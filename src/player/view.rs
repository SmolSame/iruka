//! Video surface + YouTube-style controls.
use super::aspect;
use super::controller::{KeyboardFeedback, Player, CAPTION_MARGIN, caption_align_at, caption_align_frac, caption_size_at, caption_size_frac, caption_size_percent};
use crate::i18n::{t as translate, tf};
use crate::api::json::format_duration;
use crate::api::services;
use crate::store;
use crate::ui::app::{Route, UiState, navigate};
use crate::ui::{icon, pal};
use gpui_kit::*;
use gpui_kit::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn playback_error_message(error: &str) -> String {
    if let Some((_, signed_in_error)) = error.rsplit_once("\nyt-dlp (signed in): ") {
        return if crate::api::streams::verification_requested(signed_in_error) {
            crate::i18n::t("YouTube requested verification again when opening this video with your account.").into()
        } else if signed_in_error == "No playable stream found" {
            crate::i18n::t("No playable stream found").into()
        } else {
            crate::ui::friendly_error(signed_in_error)
        };
    }
    if error == "No playable stream found" {
        return crate::i18n::t("No playable stream found").into();
    }
    let lower = error.to_ascii_lowercase();
    if lower.contains("sign in to confirm") && (lower.contains("not a bot") || lower.contains("your age")) {
        let msg = if crate::incognito::active() {
            "YouTube blocked anonymous playback for this video. Turn off Incognito to play it with your account."
        } else if crate::api::web::connected() {
            "YouTube requested verification before providing a video stream."
        } else {
            "YouTube blocked anonymous playback for this video. Connect “YouTube watch history” in Settings to play it with your account, or try another network."
        };
        return crate::i18n::t(msg).into();
    }
    crate::ui::friendly_error(error)
}

/// Captions are text: past roughly 1080p the extra pixels are invisible but
/// still cost a full frame conversion, so the caption-driven growth stops there.
const CAPTION_MAX_W: f32 = 1920.0;
const CAPTION_MAX_H: f32 = 1080.0;
/// Round the caption render target to whole steps so resizing the window
/// doesn't reallocate the frame every pixel.
const CAPTION_STEP: f32 = 64.0;

/// How many times the video's native size mpv renders at.
///
/// Rendering at the video's size keeps low-resolution playback cheap, but mpv
/// rasterizes subtitles into the same frame: at 144p they are 144p text scaled
/// up with the picture (#364). When captions are visible, grow the target
/// toward the player's on-screen size, capped at 1080p for text, so the
/// subtitles stay sharp without converting a 4K-sized frame for a 144p video.
///
/// With `full` the frame stays at the video's native size (still capped at 4K)
/// and the GPU does the downscaling, instead of mpv shrinking it with its fast
/// bilinear scaler (#378).
fn render_scale(vw: f32, vh: f32, aw: f32, ah: f32, crops: bool, captions: bool, full: bool) -> f32 {
    let max = (3840.0 / vw).min(2160.0 / vh);
    let cap = max.min(1.0);
    let crop = if crops { 1.35 } else { 1.0 };
    let need = (aw / (vw * cap)).max(ah / (vh * cap)) * crop;
    // `full` deliberately ignores the crop multiplier: keep the native frame and
    // let the GPU upscale a cropped view instead of shrinking the source first.
    // Otherwise round the scale in eighths, so resizing the window doesn't change
    // the size every frame.
    let mut k = if full { cap } else { cap * ((need * 8.0).ceil() / 8.0).clamp(0.25, 1.0) };
    if captions {
        let screen = ((aw / vw).max(ah / vh) * crop)
            .min(max)
            .min((CAPTION_MAX_W / vw).min(CAPTION_MAX_H / vh));
        let target = (vh * screen / CAPTION_STEP).ceil() * CAPTION_STEP;
        k = k.max((target / vh).min(max));
    }
    k
}

#[cfg(test)]
mod playback_error_tests {
    use super::playback_error_message;

    #[::core::prelude::v1::test]
    fn explains_youtube_bot_check_errors() {
        let message = playback_error_message("visionOS: Sign in to confirm you’re not a bot");
        assert!(message.contains("anonymous playback"));
        assert!(message.contains("try another network."));
    }

    #[::core::prelude::v1::test]
    fn explains_incognito_anonymous_playback_errors() {
        let _guard = crate::incognito::TestGuard::enable();
        let message = playback_error_message("visionOS: Sign in to confirm you’re not a bot");
        assert!(message.contains("Turn off Incognito"));
    }

    #[::core::prelude::v1::test]
    fn keeps_unrelated_playback_errors() {
        let error = "Playback error: invalid parameter";
        assert_eq!(playback_error_message(error), error);
    }

    #[::core::prelude::v1::test]
    fn keeps_the_premature_end_notice() {
        let error = "Playback stopped before the end of the video.";
        assert_eq!(playback_error_message(error), error);
    }
}

#[cfg(test)]
mod render_scale_tests {
    use super::render_scale;

    #[::core::prelude::v1::test]
    fn low_resolution_captions_render_at_a_sharp_size() {
        // 144p in a 1200x675 window at 2x: 144p video, but text rasterized at
        // 1080p (rounded up to 64-pixel steps) instead of 144p.
        let k = render_scale(256.0, 144.0, 2400.0, 1350.0, false, true, false);
        let height = 144.0 * k;
        assert!((height - 1088.0).abs() < 0.001, "{height}");
        // Without captions the frame stays at the video's native size.
        assert_eq!(
            render_scale(256.0, 144.0, 2400.0, 1350.0, false, false, false),
            1.0
        );
    }

    #[::core::prelude::v1::test]
    fn caption_growth_is_capped_at_1080p() {
        // The cap keeps a 144p video in a 4K-sized player from rendering a 4K frame.
        let k = render_scale(256.0, 144.0, 3840.0, 2160.0, false, true, false);
        assert!(144.0 * k <= 1088.0 + 0.001, "{k}");
    }

    #[::core::prelude::v1::test]
    fn caption_size_moves_in_64_pixel_steps() {
        let base = render_scale(256.0, 144.0, 640.0, 360.0, false, true, false);
        let resized = render_scale(256.0, 144.0, 640.0, 361.0, false, true, false);
        let next = render_scale(256.0, 144.0, 640.0, 385.0, false, true, false);
        assert_eq!(base, resized);
        assert!((144.0 * base - 384.0).abs() < 0.001, "{base}");
        assert!((144.0 * next - 448.0).abs() < 0.001, "{next}");
    }

    #[::core::prelude::v1::test]
    fn captions_do_not_make_a_large_video_render_larger() {
        let k = render_scale(2560.0, 1440.0, 2400.0, 1350.0, false, true, false);
        assert!((k - 1.0).abs() < 0.001, "{k}");
    }

    #[::core::prelude::v1::test]
    fn a_small_player_keeps_the_ordinary_render_size() {
        // 1080p in a 640x360 (2x) window: captions must not force a bigger frame.
        let base = render_scale(1920.0, 1080.0, 640.0, 360.0, false, false, false);
        assert_eq!(
            render_scale(1920.0, 1080.0, 640.0, 360.0, false, true, false),
            base
        );
    }

    #[::core::prelude::v1::test]
    fn cropping_captions_respects_the_caption_cap() {
        // Auto-crop enlarges the frame by 1.35x, but the caption cap still wins.
        let k = render_scale(256.0, 144.0, 2400.0, 1350.0, true, true, false);
        assert!(144.0 * k <= 1088.0 + 0.001, "{k}");
    }

    #[::core::prelude::v1::test]
    fn captions_stay_within_the_4k_render_cap() {
        let k = render_scale(7680.0, 4320.0, 3840.0, 2160.0, false, true, false);
        assert!((k - 0.5).abs() < 0.001, "{k}");
        assert!(7680.0 * k <= 3840.0 + 0.5);
    }

    #[::core::prelude::v1::test]
    fn full_resolution_skips_downscaling_but_keeps_the_4k_cap() {
        // 1440p in a 1080p-sized player: normally shrunk, native with the setting.
        let windowed = render_scale(2560.0, 1440.0, 1920.0, 1080.0, false, false, false);
        assert!((windowed - 0.75).abs() < 0.001, "{windowed}");
        assert_eq!(render_scale(2560.0, 1440.0, 1920.0, 1080.0, false, false, true), 1.0);
        // 8K still renders at 4K: no frame conversion at 8K.
        assert_eq!(render_scale(7680.0, 4320.0, 3840.0, 2160.0, false, false, true), 0.5);
    }

    #[::core::prelude::v1::test]
    fn full_resolution_ignores_the_crop_multiplier() {
        // Cropping normally asks for 1.35x the player size: 4K in a 2600x1400
        // player renders at 0.75 without it and 1.0 with it.
        assert_eq!(render_scale(3840.0, 2160.0, 2600.0, 1400.0, false, false, false), 0.75);
        assert_eq!(render_scale(3840.0, 2160.0, 2600.0, 1400.0, true, false, false), 1.0);
        // Full keeps the native frame either way: the GPU upscales the cropped view.
        assert_eq!(render_scale(3840.0, 2160.0, 2600.0, 1400.0, false, false, true), 1.0);
        assert_eq!(render_scale(3840.0, 2160.0, 2600.0, 1400.0, true, false, true), 1.0);
    }
}

/// A subtitle language's name in the language of the app.
fn language_name(code: &str) -> String {
    crate::locale::CAPTION_LANGUAGES.iter().find(|(c, _)| *c == code).map_or_else(|| code.to_string(), |(_, name)| translate(name).to_string())
}

/// Whether a caption track's name still needs the app's "(auto-generated)" label.
/// YouTube already puts the label, in the app's language, in the names it sends
/// ("الإنجليزية (تم إنشاؤها تلقائياً)"). Looking only for the English "auto" added
/// a second copy in every language whose word for it doesn't contain "auto".
fn needs_auto_label(name: &str, lang: &str, label: &str) -> bool {
    let name_lc = name.to_lowercase();
    let label_text = label
        .trim()
        .trim_matches(|c| matches!(c, '(' | ')' | '（' | '）'))
        .trim()
        .to_lowercase();
    if name_lc.contains("auto") || (!label_text.is_empty() && name_lc.contains(&label_text)) {
        return false;
    }
    // yt-dlp calls its original ASR track "English (Original)": no label yet.
    // Any other name ending in a parenthesis already has YouTube's own label.
    lang.ends_with("-orig") || !name.trim_end().ends_with([')', '）'])
}

#[cfg(test)]
mod auto_label_tests {
    use super::needs_auto_label;

    #[::core::prelude::v1::test]
    fn does_not_repeat_the_label_youtube_already_localized() {
        // Arabic: the name from YouTube already carries the app's own wording.
        assert!(!needs_auto_label("الإنجليزية (تم إنشاؤها تلقائياً)", "en", " (تم إنشاؤها تلقائياً)"));
        // A wording that differs from the app's is still recognised by its parenthesis.
        assert!(!needs_auto_label("английский (создано автоматически)", "en", " (автоматически создано)"));
        assert!(!needs_auto_label("English (auto-generated)", "en", " (auto-generated)"));
    }

    #[::core::prelude::v1::test]
    fn adds_the_label_when_the_name_has_none() {
        assert!(needs_auto_label("French", "fr", " (auto-generated)"));
        assert!(needs_auto_label("English (Original)", "en-orig", " (auto-generated)"));
        assert!(needs_auto_label("", "en", " (auto-generated)"));
    }
}

/// YouTube's frame-rate marker: 60 fps (59.94 included) and 50 fps get a
/// suffix, ordinary rates do not. A 50 fps stream must not be labelled "60".
fn fps_suffix(fps: f64) -> &'static str {
    if fps >= 59.5 {
        "60"
    } else if fps >= 49.5 {
        "50"
    } else {
        ""
    }
}

/// Quality menu label: "1080p50 HD", "2160p60 4K", "4320p 8K".
fn quality_label(q: u32, fps: f64) -> String {
    let badge = match q {
        4320.. => " 8K",
        2160.. => " 4K",
        720.. => " HD",
        _ => "",
    };
    format!("{q}p{}{badge}", fps_suffix(fps))
}

#[cfg(test)]
mod quality_label_tests {
    use super::{fps_suffix, quality_label};

    #[test]
    fn marks_high_frame_rates_and_resolutions() {
        assert_eq!(quality_label(1080, 60.0), "1080p60 HD");
        assert_eq!(quality_label(2160, 59.94), "2160p60 4K");
        assert_eq!(quality_label(4320, 60.0), "4320p60 8K");
        assert_eq!(quality_label(1080, 30.0), "1080p HD");
        assert_eq!(quality_label(480, 0.0), "480p");
    }

    #[test]
    fn fifty_fps_is_not_labelled_sixty() {
        assert_eq!(fps_suffix(50.0), "50");
        assert_eq!(fps_suffix(59.94), "60");
        assert_eq!(fps_suffix(49.4), "");
        assert_eq!(quality_label(1080, 50.0), "1080p50 HD");
    }
}

#[cfg(test)]
mod speed_slider_tests {
    use super::{chip_label, frac_to_speed, speed_to_frac};

    #[::core::prelude::v1::test]
    fn slider_ends_are_quarter_and_double_speed() {
        assert_eq!(frac_to_speed(0.0), 0.25);
        assert_eq!(frac_to_speed(1.0), 2.0);
    }

    #[::core::prelude::v1::test]
    fn normal_speed_sits_in_the_middle() {
        assert_eq!(speed_to_frac(1.0), 0.5);
        assert_eq!(frac_to_speed(0.5), 1.0);
    }

    #[::core::prelude::v1::test]
    fn dragging_snaps_to_steps_of_0_05() {
        assert_eq!(frac_to_speed(0.6), 1.2);
        assert_eq!(frac_to_speed(0.25), 0.65);
        for s in [0.25, 0.65, 0.95, 1.25, 1.5, 2.0] {
            assert_eq!(frac_to_speed(speed_to_frac(s)), s);
        }
    }

    #[::core::prelude::v1::test]
    fn speeds_above_the_slider_pin_the_thumb_to_the_end() {
        assert_eq!(speed_to_frac(3.0), 1.0);
        assert_eq!(speed_to_frac(0.1), 0.0);
    }

    #[::core::prelude::v1::test]
    fn chips_are_labelled_like_youtube() {
        let labels: Vec<_> = [1.0, 1.25, 1.5, 1.75, 2.0, 3.0].iter().map(|&s| chip_label(s)).collect();
        assert_eq!(labels, ["1.0", "1.25", "1.5", "1.75", "2.0", "3.0"]);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Main,
    Quality,
    Speed,
    Captions,
    /// Subtitles/CC > Auto-translate
    Translate,
    Sleep,
    Audio,
    Equalizer,
    Aspect,
    Rotation,
    AudioOnly,
    Ambient,
    Annotations,
    /// Subtitles/CC > Options: how captions look
    CaptionOptions,
    CaptionPick(CapField),
    CaptionSize,
}

/// One caption look setting, picked from Subtitles/CC > Options (saved with the settings).
#[derive(Clone, Copy, PartialEq)]
enum CapField {
    Font,
    Color,
    Opacity,
    Background,
    BgColor,
    BgOpacity,
    Edge,
}

pub struct PlayerView {
    player: Entity<Player>,
    /// Repaints "Stats for nerds" every second while it's open (one task, not one per frame)
    stats_tick: Option<Task<()>>,
    pub mini: bool,
    /// shown in the picture-in-picture window
    pub pip: bool,
    show_until: Instant,
    hovering: bool,
    menu: Option<Menu>,
    /// the whole player, measured each frame (captions sit above the controls)
    root_bounds: Rc<Cell<Bounds<Pixels>>>,
    menu_closed_at: std::time::Instant,
    seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    vol_bounds: Rc<Cell<Bounds<Pixels>>>,
    speed_bounds: Rc<Cell<Bounds<Pixels>>>,
    cap_bounds: Rc<Cell<Bounds<Pixels>>>,
    align_bounds: Rc<Cell<Bounds<Pixels>>>,
    hover_frac: Option<f32>,
    drag_seek: Option<f32>,
    /// A press near the seek bar started a seek; the click layer ignores it.
    zone_seek: Option<Instant>,
    drag_vol: bool,
    drag_speed: bool,
    drag_cap: Option<u32>,
    drag_align: Option<&'static str>,
    /// pointer on the volume button/slider: in the narrow (Shorts) frame the slider
    /// only slides out then, like YouTube's
    vol_hover: bool,
    /// how far a touchpad went on the speed button or the seek bar
    wheel_way: f32,
    last_click: Option<Instant>,
    /// left button held on the video; after a moment it plays at 2x
    press: Option<Instant>,
    press_boosted: bool,
    /// picture-in-picture: where a left press on the video started; moving
    /// from there drags the whole window, like a browser's PiP
    pip_press: Option<Point<Pixels>>,
    /// the last press moved the PiP window, so its release is not a click
    pip_moved: bool,
    /// a window move was just requested; the system echoes it as a press
    pip_move_echo: bool,
    /// the player's area, for placing annotations over the picture
    area: Rc<Cell<Bounds<Pixels>>>,
    /// the annotation under the pointer (shows a highlight's rollover text)
    hover_annotation: Option<String>,
    /// whether the controls were showing at the last render (see `render`)
    controls_shown: bool,
    /// the seek bar's water; shared with the canvas that paints it
    sea: Rc<RefCell<super::sea::Sea>>,
    /// the colour of its played part
    shade: super::tint::Shade,
    /// the pointer is on the bar over the film, which stays as long as it is
    over_bar: bool,
    /// the pointer is on the controls under the film
    over_dock: bool,
    /// the controls were under the film at the last render
    docked: bool,
    /// how far a wide film is moved up from the middle of the theater
    up: f32,
    /// the controls are on the page under it, where they needn't go away
    under: bool,
    /// the window this was drawn in, and what in it can be painted again by itself
    window: Option<AnyWindowHandle>,
    film: Rc<RefCell<Film>>,
    line: Rc<RefCell<Line>>,
    /// the seek bar is in the drawn window (not the mini player's thin line)
    line_shown: bool,
    /// the position the controls were drawn with
    drawn_at: f64,
    _subs: [Subscription; 2],
}

/// The picture in the drawn window: the next one of the same size only has to take its place.
#[derive(Default)]
struct Film {
    live: Live,
    size: Size<DevicePixels>,
    paint: Option<Rc<dyn Fn(std::sync::Arc<RenderImage>, &mut Window)>>,
}

/// The seek bar in the drawn window.
#[derive(Default)]
struct Line {
    live: Live,
    paint: Option<Rc<dyn Fn(&mut Window)>>,
}

impl PlayerView {
    pub fn new(player: Entity<Player>, mini: bool, cx: &mut Context<Self>) -> Self {
        let subs = [
            cx.observe(&player, |_, _, cx| cx.notify()),
            cx.subscribe(&player, |this: &mut Self, _, event: &crate::player::controller::PlayerEvent, cx| {
                if matches!(event, crate::player::controller::PlayerEvent::Picture) && !this.touch_up(true, cx) {
                    cx.notify();
                }
            }),
        ];
        Self {
            stats_tick: None,
            player,
            mini,
            pip: false,
            show_until: Instant::now() + Duration::from_secs(3),
            hovering: false,
            menu: None,
            root_bounds: Rc::new(Cell::new(Bounds::default())),
            menu_closed_at: std::time::Instant::now() - std::time::Duration::from_secs(5),
            seek_bounds: Rc::new(Cell::new(Bounds::default())),
            vol_bounds: Rc::new(Cell::new(Bounds::default())),
            speed_bounds: Rc::new(Cell::new(Bounds::default())),
            cap_bounds: Rc::new(Cell::new(Bounds::default())),
            align_bounds: Rc::new(Cell::new(Bounds::default())),
            hover_frac: None,
            drag_seek: None,
            zone_seek: None,
            drag_vol: false,
            drag_speed: false,
            drag_cap: None,
            drag_align: None,
            vol_hover: false,
            wheel_way: 0.,
            last_click: None,
            press: None,
            press_boosted: false,
            pip_press: None,
            pip_moved: false,
            pip_move_echo: false,
            area: Rc::new(Cell::new(Bounds::default())),
            hover_annotation: None,
            controls_shown: true,
            sea: Rc::new(RefCell::new(super::sea::Sea::new())),
            shade: Default::default(),
            over_bar: false,
            over_dock: false,
            docked: false,
            up: 0.,
            under: false,
            window: None,
            film: Default::default(),
            line: Default::default(),
            line_shown: false,
            drawn_at: 0.,
            _subs: subs,
        }
    }

