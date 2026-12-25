//! Keeps the app's heap small (Linux with glibc), the way Fuka does.
//!
//! glibc gives every busy thread an arena of its own and each keeps the holes its
//! threads leave behind; reading YouTube's answers frees tens of megabytes that way.
#![cfg(all(target_os = "linux", target_env = "gnu"))]
use std::ffi::c_int;
use std::time::Duration;

const M_TRIM_THRESHOLD: c_int = -1;
const M_MMAP_THRESHOLD: c_int = -3;
const M_ARENA_MAX: c_int = -8;

/// How often memory the app is done with goes back to the system.
const TIDY: Duration = Duration::from_secs(60);

unsafe extern "C" {
    fn mallopt(param: c_int, value: c_int) -> c_int;
    fn malloc_trim(pad: usize) -> c_int;
}

/// Call first thing in `main`, before any other thread exists. Two arenas rather than
/// one: mpv's threads allocate while the window draws.
pub fn tune() {
    unsafe {
        mallopt(M_ARENA_MAX, 2);
        mallopt(M_MMAP_THRESHOLD, 256 * 1024);
        mallopt(M_TRIM_THRESHOLD, 1024 * 1024);
    }
}

pub fn tidy() {
    let _ = std::thread::Builder::new().name("tidy".into()).stack_size(64 * 1024).spawn(|| {
        // the first pages are loaded by then
        std::thread::sleep(Duration::from_secs(8));
        loop {
            // SAFETY: only gives up pages that hold no block in use
            unsafe { malloc_trim(0) };
            std::thread::sleep(TIDY);
        }
    });
}
