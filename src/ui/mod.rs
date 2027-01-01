pub mod app;
pub mod app_icon;
pub mod caelestia;
pub mod cards;
pub(crate) mod history;
pub mod emoji_picker;
pub mod film_colour;
pub mod image_cache;
pub mod look;
pub mod music;
pub mod pages;
pub mod pip;
#[cfg(target_os = "linux")]
mod hyprland;
pub mod slot;
pub mod themes;
pub mod shortcuts;
pub mod arrange;
pub mod arrange_view;
pub mod transcript_menu;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod topbar_drag;
pub mod widgets;

use gpui_kit::*;
pub use gpui_kit::prelude::*;
use std::sync::Arc;

// ───────────────────────── palette ─────────────────────────

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface2: Hsla,
    pub hover: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text2: Hsla,
    pub text3: Hsla,
    pub accent: Hsla,
    /// text and icons on `accent`
    pub on_accent: Hsla,
    pub link: Hsla,
    pub chip: Hsla,
    pub chip_active_bg: Hsla,
    pub chip_active_fg: Hsla,
    /// youtube.com's green for the "Members only" label
    pub members: Hsla,
    /// the light in the water behind the page: the accent, or a colour of its own
    pub glow: Hsla,
}

impl Global for Pal {}

/// `a` to `b` in RGB.
pub(crate) fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let at = |a: f32, b: f32| a + (b - a) * t;
    Rgba { r: at(a.r, b.r), g: at(a.g, b.g), b: at(a.b, b.b), a: at(a.a, b.a) }.into()
}

impl Pal {
    /// A button while it's held down: a step past `hover`, like youtube.com's
    /// press feedback.
    pub fn pressed(&self) -> Hsla {
        let mut c = self.hover;
        c.l = (c.l + if self.dark { 0.063 } else { -0.067 }).clamp(0.0, 1.0);
        c
    }

    /// This palette, `t` of the way (0 to 1) to another.
    pub fn towards(&self, to: &Pal, t: f32) -> Pal {
        let m = |a: Hsla, b: Hsla| mix(a, b, t);
        Pal {
            dark: if t < 0.5 { self.dark } else { to.dark },
            bg: m(self.bg, to.bg),
            surface: m(self.surface, to.surface),
            surface2: m(self.surface2, to.surface2),
            hover: m(self.hover, to.hover),
            border: m(self.border, to.border),
            text: m(self.text, to.text),
            text2: m(self.text2, to.text2),
            text3: m(self.text3, to.text3),
            accent: m(self.accent, to.accent),
            on_accent: m(self.on_accent, to.on_accent),
            link: m(self.link, to.link),
            chip: m(self.chip, to.chip),
            chip_active_bg: m(self.chip_active_bg, to.chip_active_bg),
            chip_active_fg: m(self.chip_active_fg, to.chip_active_fg),
            members: m(self.members, to.members),
            glow: m(self.glow, to.glow),
        }
    }

    /// The accent for drawing over a video: a scheme's dark accent (made for a light
    /// page) is lifted until it shows on a dark picture.
    pub fn on_video(&self) -> Hsla {
        let mut c = self.accent;
        let r = Rgba::from(c);
        let lin = |v: f32| v.powf(2.2);
        if 0.2126 * lin(r.r) + 0.7152 * lin(r.g) + 0.0722 * lin(r.b) < 0.18 {
            c.l = c.l.max(0.64);
        }
        c
    }

    pub fn new(dark: bool, accent: u32) -> Self {
        if dark {
            Self {
                dark,
                bg: rgb(0x0f0f0f).into(),
                surface: rgb(0x212121).into(),
                surface2: rgb(0x282828).into(),
                hover: rgb(0x3a3a3a).into(),
                border: rgb(0x303030).into(),
                text: rgb(0xf1f1f1).into(),
                text2: rgb(0xaaaaaa).into(),
                text3: rgb(0x717171).into(),
                accent: rgb(accent).into(),
                glow: rgb(accent).into(),
                on_accent: white(),
                link: rgb(0x3ea6ff).into(),
                chip: rgb(0x272727).into(),
                chip_active_bg: rgb(0xf1f1f1).into(),
                chip_active_fg: rgb(0x0f0f0f).into(),
                members: rgb(0x2ba640).into(),
            }
        } else {
            Self {
                dark,
                bg: rgb(0xffffff).into(),
                surface: rgb(0xf2f2f2).into(),
                surface2: rgb(0xffffff).into(),
                hover: rgb(0xe5e5e5).into(),
                border: rgb(0xe0e0e0).into(),
                text: rgb(0x0f0f0f).into(),
                text2: rgb(0x606060).into(),
                text3: rgb(0x909090).into(),
                accent: rgb(accent).into(),
                glow: rgb(accent).into(),
                on_accent: white(),
                link: rgb(0x065fd4).into(),
                chip: rgb(0xf2f2f2).into(),
                chip_active_bg: rgb(0x0f0f0f).into(),
                chip_active_fg: rgb(0xffffff).into(),
                members: rgb(0x2ba640).into(),
            }
        }
    }
}