    fn poke(&mut self, cx: &mut Context<Self>) {
        let hide = Duration::from_millis(store::settings_snapshot().controls_hide_ms.max(800));
        self.show_until = Instant::now() + hide;
        cx.notify();
        let until = self.show_until;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(hide + Duration::from_millis(100)).await;
            let _ = this.update(cx, |v, cx| {
                if v.show_until == until {
                    // the pointer goes with the controls while it's over the video,
                    // and comes back with them when the mouse moves
                    if v.hovering && !v.mini && !v.over_dock && !v.controls_visible() {
                        cx.hide_cursor_until_mouse_moves();
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Asks for the seek bar's next frame. While something answers to the pointer that is
    /// the whole window's; for the water alone only the line is painted again (`touch_up`),
    /// some 60 times a second for waves. The slow swell of a playing film moves on with its
    /// pictures, and by itself only when those are few.
    fn keep_flowing(&mut self, motion: super::sea::Motion, window: &mut Window, cx: &mut Context<Self>) {
        use super::sea::Motion;
        match motion {
            Motion::Still => return,
            Motion::Lively => return window.request_animation_frame(),
            Motion::Calm | Motion::Waves => {}
        }
        if std::mem::replace(&mut self.sea.borrow_mut().ticking, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let mut waves = motion == Motion::Waves;
            loop {
                cx.background_executor().timer(Duration::from_millis(if waves { 16 } else { 33 })).await;
                let again = this.update(cx, |v, cx| {
                    let painted = v.line_shown && {
                        let lately = v.sea.borrow().idle_for() < Duration::from_millis(if waves { 13 } else { 45 });
                        let painted = lately || v.touch_up(false, cx);
                        if !painted {
                            cx.notify();
                        }
                        painted
                    };
                    let motion = v.sea.borrow().motion();
                    waves = motion == Motion::Waves;
                    let again = painted && matches!(motion, Motion::Calm | Motion::Waves);
                    v.sea.borrow_mut().ticking = again;
                    again
                });
                if !again.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// What the seek bar's water answers to right now.
    fn sea_input(&self, pl: &Player) -> super::sea::Input {
        let (time, duration) = (self.drag_seek.map(|f| f as f64 * pl.duration).unwrap_or(pl.time), pl.duration);
        super::sea::Input {
            frac: if duration > 0.0 { (time / duration) as f32 } else { 0.0 },
            hover: self.hover_frac.filter(|_| duration > 0.0 && self.hovering),
            down: self.drag_seek.is_some(),
            playing: !(pl.paused || pl.loading || pl.buffering),
            waves: store::settings_snapshot().water_bar,
        }
    }

    /// Paints the film's next `picture` and the seek bar where they are in the drawn window.
    /// Drawing the window for them takes several times as long, and nothing else in it has
    /// changed. False when it has to be drawn after all.
    fn touch_up(&mut self, picture: bool, cx: &mut Context<Self>) -> bool {
        let Some(window) = self.window else { return false };
        window.update(cx, |_, window, cx| self.touch_up_in(picture, window, cx)).unwrap_or(false)
    }

    fn touch_up_in(&mut self, picture: bool, window: &mut Window, cx: &mut App) -> bool {
        if window.draw_pending() {
            return true;
        }
        let (film, line) = (self.film.borrow(), self.line.borrow());
        let (film_live, line_live) = (window.is_live(&film.live), window.is_live(&line.live));
        if !film_live && !line_live {
            // not in the window (the mini player's view, while the page shows the film)
            return picture;
        }
        let pl = self.player.read(cx);
        // the clock goes on, or the thin line of the mini player by half a pixel
        let step = f32::from(self.seek_bounds.get().size.width) as f64 * (pl.time - self.drawn_at).abs() / pl.duration.max(1.);
        if line_live && pl.time as u64 != self.drawn_at as u64 || self.mini && step >= 0.5 {
            return false;
        }
        if line_live {
            let (input, width) = (self.sea_input(pl), self.sea.borrow().width());
            self.sea.borrow_mut().observe(input, width, true);
            if self.sea.borrow().motion() == super::sea::Motion::Lively {
                return false;
            }
            self.shade.flow(pl.tint.colour.filter(|_| store::settings_snapshot().bar_colours));
            let Some(paint) = &line.paint else { return false };
            if !window.repaint_live(&line.live, |window| paint(window)) {
                return false;
            }
        }
        if film_live && picture {
            let Some((frame, paint)) = self.player.read(cx).frame.clone().zip(film.paint.clone()).filter(|(f, _)| f.size(0) == film.size) else { return false };
            if !window.repaint_live(&film.live, |window| paint(frame, window)) {
                return false;
            }
            if !self.mini {
                let still = cx.reduce_motion();
                self.player.update(cx, |p, _| p.glow.flow(still));
            }
        }
        true
    }

    fn frac_in(b: Bounds<Pixels>, x: Pixels) -> f32 {
        let w: f32 = b.size.width.into();
        if w <= 0.0 {
            return 0.0;
        }
        let dx: f32 = (x - b.origin.x).into();
        (dx / w).clamp(0.0, 1.0)
    }

    /// The seek bar and a margin above it: the pointer there previews a seek,
    /// and a press there starts one. In the mini player this is the only way to
    /// seek, since its strip has no handler of its own. An unpainted bar (no
    /// size yet) is no target.
    fn over_seek_bar(sb: Bounds<Pixels>, position: Point<Pixels>) -> bool {
        sb.size.width > px(0.)
            && sb.size.height > px(0.)
            && position.y >= sb.origin.y - px(12.)
            && position.y <= sb.origin.y + sb.size.height + px(8.)
            && position.x >= sb.origin.x
            && position.x <= sb.origin.x + sb.size.width
    }

    /// Whether the bar over the film shows (and the pointer with it). A pause doesn't keep
    /// it there: a still picture is looked at too.
    fn controls_visible(&self) -> bool {
        self.menu.is_some() || self.drag_seek.is_some() || self.drag_vol || self.over_bar || Instant::now() < self.show_until
    }

    /// Closes the gear menu if it is open (Esc closes it before leaving the page).
    pub fn close_menu(&mut self, cx: &mut Context<Self>) -> bool {
        if self.menu.take().is_none() {
            return false;
        }
        self.menu_closed_at = std::time::Instant::now();
        cx.notify();
        true
    }

    fn finish_pointer_press(&mut self, cx: &mut Context<Self>) {
        if self.press.take().is_some() && self.press_boosted {
            self.player.update(cx, |p, _| p.end_boost());
            cx.notify();
        }
    }
}

#[cfg(test)]
mod seek_zone_tests {
    use super::PlayerView;
    use gpui_kit::{Bounds, point, px, size};

    #[::core::prelude::v1::test]
    fn a_press_seeks_on_the_bar_and_in_a_margin_above_it() {
        // the mini player's strip: 3px tall at the bottom of its view
        let bar = Bounds { origin: point(px(10.), px(97.)), size: size(px(200.), px(3.)) };
        // on the strip itself
        assert!(PlayerView::over_seek_bar(bar, point(px(100.), px(98.))));
        // up to 12px above it: the thin strip stays easy to hit
        assert!(PlayerView::over_seek_bar(bar, point(px(100.), px(85.5))));
        assert!(!PlayerView::over_seek_bar(bar, point(px(100.), px(84.5))));
        // beside the strip: a click here still expands the mini player
        assert!(!PlayerView::over_seek_bar(bar, point(px(5.), px(98.))));
        assert!(!PlayerView::over_seek_bar(bar, point(px(215.), px(98.))));
    }

    #[::core::prelude::v1::test]
    fn an_unpainted_bar_is_no_target() {
        // until the strip is first drawn its bounds are unknown
        assert!(!PlayerView::over_seek_bar(Bounds::default(), point(px(0.), px(0.))));
    }
}

/// Hides the mouse pointer until it moves again using GPUI's platform layer,
/// so `WM_SETCURSOR` on Windows and Wayland/X11/macOS backends keep it hidden.

/// Saves the aspect mode (a value of `aspect::MODES`) and redraws every player with it.
pub fn set_aspect_mode(value: &str, cx: &mut App) {
    store::update_settings(|s| s.aspect_mode = value.to_string());
    cx.refresh_windows();
}

fn speed_label(s: f64) -> String {
    if (s - 1.0).abs() < 0.001 { translate("Normal").into() } else { format!("{s}") }
}

/// The slider covers youtube.com's range; faster speeds come from the chips and keys.
const SLIDER_MIN: f64 = 0.25;
const SLIDER_MAX: f64 = 2.0;
const SPEED_CHIPS: [f64; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 3.0];

/// Normal speed sits in the middle: each half of the slider is linear.
fn speed_to_frac(speed: f64) -> f32 {
    let speed = speed.clamp(SLIDER_MIN, SLIDER_MAX);
    let f = if speed <= 1.0 {
        (speed - SLIDER_MIN) / (1.0 - SLIDER_MIN) * 0.5
    } else {
        0.5 + (speed - 1.0) / (SLIDER_MAX - 1.0) * 0.5
    };
    f as f32
}

/// The speed at a point on the slider, in steps of 0.05.
fn frac_to_speed(f: f32) -> f64 {
    let f = f as f64;
    let raw = if f <= 0.5 {
        SLIDER_MIN + f / 0.5 * (1.0 - SLIDER_MIN)
    } else {
        1.0 + (f - 0.5) / 0.5 * (SLIDER_MAX - 1.0)
    };
    ((raw * 20.0).round() / 20.0 * 100.0).round() / 100.0
}

fn chip_label(s: f64) -> String {
    if s.fract() == 0.0 { format!("{s:.1}") } else { format!("{s}") }
}

pub(crate) fn mini_player_radius() -> Rems {
    rems(0.75 * crate::ui::thumbnail_corner_scale())
}

/// Room the controls need under a film.
const BELOW: f32 = 74.;

/// Where the controls are.
#[derive(Clone, Copy, PartialEq)]
enum Seat {
    /// in a row of their own under the film
    Dock,
    /// in the black bar under a wide film, the line on the film's lower edge: where that is,
    /// how wide the film is, and whether the bar is as light as the page
    Bar { left: f32, edge: f32, width: f32, below: f32, page: bool },
    /// on the film, in a bar of their own
    Film,
}

impl Render for PlayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::perf::add(&crate::perf::VIEW_RENDERS, 1);
        let pl = self.player.read(cx);
        let mini = self.mini;
        let pip = self.pip;
        let paused = pl.paused;
        // The pointer goes with the controls while it's over the video. Not only
        // when poke's timer fires: closing the menu with the keyboard hides the controls
        // too, without a mouse move to start a timer (#381).
        let shown = self.controls_visible();
        let ui = *cx.global::<UiState>();
        let docked = !mini && !pip && cx.global::<crate::ui::slot::Docked>().0.get();
        self.docked = docked;
        if !docked {
            self.over_dock = false;
        }
        if self.controls_shown && !shown && !mini && !self.over_dock && (self.hovering || window.is_fullscreen()) {
            cx.hide_cursor_until_mouse_moves();
        }
        self.controls_shown = shown;
        let time = self.drag_seek.map(|f| f as f64 * pl.duration).unwrap_or(pl.time);
        self.window = Some(window.window_handle());
        self.drawn_at = pl.time;
        let duration = pl.duration;
        let frame = pl.frame.clone();
        let loading_now = pl.loading || pl.buffering;
        let loading = loading_now || (pl.seeking && !pl.paused);
        let error = pl.error.clone().or(pl.init_error.clone());
        let audio_only = pl.audio_only;
        let video = pl.video.clone();
        let mpv = pl.mpv();
        let vsize = pl.video_size;
        let show = docked || self.under || shown || mini && self.hovering;
        // the bar over the film rises and sinks; it is gone a moment after `show`
        let bar = if docked || mini { if show { 1. } else { 0. } } else { crate::ui::look::shown_as(format!("film-bar-{}", cx.entity_id()).into(), show, window, cx) };
        let settings = store::settings_snapshot();
        if !mini {
            let input = self.sea_input(pl);
            self.sea.borrow_mut().observe(input, f32::from(self.seek_bounds.get().size.width), show || bar > 0.01);
        }
        let full_height = settings.theater_mode
            && settings.theater_full_height
            && !ui.fullscreen
            && !ui.shorts
            && !mini
            && !self.pip;
        let aspect = aspect::Mode::parse(&settings.aspect_mode);
        let aspect = if full_height { aspect.without_zoom() } else { aspect };
        let auto_trim = pl.auto_crop.trim;
        let captions = pl.caption.is_some() && !audio_only;
        let whole = ui.fullscreen || ui.windowed;
        // the film's light goes where black bars would be
        let lit = settings.ambient_mode && crate::ui::look::FILM_LIGHT && !mini && !pip && !full_height && !audio_only && frame.is_some();
        // the page's own light reaches in here, or there is night around the film
        let on_page = lit && (ui.shorts || !whole && !docked);
        // captions may lie in bars that are part of the picture
        let burned = if lit && (whole || on_page) && !ui.shorts && !captions && matches!(aspect, aspect::Mode::Original) { pl.burned.trim } else { (0., 0.) };
        // the picture inside the player: left, top, width, height
        let area = self.root_bounds.get().size;
        let area = (f32::from(area.width), f32::from(area.height));
        let mut film = frame.as_ref().filter(|_| !audio_only && area.0 > 0. && area.1 > 0.).map(|f| {
            let dims = f.size(0);
            let fsize = (i32::from(dims.width) as f32, i32::from(dims.height) as f32);
            let (region, fit) = aspect::resolve(aspect, fsize, (vsize.0 as f32, vsize.1 as f32), auto_trim);
            let (x, y, w, h) = region.trimmed(burned).in_frame(aspect::layout(area, fsize, region, fit));
            let (x1, y1) = ((x + w).min(area.0), (y + h).min(area.1));
            (x.max(0.), y.max(0.), x1 - x.max(0.), y1 - y.max(0.))
        });
        // a wide film goes to the top of the theater when that leaves its controls room below
        let up = film.filter(|(_, y, _, h)| on_page && !ui.shorts && burned == (0., 0.) && area.1 - y - h < BELOW && area.1 - h >= BELOW).map_or(0., |(_, y, ..)| y);
        // the theater's page has to know where the picture is
        let share = film.filter(|_| on_page).map_or([0.; 3], |(_, y, w, h)| [w / area.0, h / area.1, (y - up) / area.1]);
        let tell = !mini && !pip && !docked && !whole && !ui.shorts && crate::ui::slot::under_way().is_none() && share.iter().zip(ui.film).any(|(a, b)| (a - b).abs() > 0.002);
        let up = if mini || pip || docked { 0. } else { crate::ui::look::running("film-up", up, window, cx).max(0.) };
        self.up = up;
        if let Some(film) = &mut film {
            film.1 = (film.1 - up).max(0.);
        }
        let seat = match film {
            _ if docked => Seat::Dock,
            Some((left, y, width, h)) if !mini && !pip && !ui.shorts && !full_height && width >= 640. && area.1 - y - h >= BELOW => {
                Seat::Bar { left, edge: y + h, width, below: area.1 - y - h, page: on_page }
            }
            _ => Seat::Film,
        };
        let under = matches!(seat, Seat::Bar { page: true, .. });
        if std::mem::replace(&mut self.under, under) != under {
            window.request_animation_frame();
        }
        // like youtube.com, captions move up over the controls while they show
        // and back down when they hide
        let caption_margin = {
            let (r, s) = (self.root_bounds.get(), self.seek_bounds.get());
            let rh = f32::from(r.size.height);
            // the line sits 13 px down in its bar; the rest is air under the words
            let lift = f32::from(r.origin.y + r.size.height - s.origin.y) + 28.0;
            if show && !mini && seat == Seat::Film && rh > 0.0 && f32::from(s.size.height) > 0.0 && lift > 0.0 && lift < rh / 2.0 {
                ((lift * 720.0 / rh).ceil() as u32).max(CAPTION_MARGIN)
            } else {
                CAPTION_MARGIN
            }
        };
        pl.set_caption_margin(caption_margin);
        let scale = window.scale_factor();
        let view = cx.entity().downgrade();
        let full_resolution = settings.full_resolution;
        let short_cover = video.as_ref().filter(|_| ui.shorts && !mini && !self.pip && !audio_only && (pl.loading || frame.is_none()) && error.is_none());
        let picture = frame.clone().filter(|_| !audio_only && short_cover.is_none());

        // ── video surface ──
        // A card's overflow_hidden clips to a rectangle in GPUI, so the player rounds its
        // own corners: all four on the watch page, the top two in the mini player (its
        // title sits below), none when it fills the window.
        let round_all = !mini && !self.pip && !whole && (!settings.theater_mode || ui.shorts);
        // The mini player's video sits inside the card's one-pixel border.
        let radius = if mini { (mini_player_radius().to_pixels(window.rem_size()) - px(1.)).max(px(0.)) } else if ui.shorts { px(20.) } else { px(12.) };
        let corners = if round_all {
            Corners::all(radius)
        } else if mini {
            Corners { top_left: radius, top_right: radius, bottom_left: px(0.), bottom_right: px(0.) }
        } else {
            Corners::default()
        };
        let shine = (lit && whole && !ui.shorts).then_some(settings.ambient_strength / 100.);
        let film_spot = self.film.clone();
        let surface = div()
            .absolute()
            .inset_0()
            .when(mini, |d| d.rounded_t(radius))
            // the picture starts a pixel inside; no dark line may show around it
            .map(|d| {
                if on_page {
                    d
                } else if round_all {
                    d.child(div().absolute().inset(px(1.5)).rounded(radius - px(1.)).bg(black()))
                } else {
                    d.bg(black())
                }
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        // on its way to another size the picture is only stretched: new
                        // buffers for every step would hold it up
                        if let Some(m) = mpv.as_ref().filter(|_| crate::ui::slot::under_way().is_none()) {
                            // Render at the video's own resolution, or smaller when the
                            // player shows it smaller: every frame is converted, copied and
                            // uploaded, so pixels nobody sees cost CPU, memory and GPU time.
                            // The GPU scales the image for display. A 1440p/4K stream only
                            // renders above 1080p when the player is that large (#370).
                            let (vw, vh) = (vsize.0 as f32, vsize.1 as f32);
                            if vw > 0.0 && vh > 0.0 {
                                let aw = f32::from(bounds.size.width) * scale;
                                let ah = f32::from(bounds.size.height) * scale;
                                // cropping modes enlarge a part of the frame
                                let crops = matches!(aspect, aspect::Mode::Auto | aspect::Mode::Ratio(_));
                                // Mini-player and PiP are too small for native-size frames to
                                // look better, so don't pay the extra CPU/GPU cost there.
                                let full = full_resolution && !mini && !pip;
                                let k = render_scale(vw, vh, aw, ah, crops, captions, full);
                                m.set_render_size((vw * k) as u32, (vh * k) as u32);
                            } else {
                                let aw = f32::from(bounds.size.width) * scale;
                                let ah = f32::from(bounds.size.height) * scale;
                                m.set_render_size((aw as u32).min(1280), (ah as u32).min(720));
                            }
                        }
                    },
                    move |bounds, _, window, _| {
                        // the frame, cropped / zoomed for the aspect mode; what falls
                        // outside the player is clipped by paint_image
                        if let Some(f) = picture {
                            let dims = f.size(0);
                            let fsize = (i32::from(dims.width) as f32, i32::from(dims.height) as f32);
                            let (region, fit) = aspect::resolve(aspect, fsize, (vsize.0 as f32, vsize.1 as f32), auto_trim);
                            let area = (f32::from(bounds.size.width), f32::from(bounds.size.height) - up * 2.);
                            let layout = aspect::layout(area, fsize, region, fit);
                            let region = region.trimmed(burned);
                            if let Some(strength) = shine {
                                // it fades to black where the screen ends
                                let (x, y, w, h) = region.in_frame(layout);
                                let (left, top) = ((area.0 - w) / 2., (area.1 - h) / 2.);
                                if left > 2. || top > 2. {
                                    let (side, end) = ((left * 1.15).max(h * 0.3), (top * 1.15).max(h * 0.3));
                                    let around = Bounds::new(bounds.origin + point(px(x - side), px(y - end)), size(px(w + side * 2.), px(h + end * 2.)));
                                    window.paint_quad(fill(around, Background::film_light(side / (w + side * 2.), end / (h + end * 2.), strength, false)));
                                }
                            }
                            let (x, y, w, h) = layout;
                            let image = Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h)));
                            let clip = if full_height {
                                let (x, y, w, h) = region.in_frame(layout);
                                let visible = Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h)));
                                bounds.intersect(&visible)
                            } else {
                                bounds
                            };
                            // Snap to whole device pixels and clip to the picture itself: at a
                            // fractional edge the GPU blends in the frame's padding (mpv pads its
                            // width to a multiple of 16), which shows as a flickering 1px line
                            // around the video, most visible in the small PiP window.
                            let s = window.scale_factor();
                            let snap = |b: Bounds<Pixels>| {
                                let x0 = (f32::from(b.origin.x) * s).round() / s;
                                let y0 = (f32::from(b.origin.y) * s).round() / s;
                                let x1 = ((f32::from(b.origin.x) + f32::from(b.size.width)) * s).round() / s;
                                let y1 = ((f32::from(b.origin.y) + f32::from(b.size.height)) * s).round() / s;
                                Bounds::new(point(px(x0), px(y0)), size(px((x1 - x0).max(0.0)), px((y1 - y0).max(0.0))))
                            };
                            let image = snap(image);
                            let picture_area = {
                                let (px_, py_, pw_, ph_) = region.in_frame(layout);
                                // one device pixel inside the picture, so padding never shows
                                let inset = 1.0 / s;
                                Bounds::new(
                                    bounds.origin + point(px(px_ + inset), px(py_ + inset)),
                                    size(px((pw_ - 2.0 * inset).max(0.0)), px((ph_ - 2.0 * inset).max(0.0))),
                                )
                            };
                            let clip = snap(clip.intersect(&picture_area));
                            // on a pale page that pixel would shine at the window's edges
                            if on_page && !round_all && clip.size.width + px(6.) >= bounds.size.width {
                                window.paint_quad(fill(Bounds::new(point(bounds.origin.x, clip.origin.y), size(bounds.size.width, clip.size.height)), black()));
                            }
                            // round only where the picture reaches the film's own corners
                            let bars = clip.size.height + px(6.) < bounds.size.height || clip.size.width + px(6.) < bounds.size.width;
                            let corners = if bars && !on_page { Corners::default() } else { corners };
                            let paint = Rc::new(move |f: std::sync::Arc<RenderImage>, window: &mut Window| {
                                let _ = window.paint_image(clip, image, corners, f, 0, false);
                            });
                            let mut film = film_spot.borrow_mut();
                            film.size = dims;
                            window.paint_live(&film.live, |window| paint(f, window));
                            film.paint = Some(paint);
                        }
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                                let _ = view.update(cx, |view, cx| view.finish_pointer_press(cx));
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .when_some(short_cover, |d, v| {
                d.child(img(SharedString::from(v.thumbnail.clone())).absolute().size_full().when(round_all, |d| d.rounded(radius)).object_fit(ObjectFit::Cover))
            })
            .when(audio_only, |d| {
                d.when_some(video.as_ref().map(|v| v.thumbnail.clone()), |d, t| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img(SharedString::from(t + crate::ui::image_cache::LARGE)).h(relative(0.7)).rounded_xl().object_fit(ObjectFit::Contain))
                            .child(
                                div()
                                    .absolute()
                                    .top_3()
                                    .left_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(hsla(0., 0., 0., 0.6))
                                    .text_xs()
                                    .text_color(white())
                                    .child(icon("headphones").size_4().text_color(white()))
                                    .child(translate("Audio only")),
                            ),
                    )
                })
            });

