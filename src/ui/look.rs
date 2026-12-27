//! What the app is made of: its glass, its corners, and how it moves.
//!
//! Everything here rests when nothing changes: a spring asks for frames only until it
//! has settled, and glass costs a copy of the pixels right below it, when they are drawn.
use super::{Pal, mix, pal};
use crate::store::{self, Settings};
use gpui_kit::gpui::Glass;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

// ───────────────────────── motion ─────────────────────────

/// "full", "calm" or "off"
pub fn lively() -> bool {
    store::settings_snapshot().motion == "full"
}

/// An animation that plays once, `ms` long at the full setting.
pub fn anim(ms: u64) -> Animation {
    let ms = if lively() { ms } else { ms * 3 / 5 };
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}

/// From rest to rest, quick to start and soft to land: for things that go from one place
/// to another, where [`anim`] would be there before the eye has caught it.
pub fn glide(t: f32) -> f32 {
    let way = |t: f32| 1. - (1. + 7.5 * t) * (-7.5 * t).exp();
    (way(t) / way(1.)).clamp(0., 1.)
}

pub fn settle(ms: u64) -> Animation {
    let ms = if lively() { ms } else { ms * 3 / 5 };
    Animation::new(Duration::from_millis(ms)).with_easing(glide)
}

/// Which way the last change in a row of tabs went.
#[derive(Default)]
pub struct Turn {
    at: Option<usize>,
    pub way: f32,
    /// how many there were
    pub count: u64,
}

impl Turn {
    /// `at` is the one shown now.
    pub fn to(&mut self, at: usize) {
        if let Some(was) = self.at.replace(at).filter(|was| *was != at) {
            self.way = if at > was { 1. } else { -1. };
            self.count += 1;
        }
    }
}

/// New content comes in: from the side `way` points to, or from below where it is 0. Give
/// it another `key` each time.
pub fn come_in(content: Div, key: impl Into<ElementId>, way: f32) -> impl IntoElement {
    content.with_animation(key.into(), settle(360), move |d, t| arrive(d, way, t))
}

pub fn arrive(d: Div, way: f32, t: f32) -> Div {
    let d = d.relative().opacity((t * 1.4).min(1.));
    if way == 0. { d.top(px(30. * (1. - t))) } else { d.left(px(way * 90. * (1. - t))) }
}

/// A value that follows its target like a weight on a spring.
#[derive(Clone, Copy)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    fn new(at: f32) -> Self {
        Self { at, speed: 0. }
    }

    /// Moves on by `dt` seconds. `damping` 1 stops without swinging past.
    fn step(&mut self, to: f32, stiffness: f32, damping: f32, dt: f32) {
        let drag = 2. * stiffness.sqrt() * damping;
        let steps = (dt / 0.004).ceil().max(1.);
        let h = dt / steps;
        for _ in 0..steps as usize {
            self.speed += ((to - self.at) * stiffness - self.speed * drag) * h;
            self.at += self.speed * h;
        }
    }

    fn rests(&self, to: f32, near: f32) -> bool {
        (self.at - to).abs() < near && self.speed.abs() < near * 20.
    }
}

/// Seconds since `last`, no more than two slow frames: after a pause a spring goes on
/// from where it was instead of leaping.
fn since(last: &mut Instant) -> f32 {
    let now = Instant::now();
    let dt = now.duration_since(*last).as_secs_f32().min(1. / 30.);
    *last = now;
    dt
}

struct Glide {
    origin: Point<Pixels>,
    /// where the marked element is, from the host's corner; found anew in every frame
    target: Option<Bounds<Pixels>>,
    /// left, right, top, bottom
    edges: Option<[Spring; 4]>,
    last: Instant,
}

thread_local! {
    static GLIDES: RefCell<HashMap<SharedString, Glide>> = RefCell::new(HashMap::new());
    static FADES: RefCell<HashMap<SharedString, (Spring, Instant)>> = RefCell::new(HashMap::new());
}

