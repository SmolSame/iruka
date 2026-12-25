//! Picks the Linux display server before the window opens.
//!
//! Some Wayland compositors (ChromeOS's Linux container among them) accept the
//! window but never show it. X11, through XWayland, works there. The choice is:
//! `IRUKA_BACKEND=x11|wayland` if set, else the "Display server" setting,
//! else X11 inside ChromeOS and Wayland elsewhere. If a Wayland window still
//! hasn't drawn anything after a while, the app restarts itself on X11 and keeps
//! that setting.
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once the main window has drawn its first frame.
static DRAWN: AtomicBool = AtomicBool::new(false);
/// Set in the environment of a copy started by the fallback.
const RELAUNCHED: &str = "IRUKA_RELAUNCHED";
/// How long a Wayland window may take to show up before falling back.
#[cfg(target_os = "linux")]
const GRACE: std::time::Duration = std::time::Duration::from_secs(12);

pub fn mark_drawn() {
    DRAWN.store(true, Ordering::Relaxed);
}

/// Whether this process was started by the fallback (it must not hand over to
/// the copy that started it).
pub fn relaunched() -> bool {
    std::env::var_os(RELAUNCHED).is_some()
}

/// Call at startup, before any threads that read the environment.
#[cfg(target_os = "linux")]
pub fn choose() {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let x11 = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());
    if !wayland || !x11 {
        // only one of them is available: nothing to choose
        return;
    }
    let forced = std::env::var("IRUKA_BACKEND").unwrap_or_default().to_lowercase();
    let setting = crate::store::settings_snapshot().display_server.clone();
    let use_x11 = match forced.as_str() {
        "x11" => true,
        "wayland" => false,
        _ => setting == "x11" || (setting == "auto" && in_chromeos()),
    };
    if use_x11 {
        // SAFETY: called from main before other threads start
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
        return;
    }
    if forced == "wayland" || setting == "wayland" || relaunched() {
        return;
    }
    // safety net: no frame on screen after a while means the window never appeared
    std::thread::spawn(|| {
        std::thread::sleep(GRACE);
        if DRAWN.load(Ordering::Relaxed) {
            return;
        }
        eprintln!("Iruka: the Wayland window didn't appear; restarting on X11 (Settings → Backend & network → Display server)");
        crate::store::update_settings(|s| s.display_server = "x11".into());
        let Ok(exe) = std::env::current_exe() else { return };
        let started = std::process::Command::new(exe)
            .args(std::env::args_os().skip(1))
            .env_remove("WAYLAND_DISPLAY")
            .env(RELAUNCHED, "1")
            .spawn();
        if started.is_ok() {
            std::process::exit(0);
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub fn choose() {}

/// ChromeOS runs Linux apps in a container that has this folder.
#[cfg(target_os = "linux")]
fn in_chromeos() -> bool {
    std::path::Path::new("/opt/google/cros-containers").is_dir() || std::env::var_os("SOMMELIER_VERSION").is_some()
}

/// A laptop with a second, NVIDIA GPU that no screen is connected to: keeps its drivers
/// out of this process. Listing the GPUs alone loads them (tens of megabytes) and wakes
/// the card up, and the window is drawn by the other GPU anyway. Anything the user has
/// set for these loaders wins. IRUKA_ALL_GPUS=1 turns this off.
///
/// # Safety
/// Changes the environment: call before other threads start.
#[cfg(target_os = "linux")]
pub unsafe fn leave_idle_nvidia_alone() {
    const TAKEN: [&str; 7] = [
        "IRUKA_ALL_GPUS",
        "VK_DRIVER_FILES",
        "VK_ICD_FILENAMES",
        "VK_LOADER_DRIVERS_SELECT",
        "VK_LOADER_DRIVERS_DISABLE",
        "__NV_PRIME_RENDER_OFFLOAD",
        "__EGL_VENDOR_LIBRARY_FILENAMES",
    ];
    // under X11 the card without a screen can be the one that draws the desktop (PRIME)
    if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|v| v.is_empty()) {
        return;
    }
    if TAKEN.iter().any(|v| std::env::var_os(v).is_some()) || !nvidia_is_idle(std::path::Path::new("/sys/class/drm")) {
        return;
    }
    unsafe { std::env::set_var("VK_LOADER_DRIVERS_DISABLE", "*nvidia*") };
    let mesa = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
    if std::path::Path::new(mesa).is_file() {
        unsafe { std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", mesa) };
    }
}

/// An NVIDIA card without a screen, next to another card with one.
#[cfg(target_os = "linux")]
fn nvidia_is_idle(drm: &std::path::Path) -> bool {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_owned();
    let (mut idle_nvidia, mut other_screen) = (false, false);
    let names: Vec<String> = std::fs::read_dir(drm)
        .map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    for card in names.iter().filter(|n| n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))) {
        let nvidia = read(drm.join(card).join("device/vendor")) == "0x10de";
        let connector = format!("{card}-");
        let screen = names.iter().any(|n| n.starts_with(&connector) && read(drm.join(n).join("status")) == "connected");
        match (nvidia, screen) {
            (true, true) => return false,
            (true, false) => idle_nvidia = true,
            (false, screen) => other_screen |= screen,
        }
    }
    idle_nvidia && other_screen
}

#[cfg(all(test, target_os = "linux"))]
mod gpu_tests {
    use super::nvidia_is_idle;

    fn drm(name: &str, cards: &[(&str, &str, &[(&str, &str)])]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("streamtube-drm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (card, vendor, outputs) in cards {
            std::fs::create_dir_all(d.join(card).join("device")).unwrap();
            std::fs::write(d.join(card).join("device/vendor"), format!("{vendor}\n")).unwrap();
            for (output, status) in *outputs {
                std::fs::create_dir_all(d.join(format!("{card}-{output}"))).unwrap();
                std::fs::write(d.join(format!("{card}-{output}/status")), format!("{status}\n")).unwrap();
            }
        }
        d
    }

    #[test]
    fn nvidia_is_left_alone_only_without_a_screen_of_its_own() {
        let laptop = drm("laptop", &[("card1", "0x10de", &[("HDMI-A-1", "disconnected")]), ("card2", "0x1002", &[("eDP-1", "connected")])]);
        assert!(nvidia_is_idle(&laptop));
        let docked = drm("docked", &[("card1", "0x10de", &[("HDMI-A-1", "connected")]), ("card2", "0x1002", &[("eDP-1", "connected")])]);
        assert!(!nvidia_is_idle(&docked));
        let desktop = drm("desktop", &[("card0", "0x10de", &[("DP-1", "connected")])]);
        assert!(!nvidia_is_idle(&desktop));
        for d in [laptop, docked, desktop] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
