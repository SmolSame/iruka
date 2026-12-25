//! The film's light on the page around it (ambient mode). A few times a second the small
//! sample of the picture is averaged into a coarse grid; from there the colours run on to
//! the renderer frame by frame, which draws them without the page being laid out again.
use gpui_kit::gpui::film_light::{self, COLUMNS, DARK, Grid, ROWS};
use std::time::Instant;

pub struct Glow {
    now: Grid,
    to: Grid,
    last: Instant,
    /// black bars in the picture, which give no light
    bars: (f32, f32),
}

impl Default for Glow {
    fn default() -> Self {
        Self { now: DARK, to: DARK, last: Instant::now(), bars: (0., 0.) }
    }
}

impl Glow {
    /// Takes the colours of a picture (BGRA, width, height); None lets the light go out.
    pub fn look(&mut self, picture: Option<(&[u8], u32, u32)>) {
        let Some((data, w, h)) = picture else {
            self.to = DARK;
            return;
        };
        if let Some(bars) = super::aspect::detect_bars(data, w, h) {
            self.bars = bars;
        }
        if let Some(grid) = cells(data, w, h, self.bars) {
            self.to = grid;
        }
    }

    /// Moves the light on and says whether it is still on its way.
    pub fn flow(&mut self, still: bool) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if self.now == self.to {
            return false;
        }
        let share = if still { 1. } else { 1. - (-dt / 0.22).exp() };
        let mut left = 0f32;
        for (now, to) in self.now.iter_mut().zip(&self.to) {
            for c in 0..3 {
                now[c] += (to[c] - now[c]) * share;
                left = left.max((to[c] - now[c]).abs());
            }
        }
        if left < 0.002 {
            self.now = self.to;
        }
        film_light::set(&self.now);
        self.now != self.to
    }
}

/// The mean colour of each cell, without the bars at the sides and ends.
fn cells(data: &[u8], w: u32, h: u32, bars: (f32, f32)) -> Option<Grid> {
    let (w, h) = (w as usize, h as usize);
    if w < 48 || h < 32 || data.len() < w * h * 4 {
        return None;
    }
    let (x0, y0) = ((w as f32 * bars.0).ceil(), (h as f32 * bars.1).ceil());
    let (cw, ch) = ((w as f32 - 2. * x0) / COLUMNS as f32, (h as f32 - 2. * y0) / ROWS as f32);
    let mut grid = DARK;
    // eight by eight looks into each cell
    const LOOKS: usize = 8;
    for (i, cell) in grid.iter_mut().enumerate() {
        let (cx, cy) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
        for k in 0..LOOKS * LOOKS {
            let x = x0 + cw * (cx + ((k % LOOKS) as f32 + 0.5) / LOOKS as f32);
            let y = y0 + ch * (cy + ((k / LOOKS) as f32 + 0.5) / LOOKS as f32);
            let at = ((y as usize).min(h - 1) * w + (x as usize).min(w - 1)) * 4;
            for c in 0..3 {
                cell[c] += (data[at + 2 - c] as f32 / 255.).powi(2) / (LOOKS * LOOKS) as f32;
            }
        }
    }
    Some(grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(colour: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..90 * 160).flat_map(|i| { let [r, g, b] = colour(i % 160, i / 160); [b, g, r, 255] }).collect()
    }

    #[test]
    fn each_side_has_the_colour_next_to_it() {
        let data = picture(|x, _| if x < 80 { [255, 0, 0] } else { [0, 0, 255] });
        let g = cells(&data, 160, 90, (0., 0.)).unwrap();
        assert_eq!((g[0], g[COLUMNS - 1]), ([1., 0., 0., 0.], [0., 0., 1., 0.]));
    }

    #[test]
    fn bars_give_no_shade() {
        let mut glow = Glow::default();
        glow.look(Some((&picture(|_, y| if (12..78).contains(&y) { [0, 255, 0] } else { [0; 3] }), 160, 90)));
        assert!(glow.to.iter().all(|c| c[1] > 0.99));
    }

    #[test]
    fn the_light_arrives_and_rests() {
        let mut glow = Glow::default();
        glow.look(Some((&picture(|_, _| [255; 3]), 160, 90)));
        assert!(!glow.flow(true));
        assert_eq!(glow.now, glow.to);
        assert!(!glow.flow(false));
    }
}