        let root = div()
            .id(if mini { "player-mini" } else { "player-main" })
            .relative()
            .size_full()
            .when(docked, |d| d.flex().flex_col())
            .when(mini, |d| d.rounded_t(radius))
            .when(!docked, |d| d.overflow_hidden().when(!on_page, |d| d.bg(black())))
            .when(!docked && round_all, |d| d.rounded(radius))
            // mouse wheel = volume in the mini player and picture-in-picture
            .when(mini || self.pip, |d| {
                d.on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    if crate::ui::music::scroll_volume_of(ev, &this.player, cx) {
                        this.player.update(cx, |p, cx| {
                            p.show_keyboard_feedback(KeyboardFeedback::Volume(p.volume), cx)
                        });
                    }
                }))
            })
            // the mini player's progress strip is a seek bar: a pointer over it seeks
            .when(self.drag_seek.is_some() || (mini && self.hover_frac.is_some()), |d| d.cursor_pointer())
            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                this.hovering = *h;
                if !*h {
                    this.hover_frac = None;
                    (this.over_bar, this.over_dock) = (false, false);
                    this.finish_pointer_press(cx);
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                let film = this.root_bounds.get();
                this.over_dock = this.docked && ev.position.y > film.origin.y + film.size.height;
                // the button was let go somewhere we didn't see
                if ev.pressed_button != Some(MouseButton::Left) {
                    this.finish_pointer_press(cx);
                    this.pip_press = None;
                }
                // PiP: dragging the picture moves the window; in the mini player it
                // moves the mini player
                if let Some(origin) = this.pip_press.filter(|_| this.drag_seek.is_none() && !this.drag_vol && !this.drag_speed && this.drag_cap.is_none() && this.drag_align.is_none()) {
                    if (ev.position - origin).magnitude() >= 5. {
                        this.pip_press = None;
                        this.pip_moved = true;
                        if this.mini {
                            crate::ui::app::begin_mini_drag(origin, cx);
                        } else {
                            this.pip_move_echo = true;
                            crate::ui::pip::begin_window_move(window);
                        }
                        return;
                    }
                }
                // a seek or volume drag whose release we missed (something under
                // the pointer kept it) ends here, where the button was last held
                if (this.drag_seek.is_some() || this.drag_vol || this.drag_speed || this.drag_cap.is_some() || this.drag_align.is_some()) && ev.pressed_button != Some(MouseButton::Left) {
                    this.finish_drag(cx);
                }
                if let Some(_) = this.drag_seek {
                    let f = Self::frac_in(this.seek_bounds.get(), ev.position.x);
                    this.drag_seek = Some(f);
                    this.hover_frac = Some(f);
                } else if this.drag_vol {
                    let f = Self::frac_in(this.vol_bounds.get(), ev.position.x);
                    this.player.update(cx, |p, _| p.set_volume_live(f as f64 * 100.0));
                } else if this.drag_speed {
                    let f = Self::frac_in(this.speed_bounds.get(), ev.position.x);
                    this.player.update(cx, |p, cx| { p.set_speed_live(frac_to_speed(f)); cx.notify() });
                } else if this.drag_align.is_some() {
                    let key = caption_align_at(Self::frac_in(this.align_bounds.get(), ev.position.x));
                    if this.drag_align != Some(key) {
                        this.drag_align = Some(key);
                        this.player.read(cx).set_caption_align_live(key);
                        cx.notify();
                    }
                } else if this.drag_cap.is_some() {
                    let size = caption_size_at(Self::frac_in(this.cap_bounds.get(), ev.position.x));
                    if this.drag_cap != Some(size) {
                        this.drag_cap = Some(size);
                        this.player.read(cx).set_caption_size_live(size);
                        cx.notify();
                    }
                } else {
                    this.hover_frac = Self::over_seek_bar(this.seek_bounds.get(), ev.position).then(|| Self::frac_in(this.seek_bounds.get(), ev.position.x));
                }
                this.poke(cx);
            }))
            // a press anywhere the seek preview shows (just above/below the
            // thin bar) seeks there, the same as pressing the bar itself. The
            // mini player's strip has no handler of its own: it seeks this way (#475)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    if this.drag_seek.is_some() || !Self::over_seek_bar(this.seek_bounds.get(), ev.position) {
                        return;
                    }
                    let f = Self::frac_in(this.seek_bounds.get(), ev.position.x);
                    this.drag_seek = Some(f);
                    this.hover_frac = Some(f);
                    this.zone_seek = Some(Instant::now());
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.finish_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.finish_drag(cx)),
            );
        // the film, and everything that belongs on it
        let frame_box = root;
        let mut root = div()
            .relative()
            .w_full()
            .map(|d| if docked { d.flex_1().min_h_0() } else { d.h_full() })
            .overflow_hidden()
            .when(mini, |d| d.rounded_t(radius))
            .when(round_all, |d| d.rounded(radius))
            // docked, the film brings its own ground: a black one here would show as a line
            // around the light
            .when(!docked && !round_all && !on_page, |d| d.bg(black()))
            .child({
                let cell = self.root_bounds.clone();
                // the controls are laid out by the last frame's width: draw them again
                // when it changed, a paused video doesn't redraw by itself
                canvas(
                    move |b, window, _| {
                        if cell.replace(b).size != b.size {
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
            .child(surface);

        // click layer: pause / double-click fullscreen
        root = root.child(
            div()
                .id("click-layer")
                .absolute()
                .inset_0()
                .when(settings.video_wheel_volume && !mini && !self.pip, |layer| {
                    layer.on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                        if crate::ui::music::scroll_volume_of(ev, &this.player, cx) {
                            this.player.update(cx, |p, cx| p.show_keyboard_feedback(KeyboardFeedback::Volume(p.volume), cx));
                            this.poke(cx);
                        }
                    }))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        if this.pip {
                            if std::mem::take(&mut this.pip_move_echo) {
                                return;
                            }
                            this.pip_moved = false;
                            this.pip_press = Some(ev.position);
                            return;
                        }
                        if this.mini {
                            // a press that moves drags the mini player (see on_mouse_move)
                            this.pip_moved = false;
                            this.pip_press = Some(ev.position);
                            return;
                        }
                        let at = Instant::now();
                        this.press = Some(at);
                        this.press_boosted = false;
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(450)).await;
                            let _ = this.update(cx, |this, cx| {
                                if this.press == Some(at) && this.drag_seek.is_none() {
                                    this.press_boosted = true;
                                    this.player.update(cx, |p, cx| p.start_boost(cx));
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        if this.mini {
                            return;
                        }
                        cx.stop_propagation();
                        this.menu = None;
                        let items = context_items(&this.player, this.pip, cx);
                        crate::ui::app::open_player_menu(ev.position, items, window, cx);
                    }),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    // the release that ends a press-and-hold, or a PiP window move, isn't a click
                    this.pip_press = None;
                    if std::mem::take(&mut this.press_boosted) || std::mem::take(&mut this.pip_moved) {
                        return;
                    }
                    if this.zone_seek.take().map(|t| t.elapsed() < Duration::from_millis(800)).unwrap_or(false) {
                        return;
                    }
                    if this.menu.is_some() || this.menu_closed_at.elapsed() < std::time::Duration::from_millis(400) {
                        this.menu = None;
                        cx.notify();
                        return;
                    }
                    if this.mini {
                        return_to_player(&this.player, window, cx);
                        return;
                    }
                    let now = Instant::now();
                    let dbl = this.last_click.map(|t| now.duration_since(t) < Duration::from_millis(300)).unwrap_or(false);
                    this.last_click = Some(now);
                    if dbl && store::settings_snapshot().double_click_fullscreen {
                        crate::ui::app::toggle_fullscreen(window, cx);
                        // undo the pause toggle from the first click, and its bezel
                        this.player.update(cx, |p, cx| {
                            p.toggle_pause(cx);
                            p.clear_keyboard_feedback();
                        });
                    } else {
                        this.player.update(cx, |p, cx| p.toggle_pause_with_feedback(cx));
                    }
                    this.poke(cx);
                })),
        );

        if !mini && !audio_only {
            if let Some(layer) = self.render_annotations(time, vsize, aspect, full_height, cx) {
                root = root.child(layer);
            }
            if let Some(layer) = self.render_endscreen(time, vsize, aspect, full_height, cx) {
                root = root.child(layer);
            }
        }

        // the watch page's menu drawer dims the page; the video is drawn over the
        // page, so it dims itself to match
        if !mini && !self.pip && ui.drawer_open {
            root = root.child(div().absolute().inset_0().with_animation(
                "drawer-dim-in",
                Animation::new(std::time::Duration::from_millis(200)),
                |d, t| d.bg(hsla(0., 0., 0., 0.45 * t)),
            ));
        }

        if !mini {
            let player = self.player.read(cx);
            let big = !self.pip && (ui.fullscreen || ui.windowed);
            let boost = player.boost.map(|before| (before * 2.0).clamp(2.0, 4.0));
            for layer in feedback_layers(player.keyboard_feedback(), player.feedback_serial(), boost, big, window, cx) {
                root = root.child(layer);
            }
        }

        // loading / error overlays
        if let Some(e) = error {
            let retry_player = self.player.clone();
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .p_6()
                    .when(mini, |d| d.rounded_t(radius))
                    .bg(hsla(0., 0., 0., 0.85))
                    .child(icon("circle-alert").size_10().text_color(white()))
                    .child(div().text_color(white()).text_center().max_w(px(560.)).text_sm().child(playback_error_message(&e)))
                    .when(!mini, |d| {
                        d.child(
                            div().flex().flex_wrap().justify_center().gap_2().child(
                                div()
                                    .id("retry")
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(white())
                                    .text_color(black())
                                    .text_sm()
                                    .cursor_pointer()
                                    .child(translate("Retry"))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        retry_player.update(cx, |p, cx| {
                                            if let Some(v) = p.video.clone() {
                                                let t = p.time;
                                                p.play(v, Some(t), cx);
                                            }
                                        });
                                    }),
                            ).when_some(video.as_ref(), |buttons, video| {
                                let id = crate::api::http::urlencode(&video.id);
                                let url = format!("https://www.youtube.com/watch?v={id}");
                                buttons.child(
                                    div()
                                        .id("playback-open-youtube")
                                        .px_4()
                                        .py_2()
                                        .rounded_full()
                                        .bg(hsla(0., 0., 1., 0.15))
                                        .text_color(white())
                                        .text_sm()
                                        .cursor_pointer()
                                        .child(translate("Open on YouTube"))
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            crate::browser::open(&url);
                                        }),
                                )
                            }),
                        )
                    }),
            );
        } else if loading {
            root = root.child(
                div().absolute().inset_0().flex().items_center().justify_center().child(
                    icon("ring").size(px(52.)).text_color(white()).with_animation(
                        "player-spin",
                        Animation::new(Duration::from_millis(900)).repeat().with_max_fps(40.0),
                        |svg, d| svg.with_transformation(Transformation::rotate(percentage(d))),
                    ),
                ),
            );
        }

        if mini {
            return frame_box.child(root.child(self.render_mini_controls(show, paused, time, duration, radius, cx))).into_any_element();
        }

        // SponsorBlock prompt / highlight
        let above = match seat {
            Seat::Dock => 16.,
            Seat::Bar { below, .. } => below + 26.,
            Seat::Film => 84.,
        };
        let pl = self.player.read(cx);
        let prompt = pl.sb_prompt.clone();
        let highlight = pl.highlight().cloned().filter(|h| pl.time < h.start && pl.time < 30.0);
        if let Some(seg) = prompt {
            let pp = self.player.clone();
            let end = seg.end;
            root = root.child(
                div()
                    .id("sb-skip")
                    .absolute()
                    .right_4()
                    .bottom(px(above))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(hsla(0., 0., 0., 0.75))
                    .border_1()
                    .border_color(hsla(0., 0., 1., 0.3))
                    .text_color(white())
                    .text_sm()
                    .cursor_pointer()
                    .child(div().size_2().rounded_full().bg(rgb(services::sponsor_category_color(&seg.category))))
                    .child(tf!("Skip {0}", translate(services::sponsor_category_name(&seg.category))))
                    .child(icon("skip-forward").size_4().text_color(white()))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        pp.update(cx, |p, _| p.seek_to(end))
                    }),
            );
        } else if let Some(h) = highlight {
            let pp = self.player.clone();
            let start = h.start;
            root = root.child(
                div()
                    .id("sb-hl")
                    .absolute()
                    .right_4()
                    .bottom(px(above))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(hsla(0., 0., 0., 0.75))
                    .text_color(white())
                    .text_sm()
                    .cursor_pointer()
                    .child(icon("sparkles").size_4().text_color(rgb(0xff1684)))
                    .child(translate("Jump to highlight"))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        pp.update(cx, |p, _| p.seek_to(start))
                    }),
            );
        }

        if self.player.read(cx).show_stats {
            root = root.child(self.render_stats(cx));
        }
        if !show {
            // the controls faded out under a still pointer: no hover-out comes for them
            self.vol_hover = false;
        }
        if show {
            // the bar under a wide film has room for it
            if !docked && !self.pip && settings.show_player_title && !(whole && matches!(seat, Seat::Bar { .. })) {
                if let Some(v) = &self.player.read(cx).video {
                    root = root.child(
                        div()
                            .absolute()
                            .top_3()
                            .left_3()
                            .max_w(relative(0.65))
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(hsla(0., 0., 0., 0.55))
                            .text_color(white())
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(v.title.clone()),
                    );
                }
            }
            self.line_shown = show || bar > 0.01;
            if self.line_shown {
                let motion = self.sea.borrow().motion();
                self.keep_flowing(motion, window, cx);
            }
        }
        if tell {
            cx.defer(move |cx| cx.global_mut::<UiState>().film = share);
        }
        // a playing film brings the frames its light moves on with; asking for more would draw
        // the window as often as the screen can
        if !mini && self.player.update(cx, |p, cx| p.glow.flow(cx.reduce_motion()) && (p.paused || p.eof)) {
            window.request_animation_frame();
        }
        let controls = (show || bar > 0.01).then(|| self.render_controls(seat, bar, time, duration, ui, window, cx));
        let menu = self.menu.map(|m| self.render_menu(m, seat, cx).into_any_element());
        if docked {
            // they come out from under the film as it arrives
            let there = crate::ui::slot::under_way().unwrap_or(1.);
            let controls = controls.map(|c| div().opacity(there * there).child(c));
            return frame_box.child(root).children(controls).children(menu).into_any_element();
        }
        frame_box.child(root.children(controls).children(menu)).into_any_element()
    }
}

