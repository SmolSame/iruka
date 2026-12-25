//! Video pictures drawn and kept on the GPU (Linux).
//!
//! The usual path asks mpv for pixels in memory, so every picture is copied off the
//! decoder, converted by the CPU, copied again and uploaded. Here mpv draws with
//! OpenGL into a few buffers allocated on the GPU that also draws the window, and the
//! window samples those buffers directly. The CPU never touches a pixel, apart from a
//! small sample now and then for the ambient colour and the black bars.
//!
//! Anything missing (another driver, no Vulkan, ...) makes [`Gl::new`] fail, and the
//! player falls back to the usual path.
use anyhow::{Context as _, Result, anyhow, bail};
use gpui_kit::gpui::{self, DmabufFrame};
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

type Ptr = *mut c_void;

const FOURCC_ARGB8888: u32 = 0x3432_5241;
const MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;
const MOD_LINEAR: u64 = 0;
const GBM_BO_USE_RENDERING: u32 = 1 << 2;

const EGL_PLATFORM_GBM: c_uint = 0x31D7;
const EGL_OPENGL_API: c_uint = 0x30A2;
const EGL_NONE: c_int = 0x3038;
const EGL_CONTEXT_MAJOR_VERSION: c_int = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: c_int = 0x30FB;
const EGL_LINUX_DMA_BUF: c_uint = 0x3270;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_LINUX_DRM_FOURCC: c_int = 0x3271;
const EGL_PLANE0_FD: c_int = 0x3272;
const EGL_PLANE0_OFFSET: c_int = 0x3273;
const EGL_PLANE0_PITCH: c_int = 0x3274;
const EGL_PLANE0_MODIFIER_LO: c_int = 0x3443;
const EGL_PLANE0_MODIFIER_HI: c_int = 0x3444;

const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_TEXTURE_MIN_FILTER: c_uint = 0x2801;
const GL_TEXTURE_MAG_FILTER: c_uint = 0x2800;
const GL_LINEAR: c_int = 0x2601;
const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_READ_FRAMEBUFFER: c_uint = 0x8CA8;
const GL_DRAW_FRAMEBUFFER: c_uint = 0x8CA9;
const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
const GL_FRAMEBUFFER_COMPLETE: c_uint = 0x8CD5;
const GL_COLOR_BUFFER_BIT: c_uint = 0x4000;
const GL_SCISSOR_TEST: c_uint = 0x0C11;
const GL_BGRA: c_uint = 0x80E1;
const GL_UNSIGNED_BYTE: c_uint = 0x1401;
const GL_RGBA8: c_int = 0x8058;
const GL_PACK_ALIGNMENT: c_uint = 0x0D05;
const GL_PIXEL_PACK_BUFFER: c_uint = 0x88EB;

/// Buffers in rotation: one on screen, one replaced but maybe still being drawn, one
/// waiting for the window, one being filled, one to spare.
const BUFFERS: usize = 5;
/// The colour / black bar sample. As tall as black bar detection needs.
const SAMPLE: (u32, u32) = (480, 270);