pub fn pal(cx: &App) -> Pal {
    *cx.global::<Pal>()
}

pub fn rem_size_for_scale(scale: f32) -> Pixels {
    px(16.0 * scale.clamp(crate::store::UI_SCALE_MIN, crate::store::UI_SCALE_MAX))
}

/// The typeface of the interface: the user's choice, or the system's.
pub fn font_family() -> SharedString {
    let font = &crate::store::settings_snapshot().font;
    if font.is_empty() { ".SystemUIFont".into() } else { font.clone().into() }
}

pub fn ui_rem_size() -> Pixels {
    rem_size_for_scale(crate::store::settings_snapshot().ui_scale)
}

/// The accent a theme comes with, whatever the user put in its place.
pub fn theme_accent(s: &crate::store::Settings) -> Hsla {
    if s.theme == caelestia::THEME {
        if let Some(scheme) = caelestia::current() {
            return rgb(scheme.accent()).into();
        }
    }
    rgb(themes::find(s).map_or(s.accent, |t| t.accent)).into()
}

pub fn apply_theme(window: Option<&mut Window>, cx: &mut App) {
    let s = crate::store::settings_snapshot();
    cx.set_reduce_motion(s.motion == "off");
    let named = themes::find(&s);
    let scheme = Some(()).filter(|_| s.theme == caelestia::THEME).and_then(|_| caelestia::current());
    let dark = match s.theme.as_str() {
        _ if scheme.is_some() => scheme.as_ref().is_some_and(|s| s.dark),
        _ if named.is_some() => named.is_some_and(|t| t.dark),
        "light" => false,
        "system" => window.as_ref().map(|w| matches!(w.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)).unwrap_or(true),
        _ => true,
    };
    let mut p = match (scheme, named) {
        (Some(scheme), _) => scheme.pal(),
        (_, Some(theme)) => theme.pal(),
        _ => Pal::new(dark, s.accent),
    };
    if s.own_accent {
        p.accent = rgb(s.accent).into();
        p.on_accent = themes::ink_on(s.accent);
    }
    if let Some(colour) = film_colour::current(cx).filter(|_| s.film_colours) {
        film_colour::wear(colour, &mut p);
    }
    let lit = film_colour::current(cx).filter(|_| s.film_colours).is_none();
    p.glow = themes::own(&s).filter(|_| lit).map_or(p.accent, |t| rgb(t.glow).into());
    cx.set_global(p);
    if let Some(window) = &window {
        window.set_background_appearance(if s.window_clear > 0. { WindowBackgroundAppearance::Transparent } else { WindowBackgroundAppearance::Opaque });
    }
    let rem = rem_size_for_scale(s.ui_scale);
    gpui_kit::component::Theme::change(
        if dark { gpui_kit::component::ThemeMode::Dark } else { gpui_kit::component::ThemeMode::Light },
        window,
        cx,
    );
    // text cursor, focus rings and selections follow the accent color; font_size follows
    // ui_scale so gpui-component's Root::render keeps rem_size steady on cached frames (#337)
    gpui_kit::component::Theme::update(cx, |t| {
        t.caret = p.accent;
        t.ring = p.accent;
        t.selection = p.accent.opacity(0.35);
        t.font_size = rem;
        t.font_family = font_family().into();
    });
}

// ───────────────────────── icons ─────────────────────────

/// A Lucide icon. Give it a `text_color`: an svg paints only with its own colour
/// (it doesn't inherit the parent's), so one without stays invisible.
pub fn icon(name: &str) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).flex_none().size_5()
}