/// Items of the menu shown on right-clicking the video.
impl PlayerView {
    /// Archived annotations over the video picture (letterboxing left out).
    fn render_annotations(
        &mut self,
        time: f64,
        vsize: (f64, f64),
        mode: aspect::Mode,
        full_height: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::api::annotations::{Action, Kind};
        if !store::settings_snapshot().annotations {
            return None;
        }
        let list = self.player.read(cx).annotations.clone();
        if list.is_empty() {
            return None;
        }
        let area = self.area.get();
        let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height) - self.up * 2.);
        // the picture inside the player, placed as the surface draws it (cropped or zoomed for the aspect mode)
        let video = if vsize.0 > 0.0 && vsize.1 > 0.0 { (vsize.0 as f32, vsize.1 as f32) } else { (16.0, 9.0) };
        let (fsize, trim) = {
            let pl = self.player.read(cx);
            let dims = pl.frame.as_ref().map(|f| f.size(0));
            (dims.map(|d| (i32::from(d.width) as f32, i32::from(d.height) as f32)).unwrap_or(video), pl.auto_crop.trim)
        };
        let (region, fit) = aspect::resolve(mode, fsize, video, trim);
        let layout = aspect::layout((aw, ah), fsize, region, fit);
        let (ox, oy, pw, ph) = aspect::picture_region(fsize, video).in_frame(layout);
        let hovered = self.hover_annotation.clone();
        let rgba = |c: u32, a: f32| {
            let mut c = rgb(c);
            c.a = a.clamp(0.0, 1.0);
            c
        };
        let mut layer = div().absolute().inset_0().overflow_hidden();
        // measures the player so the next frame can place everything
        let cell = self.area.clone();
        layer = layer.child(canvas(move |b, _, _| cell.set(b), |_, _, _, _| {}).absolute().size_full());
        if pw <= 0.0 || ph <= 0.0 {
            return Some(layer.into_any_element());
        }
        let (clip_x, clip_y, clip_w, clip_h) = if full_height {
            region.in_frame(layout)
        } else {
            (0.0, 0.0, aw, ah)
        };
        let mut annotations = div()
            .absolute()
            .when(full_height, |d| d.left(px(clip_x)).top(px(clip_y)).w(px(clip_w)).h(px(clip_h)))
            .when(!full_height, |d| d.inset_0())
            .overflow_hidden();
        for (i, a) in list.iter().enumerate() {
            let shown = a.visible_at(time) || a.rollover_of.as_ref().is_some_and(|p| hovered.as_deref() == Some(p.as_str()));
            if !shown {
                continue;
            }
            let x = ox - clip_x + a.x / 100.0 * pw;
            let y = oy - clip_y + a.y / 100.0 * ph;
            let w = (a.w / 100.0 * pw).max(1.0);
            let h = (a.h / 100.0 * ph).max(1.0);
            let font = (a.text_size / 100.0 * ph).max(8.0);
            let is_hovered = hovered.as_deref() == Some(a.id.as_str());
            let mut el = div()
                .id(("annotation", i))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .overflow_hidden()
                .px(px(pw * 0.008))
                .py(px(ph * 0.008))
                .text_size(px(font))
                .line_height(px(font * 1.2))
                .text_color(rgb(a.fg));
            el = match a.kind {
                Kind::Highlight => {
                    // an outline that lights up under the pointer
                    let c = if is_hovered { rgba(a.bg, 0.9) } else { rgba(0x85_7F85, a.bg_alpha.max(0.25)) };
                    el.border(px(2.5)).border_color(c)
                }
                Kind::Note if a.rollover_of.is_some() => el,
                Kind::Note => {
                    let alpha = if is_hovered && a.action.is_some() { 0.9 } else { a.bg_alpha };
                    el.bg(rgba(a.bg, alpha)).when(a.style == "speech" || a.style == "popup", |d| d.rounded(px(ph * 0.008)))
                }
            };
            if !a.text.is_empty() {
                el = el.child(a.text.clone());
            }
            // rollover text never takes the pointer away from its highlight
            if a.rollover_of.is_none() {
                let id = a.id.clone();
                el = el.on_hover(cx.listener(move |this, h: &bool, _, cx| {
                    if *h {
                        this.hover_annotation = Some(id.clone());
                    } else if this.hover_annotation.as_deref() == Some(id.as_str()) {
                        this.hover_annotation = None;
                    }
                    cx.notify();
                }));
            }
            if let Some(action) = a.action.clone().filter(|_| a.rollover_of.is_none()) {
                el = el
                    .cursor_pointer()
                    // keep the press from pausing or starting 2x playback underneath
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        match &action {
                            Action::Seek(t) => {
                                let t = *t;
                                this.player.update(cx, |p, _| p.seek_to(t));
                            }
                            Action::YouTube(url) => {
                                if let Some(route) = crate::ui::app::route_from_link(url) {
                                    crate::ui::app::navigate(route, window, cx);
                                } else {
                                    crate::browser::open(url);
                                }
                            }
                            Action::Web(url) => {
                                this.player.update(cx, |p, cx| p.set_paused(true, cx));
                                crate::browser::open(url);
                            }
                        }
                        this.poke(cx);
                    }));
            }
            annotations = annotations.child(el);
        }
        Some(layer.child(annotations).into_any_element())
    }

    /// YouTube end-screen cards over the video picture (#334).
    fn render_endscreen(
        &self,
        time: f64,
        vsize: (f64, f64),
        mode: aspect::Mode,
        full_height: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::api::types::EndScreenTarget;
        let list = self.player.read(cx).endscreen.clone();
        if list.is_empty() {
            return None;
        }
        let active: Vec<_> = list.iter().enumerate().filter(|(_, e)| time >= e.start_secs && time <= e.end_secs).collect();
        if active.is_empty() {
            return None;
        }
        let area = self.area.get();
        let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height) - self.up * 2.);
        let video = if vsize.0 > 0.0 && vsize.1 > 0.0 { (vsize.0 as f32, vsize.1 as f32) } else { (16.0, 9.0) };
        let (fsize, trim) = {
            let pl = self.player.read(cx);
            let dims = pl.frame.as_ref().map(|f| f.size(0));
            (dims.map(|d| (i32::from(d.width) as f32, i32::from(d.height) as f32)).unwrap_or(video), pl.auto_crop.trim)
        };
        let (region, fit) = aspect::resolve(mode, fsize, video, trim);
        let layout = aspect::layout((aw, ah), fsize, region, fit);
        let (ox, oy, pw, ph) = aspect::picture_region(fsize, video).in_frame(layout);
        if pw <= 0.0 || ph <= 0.0 {
            return None;
        }
        let (clip_x, clip_y, clip_w, clip_h) = if full_height {
            region.in_frame(layout)
        } else {
            (0.0, 0.0, aw, ah)
        };
        let mut container = div()
            .absolute()
            .when(full_height, |d| d.left(px(clip_x)).top(px(clip_y)).w(px(clip_w)).h(px(clip_h)))
            .when(!full_height, |d| d.inset_0())
            .overflow_hidden();
        for (i, e) in active {
            let x = ox - clip_x + e.left * pw;
            let y = oy - clip_y + e.top * ph;
            let w = (e.width * pw).max(48.0);
            let h = (w / e.aspect_ratio).max(48.0);
            let is_channel = e.style == "CHANNEL";
            let target = e.target.clone();
            let mut card = div()
                .id(("endscreen", i))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .when(is_channel, |d| d.rounded_full())
                .when(!is_channel, |d| d.rounded_lg())
                .overflow_hidden()
                .border_2()
                .border_color(hsla(0., 0., 1., 0.35))
                .bg(hsla(0., 0., 0., 0.6))
                .shadow(crate::ui::look::shadow(crate::ui::look::Height::Hint, &crate::ui::Pal::new(true, 0)))
                .cursor_pointer()
                .hover(|s| s.border_color(hsla(0., 0., 1., 0.85)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(t) = &target {
                        let route = match t {
                            EndScreenTarget::Video { id, playlist_id } => Route::Watch {
                                id: id.clone(),
                                playlist: playlist_id.clone(),
                                start: None,
                            },
                            EndScreenTarget::Playlist { id, video_id } => {
                                if let Some(vid) = video_id {
                                    Route::Watch { id: vid.clone(), playlist: Some(id.clone()), start: None }
                                } else {
                                    Route::Playlist(id.clone())
                                }
                            }
                            EndScreenTarget::Channel { id } => Route::Channel(id.clone()),
                        };
                        navigate(route, window, cx);
                    }
                });
            if let Some(url) = &e.image {
                card = card.child(img(url.clone()).size_full().object_fit(ObjectFit::Cover));
            }
            if !e.title.is_empty() && !is_channel {
                card = card.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .px_2()
                        .py_1()
                        .bg(hsla(0., 0., 0., 0.72))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(white())
                        .truncate()
                        .child(e.title.clone()),
                );
            }
            container = container.child(card);
        }
        Some(container.into_any_element())
    }
}

/// How far behind the end of a live stream's window still counts as live.
const LIVE_EDGE_SLACK: f64 = 20.0;

/// The video's right-click menu: youtube.com's items in youtube.com's order,
/// then the app's own actions below a divider.
fn context_items(player: &Entity<Player>, pip: bool, cx: &App) -> Vec<crate::ui::app::MenuItem> {
    use crate::ui::app::MenuItem;
    let pl = player.read(cx);
    let ui = *cx.global::<UiState>();
    let id = pl.video.as_ref().map(|v| v.id.clone()).unwrap_or_default();
    let title = pl.video.as_ref().map(|v| {
        if store::settings_snapshot().dearrow_titles {
            services::branding_cached(&v.id).flatten().and_then(|b| b.title).unwrap_or_else(|| v.title.clone())
        } else {
            v.title.clone()
        }
    }).unwrap_or_default();
    let t = pl.time.max(0.0) as u64;
    let looping = pl.loop_video;
    let ab_a = pl.ab_a;
    let ab_b = pl.ab_b;
    let stats = pl.show_stats;
    let live = pl.is_live();
    let can_step = pl.video.is_some() && !pl.loading && !pl.audio_only;
    let fill = ui.windowed;
    let debug = {
        let mut lines = vec![format!("Iruka {}", crate::updater::current_version())];
        lines.extend(pl.stats().into_iter().map(|(k, v)| format!("{k}: {v}")));
        lines.join("\n")
    };
    let mut items = Vec::new();
    // youtube.com has no Loop for live streams
    if !live {
        let p_loop = player.clone();
        items.push(
            MenuItem::new("repeat", translate("Loop"), move |_, cx| {
                p_loop.update(cx, |p, cx| {
                    p.set_loop(!looping);
                    cx.notify()
                })
            })
            .checked(looping),
        );
        // A-B repeat: mark the start and end of the section to loop
        let label_a = match ab_a {
            Some(a) => tf!("Mark A ({0})", crate::api::json::format_duration(a as u64)),
            None => translate("Mark A (start)").to_string(),
        };
        let p_a = player.clone();
        items.push(MenuItem::new("flag", label_a, move |_, cx| p_a.update(cx, |p, cx| p.ab_mark_a(cx))));
        let label_b = match ab_b {
            Some(b) => tf!("Mark B ({0})", crate::api::json::format_duration(b as u64)),
            None => translate("Mark B (end)").to_string(),
        };
        let p_b = player.clone();
        items.push(MenuItem::new("flag", label_b, move |_, cx| p_b.update(cx, |p, cx| p.ab_mark_b(cx))));
        if ab_a.is_some() || ab_b.is_some() {
            let p_clear = player.clone();
            items.push(MenuItem::new("x", translate("Clear A-B repeat"), move |_, cx| p_clear.update(cx, |p, cx| p.ab_clear(cx))));
        }
    }
    // the control bar's Miniplayer button
    if !pip && !ui.shorts {
        items.push(MenuItem::new("picture-in-picture-2", translate("Miniplayer"), |window, cx| {
            crate::ui::app::go_back_keep_playing(window, cx);
        }));
        items.push(MenuItem::new("picture-in-picture", translate("Picture-in-picture"), crate::ui::pip::toggle));
    }
    if !id.is_empty() {
        let id1 = id.clone();
        items.push(MenuItem::new("link", translate("Copy video URL"), move |_, cx| {
            crate::ui::copy_to_clipboard(format!("https://youtu.be/{id1}"), cx);
        }));
        // a live stream has no fixed position to link to
        if !live {
            let id2 = id.clone();
            items.push(MenuItem::new("link", translate("Copy video URL at current time"), move |_, cx| {
                crate::ui::copy_to_clipboard(format!("https://youtu.be/{id2}?t={t}"), cx);
            }));
        }
        let id3 = id.clone();
        items.push(MenuItem::new("code", translate("Copy embed code"), move |_, cx| {
            crate::ui::copy_text_to_clipboard(
                format!(
                    "<iframe width=\"560\" height=\"315\" src=\"https://www.youtube.com/embed/{id3}\" title=\"YouTube video player\" frameborder=\"0\" allow=\"accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share\" referrerpolicy=\"strict-origin-when-cross-origin\" allowfullscreen></iframe>"
                ),
                cx,
            );
        }));
    }
    items.push(MenuItem::new("bug", translate("Copy debug info"), move |_, cx| {
        crate::ui::copy_text_to_clipboard(debug.clone(), cx);
    }));
    {
        // fetch the streams again and carry on from the same moment
        let player = player.clone();
        items.push(MenuItem::new("circle-question-mark", translate("Troubleshoot playback issue"), move |_, cx| {
            player.update(cx, |p, cx| {
                if let Some(v) = p.video.clone() {
                    crate::api::streams::invalidate(&v.id);
                    let time = (!live && p.time > 1.0).then_some(p.time);
                    p.play(v, time, cx);
                    crate::ui::toast(cx, translate("Reloading the video"));
                }
            })
        }));
    }
    {
        let player = player.clone();
        items.push(MenuItem::new("info", translate("Stats for nerds"), move |_, cx| {
            player.update(cx, |p, cx| {
                p.show_stats = !stats;
                cx.notify()
            })
        }).checked(stats));
    }
    // the app's own actions
    let first_extra = items.len();
    {
        let player = player.clone();
        items.push(MenuItem::new("camera", translate("Screenshot"), move |_, cx| player.update(cx, |p, cx| p.screenshot(cx))));
    }
    if !title.is_empty() {
        items.push(MenuItem::new("copy", translate("Copy title"), move |_, cx| {
            crate::ui::copy_text_to_clipboard(title.clone(), cx);
        }));
    }
    let music = crate::ui::music::on(cx);
    items.push(
        MenuItem::new("music", translate("Music mode"), move |window, cx| {
            if !music {
                crate::ui::app::exit_fullscreen(window, cx);
            }
            crate::ui::music::set(!music, cx);
        })
        .checked(music),
    );
    if !pip {
        items.push(MenuItem::new(if fill { "shrink" } else { "expand" }, translate(if fill { "Exit full window" } else { "Fill the window" }), |window, cx| {
            crate::ui::app::toggle_windowed_fullscreen(window, cx);
        }));
    }
    {
        let player = player.clone();
        items.push(MenuItem::new("external-link", translate("Open in external player"), move |_, cx| {
            let (id, time) = {
                let p = player.read(cx);
                (p.video.as_ref().map(|v| v.id.clone()), p.time)
            };
            if let Some(id) = id {
                player.update(cx, |p, cx| p.set_paused(true, cx));
                crate::downloads::open_external_at(&id, time, cx);
            }
        }));
    }
    if can_step && !live {
        for (forward, icon, label, key) in [
            (false, "chevron-left", translate("Previous frame"), ','),
            (true, "chevron-right", translate("Next frame"), '.'),
        ] {
            let player = player.clone();
            items.push(MenuItem::new(icon, format!("{label} ({key})"), move |_, cx| {
                player.update(cx, |p, cx| {
                    if !p.paused {
                        p.set_paused(true, cx);
                    }
                    p.frame_step(forward);
                    cx.notify();
                });
            }));
        }
    }
    if let Some(first) = items.get_mut(first_extra) {
        first.divider = true;
    }
    items
}

/// The full player for the video `player` plays: its watch page (or the Shorts
/// page). From the picture-in-picture window, that window closes and the main
/// window comes forward with the page.
fn return_to_player(player: &Entity<Player>, window: &mut Window, cx: &mut App) {
    let Some(v) = player.read(cx).video.clone() else { return };
    let route = if v.is_short && !store::settings_snapshot().shorts_in_player {
        Route::Shorts(Some(v.id))
    } else {
        Route::Watch { id: v.id, playlist: None, start: None }
    };
    let pip = crate::ui::pip::handle(cx);
    if pip.is_none_or(|h| h.window_id() != window.window_handle().window_id()) {
        crate::ui::app::return_to_player_tab(route, player, window, cx);
        return;
    }
    let main = crate::ui::pip::main_window(cx);
    let player = player.clone();
    crate::ui::pip::close(window, cx);
    if let Some(main) = main {
        let _ = main.update(cx, |_, window, cx| {
            crate::ui::app::restore_window(window);
            window.activate_window();
            crate::ui::app::return_to_player_tab(route, &player, window, cx);
        });
    }
}

