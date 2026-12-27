//! Settings → Appearance: a theme of one's own out of three colours. Everything around it
//! wears it while it is made.
use super::settings::*;
use crate::i18n::{t, tf};
use crate::store::{self, Settings};
use crate::ui::app::{confirm, prompt_text};
use crate::ui::look;
use crate::ui::themes::{self, OwnTheme};
use crate::ui::*;
use std::cell::Cell;
use std::rc::Rc;

/// The most of them there can be.
const MOST: usize = 40;

/// The colour that is being mixed: whose, which of the three, and its parts. Kept beside the
/// colour itself, for black and grey forget which hue they had.
#[derive(Default)]
pub(super) struct Mixing {
    theme: String,
    well: usize,
    parts: [f32; 3],
    made: u32,
}

const WELLS: [(&str, &str); 3] = [("Background", "Everything lies on it"), ("Accent", "Buttons, switches and the seek bar"), ("Glow", "The light behind the glass")];
/// The most a part can be: lightness, strength, hue. A background is never as strong as a button.
fn most(well: usize, which: usize) -> f32 {
    match which {
        1 if well == 0 => 0.06,
        1 => 0.26,
        _ => 1.,
    }
}

fn part(t: &mut OwnTheme, well: usize) -> &mut u32 {
    match well {
        0 => &mut t.base,
        1 => &mut t.accent,
        _ => &mut t.glow,
    }
}

impl Mixing {
    /// The parts of the chosen colour of `t`.
    fn of(&mut self, t: &OwnTheme) -> [f32; 3] {
        let now = *part(&mut t.clone(), self.well);
        if self.theme != t.id || self.made != now {
            let (l, c, h) = themes::lch(now);
            self.theme = t.id.clone();
            self.made = now;
            self.parts = [l, c, h];
        }
        self.parts
    }
}

fn worn(s: &mut Settings) -> Option<&mut OwnTheme> {
    let id = s.theme.clone();
    s.own_themes.iter_mut().find(|t| t.id == id)
}

/// Adds a theme and wears it.
fn add(mut theme: OwnTheme, window: &mut Window, cx: &mut App) {
    if store::settings_snapshot().own_themes.len() >= MOST {
        toast(cx, tf!("You can keep up to {0} themes of your own", MOST));
        return;
    }
    store::update_settings(|s| {
        let last = s.own_themes.iter().filter_map(|t| t.id.strip_prefix("own:")?.parse::<u32>().ok()).max().unwrap_or(0);
        theme.id = format!("own:{}", last + 1);
        if theme.name.is_empty() {
            theme.name = tf!("My theme {0}", last + 1);
        }
        s.theme = theme.id.clone();
        s.own_accent = false;
        s.own_themes.push(theme);
    });
    after_change("theme", window, cx);
}

fn flat(c: Hsla) -> u32 {
    let c = Rgba::from(c);
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b)
}

/// The last tile of the themes: begins a new one from the colours that are worn now.
pub(super) fn new_tile(cx: &App) -> impl IntoElement + use<> {
    let p = pal(cx);
    div()
        .id("theme-new")
        .flex()
        .flex_col()
        .gap_1p5()
        .w(px(129.))
        .cursor_pointer()
        .child(
            div().p(px(3.)).child(
                div()
                    .h(px(78.))
                    .rounded(look::corner(11.))
                    .border_1()
                    .border_dashed()
                    .border_color(p.text3)
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.border_color(p.accent).bg(p.accent.opacity(0.08)))
                    .child(icon("plus").text_color(p.text2)),
            ),
        )
        .child(div().px_1().text_xs().text_color(p.text2).child(t("Make a theme")))
        .on_click(|_, window, cx| {
            let p = pal(cx);
            add(OwnTheme { base: flat(p.bg), accent: flat(p.accent), glow: flat(p.glow), ..Default::default() }, window, cx);
        })
}

fn open_file(window: &mut Window, cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t("Open a theme").into()) });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = rx.await else { return };
        let Some(path) = paths.into_iter().next() else { return };
        let theme = blocking(move || {
            // a theme is a few lines; anything big is something else
            let small = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() < 16 * 1024);
            small.then(|| std::fs::read_to_string(&path).ok()).flatten().and_then(|t| OwnTheme::read(&t))
        })
        .await;
        let _ = handle.update(cx, |_, window, cx| match theme {
            Some(theme) => add(theme, window, cx),
            None => toast(cx, t("This file is not an Iruka theme")),
        });
    })
    .detach();
}

fn save_file(theme: OwnTheme, cx: &mut App) {
    let name: String = theme.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let dir = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default();
    let rx = cx.prompt_for_new_path(&dir, Some(&format!("{name}.{}", themes::FILE)));
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(path))) = rx.await else { return };
        let to = path.clone();
        let done = blocking(move || std::fs::write(&to, theme.file())).await;
        cx.update(|cx| match done {
            Ok(()) => toast(cx, tf!("Exported to {0}", path.display())),
            Err(e) => toast(cx, tf!("Export failed: {0}", e)),
        });
    })
    .detach();
}