/// The highlight behind the chosen item of a menu or a row of tabs. It flows from one to
/// the next: the edge in front runs ahead and the one behind catches up. Goes first into
/// a `relative` parent; the chosen item holds a [`glider_mark`] of the same name.
pub fn glider(name: impl Into<SharedString>, colour: Hsla, radius: Pixels) -> impl IntoElement {
    let name = name.into();
    let drawn = name.clone();
    canvas(
        move |bounds, _, _| {
            GLIDES.with(|g| {
                let mut g = g.borrow_mut();
                let glide = g.entry(name).or_insert_with(|| Glide { origin: bounds.origin, target: None, edges: None, last: Instant::now() });
                glide.origin = bounds.origin;
                glide.target = None;
            })
        },
        move |bounds, _, window, cx| {
            let still = cx.reduce_motion();
            let drawn = GLIDES.with(|g| {
                let mut g = g.borrow_mut();
                let glide = g.get_mut(&drawn)?;
                let Some(to) = glide.target else {
                    // nothing chosen here: the next choice appears where it is
                    glide.edges = None;
                    return None;
                };
                let to = [to.left(), to.right(), to.top(), to.bottom()].map(f32::from);
                let dt = since(&mut glide.last);
                let edges = glide.edges.get_or_insert_with(|| to.map(Spring::new));
                if still {
                    *edges = to.map(Spring::new);
                }
                let mut moving = false;
                for pair in [[0, 1], [2, 3]] {
                    let forward = to[pair[0]] + to[pair[1]] > edges[pair[0]].at + edges[pair[1]].at;
                    for (i, &e) in pair.iter().enumerate() {
                        if edges[e].rests(to[e], 0.2) {
                            edges[e] = Spring::new(to[e]);
                            continue;
                        }
                        moving = true;
                        let ahead = (i == 1) == forward;
                        edges[e].step(to[e], if ahead { 620. } else { 300. }, 0.86, dt);
                    }
                }
                Some((edges.map(|e| px(e.at)), moving))
            });
            let Some(([left, right, top, bottom], moving)) = drawn else { return };
            let at = Bounds::from_corners(bounds.origin + point(left, top), bounds.origin + point(right.max(left + px(2.)), bottom.max(top + px(2.))));
            let radius = radius.min(at.size.height / 2.);
            match drop(colour, &pal(cx)) {
                Some(glass) => {
                    let glass = Glass { tint: if colour.a > 0.9 { colour.opacity(0.84) } else { glass.tint }, band: glass.band.min(radius.max(px(8.))), ..glass };
                    window.paint_glass(at, Corners::all(radius), glass)
                }
                None => window.paint_quad(fill(at, colour).corner_radii(radius)),
            }
            if moving {
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Marks its `relative` parent as the item [`glider`] rests behind.
pub fn glider_mark(name: impl Into<SharedString>) -> impl IntoElement {
    let name = name.into();
    canvas(
        move |bounds, _, _| {
            GLIDES.with(|g| {
                if let Some(glide) = g.borrow_mut().get_mut(&name) {
                    glide.target = Some(Bounds { origin: bounds.origin - glide.origin, size: bounds.size });
                }
            })
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// How far `name` is on its way to `to` (0 to 1), and whether it still moves.
fn fade(name: &SharedString, to: f32, stiffness: f32, damping: f32, still: bool) -> (Spring, bool) {
    FADES.with(|f| {
        let mut f = f.borrow_mut();
        if f.len() > 400 {
            // cards long gone
            f.retain(|_, (s, last)| s.at > 0.01 && last.elapsed() < Duration::from_secs(5));
        }
        let (spring, last) = f.entry(name.clone()).or_insert_with(|| (Spring::new(to), Instant::now()));
        let dt = since(last);
        if still || spring.rests(to, 0.004) {
            *spring = Spring::new(to);
            return (*spring, false);
        }
        spring.step(to, stiffness, damping, dt);
        (*spring, true)
    })
}

/// A switch: the knob stretches as it runs across, like a drop.
pub fn toggle(name: impl Into<SharedString>, on: bool, cx: &App) -> impl IntoElement {
    let name = name.into();
    let p = pal(cx);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let (spring, moving) = fade(&name, if on { 1. } else { 0. }, 420., 0.72, cx.reduce_motion());
            let t = spring.at.clamp(0., 1.);
            let h = bounds.size.height;
            window.paint_quad(fill(bounds, mix(p.hover, p.accent, t)).corner_radii(h / 2.));
            let gap = h * 0.14;
            let d = h - gap * 2.;
            let stretch = d * (spring.speed.abs() * 0.045).min(0.55);
            let w = d + stretch;
            let x = bounds.left() + gap + (bounds.size.width - gap * 2. - w) * t;
            let flat = d - stretch * 0.22;
            let knob = Bounds::new(point(x, bounds.top() + (h - flat) / 2.), size(w, flat));
            let colour = mix(if p.dark { p.text } else { white() }, p.on_accent, t);
            // on its way it turns to glass
            let fast = (spring.speed.abs() * 0.12).min(1.);
            match drop(colour.opacity(1. - 0.75 * fast), &p) {
                Some(glass) if moving => {
                    let grown = Bounds::from_corners(knob.origin - point(px(3. * fast), px(3. * fast)), knob.bottom_right() + point(px(3. * fast), px(3. * fast)));
                    let radius = grown.size.height / 2.;
                    window.paint_glass(grown, Corners::all(radius), Glass { band: radius, ..glass })
                }
                _ => window.paint_quad(fill(knob, colour).corner_radii(flat / 2.)),
            }
            if moving {
                window.request_animation_frame();
            }
        },
    )
    .size_full()
}

/// The rounded ground that swells up behind a card under the pointer.
pub fn swell(name: impl Into<SharedString>, colour: Hsla, radius: Pixels) -> impl IntoElement {
    let name = name.into();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let over = hitbox.is_hovered(window);
            let still = cx.reduce_motion() || !lively();
            let known = FADES.with(|f| f.borrow().contains_key(&name));
            if !over && !known {
                // most cards, most of the time
                return listen(window, hitbox, over);
            }
            if !known {
                FADES.with(|f| f.borrow_mut().insert(name.clone(), (Spring::new(0.), Instant::now())));
            }
            let (spring, moving) = fade(&name, if over { 1. } else { 0. }, 520., 1., still);
            let t = spring.at.clamp(0., 1.);
            if t > 0.004 {
                let short = px(8. * (1. - t));
                let at = Bounds::from_corners(bounds.origin + point(short, short), bounds.bottom_right() - point(short, short));
                match drop(colour.opacity(0.7), &pal(cx)) {
                    Some(glass) => window.with_element_opacity(Some(t), |window| window.paint_glass(at, Corners::all(radius), glass)),
                    None => window.paint_quad(fill(at, colour.opacity(t)).corner_radii(radius)),
                }
            }
            if moving {
                window.request_animation_frame();
            } else if !over {
                FADES.with(|f| f.borrow_mut().remove(&name));
            }
            listen(window, hitbox, over)
        },
    )
    .absolute()
    .top(px(-8.))
    .bottom(px(-8.))
    .left(px(-8.))
    .right(px(-8.))
}

/// Draws the view again when the pointer comes or goes.
fn listen(window: &mut Window, hitbox: Hitbox, was: bool) {
    let view = window.current_view();
    let told = std::cell::Cell::new(was);
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() && hitbox.is_hovered(window) != told.get() {
            told.set(!told.get());
            cx.notify(view);
        }
    });
}

// ───────────────────────── corners ─────────────────────────

/// A corner of the interface, scaled by the "Corners" setting (12 is the usual).
pub fn corner(usual: f32) -> Pixels {
    px(usual * (store::settings_snapshot().thumb_radius / 12.).min(1.6))
}

// ───────────────────────── glass ─────────────────────────

/// Where a piece of glass is used: how much must be readable on it.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// the bars that float over a page: icons and a few words
    Bar,
    /// menus and dialogs: text
    Panel,
    /// the controls over a film, always dark
    Film,
}

