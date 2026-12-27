//! Settings → Appearance: themes, typeface, glass, corners and motion, with a piece of
//! glass to try them on.
use super::settings::*;
use crate::i18n::t;
use crate::store::{self, Settings};
use crate::ui::look::{self, Kind};
use crate::ui::themes::{self, THEMES};
use crate::ui::*;
use std::cell::Cell;
use std::rc::Rc;

/// (name, clear, blur, bend, rim)
const GLASSES: [(&str, [f32; 4]); 3] = [("Crystal", [100., 0., 75., 85.]), ("Balanced", [70., 6., 65., 75.]), ("Frosted", [45., 20., 40., 55.])];

/// The look of a fresh install, theme and typeface left alone.
fn usual_look(s: &mut Settings) {
    let new = Settings::default();
    s.glass = new.glass;
    s.glass_clear = new.glass_clear;
    s.glass_blur = new.glass_blur;
    s.glass_bend = new.glass_bend;
    s.glass_rim = new.glass_rim;
    s.glass_rainbow = new.glass_rainbow;
    s.wash = new.wash;
    s.window_clear = new.window_clear;
    s.motion = new.motion;
    s.water_bar = new.water_bar;
    s.bar_colours = new.bar_colours;
    s.ambient_mode = new.ambient_mode;
    s.thumb_radius = new.thumb_radius;
}

