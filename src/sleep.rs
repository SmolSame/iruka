//! The sleep timer: the film grows quiet and stops after a while, or at its end.
use crate::i18n::{t, tf};
use crate::player::controller::{Player, player, tab_players};
use crate::ui::toast_with_actions_for;
use gpui_kit::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MINUTES: &[u32] = &[15, 30, 45, 60, 90];
/// How long the sound takes to fade away.
const FADE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Timer {
    #[default]
    Off,
    /// the length picked, and when it is over
    At(u32, Instant),
    /// once the video that plays has ended
    End,
}

#[derive(Default)]
struct Sleep {
    timer: Timer,
    /// one per timer set, so an older one stops counting
    turn: u64,
}
impl Global for Sleep {}

pub fn timer(cx: &App) -> Timer {
    cx.try_global::<Sleep>().map_or(Timer::Off, |s| s.timer)
}

/// "28 min", for the menu.
pub fn label(cx: &App) -> String {
    match timer(cx) {
        Timer::Off => t("Off").into(),
        Timer::End => t("End of video").into(),
        Timer::At(_, at) => minutes(left(at, Instant::now())),
    }
}

pub fn minutes(left: u32) -> String {
    tf!("{0} min", left)
}

/// Whole minutes left, the one that is running included.
fn left(at: Instant, now: Instant) -> u32 {
    at.saturating_duration_since(now).as_secs().div_ceil(60) as u32
}

/// How loud the film is this long before the end, 0 to 1. Even to the ear, so not a straight line.
fn loudness(left: Duration) -> f64 {
    let f = (left.as_secs_f64() / FADE.as_secs_f64()).clamp(0., 1.);
    f.sqrt()
}

pub fn off(cx: &mut App) {
    set(Timer::Off, cx);
}

pub fn in_minutes(n: u32, cx: &mut App) {
    set(Timer::At(n, Instant::now() + Duration::from_secs(n as u64 * 60)), cx);
}

pub fn at_the_end(cx: &mut App) {
    set(Timer::End, cx);
}

fn set(timer: Timer, cx: &mut App) {
    let sleep = cx.default_global::<Sleep>();
    sleep.turn += 1;
    sleep.timer = timer;
    let turn = sleep.turn;
    fade(1., cx);
    let Timer::At(_, at) = timer else { return };
    cx.spawn(async move |cx| {
        loop {
            let left = at.saturating_duration_since(Instant::now());
            // asleep until the fade, then a step every half second
            let wait = if left > FADE { left - FADE } else { left.min(Duration::from_millis(500)) };
            cx.background_executor().timer(wait).await;
            let going = cx.update(|cx| {
                if cx.try_global::<Sleep>().is_none_or(|s| s.turn != turn) {
                    return false;
                }
                let left = at.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    stop(cx);
                    return false;
                }
                fade(loudness(left), cx);
                true
            });
            if !going {
                return;
            }
        }
    })
    .detach();
}

fn fade(to: f64, cx: &mut App) {
    for p in tab_players(cx) {
        p.update(cx, |p, _| p.set_fade(to));
    }
}

fn stop(cx: &mut App) {
    let mut playing = false;
    for p in tab_players(cx) {
        p.update(cx, |p: &mut Player, cx| {
            if p.video.is_some() && !p.paused && !p.eof {
                playing = true;
                p.set_paused(true, cx);
                cx.notify();
            }
        });
    }
    cx.default_global::<Sleep>().timer = Timer::Off;
    fade(1., cx);
    if playing {
        slept(cx);
    }
}

/// The video that plays has ended: whether it was to be the last one. Asked before anything
/// follows it.
pub fn ends_here(cx: &mut App) -> bool {
    if timer(cx) != Timer::End {
        return false;
    }
    cx.default_global::<Sleep>().timer = Timer::Off;
    slept(cx);
    true
}

/// Says why it is quiet, for whoever is still up.
fn slept(cx: &mut App) {
    let on: Arc<dyn Fn(&mut Window, &mut App)> = Arc::new(|_, cx| {
        let p = player(cx);
        p.update(cx, |p, cx| {
            if p.paused || p.eof {
                p.toggle_pause(cx);
                cx.notify();
            }
        });
    });
    let text = t("Stopped by the sleep timer");
    // later: the player may be in the middle of an update
    cx.defer(move |cx| toast_with_actions_for(cx, text, vec![(t("Keep watching").to_string().into(), on)], Duration::from_secs(60)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn the_sound_fades_only_at_the_very_end() {
        assert_eq!(loudness(Duration::from_secs(600)), 1.);
        assert_eq!(loudness(FADE), 1.);
        assert_eq!(loudness(Duration::ZERO), 0.);
        let steps: Vec<f64> = (0..=30).rev().map(|s| loudness(Duration::from_secs(s))).collect();
        assert!(steps.windows(2).all(|w| w[0] > w[1]));
    }

    #[::core::prelude::v1::test]
    fn the_running_minute_counts() {
        let now = Instant::now();
        assert_eq!(left(now + Duration::from_secs(1800), now), 30);
        assert_eq!(left(now + Duration::from_secs(1741), now), 30);
        assert_eq!(left(now + Duration::from_secs(59), now), 1);
        assert_eq!(left(now, now + Duration::from_secs(5)), 0);
    }
}