/// The settings for a kind of glass, or None when it is drawn as a plain surface.
fn material(s: &Settings, kind: Kind, p: &Pal) -> Option<Glass> {
    if !s.glass || !gpui_kit::gpui::draws_glass() {
        return None;
    }
    let share = |v: f32| (v / 100.).clamp(0., 1.);
    let clear = share(s.glass_clear);
    let between = |a: f32, b: f32| a + (b - a) * clear;
    let blur = s.glass_blur.clamp(0., 24.);
    let (tint, blur) = match kind {
        // never quite sharp: words that pass below a bar would mix with its own
        Kind::Bar => (p.surface2.opacity(between(0.9, 0.16)), blur.max(2.6)),
        // words over words can't be read, however clear the rest is
        Kind::Panel => (p.surface2.opacity(between(0.94, 0.58)), blur.max(10.)),
        Kind::Film => (hsla(0.6, 0.2, 0.07, between(0.8, 0.2)), blur),
    };
    Some(Glass {
        tint,
        rim: white().opacity(share(s.glass_rim) * if p.dark || kind == Kind::Film { 0.6 } else { 0.95 }),
        bend: px(share(s.glass_bend) * 54.),
        band: px(22.),
        blur: px(blur),
        rainbow: if s.glass_rainbow { 1. } else { 0. },
    })
}

