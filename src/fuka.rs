//! Works together with Fuka, the music player: a video's sound can go on there from
//! the same second, the song playing there can be opened here as a video, and when
//! one of the two starts the other one pauses. The home page has a row of videos that
//! go with the last song.
//!
//! Everything goes through Fuka's own command line, so Fuka needs no changes. Where
//! it isn't installed the buttons don't show and nothing runs.
use crate::i18n::{t, tf};
use crate::media_session::{self, State};
use crate::player::controller::player;
use crate::store;
use crate::ui::{app, blocking, toast};
use futures::StreamExt;
use gpui_kit::*;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Fuka's exit code when it isn't running.
const NOT_RUNNING: i32 = 3;

/// The active video plays with its sound on.
static AUDIBLE: AtomicBool = AtomicBool::new(false);
/// `fuka watch`, ended with the app.
static WATCHER: parking_lot::Mutex<Option<Child>> = parking_lot::Mutex::new(None);

fn exe() -> Option<&'static PathBuf> {
    static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();
    EXE.get_or_init(|| {
        // another copy, or a stand-in for tests
        if let Some(p) = std::env::var_os("IRUKA_FUKA") {
            return Some(PathBuf::from(p)).filter(|p| p.is_file());
        }
        let name = if cfg!(windows) { "fuka.exe" } else { "fuka" };
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        // an app started from a menu may not have the user's own bin folder in PATH
        dirs.extend(dirs::executable_dir());
        dirs.extend(dirs::data_local_dir().filter(|_| cfg!(windows)).map(|d| d.join("Programs").join("Fuka")));
        dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
    })
    .as_ref()
}

pub fn available() -> bool {
    exe().is_some()
}

fn command(args: &[&str]) -> Option<Command> {
    let mut c = Command::new(exe()?);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    crate::api::streams::hide_window(&mut c);
    Some(c)
}

fn run(args: &[&str]) -> Option<(i32, String)> {
    let out = command(args)?.output().ok()?;
    Some((out.status.code()?, String::from_utf8_lossy(&out.stdout).into_owned()))
}

#[derive(Clone, Debug, PartialEq)]
struct Now {
    /// playing, or loading a song to play
    playing: bool,
    /// still loading
    loading: bool,
    id: String,
    title: String,
    position: f64,
    /// the id is a YouTube video's
    youtube: bool,
}

fn parse(json: &str) -> Option<Now> {
    let v: Value = serde_json::from_str(json).ok()?;
    let track = v.get("track")?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let id = text(track, "id");
    let youtube = text(&v, "provider") == "youtube" && id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let state = text(&v, "state");
    Some(Now { playing: state == "playing" || state == "loading", loading: state == "loading", id, title: text(track, "title"), position: v.get("position").and_then(Value::as_f64).unwrap_or(0.0), youtube })
}

fn now() -> Option<Now> {
    run(&["current"]).filter(|(code, _)| *code == 0).and_then(|(_, out)| parse(&out))
}

/// The last YouTube song Fuka played, as (video id, title): asked from it when it runs,
/// else as it was last seen here.
pub fn last_song() -> Option<(String, String)> {
    if !available() || crate::incognito::active() {
        return None;
    }
    if let Some(n) = now() {
        remember(&n);
    }
    serde_json::from_str(&store::kv_get(LAST_SONG)?).ok()
}

const LAST_SONG: &str = "fuka_song";

fn remember(n: &Now) {
    static SAVED: parking_lot::Mutex<String> = parking_lot::Mutex::new(String::new());
    if !n.youtube || crate::incognito::active() || std::mem::replace(&mut *SAVED.lock(), n.id.clone()) == n.id {
        return;
    }
    store::kv_set(LAST_SONG, &serde_json::json!([n.id, n.title]).to_string());
}

