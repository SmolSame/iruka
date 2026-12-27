//! The seek bar's colour, taken from the scene that plays. The same small sample of the picture
//! the film's light comes from says which colour a scene has; the bar goes over to it slowly,
//! and is only painted when it is painted anyway.
use crate::ui::film_colour::{Hues, readable};
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// What stays of the hues at each look: about a second of film decides, so one that flickers
/// or a short cut does not pull the bar back and forth.
const STAYS: f32 = 0.8;
/// Pixels looked at, at most.
const LOOKS: usize = 4000;
/// Seconds in which the bar goes most of the way to another colour.
const SLOW: f32 = 0.9;

/// The colour of the scene.
#[derive(Default)]
pub struct Tint {
    hues: Hues,
    pub colour: Option<u32>,
}

impl Tint {
    /// Takes the colours of a picture (BGRA, width, height).
    pub fn look(&mut self, picture: Option<(&[u8], u32, u32)>) {
        let Some((data, w, h)) = picture else { return };
        let (w, h) = (w as usize, h as usize);
        if w == 0 || data.len() < w * h * 4 {
            return;
        }
        // odd, so the looks don't stand in columns
        let step = (w * h / LOOKS).max(1) | 1;
        self.hues.fade(STAYS);
        self.hues.look(data[..w * h * 4].chunks_exact(4).step_by(step).map(|p| [p[2], p[1], p[0]]));
        self.colour = self.hues.liveliest();
    }
}

/// The bar's colour on its way, and what it is seen on.
pub struct Shade {
    pub now: Rc<Cell<Hsla>>,
    own: Cell<Hsla>,
    dark: Cell<bool>,
    bg: Cell<Hsla>,
    last: Cell<Option<Instant>>,
}

impl Default for Shade {
    fn default() -> Self {
        Self { now: Rc::new(Cell::new(black())), own: Cell::new(black()), dark: Cell::new(true), bg: Cell::new(black()), last: Cell::new(None) }
    }
}

impl Shade {
    /// The bar is about to be drawn: `own` is its colour without a film's, `bg` is behind it.
    pub fn stand(&self, own: Hsla, dark: bool, bg: Hsla) {
        let other = self.own.replace(own) != own;
        self.dark.set(dark);
        self.bg.set(bg);
        if self.last.get().is_none() || other {
            // the first time, or another theme
            self.now.set(own);
        }
    }

    /// Goes on towards the scene's colour, or back to the bar's own.
    pub fn flow(&self, scene: Option<u32>) {
        let now = Instant::now();
        let dt = self.last.replace(Some(now)).map_or(0., |l| (now - l).as_secs_f32().min(0.1));
        let to = scene.map_or(self.own.get(), |c| readable(c, self.dark.get(), self.bg.get(), 3.));
        self.now.set(towards(self.now.get(), to, 1. - (-dt / SLOW).exp()));
    }
}

/// Straight from one to the other, not around the wheel of hues through colours neither has.
fn towards(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let near = [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a].iter().all(|d| d.abs() < 0.004);
    if near {
        return to;
    }
    let mix = |a: f32, b: f32| a + (b - a) * share;
    Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(rgb: [u8; 3]) -> Vec<u8> {
        (0..160 * 90).flat_map(|_| [rgb[2], rgb[1], rgb[0], 255]).collect()
    }

    fn hue(t: &Tint) -> f32 {
        Hsla::from(rgb(t.colour.unwrap())).h * 360.
    }

    #[::core::prelude::v1::test]
    fn a_scene_takes_over_and_a_single_picture_does_not() {
        let (sea, fire) = (picture([20, 90, 220]), picture([230, 60, 20]));
        let mut t = Tint::default();
        (0..8).for_each(|_| t.look(Some((&sea, 160, 90))));
        assert!((200. ..240.).contains(&hue(&t)));
        t.look(Some((&fire, 160, 90)));
        assert!((200. ..240.).contains(&hue(&t)), "one picture is no scene");
        (0..8).for_each(|_| t.look(Some((&fire, 160, 90))));
        assert!(hue(&t) < 40.);
    }

    #[::core::prelude::v1::test]
    fn a_grey_scene_gives_the_bar_its_own_colour_back() {
        let mut t = Tint::default();
        t.look(Some((&picture([20, 90, 220]), 160, 90)));
        assert!(t.colour.is_some());
        (0..30).for_each(|_| t.look(Some((&picture([90, 90, 90]), 160, 90))));
        assert_eq!(t.colour, None);
        // a picture that is not all there is no reason to panic
        t.look(Some((&[0; 16], 160, 90)));
        t.look(None);
    }

    #[::core::prelude::v1::test]
    fn it_goes_over_slowly_and_arrives() {
        let (red, blue) = (Hsla::from(rgb(0xff0000)), Hsla::from(rgb(0x0000ff)));
        let first = Rgba::from(towards(red, blue, 0.02));
        assert!(first.r > 0.95 && first.b < 0.05);
        let mut c = red;
        (0..600).for_each(|_| c = towards(c, blue, 0.02));
        assert_eq!(c, blue);
    }
}