macro_rules! functions {
    ($name:ident { $($f:ident = $sym:literal : fn($($a:ty),*) $(-> $r:ty)?;)* }) => {
        struct $name { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl $name {
            fn load(mut find: impl FnMut(&CStr) -> Ptr) -> Result<Self> {
                Ok(Self { $($f: {
                    let p = find($sym);
                    if p.is_null() { bail!("{} is missing", $sym.to_string_lossy()); }
                    // SAFETY: the symbol has this documented signature
                    unsafe { std::mem::transmute::<Ptr, unsafe extern "C" fn($($a),*) $(-> $r)?>(p) }
                },)* })
            }
        }
    };
}

functions!(Gbm {
    create_device = c"gbm_create_device": fn(c_int) -> Ptr;
    device_destroy = c"gbm_device_destroy": fn(Ptr);
    bo_create = c"gbm_bo_create_with_modifiers2": fn(Ptr, u32, u32, u32, *const u64, c_uint, u32) -> Ptr;
    bo_destroy = c"gbm_bo_destroy": fn(Ptr);
    bo_fd = c"gbm_bo_get_fd": fn(Ptr) -> c_int;
    bo_stride = c"gbm_bo_get_stride_for_plane": fn(Ptr, c_int) -> u32;
    bo_offset = c"gbm_bo_get_offset": fn(Ptr, c_int) -> u32;
    bo_modifier = c"gbm_bo_get_modifier": fn(Ptr) -> u64;
    bo_planes = c"gbm_bo_get_plane_count": fn(Ptr) -> c_int;
});

functions!(Egl {
    get_platform_display = c"eglGetPlatformDisplay": fn(c_uint, Ptr, *const isize) -> Ptr;
    initialize = c"eglInitialize": fn(Ptr, *mut c_int, *mut c_int) -> c_uint;
    terminate = c"eglTerminate": fn(Ptr) -> c_uint;
    bind_api = c"eglBindAPI": fn(c_uint) -> c_uint;
    create_context = c"eglCreateContext": fn(Ptr, Ptr, Ptr, *const c_int) -> Ptr;
    destroy_context = c"eglDestroyContext": fn(Ptr, Ptr) -> c_uint;
    make_current = c"eglMakeCurrent": fn(Ptr, Ptr, Ptr, Ptr) -> c_uint;
    create_image = c"eglCreateImageKHR": fn(Ptr, Ptr, c_uint, Ptr, *const c_int) -> Ptr;
    destroy_image = c"eglDestroyImageKHR": fn(Ptr, Ptr) -> c_uint;
    query_modifiers = c"eglQueryDmaBufModifiersEXT": fn(Ptr, c_int, c_int, *mut u64, *mut c_uint, *mut c_int) -> c_uint;
});

functions!(GlFns {
    gen_textures = c"glGenTextures": fn(c_int, *mut c_uint);
    delete_textures = c"glDeleteTextures": fn(c_int, *const c_uint);
    bind_texture = c"glBindTexture": fn(c_uint, c_uint);
    tex_parameter = c"glTexParameteri": fn(c_uint, c_uint, c_int);
    tex_image = c"glTexImage2D": fn(c_uint, c_int, c_int, c_int, c_int, c_int, c_uint, c_uint, *const c_void);
    image_target = c"glEGLImageTargetTexture2DOES": fn(c_uint, Ptr);
    gen_framebuffers = c"glGenFramebuffers": fn(c_int, *mut c_uint);
    delete_framebuffers = c"glDeleteFramebuffers": fn(c_int, *const c_uint);
    bind_framebuffer = c"glBindFramebuffer": fn(c_uint, c_uint);
    framebuffer_texture = c"glFramebufferTexture2D": fn(c_uint, c_uint, c_uint, c_uint, c_int);
    framebuffer_status = c"glCheckFramebufferStatus": fn(c_uint) -> c_uint;
    blit = c"glBlitFramebuffer": fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_uint, c_uint);
    read_pixels = c"glReadPixels": fn(c_int, c_int, c_int, c_int, c_uint, c_uint, Ptr);
    pixel_store = c"glPixelStorei": fn(c_uint, c_int);
    bind_buffer = c"glBindBuffer": fn(c_uint, c_uint);
    disable = c"glDisable": fn(c_uint);
    finish = c"glFinish": fn();
});

type GetProc = unsafe extern "C" fn(*const c_char) -> Ptr;

/// For mpv, which looks its OpenGL functions up through this.
pub unsafe extern "C" fn get_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let gl = unsafe { &*(ctx as *const Gl) };
    unsafe { (gl.get_proc)(name) }
}

struct Buffer {
    bo: Ptr,
    image: Ptr,
    texture: c_uint,
    fbo: c_uint,
    fd: Arc<OwnedFd>,
    id: u64,
    stride: u32,
    offset: u32,
    modifier: u64,
    /// Cloned into every picture handed out: free when nobody else holds it.
    lease: Arc<()>,
}

/// Where the next picture goes.
pub struct Target {
    index: usize,
    pub fbo: c_uint,
}

/// An OpenGL context without a window, and the buffers mpv draws into.
pub struct Gl {
    egl: Egl,
    gbm: Gbm,
    gl: GlFns,
    get_proc: GetProc,
    display: Ptr,
    context: Ptr,
    device: Ptr,
    node: File,
    modifiers: Vec<u64>,
    buffers: Vec<Buffer>,
    next: usize,
    size: (u32, u32),
    sample: (c_uint, c_uint),
}

// SAFETY: used by one thread at a time; the context is released before it moves.
unsafe impl Send for Gl {}

/// The render node of the GPU that draws the window.
pub fn render_node() -> Option<std::path::PathBuf> {
    let pci = gpui::dmabuf::device()?;
    let p = std::path::PathBuf::from(format!("/dev/dri/by-path/pci-{pci}-render"));
    p.exists().then_some(p)
}

/// STREAMTUBE_GPU_VIDEO=0 goes back to the usual path.
fn wanted() -> bool {
    std::env::var("STREAMTUBE_GPU_VIDEO").map_or(true, |v| v != "0")
}