/// A position as `fuka seek` takes it (a bare number would be a percentage).
fn clock(t: f64) -> String {
    let s = t.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Plays a video's sound in Fuka from `at`, starting Fuka first if need be.
fn play_at(id: &str, at: f64) -> bool {
    let link = format!("https://music.youtube.com/watch?v={id}");
    let before = now();
    let Some((mut code, _)) = run(&["play", &link]) else { return false };
    let mut patience = Duration::from_secs(10);
    if code == NOT_RUNNING {
        let Some(mut c) = command(&[&link]) else { return false };
        code = if c.stdout(Stdio::null()).spawn().is_ok() { 0 } else { 1 };
        patience = Duration::from_secs(30);
    }
    if code != 0 {
        return false;
    }
    let since = Instant::now();
    let mut placed = false;
    while since.elapsed() < patience {
        std::thread::sleep(Duration::from_millis(150));
        // the song that was on before may still show for a moment
        let old = |n: &Now| before.as_ref().is_some_and(|b| b.id == n.id) && n.id != id;
        let Some(n) = now().filter(|n| n.playing && !old(n)) else { continue };
        // it takes a position while it still loads, so the beginning isn't heard first
        if !placed {
            placed = at < 3.0 || run(&["seek", &clock(at)]).is_some_and(|(code, _)| code == 0);
        } else if !n.loading {
            // the load may have started over from the beginning
            if at >= 3.0 && n.position + 5.0 < at {
                run(&["seek", &clock(at)]);
            }
            return true;
        }
    }
    false
}

/// "Continue in Fuka": the active video pauses here and its sound goes on there.
pub fn continue_there(cx: &mut App) {
    let p = player(cx);
    let (id, at) = {
        let p = p.read(cx);
        let Some(video) = &p.video else { return };
        (video.id.clone(), p.time)
    };
    p.update(cx, |p, cx| {
        p.set_paused(true, cx);
        cx.notify();
    });
    toast(cx, t("Continuing in Fuka…").to_string());
    cx.spawn(async move |cx| {
        if !blocking(move || play_at(&id, at)).await {
            cx.update(|cx| toast(cx, t("Fuka couldn't play this video").to_string()));
        }
    })
    .detach();
}

/// Opens the song playing in Fuka here, at the same position.
pub fn continue_here(window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let song = blocking(|| {
                let song = now().filter(|n| n.youtube)?;
                run(&["pause"]);
                Some(song)
            })
            .await;
            let _ = cx.update(|window, cx| match song {
                Some(s) => {
                    let id = s.id.clone();
                    app::navigate_in_current_tab(app::Route::Watch { id: s.id, playlist: None, start: Some(s.position).filter(|t| *t > 0.0) }, window, cx);
                    // the video that was already open, paused when it went to Fuka
                    player(cx).update(cx, |p, cx| {
                        if p.paused && p.video.as_ref().is_some_and(|v| v.id == id) {
                            p.set_paused(false, cx);
                            cx.notify();
                        }
                    });
                }
                None => toast(cx, t("Fuka isn't playing a YouTube song").to_string()),
            });
        })
        .detach();
}

fn take_turns() -> bool {
    store::settings_snapshot().fuka_turns
}

pub fn init(cx: &mut App) {
    if !available() {
        return;
    }
    // this side starts: Fuka pauses
    media_session::follow(cx, |snapshot, _, cx| {
        let audible = snapshot.is_some_and(|s| s.state == State::Playing) && {
            let p = player(cx).read(cx);
            !p.loading && !p.muted && p.volume > 0.0
        };
        if audible && !AUDIBLE.swap(true, Ordering::Relaxed) && take_turns() {
            std::thread::spawn(|| {
                if now().is_some_and(|n| n.playing) {
                    run(&["pause"]);
                }
            });
        } else if !audible {
            AUDIBLE.store(false, Ordering::Relaxed);
        }
    });

    // Fuka starts: this side pauses
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<String>();
    std::thread::spawn(move || watch(tx));
    cx.spawn(async move |cx| {
        while let Some(title) = rx.next().await {
            cx.update(|cx| {
                if !AUDIBLE.load(Ordering::Relaxed) || !take_turns() {
                    return;
                }
                media_session::apply(media_session::Command::Pause, cx);
                toast(cx, tf!("Paused for Fuka: {0}", title));
            });
        }
    })
    .detach();
    cx.on_app_quit(|_| {
        if let Some(mut child) = WATCHER.lock().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        std::future::ready(())
    })
    .detach();
}

/// Reports each time Fuka goes from silent to playing, for as long as the app runs.
fn watch(tx: futures::channel::mpsc::UnboundedSender<String>) {
    // Fuka was away when last looked for, so finding it playing means it just started
    let mut away = false;
    loop {
        if let Some(mut child) = command(&["watch"]).and_then(|mut c| c.stdout(Stdio::piped()).spawn().ok()) {
            let out = child.stdout.take();
            *WATCHER.lock() = Some(child);
            let mut playing = !away;
            for line in out.into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
                let Some(now) = parse(&line) else { continue };
                remember(&now);
                if now.playing && !playing && tx.unbounded_send(now.title).is_err() {
                    return;
                }
                playing = now.playing;
            }
            if let Some(mut child) = WATCHER.lock().take() {
                let _ = child.wait();
            }
        }
        away = true;
        // looking for Fuka again only matters while something can be paused
        std::thread::sleep(Duration::from_secs(5));
        while !AUDIBLE.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn reads_what_fuka_prints() {
        let n = parse(r#"{"state":"playing","track":{"id":"fCXGn9Mrz2c","title":"Chocolate","duration":131},"position":59,"provider":"youtube"}"#).unwrap();
        assert_eq!(n, Now { playing: true, loading: false, id: "fCXGn9Mrz2c".into(), title: "Chocolate".into(), position: 59.0, youtube: true });
        // between two songs it is still on, so the next one is no new start
        assert!(parse(r#"{"state":"loading","track":{"id":"fCXGn9Mrz2c"}}"#).unwrap().playing);
        // a local file or another service's song has no video to open
        assert!(!parse(r#"{"state":"paused","track":{"id":"fCXGn9Mrz2c"},"provider":"local"}"#).unwrap().youtube);
        assert!(!parse(r#"{"state":"paused","track":{"id":"/music/a.flac"},"provider":"youtube"}"#).unwrap().youtube);
        assert!(parse("null").is_none());
    }

    #[::core::prelude::v1::test]
    fn positions_are_never_percentages() {
        assert_eq!(clock(5.9), "0:05");
        assert_eq!(clock(90.0), "1:30");
        assert_eq!(clock(3723.0), "1:02:03");
    }
}
