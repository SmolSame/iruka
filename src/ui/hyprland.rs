//! The picture-in-picture window under Hyprland. It floats there already, because it comes
//! with one fixed size (see GPUI's Wayland window). Staying in sight on every workspace and
//! sitting in a corner is something only the compositor can do, so it is asked to, unless
//! the user has a rule of their own for such windows.
use gpui_kit::{Pixels, Size};
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// Between the window and the edges of the screen.
const GAP: f64 = 24.;

fn socket() -> Option<PathBuf> {
    // the app may run through XWayland or a nested compositor: only its own Hyprland counts
    std::env::var_os("WAYLAND_DISPLAY").filter(|v| !v.is_empty())?;
    let which = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").filter(|v| !v.is_empty())?;
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("hypr").join(which);
    Some(dir.join(".socket.sock")).filter(|s| s.exists())
}

fn ask(socket: &PathBuf, what: &str) -> Option<String> {
    let mut s = UnixStream::connect(socket).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(what.as_bytes()).ok()?;
    let mut answer = String::new();
    s.read_to_string(&mut answer).ok()?;
    Some(answer)
}

fn list(socket: &PathBuf, what: &str) -> Vec<Value> {
    ask(socket, &format!("j/{what}")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Puts this app's window called `title` in the corner of its screen, on every workspace.
pub fn settle(title: &'static str, size: Size<Pixels>) {
    let Some(socket) = socket() else { return };
    let _ = std::thread::Builder::new().name("pip-place".into()).spawn(move || {
        let me = std::process::id() as u64;
        let find = || list(&socket, "clients").into_iter().find(|c| c["pid"].as_u64() == Some(me) && c["title"] == title && c["mapped"] == true);
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            if find().is_none() {
                continue;
            }
            // the user's own rules first
            std::thread::sleep(Duration::from_millis(150));
            let Some(window) = find() else { return };
            let monitor = list(&socket, "monitors").into_iter().find(|m| m["id"] == window["monitor"]);
            for (new, old) in orders(&window, monitor.as_ref(), (f32::from(size.width) as i64, f32::from(size.height) as i64)) {
                // Hyprland with a Lua config takes calls, the ones before it words
                if ask(&socket, &format!("dispatch {new}")).is_none_or(|a| a.trim() != "ok") {
                    ask(&socket, &format!("dispatch {old}"));
                }
            }
            return;
        }
    });
}

/// What to ask for, in Hyprland's new way and in the old one.
fn orders(window: &Value, monitor: Option<&Value>, (w, h): (i64, i64)) -> Vec<(String, String)> {
    // pinned already: somebody's rule looks after such windows
    let (Some(at), false) = (window["address"].as_str(), window["pinned"] == true) else { return Vec::new() };
    let mut all = Vec::new();
    if window["floating"] != true {
        all.push((format!("hl.dsp.window.float({{ action = \"on\", window = \"address:{at}\" }})"), format!("setfloating address:{at}")));
        all.push((format!("hl.dsp.window.resize({{ x = {w}, y = {h}, relative = false, window = \"address:{at}\" }})"), format!("resizewindowpixel exact {w} {h},address:{at}")));
    }
    if let Some((x, y)) = monitor.and_then(|m| corner(m, (w, h))) {
        all.push((format!("hl.dsp.window.move({{ x = {x}, y = {y}, relative = false, window = \"address:{at}\" }})"), format!("movewindowpixel exact {x} {y},address:{at}")));
    }
    all.push((format!("hl.dsp.window.pin({{ action = \"on\", window = \"address:{at}\" }})"), format!("pin address:{at}")));
    all
}

/// Where a window of that size sits at the bottom right, clear of bars.
fn corner(monitor: &Value, (w, h): (i64, i64)) -> Option<(i64, i64)> {
    let n = |k: &str| monitor[k].as_f64();
    let scale = n("scale").filter(|s| *s > 0.)?;
    let (mut width, mut height) = (n("width")? / scale, n("height")? / scale);
    // turned by a quarter
    if monitor["transform"].as_i64().is_some_and(|t| t % 2 == 1) {
        std::mem::swap(&mut width, &mut height);
    }
    // left, top, right, bottom
    let bar = |i: usize| monitor["reserved"][i].as_f64().unwrap_or(0.);
    let (x, y) = (n("x")? + width - bar(2) - GAP - w as f64, n("y")? + height - bar(3) - GAP - h as f64);
    Some((x.max(n("x")?) as i64, y.max(n("y")?) as i64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[::core::prelude::v1::test]
    fn the_corner_is_clear_of_bars_and_on_the_right_screen() {
        let m = json!({ "x": 1920, "y": 0, "width": 2560, "height": 1440, "scale": 1.25, "transform": 0, "reserved": [0, 40, 0, 10] });
        assert_eq!(corner(&m, (480, 270)), Some((1920 + 2048 - 24 - 480, 1152 - 10 - 24 - 270)));
        let turned = json!({ "x": 0, "y": 0, "width": 1920, "height": 1080, "scale": 1.0, "transform": 1, "reserved": [0, 0, 0, 0] });
        assert_eq!(corner(&turned, (480, 270)), Some((1080 - 24 - 480, 1920 - 24 - 270)));
        assert_eq!(corner(&json!({}), (480, 270)), None);
    }

    #[::core::prelude::v1::test]
    fn a_window_somebody_has_a_rule_for_is_left_alone() {
        let window = |floating: bool, pinned: bool| json!({ "address": "0x1", "floating": floating, "pinned": pinned });
        assert!(orders(&window(true, true), None, (480, 270)).is_empty());
        let old = |w: &Value| orders(w, None, (480, 270)).into_iter().map(|o| o.1).collect::<Vec<_>>();
        assert_eq!(old(&window(true, false)), ["pin address:0x1"]);
        assert_eq!(old(&window(false, false)), ["setfloating address:0x1", "resizewindowpixel exact 480 270,address:0x1", "pin address:0x1"]);
    }
}