/// A theme as a small window in its own colours.
fn theme_tile(id: &str, name: &str, look: Pal, active: bool, cx: &App) -> impl IntoElement + use<> {
    let p = pal(cx);
    let id = id.to_string();
    let bar = |w: f32, c: Hsla| div().w(relative(w)).h(px(4.)).rounded_full().bg(c);
    div()
        .id(SharedString::from(format!("theme-{id}")))
        .flex()
        .flex_col()
        .gap_1p5()
        // six to a row in the widest layout
        .w(px(129.))
        .cursor_pointer()
        .child(
            div()
                .p(px(3.))
                .rounded(look::corner(15.))
                .border_2()
                .border_color(if active { p.accent } else { p.accent.opacity(0.) })
                .hover(move |s| s.border_color(if active { p.accent } else { p.text3.opacity(0.6) }))
                .child(
                    div()
                        .relative()
                        .h(px(74.))
                        .rounded(look::corner(11.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(look.border)
                        .bg(look.bg)
                        .flex()
                        .gap(px(6.))
                        .p(px(7.))
                        .child(div().w(px(18.)).h_full().rounded(px(5.)).bg(look.surface).p(px(4.)).child(div().w_full().h(px(5.)).rounded_full().bg(look.accent)))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(div().w_full().h(px(28.)).rounded(px(5.)).bg(linear_gradient(120., linear_color_stop(look.accent.opacity(0.75), 0.), linear_color_stop(look.hover, 1.))))
                                .child(bar(0.8, look.text))
                                .child(bar(0.5, look.text2)),
                        ),
                ),
        )
        .child(div().px_1().text_xs().truncate().text_color(if active { p.text } else { p.text2 }).when(active, |d| d.font_weight(FontWeight::MEDIUM)).child(name.to_string()))
        .on_click(move |_, window, cx| {
            store::update_settings(|s| {
                s.theme = id.clone();
                s.own_accent = false;
            });
            after_change("theme", window, cx);
        })
}

/// A piece of glass over a small painted sea. It goes where the pointer goes.
fn stage(place: Rc<Cell<Option<Point<Pixels>>>>, cx: &mut Context<SettingsPage>) -> AnyElement {
    let p = pal(cx);
    let view = cx.entity_id();
    let words = |text: &str, x: f32, y: f32, size: f32, a: f32| div().absolute().left(relative(x)).top(relative(y)).text_size(px(size)).font_weight(FontWeight::BOLD).text_color(white().opacity(a)).child(text.to_string());
    let (glass_w, glass_h) = (px(220.), px(64.));
    let at = place.get();
    let (deep, high) = (mix(p.accent, black(), 0.55), mix(p.accent, white(), 0.35));
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let seen = bounds.clone();
    div()
        .id("glass-stage")
        .relative()
        .w_full()
        .h(px(190.))
        .rounded(look::corner(16.))
        .overflow_hidden()
        .child(
            canvas(
                move |b, _, _| seen.set(b),
                move |b, _, window, _| {
                    let round = Corners::all(look::corner(16.));
                    window.paint_quad(fill(b, linear_gradient(180., linear_color_stop(high, 0.), linear_color_stop(deep, 1.))).corner_radii(round));
                    // three swells, one behind the other
                    for (i, (level, tall, long, shift)) in [(0.42, 15., 210., 0.4), (0.6, 12., 160., 1.9), (0.78, 9., 120., 3.1)].into_iter().enumerate() {
                        let r = round.bottom_left;
                        let mut path = PathBuilder::fill();
                        path.move_to(point(b.left(), b.bottom() - r));
                        let mut x = 0.;
                        while x <= f32::from(b.size.width) + 6. {
                            let y = f32::from(b.size.height) * level + (x / long * std::f32::consts::TAU + shift).sin() * tall;
                            path.line_to(b.origin + point(px(x).min(b.size.width), px(y)));
                            x += 6.;
                        }
                        path.line_to(point(b.right(), b.bottom() - r));
                        path.curve_to(point(b.right() - r, b.bottom()), b.bottom_right());
                        path.line_to(point(b.left() + r, b.bottom()));
                        path.curve_to(point(b.left(), b.bottom() - r), point(b.left(), b.bottom()));
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, mix(high, deep, 0.35 + 0.28 * i as f32));
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(words("Iruka", 0.06, 0.1, 58., 0.95))
        .child(words("12:34", 0.72, 0.52, 40., 0.8))
        .child({
            let glass = div()
                .absolute()
                .w(glass_w)
                .h(glass_h)
                .flex()
                .items_center()
                .justify_center()
                .gap_3()
                .child(look::ground(Kind::Bar, px(99.), cx))
                .child(icon("search").relative().text_color(p.text))
                .child(div().relative().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).child(t("Move me around")));
            match at {
                Some(at) => glass.left(at.x - glass_w / 2.).top(at.y - glass_h / 2.),
                None => glass.left(relative(0.3)).top(px(58.)),
            }
        })
        .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
            place.set(Some(ev.position - bounds.get().origin));
            cx.notify(view);
        })
        .into_any_element()
}

type SetNumber = fn(&mut Settings, f32);

impl SettingsPage {
    /// A number on a line. It shows at once while dragged and is saved when let go.
    pub(super) fn slider(&self, id: &'static str, value: f32, most: f32, unit: &str, set: SetNumber, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let share = (value / most).clamp(0., 1.);
        let line: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let seen = line.clone();
        let step = if most > 30. { 5. } else { 1. };
        let page = cx.entity().downgrade();
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .id(id)
                    .w(px(220.))
                    .h(px(28.))
                    .cursor_pointer()
                    .child(
                        canvas(
                            move |b, window, _| {
                                seen.set(b);
                                window.insert_hitbox(b, HitboxBehavior::Normal)
                            },
                            move |b, hitbox, window, _| {
                                let r = px(8.);
                                let mid = b.top() + b.size.height / 2.;
                                let x = b.left() + r + (b.size.width - r * 2.) * share;
                                let bar = |from: Pixels, to: Pixels| Bounds::from_corners(point(from, mid - px(2.)), point(to, mid + px(2.)));
                                window.paint_quad(fill(bar(b.left(), b.right()), p.text.opacity(0.16)).corner_radii(px(2.)));
                                window.paint_quad(fill(bar(b.left(), x), p.accent).corner_radii(px(2.)));
                                window.paint_quad(fill(Bounds::centered_at(point(x, mid), size(r * 2., r * 2.)), p.accent).corner_radii(r));
                                let read = move |x: Pixels| {
                                    let b = line.get();
                                    let share = ((x - b.left() - r) / (b.size.width - r * 2.)).clamp(0., 1.);
                                    (share * most / step).round() * step
                                };
                                let apply = {
                                    let page = page.clone();
                                    move |x: Pixels, window: &mut Window, cx: &mut App| {
                                        let v = read(x);
                                        store::preview_settings(|s| set(s, v));
                                        apply_theme(Some(window), cx);
                                        crate::ui::app::refresh_all_pages(cx);
                                        let _ = page.update(cx, |page, _| page.sliding = Some(id));
                                    }
                                };
                                let press = apply.clone();
                                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                                    if phase.bubble() && ev.button == MouseButton::Left && hitbox.is_hovered(window) {
                                        press(ev.position.x, window, cx);
                                        cx.stop_propagation();
                                    }
                                });
                                let held = page.clone();
                                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                                    if phase.capture() && ev.dragging() && held.upgrade().is_some_and(|p| p.read(cx).sliding == Some(id)) {
                                        apply(ev.position.x, window, cx);
                                    }
                                });
                                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                    if phase.capture() && page.update(cx, |p, _| p.sliding.take_if(|s| *s == id).is_some()).unwrap_or(false) {
                                        // writes what the drag showed
                                        store::update_settings(|_| {});
                                    }
                                });
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(div().flex_none().w(px(44.)).text_right().text_sm().text_color(p.text2).child(format!("{value:.0}{unit}")))
            .into_any_element()
    }

    fn typefaces(&self, current: &str, cx: &mut Context<Self>) -> AnyElement {
        let mut names = Vec::new();
        // the list is long and only wanted once open
        if self.open_dd == Some("font") {
            names = cx.text_system().all_font_names();
            names.retain(|n| !n.starts_with('.') && !n.trim().is_empty());
            names.sort_by_key(|n| n.to_lowercase());
            names.dedup();
        }
        let mut items = vec![(t("System font").to_string(), String::new(), current.is_empty(), String::new())];
        items.extend(names.into_iter().map(|n| (n.clone(), String::new(), n == current, n)));
        let label = if current.is_empty() { t("System font").to_string() } else { current.to_string() };
        self.select("font", label, 280., items, |s, v| s.font = v, cx)
    }

    pub(super) fn appearance(&self, cx: &mut Context<Self>) -> Div {
        let s = store::settings_snapshot();
        let searching = searching();
        let quiet = pal(cx).text2;
        let head = |text: &str| div().px_1().pt_2().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(quiet).child(t(text).to_string());
        let kept = (rgb(s.accent).into(), themes::ink_on(s.accent));
        let theirs = |p: Pal| if s.own_accent { Pal { accent: kept.0, on_accent: kept.1, ..p } } else { p };

        let mut tiles = div().flex().flex_wrap().gap_x_2().gap_y_4();
        if let Some(scheme) = caelestia::available().then(caelestia::current).flatten() {
            tiles = tiles.child(theme_tile(caelestia::THEME, "Caelestia", theirs(scheme.pal()), s.theme == caelestia::THEME, cx));
        }
        tiles = tiles
            .child(theme_tile("dark", t("Dark"), Pal::new(true, s.accent), s.theme == "dark", cx))
            .child(theme_tile("light", t("Light"), Pal::new(false, s.accent), s.theme == "light", cx))
            .child(theme_tile("system", t("System"), Pal { bg: rgb(0x8a8a8a).into(), ..Pal::new(true, s.accent) }, s.theme == "system", cx));
        for theme in THEMES {
            tiles = tiles.child(theme_tile(theme.id, t(theme.name), theirs(theme.pal()), s.theme == theme.id, cx));
        }
        for theme in &s.own_themes {
            tiles = tiles.child(theme_tile(&theme.id, &theme.name, theirs(Pal { glow: rgb(theme.glow).into(), ..theme.theme().pal() }), s.theme == theme.id, cx));
        }
        tiles = tiles.child(super::theme_maker::new_tile(cx));

        let now = [s.glass_clear, s.glass_blur, s.glass_bend, s.glass_rim];
        let made = GLASSES.iter().position(|(_, g)| *g == now).unwrap_or(9);
        let glasses: Vec<(usize, &str)> = GLASSES.iter().enumerate().map(|(i, (name, _))| (i, *name)).collect();
        let bends = look::FILM_LIGHT;

        let mut colours = card(cx);
        if !searching {
            colours = colours.child(div().py_3().child(tiles)).child(self.theme_maker(cx));
        }
        colours = colours
            .child(row("Accent color", "Switches, highlights, progress and the seek bar", accent_swatches(&s, cx), cx))
            .child(row("Colors from the video", "While a video is open, buttons and the seek bar take their color from it", switch("film-colours", s.film_colours, |s, v| s.film_colours = v, cx), cx))
            .child(row("Seek bar follows the scene", "The played part takes the color of what is on screen", switch("bar-colours", s.bar_colours, |s, v| s.bar_colours = v, cx), cx))
            .child(row("Water behind the page", "Soft colours and swells behind everything, for the glass to bend", self.slider("wash", s.wash, 100., "%", |s, v| s.wash = v, cx), cx));

        let mut glass = card(cx);
        if bends {
            if !searching {
                glass = glass.child(div().py_3().child(stage(self.lens.clone(), cx)));
            }
            glass = glass.child(row("Liquid glass", "Bars, buttons, boxes and menus are glass that bends what lies behind it", switch("glass", s.glass, |s, v| s.glass = v, cx), cx)).when(s.glass, |c| {
                c.child(row(
                    "Kind of glass",
                    "",
                    segmented("glass-kind", &glasses, made, |s, i: usize| {
                        let [clear, blur, bend, rim] = GLASSES[i].1;
                        (s.glass_clear, s.glass_blur, s.glass_bend, s.glass_rim) = (clear, blur, bend, rim);
                    }, cx),
                    cx,
                ))
                .child(row(
                    "Fine-tune the glass",
                    "Clearness, blur, bending and light",
                    icon_button("glass-fine", if self.fine { "chevron-up" } else { "chevron-down" }, cx).on_click(cx.listener(|this, _, _, cx| {
                        this.fine ^= true;
                        cx.notify();
                    })),
                    cx,
                ))
            })
            // a search finds them folded as well
            .when(s.glass && (self.fine || searching), |c| {
                c.child(row("Clearness", "", self.slider("glass-clear", s.glass_clear, 100., "%", |s, v| s.glass_clear = v, cx), cx))
                .child(row("Blur", "", self.slider("glass-blur", s.glass_blur, 24., " px", |s, v| s.glass_blur = v, cx), cx))
                .child(row("Bending at the edge", "", self.slider("glass-bend", s.glass_bend, 100., "%", |s, v| s.glass_bend = v, cx), cx))
                .child(row("Light on the edge", "", self.slider("glass-rim", s.glass_rim, 100., "%", |s, v| s.glass_rim = v, cx), cx))
                .child(row("Rainbow edge", "The edge splits light into colours, like a prism", switch("glass-rainbow", s.glass_rainbow, |s, v| s.glass_rainbow = v, cx), cx))
            });
        }
        glass = glass.child(row(
            "See-through window",
            "Shows the desktop behind the window. Costs more on systems that blur it",
            self.slider("window-clear", s.window_clear, 60., "%", |s, v| s.window_clear = v, cx),
            cx,
        ));

        let scales: Vec<(f32, String)> = (0..=20).map(|i| (50 + i * 5) as f32 / 100.).map(|v| (v, format!("{:.0}%", v * 100.))).collect();
        let scale_refs: Vec<(f32, &str)> = scales.iter().map(|(v, l)| (*v, l.as_str())).collect();
        let shape = card(cx)
            .child(row("Font", "", self.typefaces(&s.font, cx), cx))
            .child(row("Interface size", "", self.choice("scale", &scale_refs, s.ui_scale, |s, v| s.ui_scale = v, cx), cx))
            .child(row("Corners", "Thumbnails, menus and bars", self.choice("radius", &[(0.0f32, "Square"), (6.0, "Small"), (12.0, "Rounded"), (18.0, "Large")], s.thumb_radius, |s, v| s.thumb_radius = v, cx), cx))
            .child(row(
                "Arrange buttons and sidebar",
                "Drag what is under the video and in the sidebar to where you want it",
                pill("arrange", Some("pencil"), "Arrange", cx).on_click(|_, _, cx| crate::ui::arrange_view::set(true, cx)),
                cx,
            ))
            .child(row("Density", "", self.choice("density", &[("compact".to_string(), "Compact"), ("default".to_string(), "Default"), ("comfortable".to_string(), "Comfortable")], s.density.clone(), |s, v| s.density = v, cx), cx))
            .child(row("Grid columns", "", self.choice("cols", &[(0u32, "Auto"), (3, "3"), (4, "4"), (5, "5"), (6, "6")], s.grid_columns, |s, v| s.grid_columns = v, cx), cx))
            .child(row("Up next thumbnail size", "", self.choice("up-next-thumbnail-size", store::UP_NEXT_THUMBNAIL_SIZES, s.up_next_thumbnail_width, |s, v| s.up_next_thumbnail_width = v, cx), cx));

        let motion = card(cx)
            .child(row("Motion", "Nothing moves by itself: everything rests as soon as it has arrived", segmented("motion", &[("full".to_string(), "Full"), ("calm".to_string(), "Calm"), ("off".to_string(), "Off")], s.motion.clone(), |s, v| s.motion = v, cx), cx))
            .child(row("Water seek bar", "The line is the surface of water and answers to the pointer. Off: a plain line", switch("water-bar", s.water_bar, |s, v| s.water_bar = v, cx), cx))
            .child(row(
                "Everything at once",
                "Brings back the look of a fresh install. The theme and the font stay",
                pill("look-usual", Some("rotate-ccw"), "Usual", cx).on_click(|_, window, cx| {
                    store::update_settings(usual_look);
                    after_change("look", window, cx);
                }),
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(colours)
            .when(!searching, |d| d.child(head("Glass")))
            .child(glass)
            .when(!searching, |d| d.child(head("Text and shape")))
            .child(shape)
            .when(!searching, |d| d.child(head("Motion")))
            .child(motion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_fresh_install_has_one_of_the_named_glasses() {
        let s = Settings::default();
        assert!(GLASSES.iter().any(|(_, g)| *g == [s.glass_clear, s.glass_blur, s.glass_bend, s.glass_rim]));
    }

    #[::core::prelude::v1::test]
    fn the_usual_look_leaves_theme_and_font() {
        let mut s = Settings { theme: "nord".into(), font: "Inter".into(), glass: false, water_bar: false, motion: "off".into(), ..Settings::default() };
        usual_look(&mut s);
        assert!(s.glass && s.water_bar && s.motion == "full");
        assert_eq!((s.theme.as_str(), s.font.as_str()), ("nord", "Inter"));
    }
}