// ───────────────────────── background work ─────────────────────────

/// Runs blocking work on a dedicated OS thread and returns a future for its result.
pub fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = T> {
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.expect("worker thread panicked") }
}

// ───────────────────────── HTTP client for gpui img() ─────────────────────────

pub struct UreqHttp {
    ua: http_client::http::HeaderValue,
}

impl UreqHttp {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { ua: http_client::http::HeaderValue::from_static(crate::api::http::BROWSER_UA) })
    }
}

impl http_client::HttpClient for UreqHttp {
    fn user_agent(&self) -> Option<&http_client::http::HeaderValue> {
        Some(&self.ua)
    }

    fn proxy(&self) -> Option<&http_client::Url> {
        None
    }

    fn send(
        &self,
        req: http_client::Request<http_client::AsyncBody>,
    ) -> futures::future::BoxFuture<'static, anyhow::Result<http_client::Response<http_client::AsyncBody>>> {
        let uri = req.uri().to_string();
        Box::pin(async move {
            let bytes = blocking(move || crate::api::http::get_bytes(&uri, &[])).await?;
            Ok(http_client::Response::builder()
                .status(200)
                .body(http_client::AsyncBody::from(bytes))?)
        })
    }
}

// ───────────────────────── toasts ─────────────────────────

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub text: SharedString,
    pub action: Option<(SharedString, Arc<dyn Fn(&mut Window, &mut App)>)>,
    /// further buttons after `action`
    pub extra: Vec<(SharedString, Arc<dyn Fn(&mut Window, &mut App)>)>,
}

#[derive(Default)]
pub struct Toasts {
    pub items: Vec<Toast>,
    pub next: u64,
}

impl Global for Toasts {}

/// Opens a web link in the browser. Links from comments, descriptions and release
/// notes are untrusted, so only http(s) goes to the system: never files, network
/// shares or other programs' URL schemes.
pub fn open_web(url: &str) {
    crate::browser::open(url);
}

pub fn is_web_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(char::is_whitespace)
}

pub fn toast(cx: &mut App, text: impl Into<SharedString>) {
    toast_with_action(cx, text, None);
}

pub fn toast_with_action(
    cx: &mut App,
    text: impl Into<SharedString>,
    action: Option<(SharedString, Arc<dyn Fn(&mut Window, &mut App)>)>,
) {
    toast_with_actions(cx, text, action.into_iter().collect());
}

pub fn toast_with_actions(cx: &mut App, text: impl Into<SharedString>, actions: Vec<(SharedString, Arc<dyn Fn(&mut Window, &mut App)>)>) {
    toast_with_actions_for(cx, text, actions, std::time::Duration::from_secs(4));
}

/// Like `toast_with_actions`, with its own lifetime: a longer one keeps an Undo
/// reachable for as long as the hide it reverses.
pub fn toast_with_actions_for(
    cx: &mut App,
    text: impl Into<SharedString>,
    mut actions: Vec<(SharedString, Arc<dyn Fn(&mut Window, &mut App)>)>,
    life: std::time::Duration,
) {
    let action = if actions.is_empty() { None } else { Some(actions.remove(0)) };
    let t = cx.default_global::<Toasts>();
    t.next += 1;
    let id = t.next;
    t.items.push(Toast { id, text: text.into(), action, extra: actions });
    if t.items.len() > 4 {
        t.items.remove(0);
    }
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(life).await;
        let _ = cx.update(|cx| {
            cx.default_global::<Toasts>().items.retain(|x| x.id != id);
            cx.refresh_windows();
        });
    })
    .detach();
}

// ───────────────────────── small builders ─────────────────────────

/// Circular icon button (YouTube style).
pub fn icon_button(id: impl Into<ElementId>, name: &str, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size_10()
        .rounded_full()
        .cursor_pointer()
        .text_color(p.text)
        .map(|d| touch(d, false, None, px(99.), cx))
        .child(icon(name).relative().text_color(p.text))
}