/// The mini player's expand button at its top left, also in the
/// picture-in-picture window: back to the full player.
pub(crate) fn expand_button(player: Entity<Player>) -> impl IntoElement {
    div()
        .id("mini-expand")
        .p_1()
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0., 0., 1., 0.2)))
        // turned a quarter: the arrows point top left and bottom right
        .child(icon("maximize-2").size_5().text_color(white()).with_transformation(Transformation::rotate(percentage(0.25))))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            return_to_player(&player, window, cx);
        })
}

/// youtube.com's tooltip on a player button: what it does and its key.
/// What a button does, with the key of `action` as it is now.
fn control_tip(label: &'static str, action: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let words = match crate::ui::shortcuts::label(action) {
            Some(key) => format!("{} ({key})", translate(label)),
            None => translate(label).to_string(),
        };
        component::tooltip::Tooltip::new(words).build(window, cx)
    }
}

/// A speed for display: "2x", "1.25x", "0.5x".
fn speed_text(speed: f64) -> String {
    format!("{}x", (speed * 100.0).round() / 100.0)
}

/// What a key just did, as a drop of water on the film: a round one in the middle (play,
/// pause, mute), one near the top with the volume or speed, one at the side when seeking,
/// shoved on by every further press; and the "2x" while the video is held. `big` is the
/// fullscreen size.
pub(crate) fn feedback_layers(feedback: Option<KeyboardFeedback>, serial: u64, boost: Option<f64>, big: bool, window: &mut Window, cx: &App) -> Vec<AnyElement> {
    use crate::ui::look;
    let k = if big { 1.4 } else { 1.0 };
    let mut layers = Vec::new();
    let layer = || div().absolute().flex().items_center().justify_center();
    let drop = |splash: &look::Splash, high: f32| {
        div()
            .relative()
            .left(px(splash.push))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(high * k))
            .opacity(splash.opacity)
            .text_color(white())
            .font_weight(FontWeight::SEMIBOLD)
    };
    let long = crate::player::controller::FEEDBACK_MS as f32 / 1000.;

    match feedback {
        Some(what @ (KeyboardFeedback::Play | KeyboardFeedback::Pause | KeyboardFeedback::Mute(_))) => {
            let name = match what {
                KeyboardFeedback::Play => "play-fill",
                KeyboardFeedback::Pause => "pause-fill",
                KeyboardFeedback::Mute(true) => "volume-x",
                _ => "volume-2",
            };
            let splash = look::splash(0, serial, 0., 0.65, window, cx);
            layers.push(
                layer()
                    .inset_0()
                    .child(drop(&splash, 68.).w(px(68. * k)).child(look::splash_ground(splash, true, cx)).child(icon(name).relative().size(px(28. * k)).text_color(white())))
                    .into_any_element(),
            );
        }
        Some(KeyboardFeedback::Volume(v)) => {
            let splash = look::splash(1, serial, 0., long, window, cx);
            let level = look::running("volume-level", (v / 100.) as f32, window, cx).clamp(0., 1.);
            let name = if v <= 0.0 { "volume-x" } else if v < 50.0 { "volume-1" } else { "volume-2" };
            layers.push(
                layer()
                    .left_0()
                    .right_0()
                    .top(relative(0.09))
                    .child(
                        drop(&splash, 44.)
                            .gap(px(10. * k))
                            .px(px(18. * k))
                            .child(look::splash_ground(splash, false, cx))
                            .child(icon(name).relative().size(px(20. * k)).text_color(white()))
                            .child(
                                div()
                                    .relative()
                                    .w(px(110. * k))
                                    .h(px(4. * k))
                                    .rounded_full()
                                    .bg(hsla(0., 0., 1., 0.28))
                                    .child(div().h_full().w(relative(level)).rounded_full().bg(white())),
                            )
                            .child(div().relative().w(px(34. * k)).text_size(px(15. * k)).text_right().child(format!("{}", v.round()))),
                    )
                    .into_any_element(),
            );
        }
        Some(KeyboardFeedback::Speed(speed)) => {
            let splash = look::splash(2, serial, 0., long, window, cx);
            layers.push(
                layer()
                    .left_0()
                    .right_0()
                    .top(relative(0.09))
                    .child(
                        drop(&splash, 44.)
                            .gap(px(8. * k))
                            .px(px(18. * k))
                            .child(look::splash_ground(splash, true, cx))
                            .child(icon("gauge").relative().size(px(20. * k)).text_color(white()))
                            .child(div().relative().text_size(px(16. * k)).child(speed_text(speed))),
                    )
                    .into_any_element(),
            );
        }
        Some(KeyboardFeedback::Seek(by)) if by.abs() >= 0.5 => {
            let forward = by > 0.0;
            let way = if forward { 1. } else { -1. };
            let splash = look::splash(if forward { 3 } else { 4 }, serial, way, long, window, cx);
            // a light runs through the two arrows with every press
            let arrows = div().relative().flex().flex_none().items_center().children((0..2).map(|i| {
                let turn = if forward { i } else { 1 - i } as f32;
                let t = ((splash.age - 0.09 * turn) / 0.42).clamp(0., 1.);
                icon(if forward { "chevron-right" } else { "chevron-left" })
                    .size(px(20. * k))
                    .when(i == 1, |d| d.ml(px(-11. * k)))
                    .text_color(white().opacity(0.5 + 0.5 * (std::f32::consts::PI * t).sin()))
            }));
            // the new number comes up from below
            let rise = 1. - (splash.age / 0.16).min(1.);
            let label = div()
                .relative()
                .top(px(7. * k * rise * rise))
                .opacity(1. - 0.7 * rise)
                .text_size(px(18. * k))
                .child(format!("{}s", by.abs().round()));
            layers.push(
                layer()
                    .top_0()
                    .bottom_0()
                    .w(relative(0.3))
                    .map(|d| if forward { d.right_0() } else { d.left_0() })
                    .child(
                        drop(&splash, 48.)
                            .min_w(px(96. * k))
                            .gap(px(5. * k))
                            .px(px(18. * k))
                            .child(look::splash_ground(splash, true, cx))
                            .map(|d| if forward { d.child(label).child(arrows) } else { d.child(arrows).child(label) }),
                    )
                    .into_any_element(),
            );
        }
        _ => {}
    }

    // pressing and holding the video: "2x" with two arrows, at the top
    thread_local!(static RATE: Cell<f64> = const { Cell::new(2.) });
    if let Some(rate) = boost {
        RATE.set(rate);
    }
    let here = look::shown("boost", boost.is_some(), window, cx);
    if here > 0.01 {
        let arrows = div().relative().flex().items_center().children((0..2u64).map(|i| {
            icon("play-fill")
                .size(px(13. * k))
                .text_color(white())
                .with_animation(("boost-arrow", i), Animation::new(Duration::from_millis(900)).repeat(), move |arrow, t| {
                    arrow.opacity(if (t * 2.0 - i as f32).rem_euclid(2.0) < 1.0 { 1.0 } else { 0.4 })
                })
        }));
        layers.push(
            layer()
                .left_0()
                .right_0()
                .top(px((16. - 30. * (1. - here)) * k))
                .opacity(here)
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(6. * k))
                        .h(px(38. * k))
                        .px(px(16. * k))
                        .child(look::ground(look::Kind::Film, px(19. * k), cx))
                        .text_color(white())
                        .text_size(px(16. * k))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().relative().child(speed_text(RATE.get())))
                        .child(arrows),
                )
                .into_any_element(),
        );
    }
    layers
}

