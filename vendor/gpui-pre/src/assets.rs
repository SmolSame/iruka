use crate::{DevicePixels, Pixels, Result, SharedString, Size, size};
use smallvec::SmallVec;

use image::{Delay, Frame};
use std::{
    borrow::Cow,
    fmt,
    hash::Hash,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};

/// A source of assets for this app to use.
pub trait AssetSource: 'static + Send + Sync {
    /// Load the given asset from the source path.
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>>;

    /// List the assets at the given path.
    fn list(&self, path: &str) -> Result<Vec<SharedString>>;
}

impl AssetSource for () {
    fn load(&self, _path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(None)
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

/// A unique identifier for the image cache
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ImageId(pub usize);

#[derive(PartialEq, Eq, Hash, Clone)]
#[expect(missing_docs)]
pub struct RenderImageParams {
    pub image_id: ImageId,
    pub frame_index: usize,
}

/// A picture that already lives in GPU memory, shared as a single-plane DMA-buf
/// in DRM_FORMAT_ARGB8888. The renderer samples it in place: nothing is copied.
#[cfg(target_os = "linux")]
#[derive(Clone)]
pub struct DmabufFrame {
    /// Identifies the buffer: a producer that cycles through a few buffers keeps
    /// one id for each, so the renderer imports every buffer only once.
    pub buffer_id: u64,
    /// The shared memory.
    pub fd: std::sync::Arc<std::os::fd::OwnedFd>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Bytes per row.
    pub stride: u32,
    /// Where the plane starts.
    pub offset: u32,
    /// DRM format modifier of the plane.
    pub modifier: u64,
    /// Held as long as the picture may be drawn; the producer reuses the buffer after.
    pub lease: std::sync::Arc<dyn std::any::Any + Send + Sync>,
}

/// The colours a film sheds on what is around it, see [`crate::Background::film_light`].
/// They are given to the renderer with every frame, so a page that shows them needn't be
/// painted again when they change.
pub mod film_light {
    use std::sync::Mutex;

    /// Cells across and down the film.
    pub const COLUMNS: usize = 12;
    /// See [`COLUMNS`].
    pub const ROWS: usize = 8;
    /// Red, green, blue of each cell, row by row, 0 to 1 and squared so that they mix like light.
    pub type Grid = [[f32; 4]; COLUMNS * ROWS];
    /// No light at all.
    pub const DARK: Grid = [[0.; 4]; COLUMNS * ROWS];

    static LIGHT: Mutex<Grid> = Mutex::new(DARK);

    /// The light from the next frame on.
    pub fn set(grid: &Grid) {
        *LIGHT.lock().unwrap() = *grid;
    }

    /// The light now.
    pub fn get() -> Grid {
        *LIGHT.lock().unwrap()
    }
}

/// The GPU that can draw [`DmabufFrame`]s, set by the renderer.
#[cfg(target_os = "linux")]
pub mod dmabuf {
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };

    static DEVICE: Mutex<Option<String>> = Mutex::new(None);
    static FAILED: AtomicBool = AtomicBool::new(false);

    /// Called by the renderer with the PCI address of its GPU ("0000:05:00.0").
    pub fn set_device(pci: Option<String>) {
        *DEVICE.lock().unwrap() = pci;
    }

    /// PCI address of the GPU the pictures must live on, if it can import them.
    pub fn device() -> Option<String> {
        if failed() { None } else { DEVICE.lock().unwrap().clone() }
    }

    /// The renderer could not import a picture: producers must hand over pixels instead.
    pub fn set_failed() {
        FAILED.store(true, Ordering::Relaxed);
    }

    /// Whether an import has failed.
    pub fn failed() -> bool {
        FAILED.load(Ordering::Relaxed)
    }
}

static NO_GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Called by a renderer that can't read back what it has drawn, which glass needs (OpenGL).
pub fn set_no_glass() {
    NO_GLASS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether [`crate::Glass`] is drawn as glass, not as a mere tint.
pub fn draws_glass() -> bool {
    cfg!(any(target_os = "linux", target_os = "android", target_os = "windows")) && !NO_GLASS.load(std::sync::atomic::Ordering::Relaxed)
}

static HUSKS_LOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a [`RenderImage::husk`] was to be drawn whose pixels the GPU no longer had (or
/// a second window never had): such images have to be loaded again.
pub fn husks_lost() -> bool {
    HUSKS_LOST.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn note_lost_husk() {
    HUSKS_LOST.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// A cached and processed image, in BGRA format
pub struct RenderImage {
    /// The ID associated with this image
    pub id: ImageId,
    /// The scale factor of this image on render.
    pub(crate) scale_factor: f32,
    data: SmallVec<[Frame; 1]>,
    /// The atlas has the pixels.
    uploaded: std::sync::atomic::AtomicBool,
    /// Set when the pixels here were given up, see [`RenderImage::husk`].
    gone: Option<Size<DevicePixels>>,
    #[cfg(target_os = "linux")]
    dmabuf: Option<DmabufFrame>,
}

impl PartialEq for RenderImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for RenderImage {}

impl RenderImage {
    /// Create a new image from the given data.
    pub fn new(data: impl Into<SmallVec<[Frame; 1]>>) -> Self {
        Self {
            id: Self::next_id(),
            scale_factor: 1.0,
            data: data.into(),
            uploaded: Default::default(),
            gone: None,
            #[cfg(target_os = "linux")]
            dmabuf: None,
        }
    }

    fn next_id() -> ImageId {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        ImageId(NEXT_ID.fetch_add(1, SeqCst))
    }

    /// An image of one frame that is already in GPU memory.
    #[cfg(target_os = "linux")]
    pub fn from_dmabuf(frame: DmabufFrame) -> Self {
        Self {
            id: Self::next_id(),
            scale_factor: 1.0,
            data: SmallVec::new(),
            uploaded: Default::default(),
            gone: None,
            dmabuf: Some(frame),
        }
    }

    /// The GPU picture behind this image, if it has one.
    #[cfg(target_os = "linux")]
    pub fn dmabuf(&self) -> Option<&DmabufFrame> {
        self.dmabuf.as_ref()
    }

    pub(crate) fn mark_uploaded(&self) {
        self.uploaded.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// The same image without its pixels, once they are on the GPU: drawing it needs no
    /// others for as long as `App::drop_image` isn't called for it. None while they are still
    /// wanted, and for animated images. Should the GPU lose them after all, the image isn't
    /// drawn and [`husks_lost`] says so.
    pub fn husk(&self) -> Option<Self> {
        let uploaded = self.uploaded.load(std::sync::atomic::Ordering::Relaxed);
        (uploaded && self.data.len() == 1).then(|| Self {
            id: self.id,
            scale_factor: self.scale_factor,
            data: SmallVec::new(),
            uploaded: Default::default(),
            gone: Some(self.size(0)),
            #[cfg(target_os = "linux")]
            dmabuf: None,
        })
    }

    /// Whether this is only a [`RenderImage::husk`].
    pub fn is_husk(&self) -> bool {
        self.gone.is_some()
    }

    /// Convert this image into a byte slice.
    pub fn as_bytes(&self, frame_index: usize) -> Option<&[u8]> {
        self.data
            .get(frame_index)
            .map(|frame| frame.buffer().as_raw().as_slice())
    }

    /// Get the size of this image, in pixels.
    pub fn size(&self, frame_index: usize) -> Size<DevicePixels> {
        #[cfg(target_os = "linux")]
        if let Some(f) = &self.dmabuf {
            return size(f.width.into(), f.height.into());
        }
        if let Some(size) = self.gone {
            return size;
        }
        self.data
            .get(frame_index)
            .map(|frame| {
                let (width, height) = frame.buffer().dimensions();
                size(width.into(), height.into())
            })
            .unwrap_or_default()
    }

    /// Get the size of this image, in pixels for display, adjusted for the scale factor.
    pub(crate) fn render_size(&self, frame_index: usize) -> Size<Pixels> {
        self.size(frame_index)
            .map(|v| (v.0 as f32 / self.scale_factor).into())
    }

    /// Get the delay of this frame from the previous
    pub fn delay(&self, frame_index: usize) -> Delay {
        self.data
            .get(frame_index)
            .map(|frame| frame.delay())
            .unwrap_or(Delay::from_numer_denom_ms(100, 1))
    }

    /// Get the number of frames for this image.
    pub fn frame_count(&self) -> usize {
        #[cfg(target_os = "linux")]
        if self.dmabuf.is_some() {
            return 1;
        }
        if self.gone.is_some() {
            return 1;
        }
        self.data.len()
    }
}

impl fmt::Debug for RenderImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageData")
            .field("id", &self.id)
            .field("size", &self.data.first().map(|f| f.buffer().dimensions()))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smallvec::SmallVec;

    #[test]
    fn a_husk_keeps_everything_but_the_pixels() {
        let image = RenderImage::new(smallvec::smallvec![Frame::new(image::RgbaImage::new(3, 2))]);
        assert!(image.husk().is_none());
        image.mark_uploaded();
        let husk = image.husk().unwrap();
        assert!(husk == image && husk.is_husk());
        assert_eq!((husk.size(0), husk.frame_count(), husk.as_bytes(0)), (image.size(0), 1, None));
        assert!(husk.husk().is_none());
    }

    #[test]
    fn empty_render_image_does_not_panic() {
        let image = RenderImage::new(SmallVec::new());
        assert_eq!(image.frame_count(), 0);
        assert_eq!(image.size(0), Size::default());
        assert_eq!(image.as_bytes(0), None);
        assert_eq!(image.render_size(0), Size::default());
        assert_eq!(image.delay(0), Delay::from_numer_denom_ms(100, 1));
        let _ = format!("{image:?}");
    }
}
