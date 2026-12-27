//! The accent colour of the video that is open: the liveliest one of its thumbnail. One for
//! the whole video, so nothing flickers while it plays and playing costs nothing more.
use super::{Pal, apply_theme, blocking, look, pal, themes};
use crate::player::controller::Player;
use gpui_kit::*;

#[derive(Default)]
struct FilmColour {
    /// the video it belongs to
    video: Option<String>,
    colour: Option<u32>,
}
impl Global for FilmColour {}

pub fn current(cx: &App) -> Option<u32> {
    cx.try_global::<FilmColour>()?.colour
}

/// Looks at the video that is open now, when it is another one than before.
pub fn follow(player: &Entity<Player>, cx: &mut App) {
    let on = crate::store::settings_snapshot().film_colours;
    let video = player.read(cx).video.as_ref().map(|v| v.id.clone()).filter(|_| on);
    if cx.try_global::<FilmColour>().map_or(video.is_none(), |f| f.video == video) {
        return;
    }
    cx.default_global::<FilmColour>().video = video.clone();
    let Some(id) = video else {
        show(None, cx);
        return;
    };
    cx.spawn(async move |cx| {
        let url = format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
        let colour = blocking(move || {
            let picture = image::load_from_memory(&crate::api::http::get_bytes(&url, &[]).ok()?).ok()?.to_rgb8();
            liveliest(picture.pixels().map(|p| p.0))
        })
        .await;
        cx.update(|cx| {
            // another one may be open by now
            if cx.default_global::<FilmColour>().video.as_ref() == Some(&id) {
                show(colour, cx);
            }
        });
    })
    .detach();
}

fn show(colour: Option<u32>, cx: &mut App) {
    if std::mem::replace(&mut cx.default_global::<FilmColour>().colour, colour) == colour {
        return;
    }
    // later: this may be in the middle of an update of the window it needs
    cx.defer(|cx| {
        let before = pal(cx);
        let Some(main) = super::pip::main_window(cx) else { return };
        let _ = main.update(cx, |_, window, cx| apply_theme(Some(window), cx));
        look::blend_from(before, cx);
        super::app::refresh_all_pages(cx);
    });
}

fn liveliest(pixels: impl Iterator<Item = [u8; 3]>) -> Option<u32> {
    let mut hues = Hues::default();
    hues.look(pixels);
    hues.liveliest()
}

const HUES: usize = 36;

/// How much there is of each hue, where a strong colour counts for more than a pale one.
pub struct Hues {
    /// weight, and the sum of saturation
    of: [(f32, f32); HUES],
    all: f32,
    strong: f32,
}

impl Default for Hues {
    fn default() -> Self {
        Self { of: [(0., 0.); HUES], all: 0., strong: 0. }
    }
}

impl Hues {
    /// Leaves `share` of what was seen before.
    pub fn fade(&mut self, share: f32) {
        self.of.iter_mut().for_each(|h| *h = (h.0 * share, h.1 * share));
        self.all *= share;
        self.strong *= share;
    }

    pub fn look(&mut self, pixels: impl Iterator<Item = [u8; 3]>) {
        for [r, g, b] in pixels {
            self.all += 1.;
            let c = Hsla::from(rgb((r as u32) << 16 | (g as u32) << 8 | b as u32));
            // how far it is from grey, which "saturation" says nothing about near black and white
            let chroma = c.s * (1. - (2. * c.l - 1.).abs());
            if chroma < 0.18 {
                continue;
            }
            self.strong += 1.;
            let hue = &mut self.of[((c.h * HUES as f32) as usize).min(HUES - 1)];
            // skin, wood and sand are in every picture and are not what it looks like
            let plain = (0.02..0.12).contains(&c.h) && c.s < 0.65;
            let weight = chroma * chroma * if plain { 0.35 } else { 1. };
            hue.0 += weight;
            hue.1 += weight * c.s;
        }
    }

    /// The colour there is most of. None for a picture that is as good as grey.
    pub fn liveliest(&self) -> Option<u32> {
        if self.all < 0.5 || self.strong < self.all * 0.03 {
            return None;
        }
        let hues = &self.of;
        let near = |i: usize| [hues[(i + HUES - 1) % HUES], hues[i], hues[(i + 1) % HUES]];
        let best = (0..HUES).max_by(|a, b| {
            let sum = |i: usize| near(i).iter().map(|h| h.0).sum::<f32>();
            sum(*a).total_cmp(&sum(*b))
        })?;
        let around = near(best);
        let weight: f32 = around.iter().map(|h| h.0).sum();
        // the middle of the three, as far as each one pulls it
        let h = (best as f32 + 0.5 + (around[2].0 - around[0].0) / weight) / HUES as f32;
        let s = (around.iter().map(|h| h.1).sum::<f32>() / weight).clamp(0.45, 0.85);
        let c = Rgba::from(hsla(h.rem_euclid(1.), s, 0.55, 1.));
        let byte = |v: f32| (v * 255.).round() as u32;
        Some(byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b))
    }
}

fn luminance(c: Hsla) -> f32 {
    let c = Rgba::from(c);
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The colour, as light or dark as it takes to stand out from `bg` by `least`.
pub fn readable(colour: u32, dark: bool, bg: Hsla, least: f32) -> Hsla {
    let mut c = Hsla::from(rgb(colour));
    c.l = if dark { 0.62 } else { 0.5 };
    while contrast(c, bg) < least && c.l > 0.12 && c.l < 0.92 {
        c.l += if dark { 0.02 } else { -0.02 };
    }
    c
}

/// Puts the colour in place of the theme's own, as light or dark as this page needs it to
/// be read.
pub fn wear(colour: u32, p: &mut Pal) {
    let c = readable(colour, p.dark, p.bg, 4.5);
    let byte = |v: f32| (v * 255.).round() as u32;
    let flat = Rgba::from(c);
    p.accent = c;
    p.on_accent = themes::ink_on(byte(flat.r) << 16 | byte(flat.g) << 8 | byte(flat.b));
    p.link = c;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue(c: u32) -> f32 {
        Hsla::from(rgb(c)).h * 360.
    }

    #[::core::prelude::v1::test]
    fn a_strong_colour_wins_over_grey_and_skin() {
        let scene = std::iter::repeat_n([120, 120, 124], 700).chain(std::iter::repeat_n([214, 170, 140], 220)).chain(std::iter::repeat_n([20, 90, 220], 80));
        let c = liveliest(scene).unwrap();
        assert!((200. ..240.).contains(&hue(c)), "{c:06x}");
        // red lies on both sides of the wheel's seam
        let red = std::iter::repeat_n([220, 20, 30], 50).chain(std::iter::repeat_n([220, 30, 20], 50));
        let h = hue(liveliest(red).unwrap());
        assert!(!(12. ..348.).contains(&h), "{h}");
    }

    #[::core::prelude::v1::test]
    fn a_grey_film_leaves_the_theme_alone() {
        assert_eq!(liveliest((0..=255).map(|v| [v, v, v])), None);
        assert_eq!(liveliest(std::iter::empty()), None);
    }

    #[::core::prelude::v1::test]
    fn it_can_be_read_on_every_theme() {
        for dark in [true, false] {
            for colour in [0xffee00, 0x2233ff, 0xff2030, 0x30ff60, 0xff66cc, 0x00e5ff] {
                let mut p = Pal::new(dark, 0xff0000);
                wear(colour, &mut p);
                assert!(contrast(p.accent, p.bg) >= 4.5 && contrast(p.on_accent, p.accent) >= 3., "{colour:06x} dark {dark}");
            }
        }
    }
}