/// Whether things are made of glass: chosen in the settings, and known to the renderer.
pub fn liquid() -> bool {
    store::settings_snapshot().glass && gpui_kit::gpui::draws_glass()
}

/// Whether the renderer can shed the film's light on the page (ambient mode) and draw water; the
/// Metal one can not.
pub const FILM_LIGHT: bool = cfg!(any(target_os = "linux", target_os = "android", target_os = "windows"));

/// A drop of coloured glass, or None when glass is off.
fn drop(colour: Hsla, p: &Pal) -> Option<Glass> {
    let s = store::settings_snapshot();
    let glass = material(&s, Kind::Bar, p)?;
    // a deep colour spread thin over a pale page would look like dirt: more of a pale one
    let tint = if !p.dark && colour.a < 0.5 { mix(colour.alpha(1.), white(), 0.5).opacity((colour.a * 3.).min(0.75)) } else { colour };
    Some(Glass { tint, blur: px(0.), ..glass })
}

/// Glass in a strong colour, for a chosen or important thing.
pub fn tinted(colour: Hsla, p: &Pal) -> Background {
    drop(colour.opacity(0.84), p).map_or(colour.into(), Background::from)
}

/// Glass that lies in the page, with nothing but water below it: buttons, boxes, cards.
fn sheet(p: &Pal, lit: f32) -> Option<Glass> {
    let s = store::settings_snapshot();
    let glass = material(&s, Kind::Bar, p)?;
    let clear = (s.glass_clear / 100.).clamp(0., 1.);
    let (colour, cover) = if p.dark { (p.hover, 0.85 - 0.5 * clear) } else { (mix(p.surface2, white(), 0.6), 0.85 - 0.45 * clear) };
    Some(Glass { tint: colour.opacity((cover + lit).min(0.95)), blur: px(0.), ..glass })
}

/// The ground of a box or a button in the page.
pub fn pane(p: &Pal) -> Background {
    sheet(p, 0.).map_or(p.chip.into(), Background::from)
}

/// The same for a large box, which without glass is as faint as the sidebar.
pub fn slab(p: &Pal) -> Background {
    sheet(p, -0.08).map_or(p.surface.opacity(if p.dark { 0.62 } else { 0.72 }).into(), Background::from)
}

/// The same for a box to type in.
pub fn well(p: &Pal) -> Background {
    sheet(p, 0.1).map_or(p.bg.into(), Background::from)
}

/// The ground of what the pointer is over.
pub fn lit(p: &Pal) -> Background {
    drop(if p.dark { p.text.opacity(0.13) } else { p.accent.opacity(0.13) }, p).map_or(p.hover.into(), Background::from)
}

struct Jelly {
    over: Spring,
    press: Spring,
    down: bool,
    last: Instant,
}

thread_local!(static JELLIES: RefCell<HashMap<u64, Jelly>> = RefCell::new(HashMap::new()));