impl SettingsPage {
    /// What is under the tiles: the maker while a theme of one's own is worn, else only the
    /// way to open somebody else's.
    pub(super) fn theme_maker(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = store::settings_snapshot();
        let p = pal(cx);
        let open = pill("theme-open", Some("folder-open"), "Open a file", cx).on_click(|_, window, cx| open_file(window, cx));
        let Some(theme) = themes::own(&s).cloned() else {
            return div().flex().justify_end().pb_3().child(open).into_any_element();
        };
        let made = theme.theme();
        let well = self.mixing.borrow().well;
        let parts = self.mixing.borrow_mut().of(&theme);
        let wells = div().flex().gap_2().children(WELLS.into_iter().enumerate().map(|(i, (name, what))| {
            let c = *part(&mut theme.clone(), i);
            let on = i == well;
            div()
                .id(SharedString::from(format!("well-{i}")))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_3()
                .p_2()
                .rounded(look::corner(14.))
                .border_1()
                .border_color(if on { p.accent } else { p.border })
                .cursor_pointer()
                .hover(move |d| d.bg(look::lit(&p)))
                .child(div().flex_none().size(px(38.)).rounded(look::corner(11.)).border_1().border_color(p.text.opacity(0.25)).bg(rgb(c)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).child(t(name)))
                        .child(div().text_xs().text_color(p.text2).truncate().child(t(what))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.mixing.borrow_mut().well = i;
                    this.mixing.borrow_mut().theme.clear();
                    cx.notify();
                }))
        }));
        let now = *part(&mut theme.clone(), well);
        let lines = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.colour_line("mix-hue", 2, "Color", parts, cx))
            .child(self.colour_line("mix-strength", 1, "Strength", parts, cx))
            .child(self.colour_line("mix-light", 0, "Lightness", parts, cx));
        let hex = pill("mix-hex", None, format!("#{now:06x}"), cx).on_click(move |_, window, cx| {
            prompt_text("Color code", "#56c2f5", window, cx, move |code, window, cx| match themes::parse_hex(&code) {
                Some(c) => {
                    store::update_settings(|s| {
                        if let Some(t) = worn(s) {
                            *part(t, well) = c;
                        }
                    });
                    after_change("theme", window, cx);
                }
                None => toast(cx, t("A color code is # and six letters or digits, like #56c2f5")),
            });
        });
        let scene = crate::player::controller::player(cx).read(cx).tint.colour;
        let from_film = scene.map(|c| {
            pill("mix-film", Some("film"), "From the video", cx).on_click(move |_, window, cx| {
                store::update_settings(|s| {
                    if let Some(t) = worn(s) {
                        *part(t, well) = c;
                    }
                });
                after_change("theme", window, cx);
            })
        });
        let dice = pill("mix-dice", Some("dices"), "Surprise me", cx).on_click(|_, window, cx| {
            let r = |a: f32, b: f32| a + (b - a) * rand::random::<f32>();
            let (h, dark) = (r(0., 1.), rand::random::<f32>() < 0.7);
            let apart = [0.33, 0.5, 0.12, -0.14][rand::random::<u32>() as usize % 4];
            store::update_settings(|s| {
                if let Some(t) = worn(s) {
                    t.base = if dark { themes::colour(r(0.16, 0.27), 0.035, h) } else { themes::colour(0.965, 0.014, h) };
                    t.accent = themes::colour(if dark { 0.78 } else { 0.55 }, 0.15, h + apart);
                    t.glow = themes::colour(if dark { 0.45 } else { 0.8 }, 0.13, h + 0.08);
                }
            });
            after_change("theme", window, cx);
        });
        let id = theme.id.clone();
        let name = theme.name.clone();
        let rename = pill("theme-name", Some("pencil"), "Rename", cx).on_click(move |_, window, cx| {
            let id = id.clone();
            prompt_text("Name of the theme", &name, window, cx, move |name, _, cx| {
                let name: String = name.chars().filter(|c| !c.is_control()).take(themes::NAME).collect();
                store::update_settings(|s| {
                    if let Some(t) = s.own_themes.iter_mut().find(|t| t.id == id) {
                        t.name = name;
                    }
                });
                crate::ui::app::refresh_all_pages(cx);
            });
        });
        let (id, title) = (theme.id.clone(), theme.name.clone());
        let remove = pill("theme-remove", Some("trash-2"), "Delete", cx).on_click(move |_, window, cx| {
            let id = id.clone();
            confirm(&tf!("Delete \"{0}\"?", title), "", "Delete", window, cx, move |window, cx| {
                store::update_settings(|s| {
                    s.own_themes.retain(|t| t.id != id);
                    if s.theme == id {
                        s.theme = "deep-sea".into();
                    }
                });
                window.defer(cx, |window, cx| after_change("theme", window, cx));
            });
        });
        let export = theme.clone();
        let export = pill("theme-export", Some("share-2"), "Save as a file", cx).on_click(move |_, _, cx| save_file(export.clone(), cx));
        let read = |name: &str, c: u32| div().text_sm().text_color(rgb(c)).child(t(name).to_string());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .py_4()
            .border_t_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().truncate().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(theme.name.clone()))
                    .child(rename)
                    .child(remove),
            )
            .child(wells)
            .child(lines)
            .child(div().flex().flex_wrap().items_center().gap_2().child(hex).children(from_film).child(dice).child(div().flex_1()).child(open).child(export))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_5()
                    .gap_y_1()
                    .child(read("Words", made.text))
                    .child(read("Quiet words", made.text2))
                    .child(read("Accent", made.accent))
                    .when(theme.bent(), |d| d.child(div().text_xs().text_color(p.text2).child(t("Changed a little, so everything can be read")))),
            )
            .into_any_element()
    }

    /// One part of the colour on a line that shows what it leads to.
    fn colour_line(&self, id: &'static str, which: usize, name: &str, parts: [f32; 3], cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let most = most(self.mixing.borrow().well, which);
        let share = (parts[which] / most).clamp(0., 1.);
        let place: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let seen = place.clone();
        let page = cx.entity().downgrade();
        // pale and very dark colours have no hue to choose from by eye: the line shows a strong one
        let shown = move |v: f32| {
            let mut c = parts;
            c[which] = v * most;
            if which == 2 {
                c = [parts[0].clamp(0.5, 0.8), parts[1].max(0.12), c[2]];
            }
            rgb(themes::colour(c[0], c[1], c[2]))
        };
        let track: Vec<Rgba> = (0..=STEPS).map(|i| shown(i as f32 / STEPS as f32)).collect();
        const STEPS: usize = 36;
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(div().w(px(110.)).text_sm().text_color(p.text2).child(t(name).to_string()))
            .child(
                div().id(id).flex_1().h(px(30.)).cursor_pointer().child(
                    canvas(
                        move |b, window, _| {
                            seen.set(b);
                            window.insert_hitbox(b, HitboxBehavior::Normal)
                        },
                        move |b, hitbox, window, _| {
                            let r = px(9.);
                            let mid = b.top() + b.size.height / 2.;
                            let line = Bounds::from_corners(point(b.left(), mid - px(6.)), point(b.right(), mid + px(6.)));
                            let one = line.size.width / STEPS as f32;
                            for i in 0..STEPS {
                                let mut piece = Bounds::new(line.origin + point(one * i as f32, px(0.)), size(one, line.size.height));
                                let mut round = Corners::all(px(0.));
                                if i == 0 {
                                    (round.top_left, round.bottom_left) = (px(6.), px(6.));
                                }
                                if i == STEPS - 1 {
                                    (round.top_right, round.bottom_right) = (px(6.), px(6.));
                                } else {
                                    // no seam between two of them
                                    piece.size.width += px(0.5);
                                }
                                window.paint_quad(fill(piece, linear_gradient(90., linear_color_stop(track[i], 0.), linear_color_stop(track[i + 1], 1.))).corner_radii(round));
                            }
                            // a line as pale as the page still has an edge
                            window.paint_quad(quad(line, px(6.), gpui_kit::transparent_black(), px(1.), p.text.opacity(0.14), BorderStyle::Solid));
                            let x = b.left() + r + (b.size.width - r * 2.) * share;
                            let knob = Bounds::centered_at(point(x, mid), size(r * 2., r * 2.));
                            window.paint_drop_shadows(knob, Corners::all(r), &look::shadow(look::Height::Hint, &p));
                            window.paint_quad(fill(knob, white()).corner_radii(r));
                            window.paint_quad(fill(Bounds::centered_at(point(x, mid), size(r * 1.4, r * 1.4)), shown(share)).corner_radii(r));
                            let apply = {
                                let page = page.clone();
                                move |x: Pixels, window: &mut Window, cx: &mut App| {
                                    let b = place.get();
                                    let v = ((x - b.left() - r) / (b.size.width - r * 2.)).clamp(0., 1.) * most;
                                    let _ = page.update(cx, |page, _| {
                                        page.sliding = Some(id);
                                        let mut m = page.mixing.borrow_mut();
                                        m.parts[which] = v;
                                        let [l, c, h] = m.parts;
                                        m.made = themes::colour(l, c, h);
                                        store::preview_settings(|s| {
                                            if let Some(t) = worn(s) {
                                                *part(t, m.well) = m.made;
                                            }
                                        });
                                    });
                                    apply_theme(Some(window), cx);
                                    crate::ui::app::refresh_all_pages(cx);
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
                                    store::update_settings(|_| {});
                                }
                            });
                        },
                    )
                    .size_full(),
                ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_hue_is_not_forgotten_on_the_way_through_grey() {
        let mut t = OwnTheme { id: "own:1".into(), accent: 0x56c2f5, ..Default::default() };
        let mut m = Mixing { well: 1, ..Default::default() };
        let hue = m.of(&t)[2];
        // the strength is pulled down to nothing
        m.parts[1] = 0.;
        m.made = themes::colour(m.parts[0], 0., hue);
        t.accent = m.made;
        assert_eq!(m.of(&t)[2], hue);
        // another colour from elsewhere is looked at anew
        t.accent = 0xff0000;
        assert!((m.of(&t)[2] - hue).abs() > 0.1);
    }
}