impl PlayerView {
    fn render_mini_controls(&self, show: bool, paused: bool, time: f64, duration: f64, radius: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let frac = if duration > 0.0 { (time / duration) as f32 } else { 0.0 };
        let pp = self.player.clone();
        let pp2 = self.player.clone();
        let pp3 = self.player.clone();
        let pp4 = self.player.clone();
        let (volume, muted) = {
            let p = self.player.read(cx);
            (p.volume, p.muted)
        };
        let vol_icon = if muted || volume <= 0.0 { "volume-x" } else if volume < 50.0 { "volume-1" } else { "volume-2" };
        let vol_label = if muted { translate("Muted").to_string() } else { format!("{:.0}%", volume) };
        div()
            .absolute()
            .inset_0()
            .rounded_t(radius)
            .when(show, |d| {
                d.bg(hsla(0., 0., 0., 0.4))
                    // volume: click = mute, mouse wheel anywhere on the player = louder/quieter
                    .child(
                        div().absolute().bottom_2().left_1().child(
                            div()
                                .id("mini-mute")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_1()
                                .py(px(2.))
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|s| s.bg(hsla(0., 0., 1., 0.2)))
                                .child(icon(vol_icon).size_5().text_color(white()))
                                .child(div().text_xs().text_color(white()).child(vol_label))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    pp4.update(cx, |p, cx| {
                                        p.toggle_mute_with_feedback(cx);
                                        cx.notify()
                                    })
                                }),
                        ),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_6()
                            .child(
                                div()
                                    .id("mini-prev")
                                    .cursor_pointer()
                                    .child(icon("skip-back").size_6().text_color(white()))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        pp3.update(cx, |p, cx| {
                                            if let Some(i) = p.queue_pos.filter(|i| *i > 0) {
                                                p.play_queue_index(i - 1, cx);
                                            } else {
                                                p.seek_to_start();
                                            }
                                        })
                                    }),
                            )
                            .child(
                                div()
                                    .id("mini-play")
                                    .cursor_pointer()
                                    .child(icon(if paused { "play" } else { "pause" }).size_10().text_color(white()))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        pp.update(cx, |p, cx| {
                                            p.toggle_pause(cx);
                                            cx.notify()
                                        })
                                    }),
                            )
                            .child(
                                div()
                                    .id("mini-next")
                                    .cursor_pointer()
                                    .child(icon("skip-forward").size_6().text_color(white()))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        pp2.update(cx, |p, cx| {
                                            if let Some(i) = p.queue_pos.filter(|i| i + 1 < p.queue.len()) {
                                                p.play_queue_index(i + 1, cx);
                                            }
                                        })
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_1()
                            .left_1()
                            .child(expand_button(self.player.clone())),
                    )
                    .child(
                        div().absolute().top_1().right_1().child(
                            div()
                                .id("mini-close")
                                .p_1()
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|s| s.bg(hsla(0., 0., 1., 0.2)))
                                .child(icon("x").size_5().text_color(white()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.player.update(cx, |p, cx| p.stop(cx));
                                })),
                        ),
                    )
            })
            .child({
                // The strip is the mini player's seek bar: it is measured like the
                // main one, so a press or drag there seeks, and it grows under the
                // pointer (#475).
                let active = self.drag_seek.is_some() || self.hover_frac.is_some();
                let seek_b = self.seek_bounds.clone();
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(px(if active { 5. } else { 3. }))
                    .bg(hsla(0., 0., 1., 0.2))
                    .child(canvas(move |b, _, _| seek_b.set(b), |_, _, _, _| {}).absolute().size_full())
                    .child(div().h_full().w(relative(frac)).bg(pal(cx).accent))
            })
    }

    /// The controls: under the film on the watch page, where nothing lies on the picture,
    /// in the black bar under it if there is one, or in a slim bar over it where the film has
    /// all the room (fullscreen, theater, picture-in-picture). Those two come and go with
    /// the pointer.
    fn render_controls(&mut self, seat: Seat, here: f32, time: f64, duration: f64, ui: UiState, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let st = store::settings_snapshot();
        let pl = self.player.read(cx);
        let paused = pl.paused;
        let volume = pl.volume;
        let muted = pl.muted;
        let segments = pl.segments.clone();
        let chapters = pl.chapters.clone();
        let caption_on = pl.caption.is_some();
        let has_captions = pl.streams.as_ref().map(|s| !s.captions.is_empty()).unwrap_or(false);
        let storyboard = pl.storyboard.clone();
        let jump_to = if st.jump_ahead { pl.jump_ahead_target() } else { None };
        let has_next = pl.queue_pos.map(|i| i + 1 < pl.queue.len()).unwrap_or(false)
            || crate::player::controller::player(cx) == self.player && crate::ui::app::has_autoplay_next(cx);
        let chapter_title = pl.current_chapter().map(|c| c.title.clone()).filter(|_| !st.hide_chapters);
        let is_live = pl.streams.as_ref().map(|s| s.is_live).unwrap_or(false);
        let hover = self.hover_frac.filter(|_| duration > 0.0 && self.hovering);

        let docked = seat != Seat::Film;
        let page = matches!(seat, Seat::Dock | Seat::Bar { page: true, .. });
        let whole = ui.fullscreen || ui.windowed;
        // the page's colours under the film, white on a dark bar over it
        let (ink, muted_ink, over, accent): (_, _, Background, _) = if page { (p.text, crate::ui::mix(p.text2, p.text, if st.ambient_mode { 0.45 } else { 0. }), crate::ui::look::lit(&p), p.accent) } else { (white(), hsla(0., 0., 1., 0.72), hsla(0., 0., 1., 0.14).into(), p.on_video()) };
        // the width at hand; not known before the first frame
        let room = if let Seat::Bar { width, .. } = seat { width } else { f32::from(self.root_bounds.get().size.width) };
        let narrow = room > 0.0 && room < 560.0;
        let tiny = room > 0.0 && room < 340.0;
        let wide = room >= 900.0;
        let bar_w = (room - 24.0).min(880.0).max(0.0);

        // ── the line ──
        let spans = chapter_spans(&chapters, duration, st.hide_chapters);
        let multi = spans.len() > 1;
        let sb_spans = visible_sb_spans(&segments, duration, st.sponsorblock, &st.sb_actions);
        let at = |t: f64| if duration > 0.0 { (t / duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let mut marks: Vec<(f32, f32, Hsla)> = sb_spans.iter().map(|s| (s.start, s.end, sb_segment_bg(s.color))).collect();
        marks.extend(pl.ab_loop().map(|(a, b)| (at(a), at(b), ink.opacity(0.3))));
        // over the film the bar lies on black glass
        if page { self.shade.stand(accent, p.dark, p.bg) } else { self.shade.stand(accent, true, hsla(0., 0., 0.12, 1.)) }
        self.shade.flow(pl.tint.colour.filter(|_| st.bar_colours));
        let look = super::sea::Look {
            accent: self.shade.now.clone(),
            ink,
            chapters: spans,
            loaded: pl.buffered_ranges().iter().map(|&(a, b)| (at(a), at(b))).collect(),
            marks,
            points: [pl.ab_a, pl.ab_b].into_iter().flatten().map(at).collect(),
            heat: if st.show_heatmap { smooth_heatmap_points(&pl.heatmap, duration) } else { Vec::new() },
        };
        let (mark, shine) = self.sea.borrow().pointer();
        let line_w = f32::from(self.seek_bounds.get().size.width);
        let label = hover.filter(|_| shine > 0.02 && line_w > 0.0).map(|h| {
            let t = h as f64 * duration;
            let mut text = format_duration(t as u64);
            if docked && let Some(c) = chapters.iter().rev().find(|c| c.start <= t).filter(|_| multi) {
                text = format!("{text}  {}", c.title);
            }
            let labels = hovered_sb_categories(&sb_spans, h);
            let half = 160.0f32.min(line_w / 2.0);
            let x = mark * line_w;
            div()
                .absolute()
                // under the line; the bar over the film has no room there
                .map(|d| if docked { d.top(px(super::sea::LEVEL + 12.)) } else { d.bottom(px(super::sea::BAND - 10.)) })
                .left(px(x.clamp(half.min(26.), line_w - half.min(26.)) - half))
                .w(px(half * 2.))
                .flex()
                .justify_center()
                .opacity(shine)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .max_w_full()
                        .when(!docked, |d| d.px_2().py_0p5().rounded_md().bg(hsla(0., 0., 0.07, 0.86)))
                        .children(labels.into_iter().map(|(color, _)| div().flex_none().size_2().rounded_full().bg(rgb(color))))
                        .child(div().text_xs().line_height(px(14.)).font_weight(FontWeight::MEDIUM).text_color(ink).truncate().child(text)),
                )
        });
        // a small frame of the film while the pointer looks for a place in it
        let frame = hover.zip(storyboard.filter(|_| st.show_storyboard && line_w > 0.0)).and_then(|(h, sb)| {
            let (url, col, row) = sb.frame_at(h as f64 * duration, duration)?;
            let k = if tiny { 112.0 } else { 176.0 } / sb.width.max(1) as f32;
            let (w, height) = (sb.width as f32 * k, sb.height as f32 * k);
            Some(
                div()
                    .absolute()
                    .bottom(px(if docked { super::sea::BAND + 6. } else { super::sea::BAND + 22. }))
                    .left(px((mark * line_w - w / 2.).min(line_w - w).max(0.)))
                    .w(px(w))
                    .h(px(height))
                    .overflow_hidden()
                    .rounded_lg()
                    .bg(black())
                    .shadow(crate::ui::look::shadow(crate::ui::look::Height::Hint, &p))
                    .opacity(shine)
                    .child(img(SharedString::from(url)).absolute().left(px(-w * col as f32)).top(px(-height * row as f32)).w(px(w * sb.cols as f32)).h(px(height * sb.rows as f32))),
            )
        });
        let sea = self.sea.clone();
        let water = self.sea.clone();
        let line_spot = self.line.clone();
        let seek_b = self.seek_bounds.clone();
        let line = div()
            .id("seek-wrap")
            .relative()
            .h(px(super::sea::BAND))
            .when(docked, |d| d.w_full().flex_none())
            .when(!docked, |d| d.flex_1().min_w_0().mt(px(4.)))
            .cursor_pointer()
            // the wheel seeks, but only when the pointer was put here: a page that is scrolled
            // under it goes on
            .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                if hover.is_none() || is_live || this.drag_seek.is_some() {
                    return;
                }
                cx.stop_propagation();
                let Some(way) = this.wheel(ev) else { return };
                let step = if ev.modifiers.shift { 1. } else { store::settings_snapshot().seek_step };
                this.player.update(cx, |p, cx| p.seek_by_with_feedback(way * step, cx));
                this.poke(cx);
            }))
            .child(
                canvas(
                    move |b, window, _| {
                        if !water.borrow().fits(b.size.width) {
                            window.request_animation_frame();
                        }
                        // `over_seek_bar` adds a margin of its own around these
                        seek_b.set(Bounds { origin: b.origin + point(px(0.), px(12.)), size: size(b.size.width, (b.size.height - px(20.)).max(px(1.))) })
                    },
                    move |b, _, window, _| {
                        let paint = Rc::new(move |window: &mut Window| sea.borrow().paint(&look, b.origin, window));
                        let mut line = line_spot.borrow_mut();
                        window.paint_live(&line.live, |window| paint(window));
                        line.paint = Some(paint);
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(frame)
            .children(label)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let f = Self::frac_in(this.seek_bounds.get(), ev.position.x);
                    this.drag_seek = Some(f);
                    this.hover_frac = Some(f);
                    cx.notify();
                }),
            )
            // the click is the line's release; it's kept from the pause layer,
            // so the seek it ends is finished here
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.finish_drag(cx);
            }));

        // ── the buttons ──
        let pp = self.player.clone();
        let side = if narrow { 32. } else { 38. };
        let ctl_btn = |id: &'static str, name: &str| {
            div()
                .id(id)
                .group(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(side))
                .rounded_full()
                .cursor_pointer()
                .active(move |s| s.bg(over))
                .child(icon(name).size_5().text_color(muted_ink).group_hover(id, move |s| s.text_color(ink)))
        };
        let glyph = self.sea.clone();
        let play = div()
            .id("c-play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded_full()
            .cursor_pointer()
            .active(move |s| s.bg(over))
            .child(canvas(|_, _, _| {}, move |b, _, window, _| glyph.borrow().paint_play(b, ink, window)).size(px(26.)))
            .tooltip(control_tip(if paused { "Play" } else { "Pause" }, "play"))
            .on_click({
                let pp = pp.clone();
                // the button itself shows what happened, nothing has to on the picture
                move |_, _, cx| pp.update(cx, |p, cx| { p.toggle_pause(cx); cx.notify() })
            });
        let next = has_next.then(|| {
            let playback = self.player.clone();
            ctl_btn("c-next", "skip-forward").tooltip(control_tip("Next", "next")).on_click(move |_, window, cx| {
                if crate::player::controller::player(cx) == playback {
                    crate::ui::app::play_next(window, cx);
                } else {
                    playback.update(cx, |p, cx| {
                        if let Some(index) = p.queue_pos.filter(|i| i + 1 < p.queue.len()) {
                            p.play_queue_index(index + 1, cx);
                        }
                    });
                }
            })
        });
        // like youtube.com: a red dot at the live edge, grey behind it; clicking
        // the badge goes back to live (#281)
        let behind_live = is_live && duration > 0.0 && duration - time > LIVE_EDGE_SLACK;
        let clock: AnyElement = if is_live {
            div()
                .id("c-live")
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_md()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .cursor_pointer()
                .hover(move |s| s.bg(over))
                .child(div().size_2().rounded_full().bg(if behind_live { muted_ink } else { rgb(0xff0000).into() }))
                .child(translate("LIVE").to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    // to the live edge, the newest second of the broadcast
                    this.player.update(cx, |p, cx| {
                        let end = p.duration;
                        if end > 0.0 && end - p.time > 2.0 {
                            p.seek_to(end);
                        }
                        cx.notify();
                    });
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_none()
                .gap_1()
                .text_size(px(13.))
                .text_color(muted_ink)
                .child(div().text_color(ink).font_weight(FontWeight::MEDIUM).child(format_duration(time as u64)))
                .when(room == 0. || room > 300., |d| d.child(format!("/ {}", format_duration(duration as u64))))
                .into_any_element()
        };
        let title = pl.video.as_ref().filter(|_| whole).map(|v| {
            div().min_w_0().px_2().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(v.title.clone())
        });
        let chapter = chapter_title.filter(|_| docked && !narrow && !whole).map(|c| {
            div()
                .id("c-chapter")
                .group("c-chapter")
                .flex()
                .min_w_0()
                .items_center()
                .gap_1()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(move |s| s.bg(over))
                .text_size(px(13.))
                .text_color(muted_ink)
                .child(div().min_w_0().max_w(px(260.)).truncate().child(c))
                .child(icon("chevron-right").size_4().text_color(muted_ink))
                // opens the chapter list beside the player
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    crate::ui::pages::watch::toggle_chapters(cx);
                })
        });
        let jump = jump_to.filter(|_| !narrow).map(|t| {
            div()
                .id("c-jump")
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .h_8()
                .px_3()
                .rounded_full()
                .map(|d| if page { d.bg(crate::ui::look::pane(&p)) } else { d.bg(ink.opacity(0.08)) })
                .hover(move |s| s.bg(over))
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(ink)
                .child(icon("fast-forward").size_4().text_color(ink))
                .when(wide && docked, |button| button.child(translate("Jump ahead")))
                .tooltip(|window, cx| component::tooltip::Tooltip::new(translate("Jump ahead")).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player.update(cx, |p, _| p.seek_to(t));
                    this.poke(cx);
                }))
        });
        // the slider slides out to the right of the button under the pointer
        let slider_w = if narrow { 48. } else { 76. };
        let slid = crate::ui::look::shown_as(format!("volume-{}", self.player.entity_id()).into(), (self.vol_hover || self.drag_vol) && !tiny, window, cx).clamp(0., 1.);
        let vol_icon = if muted || volume <= 0.0 { "volume-x" } else if volume < 50.0 { "volume-1" } else { "volume-2" };
        let vol_frac = if muted { 0.0 } else { (volume / 100.0).min(1.0) as f32 };
        let vol_b = self.vol_bounds.clone();
        let sound = div()
            .id("vol-group")
            .flex()
            .flex_none()
            .items_center()
            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                if this.vol_hover != *h {
                    this.vol_hover = *h;
                    cx.notify();
                }
            }))
            // the wheel over the mute button or the slider changes the volume,
            // and only there: anywhere else the page scrolls as usual
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                if crate::ui::music::scroll_volume_of(ev, &this.player, cx) {
                    // the same level popup as the up/down keys
                    this.player.update(cx, |p, cx| {
                        p.show_keyboard_feedback(KeyboardFeedback::Volume(p.volume), cx)
                    });
                    this.poke(cx);
                }
            }))
            .child(ctl_btn("c-mute", vol_icon).tooltip(control_tip(if muted { "Unmute" } else { "Mute" }, "mute")).on_click({
                let pp = pp.clone();
                move |_, _, cx| pp.update(cx, |p, cx| { p.toggle_mute(); cx.notify() })
            }))
            .when(slid > 0.01, |d| {
                d.child(div().flex_none().overflow_hidden().w(px((slider_w + 16.) * slid)).child(
                    div()
                        .id("vol-slider")
                        .relative()
                        .w(px(slider_w))
                        .py_3()
                        .mx_2()
                        .cursor_pointer()
                        .child(canvas(move |b, _, _| vol_b.set(b), |_, _, _, _| {}).absolute().size_full())
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(3.))
                                .rounded_full()
                                .bg(ink.opacity(0.24))
                                .child(div().h_full().rounded_full().w(relative(vol_frac)).bg(ink))
                                .child(div().absolute().top(px(-4.)).left(relative(vol_frac)).ml(px(-5.5)).size(px(11.)).rounded_full().bg(ink)),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.drag_vol = true;
                                let f = Self::frac_in(this.vol_bounds.get(), ev.position.x);
                                this.player.update(cx, |p, _| p.set_volume_live(f as f64 * 100.0));
                                cx.notify();
                            }),
                        ),
                ))
            });
        let captions = (has_captions && !tiny).then(|| {
            ctl_btn("c-cc", if caption_on { "captions" } else { "captions-off" }).tooltip(control_tip("Subtitles/CC", "captions")).on_click(cx.listener(|this, _, _, cx| {
                let caption = this.player.read(cx).caption;
                if caption.is_some() {
                    this.player.update(cx, |p, cx| p.set_caption(None, cx));
                } else {
                    this.menu = Some(Menu::Captions);
                    cx.notify();
                }
            }))
        });
        let fuka = (seat == Seat::Dock && !ui.shorts && !is_live && crate::fuka::available()).then(|| {
            ctl_btn("c-fuka", "fuka")
                .tooltip(|window, cx| component::tooltip::Tooltip::new(translate("Continue in Fuka (sound only)")).build(window, cx))
                .on_click(|_, _, cx| crate::fuka::continue_there(cx))
        });
        let settings = ctl_btn("c-settings", "settings")
            .when(self.menu.is_none(), |b| b.tooltip(|window, cx| component::tooltip::Tooltip::new(translate("Settings")).build(window, cx)))
            .on_click(cx.listener(|this, _, _, cx| {
                // a mouse-down here already closed an open menu (outside click); don't reopen it
                let just_closed = this.menu_closed_at.elapsed() < Duration::from_millis(400);
                this.menu = if this.menu.is_some() || just_closed { None } else { Some(Menu::Main) };
                cx.notify();
            }));
        let theater = (!ui.fullscreen && !self.pip && !narrow && !ui.shorts && !crate::ui::music::on(cx)).then(|| {
            ctl_btn("c-theater", "rectangle-horizontal")
                .tooltip(control_tip(if st.theater_mode { "Default view" } else { "Theater mode" }, "theater"))
                .on_click(|_, _, cx| crate::ui::app::toggle_theater_mode(cx))
        });
        let window = (!self.pip && !narrow && !ui.shorts && !crate::ui::music::on(cx)).then(|| {
            ctl_btn("c-pip", "picture-in-picture")
                .tooltip(control_tip("Picture-in-picture", "pip"))
                .on_click(|_, window, cx| crate::ui::pip::toggle(window, cx))
        });
        let speed_now = pl.speed;
        let speed = (!is_live && !narrow).then(|| {
            div()
                .id("c-speed")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(side))
                .min_w(px(side))
                .px_1()
                .rounded_full()
                .cursor_pointer()
                .active(move |s| s.bg(over))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if speed_now == 1. { muted_ink } else { ink })
                .hover(move |s| s.text_color(ink))
                .child(speed_text(speed_now))
                .tooltip(|window, cx| component::tooltip::Tooltip::new(translate("Playback speed (scroll to change it)")).build(window, cx))
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    cx.stop_propagation();
                    let Some(way) = this.wheel(ev) else { return };
                    this.player.update(cx, |p, cx| {
                        p.set_speed((((p.speed + way * 0.05) * 20.).round() / 20.).clamp(0.25, 4.));
                        p.show_keyboard_feedback(KeyboardFeedback::Speed(p.speed), cx);
                    });
                    this.poke(cx);
                }))
                .on_click(cx.listener(|this, _, _, cx| {
                    let just_closed = this.menu_closed_at.elapsed() < Duration::from_millis(400);
                    this.menu = if this.menu.is_some() || just_closed { None } else { Some(Menu::Speed) };
                    cx.notify();
                }))
        });
        let shot = (!narrow).then(|| {
            let pp = pp.clone();
            ctl_btn("c-shot", "camera").tooltip(control_tip("Screenshot", "shot")).on_click(move |_, _, cx| pp.update(cx, |p, cx| p.screenshot(cx)))
        });
        let (ab_a, ab_b) = (pl.ab_a.is_some(), pl.ab_b.is_some());
        let ab = (!narrow && !is_live).then(|| {
            let pp = pp.clone();
            ctl_btn("c-ab", "repeat")
                .when(ab_a, |d| d.bg(over))
                .tooltip(control_tip(if ab_b { "Clear A-B repeat" } else if ab_a { "Repeat up to here" } else { "Repeat from here" }, if ab_b { "ab-off" } else if ab_a { "ab-b" } else { "ab-a" }))
                .on_click(move |_, _, cx| {
                    pp.update(cx, |p, cx| {
                        if ab_b { p.ab_clear(cx) } else if ab_a { p.ab_mark_b(cx) } else { p.ab_mark_a(cx) }
                        cx.notify();
                    })
                })
        });
        let sleeps = crate::sleep::timer(cx) != crate::sleep::Timer::Off;
        let sleep = (!narrow).then(|| {
            ctl_btn("c-sleep", "moon")
                .when(sleeps, |d| d.bg(over))
                .when(self.menu.is_none(), |b| b.tooltip(|window, cx| component::tooltip::Tooltip::new(format!("{}: {}", translate("Sleep timer"), crate::sleep::label(cx))).build(window, cx)))
                .on_click(cx.listener(|this, _, _, cx| {
                    let just_closed = this.menu_closed_at.elapsed() < Duration::from_millis(400);
                    this.menu = if this.menu.is_some() || just_closed { None } else { Some(Menu::Sleep) };
                    cx.notify();
                }))
        });
        let only_sound = pl.audio_only;
        let audio = (!narrow && !ui.shorts).then(|| {
            let pp = pp.clone();
            ctl_btn("c-audio", "headphones").when(only_sound, |d| d.bg(over)).tooltip(control_tip("Audio only", "audio")).on_click(move |_, _, cx| pp.update(cx, |p, cx| p.set_audio_only(!only_sound, cx)))
        });
        let full = (!self.pip).then(|| {
            ctl_btn("c-fs", if ui.fullscreen { "minimize" } else { "maximize" })
                .tooltip(control_tip(if ui.fullscreen { "Exit full screen" } else { "Full screen" }, "fullscreen"))
                .on_click(|_, window, cx| crate::ui::app::toggle_fullscreen(window, cx))
        });

        // everything by its name, to be taken in the order the user gave it
        let mut things: Vec<(&str, AnyElement)> = Vec::new();
        things.push(("play", play.into_any_element()));
        things.extend(next.filter(|_| docked || !narrow).map(|e| ("next", e.into_any_element())));
        things.extend((room > 200. || !docked && !tiny).then(|| ("sound", sound.into_any_element())));
        things.extend((docked || !narrow || is_live).then(|| ("clock", div().flex_none().when(docked, |d| d.pl_1()).child(clock).into_any_element())));
        things.extend(jump.filter(|_| !tiny).map(|e| ("jump", e.into_any_element())));
        things.extend(speed.map(|e| ("speed", e.into_any_element())));
        things.extend(captions.filter(|_| docked || !self.pip).map(|e| ("captions", e.into_any_element())));
        things.extend(fuka.map(|e| ("fuka", e.into_any_element())));
        things.push(("settings", settings.into_any_element()));
        things.extend(window.map(|e| ("pip", e.into_any_element())));
        things.extend(theater.map(|e| ("theater", e.into_any_element())));
        things.extend(full.map(|e| ("full", e.into_any_element())));
        things.extend(shot.map(|e| ("shot", e.into_any_element())));
        things.extend(ab.map(|e| ("ab", e.into_any_element())));
        things.extend(sleep.map(|e| ("sleep", e.into_any_element())));
        things.extend(audio.map(|e| ("audio", e.into_any_element())));
        let mut take = |z: crate::ui::arrange::Zone| -> Vec<AnyElement> {
            let ids = crate::ui::arrange::zone(z, &st);
            ids.iter().filter_map(|id| things.iter().position(|(name, _)| name == id).map(|i| things.swap_remove(i).1)).collect()
        };
        let left_things = take(crate::ui::arrange::Zone::Left);
        let right_things = take(crate::ui::arrange::Zone::Right);

        if docked {
            let row = if seat == Seat::Dock && crate::ui::arrange_view::on() {
                crate::ui::arrange_view::bar(cx)
            } else {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(if tiny { 0. } else { 16. }))
                    .h(px(40.))
                    .child(div().flex().flex_1().min_w_0().items_center().gap_1().children(left_things).children(title).children(chapter))
                    .child(div().flex().flex_none().items_center().when(!tiny, |d| d.gap_1()).children(right_things))
            };
            let dock = div().id("player-dock").flex().flex_col().flex_none();
            let Seat::Bar { left, edge, width, below, .. } = seat else {
                // the glyphs line up with the film's edges, not the round buttons
                return dock.w_full().h(px(crate::ui::slot::DOCK)).child(line).child(row.mx(px(-6.))).into_any_element();
            };
            // halfway down the bar, as far as the line leaves it room
            let line_below = super::sea::BAND - super::sea::LEVEL;
            let down = ((below - 40.) / 2.).max(line_below);
            return dock
                .absolute()
                .left(px(left))
                .top(px(edge - super::sea::LEVEL))
                .w(px(width))
                .opacity(here)
                .on_hover(cx.listener(|this, h: &bool, _, cx| {
                    this.over_bar = *h;
                    if !*h {
                        this.poke(cx);
                    }
                    cx.notify();
                }))
                // as for the bar over the film
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(line)
                .child(row.mt(px(down - line_below)).mx(px((18. - left).max(-6.))))
                .into_any_element();
        }
        let shade = match st.controls_shade.as_str() {
            "light" => 0.66,
            "strong" => 0.96,
            _ => 0.84,
        };
        div()
            .id("player-control-bar")
            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                this.over_bar = *h;
                if !*h {
                    // hide on the usual delay from here, not at once
                    this.poke(cx);
                }
                cx.notify();
            }))
            .absolute()
            .bottom(px(if narrow { 10. } else { 18. } - 26. * (1. - here)))
            .opacity(here)
            .left(px((room - bar_w) / 2.))
            .w(px(bar_w))
            .h(px(48.))
            .flex()
            .items_center()
            .gap(px(if narrow { 2. } else { 6. }))
            .px(px(if narrow { 6. } else { 10. }))
            .rounded(px(14.))
            // plain glass keeps the shade asked for; liquid glass has its own
            .child(if crate::ui::look::liquid() { crate::ui::look::ground(crate::ui::look::Kind::Film, px(20.), cx) } else { div().absolute().inset_0().rounded(px(14.)).bg(hsla(0.62, 0.18, 0.085, shade)).into_any_element() })
            // presses and clicks here stay away from the click-to-pause layer below and its
            // press-and-hold 2x timer: the bar eats the release, so the layer would think
            // the button is still held
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(left_things)
            .child(div().flex().flex_1().min_w_0().px_2().child(line))
            .children(right_things)
            .into_any_element()
    }

    /// A notch of the wheel: up is 1, down is -1. None until a touchpad went far enough.
    fn wheel(&mut self, ev: &ScrollEvent) -> Option<f64> {
        crate::ui::music::wheel_step(ev.delta, &mut self.wheel_way).map(f64::signum)
    }

    /// Ends a seek-bar, volume or speed drag: seeks to where the bar was let go, or saves the value.
    fn finish_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.drag_seek.take() {
            self.player.update(cx, |p, _| {
                let d = p.duration;
                p.seek_interactive(f as f64 * d)
            });
        }
        if std::mem::take(&mut self.drag_vol) {
            self.player.read(cx).save_volume();
        }
        if std::mem::take(&mut self.drag_speed) {
            self.player.read(cx).save_speed();
        }
        if let Some(key) = self.drag_align.take() {
            store::update_settings(|s| s.caption_align = key.to_string());
            self.player.read(cx).restyle_captions();
        }
        if let Some(size) = self.drag_cap.take() {
            store::update_settings(|s| s.caption_size = size);
            self.player.read(cx).restyle_captions();
        }
        cx.notify();
    }

    /// The "Stats for nerds" panel; refreshes itself every second while open.
    fn render_stats(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.player.read(cx).stats();
        if self.stats_tick.is_none() {
            self.stats_tick = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_millis(1000)).await;
                let open = this.update(cx, |this, cx| {
                    let open = this.player.read(cx).show_stats;
                    if open {
                        cx.notify();
                    } else {
                        this.stats_tick = None;
                    }
                    open
                });
                if !matches!(open, Ok(true)) {
                    break;
                }
            }));
        }
        let player = self.player.clone();
        div()
            .id("stats")
            .absolute()
            .top_3()
            .left_3()
            .max_w(px(470.))
            .p_3()
            .pr_8()
            .rounded_lg()
            .bg(hsla(0., 0., 0., 0.72))
            .text_xs()
            .text_color(white())
            .occlude()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("stats-close")
                    .absolute()
                    .top_2()
                    .right_2()
                    .size_5()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|s| s.bg(hsla(0., 0., 1., 0.15)))
                    .child(icon("x").size_4().text_color(white()))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        player.update(cx, |p, cx| {
                            p.show_stats = false;
                            cx.notify()
                        })
                    }),
            )
            .children(rows.into_iter().enumerate().map(|(i, (k, v))| {
                div()
                    .flex()
                    .gap_3()
                    .child(div().w(px(130.)).flex_none().text_right().font_weight(FontWeight::SEMIBOLD).child(translate(k)))
                    .child(crate::ui::widgets::selectable_text(SharedString::from(format!("stats-v-{i}")), v).flex_1().text_color(hsla(0., 0., 1., 0.85)))
            }))
            .with_animation("stats-in", Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()), |d, t| d.opacity(t))
    }

    fn render_menu(&mut self, menu: Menu, seat: Seat, cx: &mut Context<Self>) -> impl IntoElement {
        // above the button it opens from: the row under the film, or the bar over it
        let room = f32::from(self.root_bounds.get().size.width);
        let (right, bottom) = match seat {
            Seat::Dock => (0., 46.),
            Seat::Bar { left, width, below, .. } => ((room - left - width).max(0.) + 18., below + 8.),
            Seat::Film => (((room - 880.) / 2.).max(12.), 74.),
        };
        let p = pal(cx);
        let pl = self.player.read(cx);
        let live = pl.streams.as_ref().is_some_and(|s| s.is_live);
        let row = |id: SharedString, icon_name: Option<&str>, label: String, value: Option<String>, active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .px_4()
                .h_10()
                .w_full()
                .cursor_pointer()
                .text_sm()
                .text_color(white())
                .hover(|s| s.bg(hsla(0., 0., 1., 0.1)))
                .child(div().w_5().when_some(icon_name.map(str::to_string), |d, n| d.child(icon(&n).size_5().text_color(white()))).when(active && icon_name.is_none(), |d| d.child(icon("check").size_5().text_color(white()))))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .when_some(value, |d, v| d.child(div().flex_none().text_color(hsla(0., 0., 1., 0.7)).child(v)).child(icon("chevron-right").flex_none().size_4().text_color(white())))
        };
        let header = |title: &str, back: Menu, cx: &mut Context<Self>| {
            div()
                .id("menu-back")
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h_10()
                .border_b_1()
                .border_color(hsla(0., 0., 1., 0.2))
                .cursor_pointer()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(white())
                .child(icon("chevron-left").size_5().text_color(white()))
                .child(translate(title).to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = Some(back);
                    cx.notify();
                }))
        };
        let mut panel = div()
            .id("player-menu")
            .w(px(320.))
            .max_h((self.root_bounds.get().size.height - px(if seat == Seat::Dock { 0. } else { bottom + 16. })).clamp(px(200.), px(560.)))
            .relative()
            .overflow_y_scroll()
            .py_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            // any press outside the menu closes it, anywhere in the window
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.menu.is_some() {
                    this.menu = None;
                    this.menu_closed_at = std::time::Instant::now();
                    cx.notify();
                }
            }));
        match menu {
            Menu::Main => {
                let q = if pl.audio_only {
                    translate("Audio only").to_string()
                } else {
                    let h = pl.current_height();
                    let fps = pl.current_fps();
                    match (pl.quality, h) {
                        (_, 0) => translate("Auto").into(),
                        // like youtube.com: "Auto (1080p60)" while Auto picks
                        (0, h) => format!("{} ({h}p{})", translate("Auto"), fps_suffix(fps)),
                        (_, h) => format!("{h}p{}", fps_suffix(fps)),
                    }
                };
                let caption = pl
                    .caption
                    .and_then(|i| pl.streams.as_ref()?.captions.get(i))
                    .map(|c| pl.translate.as_deref().map_or_else(|| c.name.clone(), language_name))
                    .unwrap_or_else(|| translate("Off").into());
                let audio_tracks = pl.audio_tracks();
                let audio_only = pl.audio_only;
                let speed = pl.speed;
                // youtube.com's order, top to bottom: Ambient mode, Annotations, Audio track,
                // Subtitles/CC, Playback speed, Quality. The app's own audio options go
                // first, where youtube.com has Stable Volume; Loop, Stats for nerds and the
                // rest are in the right-click menu, as on youtube.com.
                let ui = *cx.global::<UiState>();
                if !self.pip && !ui.shorts {
                    let on = store::settings_snapshot().autoplay_next;
                    let toggle = row("m-next".into(), Some("list-video"), translate("Autoplay").into(), None, false).child(
                        div().relative().w(px(30.)).h(px(18.)).rounded_full().bg(if on { p.on_video() } else { hsla(0., 0., 1., 0.25) }).child(
                            div().absolute().top(px(3.)).left(px(if on { 15. } else { 3. })).size(px(12.)).rounded_full().bg(white()),
                        ),
                    );
                    panel = panel.child(toggle.on_click(cx.listener(|_, _, _, cx| {
                        store::update_settings(|s| s.autoplay_next ^= true);
                        cx.refresh_windows();
                    })));
                    if !ui.fullscreen {
                        panel = panel.child(row("m-fill".into(), Some(if ui.windowed { "shrink" } else { "expand" }), translate(if ui.windowed { "Exit full window" } else { "Fill the window" }).into(), None, false).on_click(cx.listener(|this, _, window, cx| {
                            this.menu = None;
                            crate::ui::app::toggle_windowed_fullscreen(window, cx);
                        })));
                    }
                    panel = panel.child(row("m-pip".into(), Some("picture-in-picture-2"), translate("Miniplayer").into(), None, false).on_click(cx.listener(|this, _, window, cx| {
                        this.menu = None;
                        crate::ui::app::go_back_keep_playing(window, cx);
                    })));
                    // the bar has no room for its button
                    if f32::from(self.root_bounds.get().size.width) < 560. {
                        panel = panel.child(row("m-window".into(), Some("picture-in-picture"), translate("Picture-in-picture").into(), None, false).on_click(cx.listener(|this, _, window, cx| {
                            this.menu = None;
                            crate::ui::pip::toggle(window, cx);
                        })));
                    }
                }
                panel = panel
                    .child(
                        row("m-ao".into(), Some("headphones"), translate("Audio only (background)").into(), Some(translate(if audio_only { "On" } else { "Off" }).into()), false)
                            .on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::AudioOnly); cx.notify() })),
                    )
                    .child({
                        let cur = translate(crate::player::controller::eq_label(&store::settings_snapshot().eq_preset)).to_string();
                        row("m-eq".into(), Some("sliders-horizontal"), translate("Equalizer").into(), Some(cur), false)
                            .on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Equalizer); cx.notify() }))
                    })
                    .when(!audio_only, |d| {
                        let cur = translate(aspect::label(&store::settings_snapshot().aspect_mode)).to_string();
                        d.child(row("m-ar".into(), Some("ratio"), translate("Aspect ratio").into(), Some(cur), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Aspect); cx.notify() })))
                            .child(row("m-rotation".into(), Some("rotate-cw"), translate("Video rotation").into(), Some(format!("{}°", pl.rotation)), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Rotation); cx.notify() })))
                    })
                    .when(crate::ui::look::FILM_LIGHT, |d| d.child({
                        let ambient = store::settings_snapshot().ambient_mode;
                        row("m-amb".into(), Some("sun"), translate("Ambient mode").into(), Some(translate(if ambient { "On" } else { "Off" }).into()), false)
                            .on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Ambient); cx.notify() }))
                    }))
                    .when(!pl.annotations.is_empty(), |d| {
                        let on = store::settings_snapshot().annotations;
                        d.child(
                            row("m-ann".into(), Some("message-square"), translate("Annotations").into(), Some(translate(if on { "On" } else { "Off" }).into()), false)
                                .on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Annotations); cx.notify() })),
                        )
                    })
                    .when(audio_tracks.len() > 1, |d| {
                        let cur = pl.audio_track.clone().unwrap_or_else(|| translate("Default").into());
                        d.child(row("m-a".into(), Some("languages"), translate("Audio track").into(), Some(cur), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Audio); cx.notify() })))
                    })
                    .child(row("m-c".into(), Some("captions"), translate("Subtitles/CC").into(), Some(caption), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Captions); cx.notify() })))
                    .child(row("m-sleep".into(), Some("moon"), translate("Sleep timer").into(), Some(crate::sleep::label(cx)), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Sleep); cx.notify() })))
                    .child(row("m-s".into(), Some("gauge"), translate("Playback speed").into(), Some(speed_label(speed)), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Speed); cx.notify() })))
                    .child(row("m-q".into(), Some("sliders-horizontal"), translate("Quality").into(), Some(q), false).on_click(cx.listener(|t, _, _, cx| { t.menu = Some(Menu::Quality); cx.notify() })));
            }
            Menu::Quality => {
                let cur = pl.quality;
                let quals: Vec<(u32, f64)> = pl.available_qualities().into_iter().map(|q| (q, pl.quality_fps(q))).collect();
                let playing = pl.current_height();
                let playing_fps = pl.current_fps();
                panel = panel.child(header("Quality", Menu::Main, cx));
                for (q, fps) in quals {
                    panel = panel.child(
                        row(SharedString::from(format!("q-{q}")), None, quality_label(q, fps), None, q == cur)
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.menu = None;
                                // set_quality keeps it as the default only when "Remember last quality" is on
                                t.player.update(cx, |p, cx| p.set_quality(q, cx));
                            })),
                    );
                }
                // last, like youtube.com: the best the video offers, showing what plays now
                let auto = if cur == 0 && playing > 0 {
                    format!("{} ({playing}p{})", translate("Auto"), fps_suffix(playing_fps))
                } else {
                    translate("Auto").to_string()
                };
                panel = panel.child(row("q-auto".into(), None, auto, None, cur == 0).on_click(cx.listener(|t, _, _, cx| {
                    t.menu = None;
                    t.player.update(cx, |p, cx| p.set_quality(0, cx));
                })));
            }
            Menu::Speed => {
                let cur = pl.speed;
                let frac = speed_to_frac(cur);
                let speed_b = self.speed_bounds.clone();
                // the sign is drawn, not typeset: font glyphs for "−" and "+" differ in
                // width and height, so they looked off-centre in the circle
                let round_btn = |id: &'static str, plus: bool| {
                    let bar = || div().absolute().rounded_full().bg(white());
                    div()
                        .id(id)
                        .relative()
                        .size(px(32.))
                        .flex_none()
                        .rounded_full()
                        .bg(hsla(0., 0., 1., 0.15))
                        .cursor_pointer()
                        .child(bar().left(px(10.)).top(px(15.)).w(px(12.)).h(px(2.)))
                        .when(plus, |d| d.child(bar().left(px(15.)).top(px(10.)).w(px(2.)).h(px(12.))))
                };
                let slider = div()
                    .id("speed-slider")
                    .relative()
                    .flex_1()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(canvas(move |b, _, _| speed_b.set(b), |_, _, _, _| {}).absolute().size_full())
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(4.))
                            .rounded_full()
                            .bg(hsla(0., 0., 1., 0.2))
                            .child(div().h_full().rounded_full().w(relative(frac)).bg(white()))
                            .child(div().absolute().top(px(-8.)).left(relative(frac)).ml(px(-10.)).size(px(20.)).rounded_full().bg(white())),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.drag_speed = true;
                            let f = Self::frac_in(this.speed_bounds.get(), ev.position.x);
                            this.player.update(cx, |p, cx| { p.set_speed_live(frac_to_speed(f)); cx.notify() });
                            cx.notify();
                        }),
                    );
                let chips = div().flex().gap(px(10.)).px_4().pb_4().children(SPEED_CHIPS.iter().map(|&s| {
                    let on = (cur - s).abs() < 0.001;
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id(SharedString::from(format!("s-{s}")))
                                .w_full()
                                .h(px(32.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(if on { white() } else { hsla(0., 0., 1., 0.15) })
                                .text_color(if on { black() } else { white() })
                                .text_size(px(12.5))
                                .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
                                .cursor_pointer()
                                .child(chip_label(s))
                                .on_click(cx.listener(move |t, _, _, cx| t.player.update(cx, |p, cx| { p.set_speed(s); cx.notify() }))),
                        )
                        .when(s == 1.0, |d| d.child(div().text_size(px(11.)).text_color(hsla(0., 0., 1., 0.8)).child(translate("Normal"))))
                }));
                panel = panel
                    .child(header("Playback speed", Menu::Main, cx))
                    .child(div().pt_4().text_center().text_size(px(18.)).font_weight(FontWeight::BOLD).text_color(white()).child(format!("{cur:.2}x")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .px_4()
                            .py_4()
                            .child(round_btn("s-dec", false).on_click(cx.listener(|t, _, _, cx| t.player.update(cx, |p, cx| { let s = p.speed; p.set_speed((s - 0.05).max(SLIDER_MIN)); cx.notify() }))))
                            .child(slider)
                            .child(round_btn("s-inc", true).on_click(cx.listener(|t, _, _, cx| t.player.update(cx, |p, cx| { let s = p.speed; p.set_speed(s + 0.05); cx.notify() })))),
                    )
                    .child(chips);
            }
            Menu::Captions => {
                let cur = pl.caption;
                let tracks = pl.streams.as_ref().map(|s| s.captions.clone()).unwrap_or_default();
                let to = pl.translate.as_deref().map(language_name);
                let auto_label = translate(" (auto-generated)");
                panel = panel
                    .child(header("Subtitles/CC", Menu::Main, cx))
                    .child(row("cap-opts".into(), Some("settings"), translate("Options").into(), Some(String::new()), false).on_click(cx.listener(|t, _, _, cx| {
                        t.menu = Some(Menu::CaptionOptions);
                        cx.notify();
                    })))
                    .child(
                    row("cap-off".into(), None, translate("Off").into(), None, cur.is_none()).on_click(cx.listener(|t, _, _, cx| {
                        t.menu = None;
                        t.player.update(cx, |p, cx| p.set_caption(None, cx));
                    })),
                );
                for (i, c) in tracks.iter().enumerate() {
                    panel = panel.child(
                        row(SharedString::from(format!("cap-{i}")), None, format!("{}{}", c.name, if c.auto && needs_auto_label(&c.name, &c.lang, auto_label) { auto_label } else { "" }), None, cur == Some(i) && to.is_none())
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.menu = None;
                                t.player.update(cx, |p, cx| p.set_caption(Some(i), cx));
                            })),
                    );
                }
                // a live stream's subtitles come line by line
                if !tracks.is_empty() && !live {
                    panel = panel.child(row("cap-tr".into(), Some("languages"), translate("Auto-translate").into(), Some(to.unwrap_or_default()), false).on_click(cx.listener(|t, _, _, cx| {
                        t.menu = Some(Menu::Translate);
                        cx.notify();
                    })));
                }
            }
            Menu::Translate => {
                let cur = pl.translate.clone();
                panel = panel.child(header("Auto-translate", Menu::Captions, cx));
                // the app's own language first
                let own = store::settings_snapshot().app_language.code().to_string();
                let langs = crate::locale::CAPTION_LANGUAGES.iter().map(|(code, _)| *code).filter(|c| *c != crate::locale::ORIGINAL_CAPTION_LANG);
                let (first, rest): (Vec<&str>, Vec<&str>) = langs.partition(|c| *c == own);
                for code in first.into_iter().chain(rest) {
                    panel = panel.child(row(SharedString::from(format!("tr-{code}")), None, language_name(code), None, cur.as_deref() == Some(code)).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = None;
                        t.player.update(cx, |p, cx| p.set_translation(code, cx));
                    })));
                }
            }
            Menu::Sleep => {
                use crate::sleep::{self, Timer};
                let cur = sleep::timer(cx);
                panel = panel.child(header("Sleep timer", Menu::Main, cx));
                panel = panel.child(row("sl-off".into(), None, translate("Off").into(), None, cur == Timer::Off).on_click(cx.listener(|t, _, _, cx| {
                    t.menu = None;
                    sleep::off(cx);
                    cx.notify();
                })));
                for &n in sleep::MINUTES {
                    let on = matches!(cur, Timer::At(m, _) if m == n);
                    panel = panel.child(row(SharedString::from(format!("sl-{n}")), None, sleep::minutes(n), None, on).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = None;
                        sleep::in_minutes(n, cx);
                        cx.notify();
                    })));
                }
                if !live {
                    panel = panel.child(row("sl-end".into(), None, translate("End of video").into(), None, cur == Timer::End).on_click(cx.listener(|t, _, _, cx| {
                        t.menu = None;
                        sleep::at_the_end(cx);
                        cx.notify();
                    })));
                }
            }
            Menu::Audio => {
                let cur = pl.audio_track.clone();
                let tracks = pl.audio_tracks();
                panel = panel.child(header("Audio track", Menu::Main, cx));
                panel = panel.child(row("at-default".into(), None, translate("Default").into(), None, cur.is_none()).on_click(cx.listener(|t, _, _, cx| {
                    t.menu = None;
                    t.player.update(cx, |p, cx| p.set_audio_track(None, cx));
                    cx.notify();
                })));
                for (i, t) in tracks.into_iter().enumerate() {
                    let active = cur.as_deref() == Some(t.as_str());
                    let t2 = t.clone();
                    panel = panel.child(
                        row(SharedString::from(format!("at-{i}")), None, t, None, active).on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            let t3 = t2.clone();
                            this.player.update(cx, |p, cx| p.set_audio_track(Some(t3), cx));
                        })),
                    );
                }
            }
            Menu::Equalizer => {
                let cur = store::settings_snapshot().eq_preset.clone();
                panel = panel.child(header("Equalizer", Menu::Main, cx));
                for &(value, label, _) in crate::player::controller::EQ_PRESETS {
                    panel = panel.child(row(SharedString::from(format!("eq-{value}")), None, translate(label).into(), None, cur == value).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = None;
                        t.player.update(cx, |p, cx| {
                            p.set_eq_preset(value);
                            cx.notify();
                        });
                    })));
                }
            }
            Menu::AudioOnly | Menu::Ambient | Menu::Annotations => {
                let settings = store::settings_snapshot();
                let (title, cur) = match menu {
                    Menu::AudioOnly => ("Audio only (background)", pl.audio_only),
                    Menu::Ambient => ("Ambient mode", settings.ambient_mode),
                    _ => ("Annotations", settings.annotations),
                };
                panel = panel.child(header(title, Menu::Main, cx));
                for (on, label) in [(false, "Off"), (true, "On")] {
                    panel = panel.child(row(SharedString::from(format!("onoff-{on}")), None, translate(label).into(), None, cur == on).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = None;
                        if on != cur {
                            match menu {
                                Menu::AudioOnly => t.player.update(cx, |p, cx| p.set_audio_only(on, cx)),
                                Menu::Ambient => {
                                    store::update_settings(|s| s.ambient_mode = on);
                                    t.player.update(cx, |p, cx| {
                                        if !on {
                                            p.glow.look(None);
                                        }
                                        cx.notify()
                                    });
                                    cx.refresh_windows();
                                }
                                _ => store::update_settings(|s| s.annotations = on),
                            }
                        }
                        cx.notify();
                    })));
                }
            }
            Menu::CaptionOptions => {
                use crate::player::controller::{CAPTION_ALIGNS, CAPTION_COLORS, CAPTION_EDGES, CAPTION_FONTS, CAPTION_OPACITIES};
                let s = store::settings_snapshot();
                fn name<T: PartialEq>(list: &[(T, &'static str)], v: &T) -> String {
                    translate(list.iter().find(|(k, _)| k == v).map(|(_, l)| *l).unwrap_or("Custom")).to_string()
                }
                let font = CAPTION_FONTS.iter().find(|(k, _)| *k == s.caption_font).map(|(_, l)| *l).unwrap_or("Sans-serif");
                let edge = CAPTION_EDGES.iter().find(|(k, _)| *k == s.caption_edge).map(|(_, l)| *l).unwrap_or("Outline and shadow");
                let align = CAPTION_ALIGNS.iter().find(|(k, _)| *k == s.caption_align).map(|(_, l)| *l).unwrap_or("Center");
                let mut rows = vec![
                    (Menu::CaptionPick(CapField::Font), "Font family", translate(font).to_string()),
                    (Menu::CaptionPick(CapField::Color), "Font color", name(CAPTION_COLORS, &s.caption_color)),
                    (Menu::CaptionSize, "Font size", format!("{}%, {}", caption_size_percent(s.caption_size), translate(align))),
                    (Menu::CaptionPick(CapField::Opacity), "Font opacity", name(CAPTION_OPACITIES, &s.caption_opacity)),
                    (Menu::CaptionPick(CapField::Background), "Background", translate(if s.caption_background { "On" } else { "Off" }).to_string()),
                ];
                if s.caption_background {
                    rows.push((Menu::CaptionPick(CapField::BgColor), "Background color", name(CAPTION_COLORS, &s.caption_bg_color)));
                    rows.push((Menu::CaptionPick(CapField::BgOpacity), "Background opacity", name(CAPTION_OPACITIES, &s.caption_bg_opacity)));
                } else {
                    rows.push((Menu::CaptionPick(CapField::Edge), "Character edge style", translate(edge).to_string()));
                }
                panel = panel.child(header("Options", Menu::Captions, cx));
                for (i, (target, label, value)) in rows.into_iter().enumerate() {
                    panel = panel.child(row(SharedString::from(format!("co-{i}")), None, translate(label).into(), Some(value), false).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = Some(target);
                        cx.notify();
                    })));
                }
                panel = panel.child(row("co-reset".into(), None, translate("Reset").into(), None, false).on_click(cx.listener(|t, _, _, cx| {
                    let d = store::Settings::default();
                    store::update_settings(|s| {
                        s.caption_font = d.caption_font;
                        s.caption_color = d.caption_color;
                        s.caption_size = d.caption_size;
                        s.caption_opacity = d.caption_opacity;
                        s.caption_background = d.caption_background;
                        s.caption_bg_color = d.caption_bg_color;
                        s.caption_bg_opacity = d.caption_bg_opacity;
                        s.caption_edge = d.caption_edge;
                        s.caption_align = d.caption_align;
                    });
                    t.player.read(cx).restyle_captions();
                    cx.notify();
                })));
            }
            Menu::CaptionSize => {
                let snap = store::settings_snapshot();
                let align_key: String = self.drag_align.map(String::from).unwrap_or_else(|| snap.caption_align.clone());
                let align_frac = caption_align_frac(&align_key);
                let align_name = crate::player::controller::CAPTION_ALIGNS.iter().find(|(k, _)| *k == align_key).map(|(_, l)| *l).unwrap_or("Center");
                let align_bounds = self.align_bounds.clone();
                let tick = |at: f32| div().absolute().top(px(-1.)).left(relative(at)).ml(px(-3.)).size(px(6.)).rounded_full().bg(hsla(0., 0., 1., 0.55));
                let align_row = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .h_12()
                    .child(div().flex_none().w(px(14.)).h(px(10.)).flex().items_center().justify_start().child(div().w(px(10.)).h(px(3.)).rounded_full().bg(white())))
                    .child(
                        div()
                            .id("cap-align-slider")
                            .relative()
                            .flex_1()
                            .py_3()
                            .cursor_pointer()
                            .child(canvas(move |b, _, _| align_bounds.set(b), |_, _, _, _| {}).absolute().size_full())
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(hsla(0., 0., 1., 0.3))
                                    .child(tick(0.0))
                                    .child(tick(0.5))
                                    .child(tick(1.0))
                                    .child(div().absolute().top(px(-4.)).left(relative(align_frac)).ml(px(-6.)).size(px(12.)).rounded_full().bg(white())),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    let key = caption_align_at(Self::frac_in(this.align_bounds.get(), ev.position.x));
                                    this.drag_align = Some(key);
                                    this.player.read(cx).set_caption_align_live(key);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(div().flex_none().w(px(14.)).h(px(10.)).flex().items_center().justify_end().child(div().w(px(10.)).h(px(3.)).rounded_full().bg(white())))
                    .child(div().flex_none().w_16().text_right().text_sm().text_color(hsla(0., 0., 1., 0.7)).child(translate(align_name).to_string()));
                let size = self.drag_cap.unwrap_or_else(|| store::settings_snapshot().caption_size);
                let frac = caption_size_frac(size);
                let bounds = self.cap_bounds.clone();
                panel = panel.child(header("Font size", Menu::CaptionOptions, cx)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_4()
                        .h_12()
                        .child(div().flex_none().w(px(14.)).flex().items_center().justify_center().text_xs().text_color(white()).child("A"))
                        .child(
                            div()
                                .id("cap-size-slider")
                                .relative()
                                .flex_1()
                                .py_3()
                                .cursor_pointer()
                                .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
                                .child(
                                    div()
                                        .relative()
                                        .w_full()
                                        .h(px(4.))
                                        .rounded_full()
                                        .bg(hsla(0., 0., 1., 0.3))
                                        .child(div().h_full().rounded_full().w(relative(frac)).bg(white()))
                                        .child(div().absolute().top(px(-4.)).left(relative(frac)).ml(px(-6.)).size(px(12.)).rounded_full().bg(white())),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        let size = caption_size_at(Self::frac_in(this.cap_bounds.get(), ev.position.x));
                                        this.drag_cap = Some(size);
                                        this.player.read(cx).set_caption_size_live(size);
                                        cx.notify();
                                    }),
                                ),
                        )
                        .child(div().flex_none().w(px(14.)).flex().items_center().justify_center().text_xl().text_color(white()).child("A"))
                        .child(div().flex_none().w_16().text_right().text_sm().text_color(hsla(0., 0., 1., 0.7)).child(format!("{}%", caption_size_percent(size)))),
                )
                .child(align_row);
            }
            Menu::CaptionPick(field) => {
                use crate::player::controller::{CAPTION_COLORS, CAPTION_EDGES, CAPTION_FONTS, CAPTION_OPACITIES};
                type Set = Rc<dyn Fn(&mut store::Settings)>;
                fn num(list: &'static [(u32, &'static str)], cur: u32, set: fn(&mut store::Settings, u32)) -> Vec<(&'static str, bool, Set)> {
                    list.iter().map(|&(v, l)| (l, v == cur, Rc::new(move |s: &mut store::Settings| set(s, v)) as Set)).collect()
                }
                fn text(list: &'static [(&'static str, &'static str)], cur: &str, set: fn(&mut store::Settings, &'static str)) -> Vec<(&'static str, bool, Set)> {
                    list.iter().map(|&(v, l)| (l, v == cur, Rc::new(move |s: &mut store::Settings| set(s, v)) as Set)).collect()
                }
                let s = store::settings_snapshot();
                let (title, choices) = match field {
                    CapField::Font => ("Font family", text(CAPTION_FONTS, &s.caption_font, |s, v| s.caption_font = v.into())),
                    CapField::Color => ("Font color", num(CAPTION_COLORS, s.caption_color, |s, v| s.caption_color = v)),
                    CapField::Opacity => ("Font opacity", num(CAPTION_OPACITIES, s.caption_opacity, |s, v| s.caption_opacity = v)),
                    CapField::Background => ("Background", num(&[(0, "Off"), (1, "On")], s.caption_background as u32, |s, v| s.caption_background = v == 1)),
                    CapField::BgColor => ("Background color", num(CAPTION_COLORS, s.caption_bg_color, |s, v| s.caption_bg_color = v)),
                    CapField::BgOpacity => ("Background opacity", num(CAPTION_OPACITIES, s.caption_bg_opacity, |s, v| s.caption_bg_opacity = v)),
                    CapField::Edge => ("Character edge style", text(CAPTION_EDGES, &s.caption_edge, |s, v| s.caption_edge = v.into())),
                };
                panel = panel.child(header(title, Menu::CaptionOptions, cx));
                for (i, (label, active, set)) in choices.into_iter().enumerate() {
                    panel = panel.child(row(SharedString::from(format!("cp-{i}")), None, translate(label).into(), None, active).on_click(cx.listener(move |t, _, _, cx| {
                        let set = set.clone();
                        store::update_settings(move |s| set(s));
                        t.player.read(cx).restyle_captions();
                        // back to the list, like youtube.com, to change something else
                        t.menu = Some(Menu::CaptionOptions);
                        cx.notify();
                    })));
                }
            }
            Menu::Rotation => {
                let current = self.player.read(cx).rotation;
                panel = panel.child(header("Video rotation", Menu::Main, cx));
                for degrees in [0, 90, 180, 270] {
                    panel = panel.child(row(format!("rotate-{degrees}").into(), None, format!("{degrees}°"), None, current == degrees).on_click(cx.listener(move |t, _, _, cx| {
                        t.player.update(cx, |p, cx| { p.set_rotation(degrees); cx.notify() });
                        t.menu = None;
                        cx.notify();
                    })));
                }
            }
            Menu::Aspect => {
                let cur = store::settings_snapshot().aspect_mode.clone();
                panel = panel.child(header("Aspect ratio", Menu::Main, cx));
                for &(value, label) in aspect::MODES {
                    panel = panel.child(row(SharedString::from(format!("ar-{value}")), None, translate(label).into(), None, cur == value).on_click(cx.listener(move |t, _, _, cx| {
                        t.menu = None;
                        set_aspect_mode(value, cx);
                    })));
                }
            }
        }
        div()
            .id("player-menu-wrap")
            .absolute()
            .right(px(right))
            .bottom(px(bottom))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(crate::ui::look::ground(crate::ui::look::Kind::Film, crate::ui::look::corner(16.), cx))
            .child(panel)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SbBarSpan {
    pub start: f32,
    pub end: f32,
    pub color: u32,
    pub category: String,
}