/// The glass of a button. It swells under the pointer, is squeezed flat while pressed, and
/// wobbles back when let go. Goes first into a `relative` parent with an id. `rests` is
/// whether there is glass at all while nothing touches it.
pub fn jelly(rests: bool, colour: Option<Hsla>, radius: Pixels, cx: &App) -> impl IntoElement + use<> {
    let p = pal(cx);
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let place = window.element_place();
            let over = hitbox.is_hovered(window);
            let still = cx.reduce_motion();
            let (over_at, press_at) = JELLIES.with(|j| {
                let mut j = j.borrow_mut();
                if !over && !j.contains_key(&place) {
                    return (0., 0.);
                }
                let jelly = j.entry(place).or_insert_with(|| Jelly { over: Spring::new(0.), press: Spring::new(0.), down: false, last: Instant::now() });
                jelly.down &= over;
                let to = [if over { 1. } else { 0. }, if jelly.down { 1. } else { 0. }];
                let dt = since(&mut jelly.last);
                let mut moving = false;
                for (spring, to, stiffness, damping) in [(&mut jelly.over, to[0], 420., 0.7), (&mut jelly.press, to[1], 560., 0.38)] {
                    if still || spring.rests(to, 0.01) {
                        *spring = Spring::new(to);
                    } else {
                        spring.step(to, stiffness, damping, dt);
                        moving = true;
                    }
                }
                let at = (jelly.over.at, jelly.press.at);
                if moving {
                    window.request_animation_frame();
                } else if !over {
                    j.remove(&place);
                }
                at
            });
            let there = if rests { 1. } else { over_at.clamp(0., 1.) };
            if there > 0.01 {
                let wide = px(over_at * 1.5 + press_at * 3.);
                let high = px(over_at * 1. - press_at * 2.5);
                let at = Bounds::from_corners(bounds.origin - point(wide, high), bounds.bottom_right() + point(wide, high));
                let radius = (radius + high).min(at.size.height / 2.).max(px(0.));
                let glass = match colour {
                    Some(c) => drop(c.opacity(0.82), &p),
                    None => sheet(&p, 0.12 * over_at + 0.12 * press_at - if rests { 0. } else { 0.1 }),
                };
                if let Some(glass) = glass {
                    let band = glass.band.min(radius.max(px(8.)));
                    window.with_element_opacity(Some(there), |window| window.paint_glass(at, Corners::all(radius), Glass { band, ..glass }));
                }
            }
            if over {
                window.on_mouse_event({
                    let view = window.current_view();
                    let hitbox = hitbox.clone();
                    move |_: &MouseDownEvent, phase, window, cx| {
                        if phase.capture() && hitbox.is_hovered(window) {
                            JELLIES.with(|j| {
                                if let Some(jelly) = j.borrow_mut().get_mut(&place) {
                                    (jelly.down, jelly.last) = (true, Instant::now());
                                }
                            });
                            cx.notify(view);
                        }
                    }
                });
                window.on_mouse_event({
                    let view = window.current_view();
                    move |_: &MouseUpEvent, phase, _, cx| {
                        if phase.capture() {
                            let was = JELLIES.with(|j| j.borrow_mut().get_mut(&place).is_some_and(|jelly| {
                                jelly.last = Instant::now();
                                std::mem::take(&mut jelly.down)
                            }));
                            if was {
                                cx.notify(view);
                            }
                        }
                    }
                });
            }
            listen(window, hitbox, over);
        },
    )
    .absolute()
    .inset_0()
}

/// How high something floats over the page: the higher, the further and softer its shadow.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Height {
    /// bars and buttons that lie on the page
    Low,
    /// small things over the film or a page: hints, frames
    Hint,
    /// menus, panels and dialogs
    High,
    /// what hangs on the pointer
    Held,
}

/// The shadow of something that floats: a thin dark line where it touches, a soft one below
/// it, and for what is high a wide one around. It has the hue of the page, for a grey one
/// looks like dirt on it.
pub fn shadow(height: Height, p: &Pal) -> Vec<BoxShadow> {
    let hue = if p.glow.s > 0.05 { p.glow } else { p.bg };
    let ink = if p.dark { Hsla { h: hue.h, s: hue.s.min(0.5), l: 0.02, a: 1. } } else { Hsla { h: hue.h, s: hue.s.min(0.55), l: 0.2, a: 1. } };
    let one = |alpha: f32, y: f32, blur: f32, spread: f32| BoxShadow { color: ink.opacity(alpha), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(spread), inset: false };
    // on a dark page a shadow has to be deeper to be seen at all
    let k = if p.dark { 2.1 } else { 1. };
    match height {
        Height::Low => vec![one(0.07 * k, 1., 2., 0.), one(0.09 * k, 5., 16., -3.)],
        Height::Hint => vec![one(0.1 * k, 1., 3., 0.), one(0.16 * k, 6., 18., -2.)],
        Height::High => vec![one(0.08 * k, 1., 3., 0.), one(0.12 * k, 8., 22., -4.), one(0.16 * k, 24., 60., -8.)],
        Height::Held => vec![one(0.12 * k, 2., 5., 0.), one(0.24 * k, 18., 40., -6.)],
    }
}

