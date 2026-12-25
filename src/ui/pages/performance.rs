//! Settings → Performance: how much of the machine Iruka may use, in one press or by hand.
use super::settings::*;
use crate::i18n::{t, tf};
use crate::store::{self, Settings};
use crate::ui::look;
use crate::ui::*;

/// Everything that costs memory, processor or graphics.
#[derive(Clone, PartialEq, Debug)]
struct Costs {
    glass: bool,
    /// the window lets nothing of the desktop through
    solid: bool,
    motion: &'static str,
    water_bar: bool,
    ambient: bool,
    previews: bool,
    buffer: &'static str,
    thumbs: &'static str,
}

struct Level {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    about: &'static str,
    costs: Costs,
}

const LEVELS: [Level; 3] = [
    Level {
        id: "level-full",
        name: "Everything",
        icon: "sparkles",
        about: "Glass, motion, ambient light, previews and the sharpest thumbnails",
        costs: Costs { glass: true, solid: false, motion: "full", water_bar: true, ambient: true, previews: true, buffer: "long", thumbs: "sharp" },
    },
    Level {
        id: "level-balanced",
        name: "Balanced",
        icon: "gauge",
        about: "Looks the same. Smaller thumbnails, a shorter buffer and no previews on hover",
        costs: Costs { glass: true, solid: false, motion: "full", water_bar: true, ambient: true, previews: false, buffer: "medium", thumbs: "medium" },
    },
    Level {
        id: "level-light",
        name: "Lightest",
        icon: "feather",
        about: "No glass, motion or glow, small thumbnails and a short buffer. For weak machines and batteries",
        costs: Costs { glass: false, solid: true, motion: "off", water_bar: false, ambient: false, previews: false, buffer: "short", thumbs: "small" },
    },
];

impl Costs {
    fn apply(&self, s: &mut Settings) {
        s.glass = self.glass;
        if self.solid {
            s.window_clear = 0.;
        }
        s.motion = self.motion.into();
        s.water_bar = self.water_bar;
        s.ambient_mode = self.ambient;
        s.hover_preview = self.previews;
        s.buffer = self.buffer.into();
        s.thumbs = self.thumbs.into();
    }

    /// Whether these are the settings already.
    fn hold(&self, s: &Settings) -> bool {
        s.glass == self.glass
            && (!self.solid || s.window_clear == 0.)
            && s.motion == self.motion
            && s.water_bar == self.water_bar
            && s.ambient_mode == self.ambient
            && s.hover_preview == self.previews
            && s.buffer == self.buffer
            && s.thumbs == self.thumbs
    }
}

/// What the system says Iruka holds, in MB.
#[cfg(target_os = "linux")]
fn memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb: u64 = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb / 1024)
}

#[cfg(not(target_os = "linux"))]
fn memory() -> Option<u64> {
    None
}

fn level_card(level: &'static Level, active: bool, cx: &App) -> impl IntoElement + use<> {
    let p = pal(cx);
    div()
        .id(level.id)
        .flex_1()
        .min_w(px(200.))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(look::corner(18.))
        .bg(look::slab(&p))
        .border_2()
        .border_color(if active { p.accent } else { p.accent.opacity(0.) })
        .cursor_pointer()
        .hover(move |d| d.border_color(if active { p.accent } else { p.text3.opacity(0.6) }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(level.icon).text_color(if active { p.accent } else { p.text2 }))
                .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(t(level.name)))
                .when(active, |d| d.child(icon("check").size_4().text_color(p.accent))),
        )
        .child(div().text_xs().text_color(p.text2).child(t(level.about)))
        .on_click(move |_, window, cx| {
            store::update_settings(|s| level.costs.apply(s));
            after_change("level", window, cx);
        })
}

impl SettingsPage {
    pub(super) fn performance(&self, cx: &mut Context<Self>) -> Div {
        let p = pal(cx);
        let s = store::settings_snapshot();
        let searching = searching();
        let by_hand = card(cx)
            .child(row(
                "Video buffer",
                "How much film is fetched ahead and kept in memory. Longer rides out a bad connection better",
                segmented("buffer", &[("short".to_string(), "Short"), ("medium".to_string(), "Medium"), ("long".to_string(), "Long")], s.buffer.clone(), |s, v| s.buffer = v, cx),
                cx,
            ))
            .child(row(
                "Thumbnails",
                "Smaller ones take less memory. Applies to pictures loaded from now on",
                segmented("thumbs", &[("small".to_string(), "Small"), ("medium".to_string(), "Medium"), ("sharp".to_string(), "Sharp")], s.thumbs.clone(), |s, v| s.thumbs = v, cx),
                cx,
            ))
            // these have a place of their own too, where the search finds them
            .when(!searching, |d| {
                d.when(gpui_kit::gpui::draws_glass(), |d| d.child(row("Liquid glass", "", switch("level-glass", s.glass, |s, v| s.glass = v, cx), cx)))
                    .child(row("Motion", "", segmented("level-motion", &[("full".to_string(), "Full"), ("calm".to_string(), "Calm"), ("off".to_string(), "Off")], s.motion.clone(), |s, v| s.motion = v, cx), cx))
                    .when(crate::ui::look::FILM_LIGHT, |d| d.child(row("Ambient mode", "", switch("level-ambient", s.ambient_mode, |s, v| s.ambient_mode = v, cx), cx)))
                    .child(row("Water seek bar", "", switch("level-water", s.water_bar, |s, v| s.water_bar = v, cx), cx))
                    .child(row("Play videos on hover", "", switch("level-hover", s.hover_preview, |s, v| s.hover_preview = v, cx), cx))
            });
        let now = memory().filter(|_| !searching);
        if now.is_some() {
            // read again for as long as this page is the one being drawn
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                let _ = this.update(cx, |this, cx| {
                    if this.shows_performance() {
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(!searching, |d| d.child(div().flex().flex_wrap().gap_3().children(LEVELS.iter().map(|l| level_card(l, l.costs.hold(&s), cx)))))
            .child(by_hand)
            .when_some(now, |d, mb| d.child(div().px_1().text_xs().text_color(p.text2).child(tf!("Iruka is using {0} MB of memory right now", mb))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn each_level_is_recognised_and_only_that_one() {
        for level in &LEVELS {
            let mut s = Settings { window_clear: 20., ..Settings::default() };
            level.costs.apply(&mut s);
            let held: Vec<_> = LEVELS.iter().filter(|l| l.costs.hold(&s)).map(|l| l.id).collect();
            assert_eq!(held, [level.id]);
        }
    }

    #[::core::prelude::v1::test]
    fn a_change_by_hand_leaves_every_level() {
        let mut s = Settings::default();
        LEVELS[2].costs.apply(&mut s);
        s.glass = true;
        assert!(!LEVELS.iter().any(|l| l.costs.hold(&s)));
    }

    #[::core::prelude::v1::test]
    fn levels_leave_the_theme_and_the_glass_as_chosen() {
        let mut s = Settings { theme: "nord".into(), glass_clear: 33., ..Settings::default() };
        LEVELS[2].costs.apply(&mut s);
        LEVELS[0].costs.apply(&mut s);
        assert_eq!((s.theme.as_str(), s.glass_clear, s.glass), ("nord", 33., true));
    }
}