/// The ground of a button, and how it answers the pointer: glass, or plain colours.
fn touch(d: Stateful<Div>, rests: bool, colour: Option<Hsla>, radius: Pixels, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    if look::liquid() {
        return d.relative().child(look::jelly(rests, colour, radius, cx));
    }
    let d = d.when(rests, |d| d.bg(colour.unwrap_or(p.chip)));
    match colour {
        Some(c) => d.hover(move |s| s.bg(c.opacity(0.85))),
        None => d.hover(move |s| s.bg(p.hover)).active(move |s| s.bg(p.pressed())),
    }
}

/// Pill button with optional icon.
pub fn pill(id: impl Into<ElementId>, icon_name: Option<&str>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    pill_in(None, id, icon_name, label, cx)
}

/// A [`pill`] in a colour of its own, and that of its words.
pub fn pill_in(colour: Option<(Hsla, Hsla)>, id: impl Into<ElementId>, icon_name: Option<&str>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    let ink = colour.map_or(p.text, |(_, ink)| ink);
    let colour = colour.map(|(ground, _)| ground);
    let label: SharedString = label.into();
    let translated = crate::i18n::t(&label);
    let label = if translated != label.as_ref() { SharedString::from(translated.to_owned()) } else { label };
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h_9()
        .px_4()
        .rounded_full()
        .cursor_pointer()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .map(|d| touch(d, true, colour, px(99.), cx))
        .when_some(icon_name.map(str::to_string), |d, n| d.child(icon(&n).relative().size_4().text_color(ink)))
        .when(!label.is_empty(), |d| d.child(div().relative().child(label)))
}

pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    div()
        .id(id.into())
        .flex_none()
        .px_3()
        .py_1p5()
        .rounded_full()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|d| {
            let (ink, colour) = if active { (p.chip_active_fg, Some(p.chip_active_bg)) } else { (p.text, None) };
            touch(d.text_color(ink), true, colour, px(99.), cx)
        })
        .child(div().relative().child(label.into()))
}

pub fn spinner(cx: &App) -> impl IntoElement {
    let p = pal(cx);
    div()
        .flex()
        .w_full()
        .justify_center()
        .py_8()
        .child(
            icon("ring")
                .size(px(32.))
                .text_color(p.text2)
                .with_animation(
                    "spin",
                    Animation::new(std::time::Duration::from_millis(900)).repeat().with_max_fps(30.0),
                    |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
                ),
        )
}

pub fn localize_placeholder(
    input: &Entity<gpui_kit::component::input::InputState>,
    source: &'static str,
    window: &mut Window,
    cx: &mut App,
) {
    let text = crate::i18n::t(source);
    if input.read(cx).presentation().placeholder().as_ref() != text {
        input.update(cx, |state, cx| state.set_placeholder(text, window, cx));
    }
}

pub fn empty_state(icon_name: &str, title: &str, subtitle: &str, cx: &App) -> Div {
    let p = pal(cx);
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .py_20()
        .w_full()
        .child(icon(icon_name).size_16().text_color(p.text3))
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(crate::i18n::t(title).to_string()))
        .child(div().text_sm().text_color(p.text2).max_w(px(480.)).text_center().child(subtitle.to_string()))
}

pub fn error_state(err: &str, cx: &App) -> Div {
    empty_state("circle-alert", "Something went wrong", &friendly_error(err), cx)
}

pub fn incognito_state(subtitle: &str, cx: &App) -> Div {
    div()
        .size_full()
        .p_6()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(empty_state("incognito", "You're incognito", crate::i18n::t(subtitle), cx))
                .child(
                    pill("incognito-off-page", Some("incognito"), "Turn off Incognito", cx)
                        .on_click(|_, _, cx| crate::ui::app::set_incognito(false, cx)),
                ),
        )
}