/// The ground of a floating piece of the interface. Goes first into a `relative` parent
/// and fills it.
pub fn ground(kind: Kind, radius: Pixels, cx: &App) -> AnyElement {
    let p = pal(cx);
    let s = store::settings_snapshot();
    let base = div().absolute().inset_0().rounded(radius);
    let shadows = shadow(if kind == Kind::Panel { Height::High } else { Height::Low }, &p);
    let Some(glass) = material(&s, kind, &p) else {
        let base = base.shadow(shadows);
        return match kind {
            Kind::Film => base.bg(hsla(0.62, 0.18, 0.085, 0.9)).into_any_element(),
            _ => base.bg(p.surface2).border_1().border_color(p.border).into_any_element(),
        };
    };
    let line = if p.dark || kind == Kind::Film { black().opacity(0.28) } else { p.text.opacity(0.1) };
    base.child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let radius = radius.min(bounds.size.height / 2.);
                // no edge wider than the corner it goes round
                let glass = Glass { band: glass.band.min(radius.max(px(8.))), ..glass };
                window.paint_glass(bounds, Corners::all(radius), glass);
                window.paint_hollow_shadows(bounds, Corners::all(radius), &shadows);
                // a hair's width around it keeps the shape on a ground of its own colour
                let round = Bounds::from_corners(bounds.origin - point(px(1.), px(1.)), bounds.bottom_right() + point(px(1.), px(1.)));
                window.paint_quad(outline(round, line, BorderStyle::Solid).corner_radii(radius + px(1.)));
            },
        )
        .absolute()
        .inset_0(),
    )
    .into_any_element()
}

// ───────────────────────── the page below ─────────────────────────

/// The page's colour right below the top of the window, the light included.
pub fn top_colour(p: &Pal) -> Hsla {
    let strength = (store::settings_snapshot().wash / 100.).clamp(0., 1.);
    mix(p.bg, p.glow, strength * if p.dark { LIGHT_BY_NIGHT } else { LIGHT_BY_DAY } * 0.6)
}

const LIGHT_BY_DAY: f32 = 0.42;
const LIGHT_BY_NIGHT: f32 = 0.4;