/// Semi-transparent SponsorBlock segment fill (~0.7 opacity, matching the
/// SponsorBlock browser extension) so played progress shows through underneath.
pub(crate) fn sb_segment_bg(color: u32) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.a = 0.7;
    c
}

/// Visible SponsorBlock segments in normalized [0, 1] seek-bar coordinates,
/// sorted longest-first so shorter segments (such as highlights) paint on top.
pub(crate) fn visible_sb_spans(
    segments: &[services::Segment],
    duration: f64,
    enabled: bool,
    actions: &std::collections::HashMap<String, String>,
) -> Vec<SbBarSpan> {
    if !enabled || duration <= 0.0 {
        return Vec::new();
    }
    const MIN_W: f32 = 0.004;
    let mut spans: Vec<(f64, SbBarSpan)> = segments
        .iter()
        .filter(|s| actions.get(&s.category).is_some_and(|a| a != "off") && s.start <= duration && s.end >= 0.0)
        .map(|s| {
            let orig_len = (s.end - s.start).max(0.0);
            let mut start = ((s.start / duration) as f32).clamp(0.0, 1.0);
            let mut end = ((s.end / duration) as f32).clamp(start, 1.0);
            if end - start < MIN_W {
                end = (start + MIN_W).min(1.0);
                start = (end - MIN_W).max(0.0);
            }
            (
                orig_len,
                SbBarSpan { start, end, color: services::sponsor_category_color(&s.category), category: s.category.clone() },
            )
        })
        .collect();
    spans.sort_by(|a, b| b.0.total_cmp(&a.0));
    spans.into_iter().map(|(_, s)| s).collect()
}