/// One readable line instead of raw HTTP bodies or error chains.
pub fn friendly_error(err: &str) -> String {
    use crate::i18n::{t, tf};
    let lower = err.to_ascii_lowercase();
    let status = lower
        .split("http ")
        .nth(1)
        .and_then(|r| r.get(..3))
        .and_then(|c| c.parse::<u16>().ok());
    match status {
        Some(404) => return t("This page isn't available.").into(),
        Some(429) => return t("YouTube is rate limiting requests. Try again in a minute.").into(),
        Some(s) if (400..500).contains(&s) => return tf!("YouTube rejected the request (HTTP {0}).", s),
        Some(s) if s >= 500 => return tf!("YouTube had a problem (HTTP {0}). Try again.", s),
        _ => {}
    }
    // signing in through a browser; "timed out" there isn't the network
    if lower.contains("without a signed-in account") {
        return t("YouTube opened without a signed-in account. Sign in to Google in the browser window, then try again.").into();
    }
    if lower.contains("closed before sign-in finished") {
        return t("The browser was closed before sign-in finished.").into();
    }
    if lower.contains("sign-in timed out") {
        return t("Sign-in timed out.").into();
    }
    if ["dns", "timed out", "timeout", "connect", "network", "resolve"].iter().any(|k| lower.contains(k)) {
        return t("Couldn't reach YouTube. Check your connection.").into();
    }
    if lower.contains("recording is not available") {
        return t("This live stream has ended and its recording isn't available.").into();
    }
    if lower.contains("premieres in") || lower.contains("live event will begin") {
        return t("This hasn't started yet.").into();
    }
    if lower.contains("members-only") || lower.contains("join this channel") {
        return t("This video is for channel members only.").into();
    }
    if lower.contains("private video") {
        return t("This video is private.").into();
    }
    if lower.contains("playback stopped before the end of the video") {
        return t("Playback stopped before the end of the video.").into();
    }
    let line = err.lines().next().unwrap_or(err).trim();
    // which YouTube client failed is a detail, not news
    let line = ["visionOS: ", "Android VR: ", "Innertube: ", "yt-dlp: "]
        .iter()
        .fold(line, |l, p| l.strip_prefix(p).unwrap_or(l));
    if line.chars().count() > 160 { format!("{}…", line.chars().take(160).collect::<String>()) } else { line.to_string() }
}

/// Scale each thumbnail's usual corner radius by the user's selected size.
pub(crate) fn thumbnail_corner_scale() -> f32 {
    crate::store::settings_snapshot().thumb_radius / 12.0
}

pub fn avatar(url: Option<&str>, size: Pixels, name: &str, cx: &App) -> AnyElement {
    let p = pal(cx);
    if crate::store::settings_snapshot().hide_channel_avatars {
        return div().size(size).flex_none().into_any_element();
    }
    match url {
        Some(u) if !u.is_empty() => img(SharedString::from(crate::api::json::limit_avatar(u)))
            .size(size)
            .flex_none()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .with_fallback({
                let n = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                move || div().size_full().rounded_full().bg(rgb(0x5c6bc0)).flex().items_center().justify_center().text_color(white()).child(n.clone()).into_any_element()
            })
            .into_any_element(),
        _ => div()
            .size(size)
            .flex_none()
            .rounded_full()
            .bg(p.hover)
            .flex()
            .items_center()
            .justify_center()
            .text_color(p.text)
            .child(name.chars().next().unwrap_or('?').to_uppercase().to_string())
            .into_any_element(),
    }
}

pub fn copy_to_clipboard(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    toast(cx, crate::i18n::t("Link copied to clipboard"));
}

pub fn copy_text_to_clipboard(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    toast(cx, crate::i18n::t("Copied to clipboard"));
}

/// The Iruka app logo, dressed for the day or the night theme. Small ones use a drawing
/// of their own, with a bigger eye.
pub fn logo(size: Pixels, cx: &App) -> Img {
    let time = if pal(cx).dark { "night" } else { "day" };
    let cut = if size <= px(32.) { "-small" } else { "" };
    img(SharedString::from(format!("brand/{time}{cut}.svg"))).size(size).flex_none()
}

/// The name next to the logo.
pub fn wordmark(cx: &App) -> Div {
    let p = pal(cx);
    div()
        .flex()
        .items_baseline()
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .child(div().text_color(p.text).child("Iru"))
        .child(div().text_color(p.accent).child("ka"))
}

#[cfg(test)]
mod tests {
    use super::rem_size_for_scale;
    use gpui_kit::px;

    #[test]
    fn rem_size_clamps_and_scales_base_16() {
        assert_eq!(rem_size_for_scale(0.25), px(8.0));
        assert_eq!(rem_size_for_scale(0.5), px(8.0));
        assert_eq!(rem_size_for_scale(0.9), px(14.4));
        assert_eq!(rem_size_for_scale(1.0), px(16.0));
        assert_eq!(rem_size_for_scale(1.25), px(20.0));
        assert_eq!(rem_size_for_scale(2.0), px(24.0));
    }
}