/// Whether `name` is shown, sliding in and out: how much of it there is, 0 to 1.
pub fn shown(name: &'static str, on: bool, window: &mut Window, cx: &App) -> f32 {
    let (spring, moving) = fade(&name.into(), if on { 1. } else { 0. }, 340., 1., cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    spring.at.clamp(0., 1.)
}

/// The same for something there can be several of.
pub fn shown_as(name: SharedString, on: bool, window: &mut Window, cx: &App) -> f32 {
    let (spring, moving) = fade(&name, if on { 1. } else { 0. }, 340., 1., cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    spring.at.clamp(0., 1.)
}

/// A number that runs to its new value.
pub fn running(name: &'static str, to: f32, window: &mut Window, cx: &App) -> f32 {
    let (spring, moving) = fade(&name.into(), to, 420., 0.9, cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    spring.at
}

/// Something that is put elsewhere while others are dragged glides there. `name` tells it
/// from the others wherever it is.
pub fn slides(name: impl Into<SharedString>, child: impl IntoElement) -> Slides {
    Slides { name: name.into(), child: child.into_any_element() }
}

pub struct Slides {
    name: SharedString,
    child: AnyElement,
}

struct Way {
    /// where it lies
    at: Point<Pixels>,
    /// how far from there it is drawn
    off: (Spring, Spring),
    last: Instant,
}

thread_local!(static WAYS: RefCell<HashMap<SharedString, Way>> = RefCell::default());

impl IntoElement for Slides {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for Slides {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let dragging = cx.has_active_drag() && !cx.reduce_motion();
        let off = WAYS.with(|w| {
            let mut w = w.borrow_mut();
            if !dragging && !w.contains_key(&self.name) {
                return point(px(0.), px(0.));
            }
            if w.len() > 600 {
                w.retain(|_, way| way.last.elapsed() < Duration::from_secs(5));
            }
            let way = w.entry(self.name.clone()).or_insert_with(|| Way { at: bounds.origin, off: (Spring::new(0.), Spring::new(0.)), last: Instant::now() });
            let stale = way.last.elapsed() > Duration::from_millis(400);
            let dt = since(&mut way.last);
            let step = way.at - bounds.origin;
            way.at = bounds.origin;
            if stale && !dragging {
                way.off = (Spring::new(0.), Spring::new(0.));
            } else if dragging {
                way.off.0.at += f32::from(step.x);
                way.off.1.at += f32::from(step.y);
            }
            let (x, y) = &mut way.off;
            if x.rests(0., 0.3) && y.rests(0., 0.3) {
                if !dragging {
                    w.remove(&self.name);
                }
                return point(px(0.), px(0.));
            }
            x.step(0., 520., 0.9, dt);
            y.step(0., 520., 0.9, dt);
            window.request_animation_frame();
            point(px(x.at), px(y.at))
        });
        window.with_element_offset(off, |window| self.child.prepaint(window, cx));
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.paint(window, cx);
    }
}

/// A drop that falls on the film when a key did something: how it lies there right now.
#[derive(Clone, Copy)]
pub struct Splash {
    /// its size, swinging a little past 1 when it lands
    there: f32,
    /// how far it was shoved aside, in pixels, and how much that stretches it
    pub push: f32,
    /// seconds since the last key
    pub age: f32,
    pub opacity: f32,
    calm: bool,
}

struct Falling {
    kind: u8,
    beat: u64,
    there: Spring,
    push: Spring,
    since: Instant,
    last: Instant,
}

/// The drop for key press number `beat`. One more press of the same `kind` while it lies
/// there only shoves it (to the right with a `shove` of 1, to the left with -1).
/// `life` is how many seconds after the last press it is gone.
pub fn splash(kind: u8, beat: u64, shove: f32, life: f32, window: &mut Window, cx: &App) -> Splash {
    thread_local!(static FALLING: RefCell<Option<Falling>> = const { RefCell::new(None) });
    let calm = cx.reduce_motion() || !lively();
    let now = Instant::now();
    let splash = FALLING.with(|f| {
        let mut f = f.borrow_mut();
        let lies = f.as_ref().is_some_and(|f| f.kind == kind && f.since.elapsed().as_secs_f32() < life + 0.1);
        if !lies {
            *f = Some(Falling { kind, beat: beat.wrapping_sub(1), there: Spring::new(0.5), push: Spring::new(-14. * shove), since: now, last: now });
        }
        let d = f.as_mut().expect("just made");
        if d.beat != beat {
            (d.beat, d.since) = (beat, now);
            d.push.speed += 330. * shove;
        }
        let dt = since(&mut d.last);
        d.there.step(1., 460., 0.58, dt);
        d.push.step(0., 300., 0.5, dt);
        let age = d.since.elapsed().as_secs_f32();
        Splash {
            there: if calm { 1. } else { d.there.at },
            push: if calm { 0. } else { d.push.at },
            age,
            opacity: ((life - age) / 0.2).clamp(0., 1.) * if calm { 1. } else { ((d.there.at - 0.5) * 4.).clamp(0., 1.) },
            calm,
        }
    });
    window.request_animation_frame();
    splash
}

/// What the drop is made of, with the rings it sends over the picture when `rings`.
/// Goes first into a `relative` parent and fills it.
pub fn splash_ground(splash: Splash, rings: bool, cx: &App) -> impl IntoElement + use<> {
    let glass = material(&store::settings_snapshot(), Kind::Film, &pal(cx));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let grown = |wide: f32, high: f32| Bounds::from_corners(bounds.origin - point(px(wide), px(high)), bounds.bottom_right() + point(px(wide), px(high)));
            for late in if rings && !splash.calm { &[0.0f32, 0.13][..] } else { &[] } {
                let t = (splash.age - late) / 0.62;
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let far = 4. + 40. * (1. - (1. - t).powi(3));
                let at = grown(far, far);
                let round = Corners::all(at.size.height / 2.);
                let strength = (1. - t).powi(2);
                match glass {
                    // the picture itself is bent where the ring runs
                    Some(glass) => window.with_element_opacity(Some(strength), |window| {
                        window.paint_glass(at, round, Glass { tint: white().opacity(0.), rim: white().opacity(0.35), bend: glass.bend.max(px(18.)), band: px(16.), blur: px(0.), ..glass })
                    }),
                    None => window.paint_quad(outline(at, white().opacity(0.4 * strength), BorderStyle::Solid).corner_radii(round)),
                }
            }
            // shoved, it gets longer and thinner, as water does
            let small = (splash.there - 1.) * f32::from(bounds.size.height) * 0.42;
            let pull = splash.push.abs().min(16.);
            let at = grown(small + pull * 0.7, small - pull * 0.16);
            let radius = at.size.height / 2.;
            match glass {
                Some(glass) => window.paint_glass(at, Corners::all(radius), Glass { tint: Hsla { a: glass.tint.a.max(0.4), ..glass.tint }, band: glass.band.min(radius), ..glass }),
                None => window.paint_quad(fill(at, hsla(0.62, 0.18, 0.085, 0.78)).corner_radii(radius)),
            }
        },
    )
    .absolute()
    .inset_0()
}

thread_local!(static SCROLLED: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) });

/// How far the page is scrolled: the water behind it goes along a little.
pub fn scrolled(to: Pixels) {
    SCROLLED.with(|s| s.set(to.into()));
}

