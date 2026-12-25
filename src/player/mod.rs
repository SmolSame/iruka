pub mod aspect;
#[cfg(target_os = "linux")]
mod gpu;
pub mod controller;
pub mod glow;
pub mod mpv;
pub mod view;
pub mod preview;
pub mod proxy;
pub mod shorts_preload;
mod captions;
pub(crate) mod sea;