impl Gl {
    /// Boxed: mpv keeps a pointer to it. The context is current on return.
    pub fn new() -> Result<Box<Self>> {
        if !wanted() {
            bail!("switched off");
        }
        let path = render_node().context("the window's GPU can't share pictures")?;
        let node = File::options().read(true).write(true).open(&path)?;
        // SAFETY: plain C calls, checked one by one
        unsafe {
            let libgbm = Library::new("libgbm.so.1")?;
            let libegl = Library::new("libEGL.so.1")?;
            let symbol = |l: &Library, n: &CStr| l.get::<Ptr>(n.to_bytes_with_nul()).map_or(std::ptr::null_mut(), |s| *s);
            let gbm = Gbm::load(|n| symbol(&libgbm, n))?;
            let get_proc: GetProc = *libegl.get(b"eglGetProcAddress\0")?;
            let egl = Egl::load(|n| {
                let p = symbol(&libegl, n);
                if p.is_null() { get_proc(n.as_ptr()) } else { p }
            })?;
            let gl = GlFns::load(|n| get_proc(n.as_ptr()))?;
            let null = std::ptr::null_mut();
            let mut this = Box::new(Self {
                egl, gbm, gl, get_proc, node,
                display: null, context: null, device: null,
                modifiers: Vec::new(), buffers: Vec::new(), next: 0, size: (0, 0), sample: (0, 0),
            });
            // drivers don't like being unloaded: keep both for the life of the process
            std::mem::forget((libgbm, libegl));
            // from here on Drop cleans up whatever has been made
            this.device = (this.gbm.create_device)(this.node.as_raw_fd());
            if this.device.is_null() {
                bail!("gbm_create_device failed");
            }
            this.display = (this.egl.get_platform_display)(EGL_PLATFORM_GBM, this.device, std::ptr::null());
            if this.display.is_null() || (this.egl.initialize)(this.display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                bail!("EGL can't open {}", path.display());
            }
            (this.egl.bind_api)(EGL_OPENGL_API);
            let attributes = [EGL_CONTEXT_MAJOR_VERSION, 4, EGL_CONTEXT_MINOR_VERSION, 3, EGL_NONE];
            this.context = (this.egl.create_context)(this.display, null, null, attributes.as_ptr());
            if this.context.is_null() {
                bail!("no OpenGL 4.3 context");
            }
            this.make_current()?;
            this.modifiers = this.single_plane_modifiers();
            this.sample = this.sample_target()?;
            // find out now, not at the first picture, whether buffers can be made
            this.resize(64, 64)?;
            Ok(this)
        }
    }

    pub fn node_fd(&self) -> c_int {
        self.node.as_raw_fd()
    }

    pub fn make_current(&self) -> Result<()> {
        let null = std::ptr::null_mut();
        // SAFETY: our own display and context
        let ok = unsafe {
            (self.egl.bind_api)(EGL_OPENGL_API);
            (self.egl.make_current)(self.display, null, null, self.context)
        };
        if ok == 0 { Err(anyhow!("eglMakeCurrent failed")) } else { Ok(()) }
    }

    /// Lets another thread take the context over.
    pub fn release_current(&self) {
        let null = std::ptr::null_mut();
        unsafe { (self.egl.make_current)(self.display, null, null, null) };
    }

    /// Layouts this GPU can draw to that are one plane (compressed ones carry extra
    /// planes, which the window's renderer can't import), as the driver orders them.
    unsafe fn single_plane_modifiers(&self) -> Vec<u64> {
        unsafe {
            let (mut mods, mut external, mut n) = ([0u64; 128], [0 as c_uint; 128], 0);
            let ok = (self.egl.query_modifiers)(
                self.display, FOURCC_ARGB8888 as c_int, 128, mods.as_mut_ptr(), external.as_mut_ptr(), &mut n,
            );
            let n = if ok == 0 { 0 } else { n.clamp(0, 128) as usize };
            let mut good: Vec<u64> = (0..n)
                .filter(|&i| external[i] == 0 && mods[i] != MOD_INVALID)
                .map(|i| mods[i])
                .filter(|m| {
                    let bo = (self.gbm.bo_create)(self.device, 256, 256, FOURCC_ARGB8888, m, 1, GBM_BO_USE_RENDERING);
                    if bo.is_null() {
                        return false;
                    }
                    let one = (self.gbm.bo_planes)(bo) == 1;
                    (self.gbm.bo_destroy)(bo);
                    one
                })
                .collect();
            if good.is_empty() {
                good.push(MOD_LINEAR);
            }
            good
        }
    }