/// Distinct SponsorBlock categories covering `hover` (most specific first).
pub(crate) fn hovered_sb_categories(spans: &[SbBarSpan], hover: f32) -> Vec<(u32, &'static str)> {
    let mut out: Vec<(u32, &'static str)> = Vec::new();
    for s in spans.iter().rev() {
        if s.start <= hover && hover <= s.end {
            let name = services::sponsor_category_name(&s.category);
            if !out.iter().any(|&(_, n)| n == name) {
                out.push((s.color, name));
            }
        }
    }
    out
}

/// Normalized [0, 1] chapter spans for the seek bar.
pub(crate) fn chapter_spans(chapters: &[crate::api::types::Chapter], duration: f64, hide_chapters: bool) -> Vec<(f32, f32)> {
    let mut spans = Vec::new();
    if duration > 0.0 && !chapters.is_empty() && !hide_chapters {
        for (i, c) in chapters.iter().enumerate() {
            let a = (c.start / duration).clamp(0.0, 1.0) as f32;
            let b = chapters.get(i + 1).map(|n| (n.start / duration) as f32).unwrap_or(1.0).clamp(a, 1.0);
            if b > a {
                spans.push((a, b));
            }
        }
        if let Some(first) = spans.first_mut() {
            first.0 = 0.0;
        }
    }
    if spans.is_empty() {
        spans.push((0.0, 1.0));
    }
    spans
}

fn smooth_heatmap_points(heatmap: &[(f64, f64, f32)], duration: f64) -> Vec<(f32, f32)> {
    if duration <= 0.0 || heatmap.is_empty() {
        return Vec::new();
    }
    let mut raw: Vec<(f32, f32)> = heatmap
        .iter()
        .map(|&(start, len, k)| (((start + len * 0.5) / duration).clamp(0.0, 1.0) as f32, k.clamp(0.0, 1.0)))
        .collect();
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));

    let n = raw.len();
    let mut pts = Vec::with_capacity(n + 2);
    for i in 0..n {
        let y = if n == 1 {
            raw[0].1
        } else if i == 0 {
            0.75 * raw[0].1 + 0.25 * raw[1].1
        } else if i + 1 == n {
            0.25 * raw[n - 2].1 + 0.75 * raw[n - 1].1
        } else {
            0.20 * raw[i - 1].1 + 0.60 * raw[i].1 + 0.20 * raw[i + 1].1
        };
        pts.push((raw[i].0, y.clamp(0.0, 1.0)));
    }
    if let Some(&(_, y)) = pts.first() {
        if pts[0].0 > 0.0 {
            pts.insert(0, (0.0, y));
        }
    }
    if let Some(&(_, y)) = pts.last() {
        if pts[pts.len() - 1].0 < 1.0 {
            pts.push((1.0, y));
        }
    }
    pts
}

#[cfg(test)]
mod seekbar_tests {
    use super::{hovered_sb_categories, smooth_heatmap_points, visible_sb_spans};
    use crate::api::services::Segment;
    use std::collections::HashMap;

    #[test]
    fn sb_spans_sort_shortest_on_top_and_match_hover() {
        let segs = vec![
            Segment { category: "sponsor".into(), action: "skip".into(), start: 10.0, end: 50.0, uuid: "1".into() },
            Segment { category: "poi_highlight".into(), action: "poi".into(), start: 30.0, end: 30.0, uuid: "2".into() },
            Segment { category: "intro".into(), action: "skip".into(), start: 0.0, end: 5.0, uuid: "3".into() },
        ];
        let mut actions = HashMap::new();
        actions.insert("sponsor".into(), "skip".into());
        actions.insert("poi_highlight".into(), "show".into());
        actions.insert("intro".into(), "off".into());

        let spans = visible_sb_spans(&segs, 100.0, true, &actions);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].category, "sponsor");
        assert_eq!(spans[1].category, "poi_highlight");

        let labels = hovered_sb_categories(&spans, 0.301);
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].1, "Highlight");
        assert_eq!(labels[1].1, "Sponsor");
    }

    #[test]
    fn sb_spans_clip_end_without_shifting_start() {
        let segs = vec![
            Segment { category: "outro".into(), action: "skip".into(), start: 90.0, end: 110.0, uuid: "1".into() },
            Segment { category: "poi_highlight".into(), action: "show".into(), start: 100.0, end: 100.0, uuid: "2".into() },
        ];
        let mut actions = HashMap::new();
        actions.insert("outro".into(), "skip".into());
        actions.insert("poi_highlight".into(), "show".into());

        let spans = visible_sb_spans(&segs, 100.0, true, &actions);
        assert_eq!(spans.len(), 2);
        assert!((spans[0].start - 0.9).abs() < 1e-6);
        assert!((spans[0].end - 1.0).abs() < 1e-6);
        assert!((spans[1].start - 0.996).abs() < 1e-6);
        assert!((spans[1].end - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sb_spans_sort_by_original_duration_before_min_width() {
        let segs = vec![
            Segment { category: "poi_highlight".into(), action: "show".into(), start: 30.0, end: 30.0, uuid: "1".into() },
            Segment { category: "sponsor".into(), action: "skip".into(), start: 31.0, end: 33.0, uuid: "2".into() },
        ];
        let mut actions = HashMap::new();
        actions.insert("poi_highlight".into(), "show".into());
        actions.insert("sponsor".into(), "skip".into());

        let spans = visible_sb_spans(&segs, 3600.0, true, &actions);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].category, "sponsor");
        assert_eq!(spans[1].category, "poi_highlight");

        let labels = hovered_sb_categories(&spans, 32.0 / 3600.0);
        assert_eq!(labels[0].1, "Highlight");
        assert_eq!(labels[1].1, "Sponsor");
    }

    #[test]
    fn heatmap_points_span_full_width_and_stay_normalized() {
        let pts = smooth_heatmap_points(&[(0.0, 20.0, 0.0), (20.0, 20.0, 1.0), (40.0, 20.0, 0.2)], 60.0);
        assert_eq!(pts.first().unwrap().0, 0.0);
        assert_eq!(pts.last().unwrap().0, 1.0);
        assert!(pts.iter().all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)));
    }
}