/// What the page lies on. With Shorts the film's own colours fill the whole window: `room`
/// is how much of that is there already.
pub fn wash(room: f32, cx: &App) -> Option<Div> {
    let ground = water(cx);
    if room <= 0. {
        return ground;
    }
    let dark = pal(cx).dark;
    let strength = store::settings_snapshot().ambient_strength / 100. * if dark { 0.8 } else { 0.83 };
    Some(
        div()
            .absolute()
            .inset_0()
            .children(ground.filter(|_| room < 1.).map(|d| d.opacity(1. - room)))
            .child(div().absolute().inset_0().bg(Background::film_light(0., 0., strength * room, !dark))),
    )
}

/// Light in the water behind the page: the accent colour and its neighbour.
fn water(cx: &App) -> Option<Div> {
    let s = store::settings_snapshot();
    let strength = (s.wash / 100.).clamp(0., 1.);
    if strength <= 0. {
        return None;
    }
    let p = pal(cx);
    let light = p.glow.opacity(strength * if p.dark { LIGHT_BY_NIGHT } else { LIGHT_BY_DAY });
    if FILM_LIGHT {
        // a light of its own goes with the accent, the accent with its neighbour
        let second = if p.glow == p.accent { Hsla { h: (p.accent.h + 0.13).fract(), ..p.accent } } else { p.accent };
        let phase = if cx.reduce_motion() { 0. } else { SCROLLED.with(|s| s.get()) * 0.0035 };
        let most = strength * if p.dark { LIGHT_BY_NIGHT } else { LIGHT_BY_DAY };
        return Some(div().absolute().inset_0().bg(Background::water(p.glow.alpha(1.), second.alpha(1.), most, phase)));
    }
    Some(div().absolute().top_0().left_0().right_0().h(relative(0.72)).bg(linear_gradient(180., linear_color_stop(light, 0.), linear_color_stop(p.glow.opacity(0.), 1.))))
}

/// Changes to the palette just set, over a quarter of a second.
pub fn blend_from(from: Pal, cx: &mut App) {
    if cx.reduce_motion() || !lively() {
        return;
    }
    let to = pal(cx);
    if from.bg == to.bg && from.accent == to.accent && from.glow == to.glow && from.text == to.text {
        return;
    }
    thread_local!(static TURN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let turn = TURN.with(|t| {
        t.set(t.get() + 1);
        t.get()
    });
    cx.set_global(from);
    cx.spawn(async move |cx| {
        const STEPS: u32 = 12;
        for step in 1..=STEPS {
            cx.background_executor().timer(Duration::from_millis(20)).await;
            if TURN.with(|t| t.get()) != turn {
                return;
            }
            cx.update(|cx| {
                let t = step as f32 / STEPS as f32;
                let t = t * t * (3. - 2. * t);
                let mut now = if step == STEPS { to } else { from.towards(&to, t) };
                // between day and night the words would pass through the page's own grey
                if from.dark != to.dark {
                    let side = if t < 0.5 { &from } else { &to };
                    (now.text, now.text2, now.text3) = (side.text, side.text2, side.text3);
                }
                cx.set_global(now);
                super::app::refresh_all_pages(cx);
            });
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_spring_comes_to_rest_at_its_target() {
        for (stiffness, damping) in [(620., 0.86), (300., 0.86), (420., 0.72), (520., 1.)] {
            let mut s = Spring::new(0.);
            let mut frames = 0;
            while !s.rests(1., 0.004) {
                s.step(1., stiffness, damping, 1. / 60.);
                assert!(s.at < 1.12, "swings too far");
                frames += 1;
                assert!(frames < 60, "never rests");
            }
            assert!(frames > 6);
        }
    }

    #[::core::prelude::v1::test]
    fn glass_stays_within_reason_whatever_the_settings_say() {
        let p = Pal::new(true, 0x3ea6ff);
        let mut s = Settings { glass: true, glass_clear: 900., glass_blur: -4., glass_bend: 1e9, glass_rim: -1., ..Settings::default() };
        if let Some(g) = material(&s, Kind::Bar, &p) {
            assert!(g.tint.a >= 0.1 && g.blur <= px(3.) && g.bend <= px(54.) && g.rim.a == 0.);
        }
        // a menu is never as clear as a bar
        if let (Some(bar), Some(panel)) = (material(&s, Kind::Bar, &p), material(&s, Kind::Panel, &p)) {
            assert!(panel.tint.a > bar.tint.a && panel.blur > bar.blur);
        }
        s.glass = false;
        assert!(material(&s, Kind::Bar, &p).is_none());
    }
}