    unsafe fn framebuffer(&self, texture: c_uint) -> Result<c_uint> {
        unsafe {
            let mut fbo = 0;
            (self.gl.gen_framebuffers)(1, &mut fbo);
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, fbo);
            (self.gl.framebuffer_texture)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture, 0);
            let status = (self.gl.framebuffer_status)(GL_FRAMEBUFFER);
            (self.gl.bind_framebuffer)(GL_FRAMEBUFFER, 0);
            if status != GL_FRAMEBUFFER_COMPLETE {
                (self.gl.delete_framebuffers)(1, &fbo);
                bail!("framebuffer status {status:#x}");
            }
            Ok(fbo)
        }
    }

    unsafe fn texture(&self) -> c_uint {
        unsafe {
            let mut texture = 0;
            (self.gl.gen_textures)(1, &mut texture);
            (self.gl.bind_texture)(GL_TEXTURE_2D, texture);
            (self.gl.tex_parameter)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            (self.gl.tex_parameter)(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            texture
        }
    }

    unsafe fn sample_target(&self) -> Result<(c_uint, c_uint)> {
        unsafe {
            let texture = self.texture();
            let (w, h) = (SAMPLE.0 as c_int, SAMPLE.1 as c_int);
            (self.gl.tex_image)(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_BGRA, GL_UNSIGNED_BYTE, std::ptr::null());
            (self.gl.bind_texture)(GL_TEXTURE_2D, 0);
            Ok((texture, self.framebuffer(texture)?))
        }
    }

    unsafe fn buffer(&self, w: u32, h: u32) -> Result<Buffer> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        unsafe {
            let m = &self.modifiers;
            let bo = (self.gbm.bo_create)(self.device, w, h, FOURCC_ARGB8888, m.as_ptr(), m.len() as c_uint, GBM_BO_USE_RENDERING);
            if bo.is_null() {
                bail!("no buffer of {w}x{h}");
            }
            let fd = (self.gbm.bo_fd)(bo);
            if fd < 0 {
                (self.gbm.bo_destroy)(bo);
                bail!("the buffer can't be shared");
            }
            let mut b = Buffer {
                bo,
                image: std::ptr::null_mut(),
                texture: 0,
                fbo: 0,
                fd: Arc::new(OwnedFd::from_raw_fd(fd)),
                id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
                stride: (self.gbm.bo_stride)(bo, 0),
                offset: (self.gbm.bo_offset)(bo, 0),
                modifier: (self.gbm.bo_modifier)(bo),
                lease: Arc::new(()),
            };
            let made = (|| {
                let attributes = [
                    EGL_WIDTH, w as c_int,
                    EGL_HEIGHT, h as c_int,
                    EGL_LINUX_DRM_FOURCC, FOURCC_ARGB8888 as c_int,
                    EGL_PLANE0_FD, fd,
                    EGL_PLANE0_OFFSET, b.offset as c_int,
                    EGL_PLANE0_PITCH, b.stride as c_int,
                    EGL_PLANE0_MODIFIER_LO, b.modifier as u32 as c_int,
                    EGL_PLANE0_MODIFIER_HI, (b.modifier >> 32) as u32 as c_int,
                    EGL_NONE,
                ];
                let null = std::ptr::null_mut();
                b.image = (self.egl.create_image)(self.display, null, EGL_LINUX_DMA_BUF, null, attributes.as_ptr());
                if b.image.is_null() {
                    bail!("eglCreateImage failed");
                }
                b.texture = self.texture();
                (self.gl.image_target)(GL_TEXTURE_2D, b.image);
                (self.gl.bind_texture)(GL_TEXTURE_2D, 0);
                b.fbo = self.framebuffer(b.texture)?;
                Ok(())
            })();
            match made {
                Ok(()) => Ok(b),
                Err(e) => {
                    self.free(b);
                    Err(e)
                }
            }
        }
    }

    unsafe fn free(&self, b: Buffer) {
        unsafe {
            if b.fbo != 0 {
                (self.gl.delete_framebuffers)(1, &b.fbo);
            }
            if b.texture != 0 {
                (self.gl.delete_textures)(1, &b.texture);
            }
            if !b.image.is_null() {
                (self.egl.destroy_image)(self.display, b.image);
            }
            // the memory itself lives on while a picture on screen holds its fd
            (self.gbm.bo_destroy)(b.bo);
        }
    }

    fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        if self.size == (w, h) && !self.buffers.is_empty() {
            return Ok(());
        }
        for b in std::mem::take(&mut self.buffers) {
            unsafe { self.free(b) };
        }
        for _ in 0..BUFFERS {
            let b = unsafe { self.buffer(w, h)? };
            self.buffers.push(b);
        }
        self.next = 0;
        self.size = (w, h);
        Ok(())
    }

    /// A buffer nobody is showing. None when all are in use (the window is stuck).
    pub fn begin(&mut self, w: u32, h: u32) -> Result<Option<Target>> {
        self.resize(w, h)?;
        let n = self.buffers.len();
        // the one released longest ago first: the GPU may still be reading the latest
        let index = (0..n).map(|i| (self.next + i) % n).find(|&i| Arc::strong_count(&self.buffers[i].lease) == 1);
        let Some(index) = index else { return Ok(None) };
        self.next = (index + 1) % n;
        Ok(Some(Target { index, fbo: self.buffers[index].fbo }))
    }

    /// Waits for the GPU and hands the picture out.
    pub fn finish(&self, t: &Target) -> DmabufFrame {
        unsafe { (self.gl.finish)() };
        let b = &self.buffers[t.index];
        DmabufFrame {
            buffer_id: b.id,
            fd: b.fd.clone(),
            width: self.size.0,
            height: self.size.1,
            stride: b.stride,
            offset: b.offset,
            modifier: b.modifier,
            lease: b.lease.clone(),
        }
    }

    /// Reads pixels of a framebuffer back (BGRA, top row first: mpv draws unflipped).
    unsafe fn read(&self, fbo: c_uint, w: u32, h: u32) -> Vec<u8> {
        let bytes = w as usize * h as usize * 4;
        let mut data: Vec<u8> = Vec::with_capacity(bytes);
        unsafe {
            (self.gl.bind_buffer)(GL_PIXEL_PACK_BUFFER, 0);
            (self.gl.pixel_store)(GL_PACK_ALIGNMENT, 4);
            (self.gl.bind_framebuffer)(GL_READ_FRAMEBUFFER, fbo);
            (self.gl.read_pixels)(0, 0, w as c_int, h as c_int, GL_BGRA, GL_UNSIGNED_BYTE, data.as_mut_ptr().cast());
            (self.gl.bind_framebuffer)(GL_READ_FRAMEBUFFER, 0);
            data.set_len(bytes);
        }
        data
    }

    /// The whole picture, when the window turned out not to be able to show the buffer.
    pub fn read_back(&self, t: &Target) -> Vec<u8> {
        let mut data = unsafe { self.read(t.fbo, self.size.0, self.size.1) };
        data.chunks_exact_mut(4).for_each(|p| p[3] = 0xFF);
        data
    }

    /// A small copy of the picture: pixels, width, height.
    pub fn sample(&self, t: &Target) -> (Vec<u8>, u32, u32) {
        let (w, h) = SAMPLE;
        unsafe {
            (self.gl.disable)(GL_SCISSOR_TEST);
            (self.gl.bind_framebuffer)(GL_READ_FRAMEBUFFER, t.fbo);
            (self.gl.bind_framebuffer)(GL_DRAW_FRAMEBUFFER, self.sample.1);
            (self.gl.blit)(
                0, 0, self.size.0 as c_int, self.size.1 as c_int, 0, 0, w as c_int, h as c_int,
                GL_COLOR_BUFFER_BIT, GL_LINEAR as c_uint,
            );
            (self.gl.bind_framebuffer)(GL_DRAW_FRAMEBUFFER, 0);
            (self.read(self.sample.1, w, h), w, h)
        }
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        if !self.context.is_null() {
            let _ = self.make_current();
            for b in std::mem::take(&mut self.buffers) {
                unsafe { self.free(b) };
            }
            self.release_current();
        }
        // SAFETY: ours, and unused from here on
        unsafe {
            if !self.context.is_null() {
                (self.egl.destroy_context)(self.display, self.context);
            }
            if !self.display.is_null() {
                (self.egl.terminate)(self.display);
            }
            if !self.device.is_null() {
                (self.gbm.device_destroy)(self.device);
            }
        }
    }
}

/// What mpv needs to know to decode on the same GPU (mpv_opengl_drm_params_v2).
#[repr(C)]
pub struct DrmParams {
    pub fd: c_int,
    pub crtc_id: c_int,
    pub connector_id: c_int,
    pub atomic_request_ptr: *mut c_void,
    pub render_fd: c_int,
}

#[repr(C)]
pub struct InitParams {
    pub get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    pub ctx: *mut c_void,
}

#[repr(C)]
pub struct Fbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub fn api_type() -> CString {
    CString::from(c"opengl")
}
