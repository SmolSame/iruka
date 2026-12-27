//! Iruka's seek bar: the line is the surface of water. Something swims just under it
//! at the playhead: it swells the line where it is, pushes water up in front when the
//! position jumps and leaves a trough behind; ripples, the echo off both ends and the
//! calming down all come out of one wave equation, none of it is a canned animation.
//!
//! The simulation runs in fixed steps, some 0.05 ms for a frame, and only while the
//! line is on screen. Under a paused video it comes to rest and nothing is redrawn.
use gpui_kit::*;
use std::time::Instant;

/// Pixels between two points of the water.
const DX: f32 = 4.0;
/// Seconds a step of the simulation takes.
const H: f32 = 1.0 / 240.0;
/// Height of the whole band, and where the still surface lies in it.
pub(crate) const BAND: f32 = 46.0;
pub(crate) const LEVEL: f32 = 21.0;

/// A damped spring: a value on its way to another.
#[derive(Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    fn step(&mut self, to: f32, stiffness: f32, damping: f32) {
        self.speed += (stiffness * stiffness * (to - self.at) - 2.0 * damping * stiffness * self.speed) * H;
        self.at += self.speed * H;
    }

    fn rest(&mut self, to: f32) {
        *self = Self { at: to, speed: 0.0 };
    }

    fn resting(&self, to: f32) -> bool {
        (self.at - to).abs() < 0.01 && self.speed.abs() < 0.05
    }
}

/// What the player and the pointer do right now.
#[derive(Clone, Copy, Default)]
pub(crate) struct Input {
    /// the position, 0 to 1
    pub frac: f32,
    /// the pointer over the line, 0 to 1
    pub hover: Option<f32>,
    /// the button is held on the line
    pub down: bool,
    pub playing: bool,
    /// off draws the same line without any water in it
    pub waves: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Motion {
    /// nothing moves: no redraw needed
    Still,
    /// the slow swell of a playing video
    Calm,
    /// a jump sent waves along the line; nothing but the line itself moves
    Waves,
    /// follows the pointer, with what belongs to it, or the play button turns
    Lively,
}

pub(crate) struct Sea {
    width: f32,
    y: Vec<f32>,
    v: Vec<f32>,
    /// the swimmer, in pixels along the line
    head: Spring,
    to: f32,
    press: Spring,
    near: Spring,
    /// the play button: 0 shows "pause", 1 "play"
    glyph: Spring,
    /// where the pointer is, how much the line answers to it, how much it plays
    pointer: f32,
    hot: f32,
    run: f32,
    clock: f32,
    left_over: f32,
    /// where the button went down; a drag starts a few pixels from there
    pressed_at: Option<f32>,
    dragging: bool,
    input: Input,
    seen: Instant,
    /// a redraw is already on its way
    pub ticking: bool,
}

impl Sea {
    pub fn new() -> Self {
        Self {
            width: 0.0,
            y: Vec::new(),
            v: Vec::new(),
            head: Spring::default(),
            to: 0.0,
            press: Spring::default(),
            near: Spring::default(),
            glyph: Spring::default(),
            pointer: 0.0,
            hot: 0.0,
            run: 0.0,
            clock: 0.0,
            left_over: 0.0,
            pressed_at: None,
            dragging: false,
            input: Input::default(),
            seen: Instant::now(),
            ticking: false,
        }
    }

    /// Whether the water is as wide as the line; the next `observe` sees to it.
    pub fn fits(&self, width: Pixels) -> bool {
        (f32::from(width) - self.width).abs() <= 0.5
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    /// Since the last `observe`.
    pub fn idle_for(&self) -> std::time::Duration {
        self.seen.elapsed()
    }

    /// The pointer's mark on the line (0 to 1) and how visible it is.
    pub fn pointer(&self) -> (f32, f32) {
        (if self.width > 0.0 { (self.pointer / self.width).clamp(0.0, 1.0) } else { 0.0 }, self.hot)
    }

    /// Moves on to now; called on every render. A line that isn't shown just takes over
    /// the position, so it never swims after a video that went on without it.
    pub fn observe(&mut self, input: Input, width: f32, shown: bool) {
        let now = Instant::now();
        let dt = now.saturating_duration_since(self.seen).as_secs_f32();
        self.seen = now;
        self.advance(dt, input, width, shown);
    }

    fn advance(&mut self, dt: f32, input: Input, width: f32, shown: bool) {
        let resized = (width - self.width).abs() > 0.5;
        if resized {
            self.width = width.max(0.0);
            let n = if self.width > 0.0 { (self.width / DX).ceil() as usize + 1 } else { 0 };
            self.y = vec![0.0; n];
            self.v = vec![0.0; n];
        }
        self.to = input.frac.clamp(0.0, 1.0) * self.width;
        let pointer = input.hover.map(|h| h.clamp(0.0, 1.0) * self.width);
        match (input.down, self.pressed_at) {
            (true, None) => self.pressed_at = Some(self.to),
            (true, Some(at)) => self.dragging |= (self.to - at).abs() > 4.0,
            (false, _) => (self.pressed_at, self.dragging) = (None, false),
        }
        if let Some(x) = pointer.filter(|_| self.input.hover.is_none() && self.hot < 0.05) {
            self.pointer = x;
        }
        self.input = input;
        if resized || !shown || !input.waves || self.y.len() < 3 {
            self.y.fill(0.0);
            self.v.fill(0.0);
            self.head.rest(self.to);
            self.press.rest(0.0);
            self.near.rest(0.0);
            self.glyph.rest(if input.playing { 0.0 } else { 1.0 });
            self.run = if input.playing && input.waves { 1.0 } else { 0.0 };
            self.hot = if pointer.is_some() { 1.0 } else { 0.0 };
            self.pointer = pointer.unwrap_or(self.pointer);
            self.left_over = 0.0;
            return;
        }
        // a stalled frame doesn't have to be caught up with
        self.left_over = (self.left_over + dt).min(0.05);
        while self.left_over >= H {
            self.step(pointer);
            self.left_over -= H;
        }
    }

    fn step(&mut self, pointer: Option<f32>) {
        // the head is a spring too, so a second seek in mid-flight just bends its way
        let (stiffness, damping) = if self.dragging { (34.0, 0.95) } else { (13.5, 0.76) };
        self.head.step(self.to, stiffness, damping);
        let down = self.input.down;
        let near = down || pointer.is_some_and(|x| (x - self.head.at).abs() < 46.0);
        self.press.step(if down { 1.0 } else { 0.0 }, if down { 30.0 } else { 17.0 }, if down { 0.9 } else { 0.42 });
        self.glyph.step(if self.input.playing { 0.0 } else { 1.0 }, 24.0, 0.68);
        self.near.step(if near { 1.0 } else { 0.0 }, 20.0, 0.72);
        self.hot += (if pointer.is_some() { 1.0 } else { 0.0 } - self.hot) * H * 11.0;
        self.run += (if self.input.playing { 1.0 } else { 0.0 } - self.run) * H * 5.0;
        if let Some(x) = pointer {
            self.pointer += (x - self.pointer) * H * 34.0;
        }
        self.clock += H * (0.25 + 0.75 * self.run);

        const PULL: f32 = (560.0 / DX) * (560.0 / DX);
        let n = self.y.len();
        for (v, y) in self.v[1..n - 1].iter_mut().zip(self.y.windows(3)) {
            *v += (PULL * (y[0] + y[2] - 2.0 * y[1]) - 90.0 * y[1] - (3.4 + v.abs() * 0.004) * *v) * H;
        }
        // pushed up in front of the head and pulled down behind it, by its speed
        let speed = self.head.speed.clamp(-2600.0, 2600.0);
        let reach = 15.0 + speed.abs() * 0.006;
        let first = (((self.head.at - reach * 4.0) / DX).max(1.0)) as usize;
        let last = ((self.head.at + reach * 4.0) / DX).ceil().clamp(0.0, (n - 2) as f32) as usize;
        for i in first..=last {
            let d = (i as f32 * DX - self.head.at) / reach;
            let g = (-d * d).exp();
            self.v[i] += (-speed * 15.0 * d * g + if down { 2600.0 * g * self.press.at } else { 0.0 }) * H;
        }
        for (y, v) in self.y[1..n - 1].iter_mut().zip(&self.v[1..n - 1]) {
            *y += v * H;
        }
    }

    pub fn motion(&self) -> Motion {
        if !self.input.waves || self.width <= 0.0 {
            return Motion::Still;
        }
        let hover = self.input.hover.map(|h| h * self.width);
        let hot = if hover.is_some() { 1.0 } else { 0.0 };
        let top = |s: &[f32]| s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let (height, speed) = (top(&self.y), top(&self.v));
        let answering = (self.hot - hot).abs() > 0.02 || hover.is_some_and(|x| (x - self.pointer).abs() > 0.4);
        let turning = !self.glyph.resting(if self.input.playing { 0.0 } else { 1.0 });
        if self.input.down || answering || turning {
            return Motion::Lively;
        }
        if (self.to - self.head.at).abs() > 6.0 || self.head.speed.abs() > 60.0 || height > 0.5 || speed > 30.0 {
            return Motion::Waves;
        }
        let settled = height < 0.05 && speed < 2.0 && self.run < 0.01 && (self.to - self.head.at).abs() < 0.2 && self.press.resting(0.0);
        if settled { Motion::Still } else { Motion::Calm }
    }

    fn surface(&self, x: f32) -> f32 {
        let f = (x / DX).clamp(0.0, self.y.len() as f32 - 1.001);
        let (i, k) = (f as usize, f.fract());
        self.y[i] * (1.0 - k) + self.y[i + 1] * k
    }

    /// The line's middle at `x`, half its thickness, and how much of that is the swimmer.
    fn line(&self, x: f32, body: &Body, heat: &[(f32, f32)]) -> (f32, f32, f32) {
        let w = self.width;
        let p = self.head.at;
        let d = x - p;
        let side = if d * body.dir > 0.0 { body.front } else { body.back };
        let e2 = (d / side).powi(2);
        let swell = body.tall * (1.0 - e2).max(0.0).sqrt().max(0.62 * (-e2 * 0.62).exp() * if d > 0.0 { body.skirt } else { 1.0 });
        // the played part breathes a little; flat at the start and under the head
        let calm = (x / 70.0).min((p - x) / 60.0).clamp(0.0, 1.0);
        let calm = (x * 0.105 - self.clock * 4.4).sin() * 1.55 * self.run * calm * calm * (3.0 - 2.0 * calm) * (1.0 - 0.6 * self.hot);
        let ends = (x.min(w - x) / 1.6 + 0.02).clamp(0.0, 1.0).sqrt();
        let mark = 1.5 * self.hot * (-((x - self.pointer) / 11.0).powi(2)).exp();
        let half = (1.5 + 0.35 * self.hot + swell + heat_at(heat, x / w) * 3.2 * self.hot + mark) * ends;
        (12.0 * (self.surface(x) / 12.0).tanh() + calm, half, swell * ends)
    }

    fn body(&self) -> Body {
        let speed = self.head.speed.abs();
        let round = 5.4 + 2.4 * self.near.at + 1.5 * self.press.at;
        Body {
            dir: if self.head.speed < 0.0 { -1.0 } else { 1.0 },
            // round at rest, long and flat at speed
            tall: (3.6 + 2.6 * self.near.at - 1.2 * self.press.at) / (1.0 + speed * 0.0013),
            front: round * (1.0 + speed * 0.0009),
            back: round * (1.0 + speed * 0.0052),
            skirt: (speed / 700.0).min(1.0).powi(2),
        }
    }

    /// Everything about the line but its colours, so painting needs no more than this.
    pub fn paint(&self, look: &Look, origin: Point<Pixels>, window: &mut Window) {
        let w = self.width;
        if self.y.len() < 3 {
            return;
        }
        let body = self.body();
        let p = self.head.at;
        // the water, and the played part with the swimmer. Its front is round whatever the
        // line does there; at speed it stretches into the water ahead instead
        let (line, head): (Vec<Column>, Vec<Column>) = columns(w, p)
            .into_iter()
            .map(|x| {
                let (y, half, swell) = self.line(x, &body, &look.heat);
                let ahead = ((x - p) / body.front).max(0.0);
                let round = (1.0 - ahead * ahead).max(0.0).sqrt();
                let y = y + LEVEL;
                (Column { x, y, half: half - swell * (1.0 - body.skirt) }, Column { x, y, half: half * (round + (1.0 - round) * body.skirt) })
            })
            .unzip();
        let speed = self.head.speed.abs();
        // the accent ends right past the swell; at speed it runs out into the water ahead
        let cut = p + body.front + 0.1 + 1.4 * body.skirt;
        let fade = p + body.front + 0.5 + (3.5 + speed * 0.012) * body.skirt;
        let (cut, fade) = if fade - cut < 1.0 { ((cut + fade) / 2.0, (cut + fade) / 2.0) } else { (cut, fade) };
        let (cut, fade) = (cut.clamp(0.0, w), fade.clamp(0.0, w));
        // pieces meet on whole device pixels, or a faint seam would show between them
        let scale = window.scale_factor();
        let snap = |x: f32| ((f32::from(origin.x) + x) * scale).round() / scale - f32::from(origin.x);
        let (cut, fade) = if fade > cut { (snap(cut), snap(fade)) } else { (cut, fade) };
        let ink = |a: f32| look.ink.opacity(a);
        let accent = look.accent.get();

        // the water ahead begins under the round front, not beside it
        let ahead = if fade > cut { fade } else { p.clamp(0.0, w) };
        let mut pieces = Vec::new();
        if fade > cut {
            pieces.push(Piece { from: cut, to: fade, left: accent, right: ink(0.24) });
        }
        let mut stops = vec![ahead, w];
        if self.hot > 0.02 {
            stops.push(self.pointer);
        }
        stops.extend(look.loaded.iter().flat_map(|&(a, b)| [a * w, b * w]));
        stops.retain(|x| (ahead..=w).contains(x));
        stops.iter_mut().filter(|x| **x > ahead && **x < w).for_each(|x| *x = snap(*x));
        stops.sort_by(f32::total_cmp);
        for pair in stops.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let mid = (from + to) / 2.0;
            let loaded = look.loaded.iter().any(|&(a, b)| (a * w..b * w).contains(&mid));
            let color = ink(0.24 + if loaded { 0.10 } else { 0.0 } + if mid < self.pointer { 0.22 * self.hot } else { 0.0 });
            pieces.push(Piece { from, to, left: color, right: color });
        }
        for &(a, b, color) in &look.marks {
            pieces.push(Piece { from: (a * w).max(ahead), to: b * w, left: color, right: color });
        }
        // the played part comes last, over the water, and what is marked in it on top
        let water = pieces.len();
        pieces.push(Piece { from: 0.0, to: cut, left: accent.opacity(0.62), right: accent });
        for &(a, b, color) in &look.marks {
            let color = color.opacity(0.65);
            pieces.push(Piece { from: a * w, to: (b * w).min(cut), left: color, right: color });
        }
        // chapters are cut apart by small gaps, except where the swimmer is
        let gaps: Vec<f32> = look.chapters.iter().skip(1).map(|c| c.0 * w).filter(|x| *x < p - body.back - 3.0 || *x > p + body.front + 3.0).collect();
        for (i, piece) in pieces.into_iter().enumerate() {
            let line = if i >= water { &head } else { &line };
            let mut from = piece.from;
            for gap in gaps.iter().copied().filter(|g| *g + 1.5 > piece.from && *g - 1.5 < piece.to) {
                strip(line, &piece, from, gap - 1.5, origin, window);
                from = from.max(gap + 1.5);
            }
            strip(line, &piece, from, piece.to, origin, window);
        }
        for &at in &look.points {
            let bounds = Bounds { origin: origin + point(px(at * w - 1.0), px(LEVEL - 6.0)), size: size(px(2.), px(12.)) };
            window.paint_quad(fill(bounds, look.ink).corner_radii(px(1.)));
        }
    }
}

impl Sea {
    /// The play button: the two bars of "pause" fold into a triangle and back.
    pub fn paint_play(&self, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
        const PAUSE: [[(f32, f32); 4]; 2] = [[(7.0, 5.5), (10.5, 5.5), (10.5, 18.5), (7.0, 18.5)], [(13.5, 5.5), (17.0, 5.5), (17.0, 18.5), (13.5, 18.5)]];
        const PLAY: [[(f32, f32); 4]; 2] = [[(7.5, 5.0), (13.0, 8.6), (13.0, 15.4), (7.5, 19.0)], [(12.9, 8.5), (18.5, 12.0), (18.5, 12.0), (12.9, 15.5)]];
        let unit = f32::from(bounds.size.width) / 24.0;
        let k = self.glyph.at.clamp(-0.2, 1.2);
        // one path for both halves, so there is no seam where they meet
        let mut path = PathBuilder::fill();
        for (from, to) in PAUSE.iter().zip(&PLAY) {
            for (i, (a, b)) in from.iter().zip(to).enumerate() {
                let at = bounds.origin + point(px((a.0 + (b.0 - a.0) * k) * unit), px((a.1 + (b.1 - a.1) * k) * unit));
                if i == 0 { path.move_to(at) } else { path.line_to(at) }
            }
            path.close();
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

/// The swell over the swimmer.
struct Body {
    dir: f32,
    tall: f32,
    front: f32,
    back: f32,
    skirt: f32,
}

/// What the line shows besides the water. Positions are 0 to 1.
pub(crate) struct Look {
    /// the played part; it may change while nothing else does
    pub accent: std::rc::Rc<std::cell::Cell<Hsla>>,
    pub ink: Hsla,
    pub chapters: Vec<(f32, f32)>,
    pub loaded: Vec<(f32, f32)>,
    /// coloured stretches: SponsorBlock, the A-B repeat
    pub marks: Vec<(f32, f32, Hsla)>,
    pub points: Vec<f32>,
    /// the "most replayed" curve: it thickens the line under the pointer
    pub heat: Vec<(f32, f32)>,
}

struct Piece {
    from: f32,
    to: f32,
    left: Hsla,
    right: Hsla,
}

#[derive(Clone, Copy)]
struct Column {
    x: f32,
    y: f32,
    half: f32,
}

fn heat_at(points: &[(f32, f32)], x: f32) -> f32 {
    let i = points.partition_point(|p| p.0 < x);
    match (i.checked_sub(1).and_then(|i| points.get(i)), points.get(i)) {
        (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0),
        (Some(a), _) | (_, Some(a)) => a.1,
        _ => 0.0,
    }
}

/// Where the line is measured: on the water's own points, close together at the swell
/// and at the rounded ends.
fn columns(w: f32, head: f32) -> Vec<f32> {
    let mut xs = Vec::with_capacity((w / DX) as usize + 80);
    xs.extend([0.0, 0.15, 0.4, 0.8, 1.6].map(|x: f32| x.min(w)));
    xs.extend((1..(w / DX) as usize).map(|i| i as f32 * DX));
    let from = (head - 26.0).max(0.0);
    xs.extend((0..=((head + 26.0).min(w) - from).max(0.0) as usize * 2).map(|i| from + i as f32 * 0.5));
    xs.extend([1.6, 0.8, 0.4, 0.15, 0.0].map(|x: f32| (w - x).max(0.0)));
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| *a - *b < 0.05);
    xs
}

fn between(line: &[Column], x: f32) -> Column {
    let i = line.partition_point(|c| c.x < x).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let k = if b.x > a.x { ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) } else { 0.0 };
    Column { x, y: a.y + (b.y - a.y) * k, half: a.half + (b.half - a.half) * k }
}

/// The columns a line needs to look the same: still water is straight, and a few long
/// pieces do for it.
fn thinned(line: &[Column]) -> Vec<Column> {
    const OFF: f32 = 0.03;
    const LONGEST: f32 = 32.0;
    let mut kept = Vec::with_capacity(line.len() / 2 + 2);
    let Some(&first) = line.first() else { return kept };
    kept.push(first);
    let (mut start, mut last) = (first, first);
    // how steep a straight line from `start` may be to pass by all columns since
    let open = [(f32::MIN, f32::MAX); 2];
    let mut room = open;
    for &c in &line[1..] {
        let far = c.x - start.x;
        let steep = |c: Column, start: Column, off: f32| [(c.y - start.y + off) / (c.x - start.x).max(1e-4), (c.half - start.half + off) / (c.x - start.x).max(1e-4)];
        let fits = steep(c, start, 0.0).iter().zip(&room).all(|(s, r)| (r.0..=r.1).contains(s));
        if last.x > start.x && (far > LONGEST || !fits) {
            kept.push(last);
            (start, room) = (last, open);
        }
        for ((r, low), high) in room.iter_mut().zip(steep(c, start, -OFF)).zip(steep(c, start, OFF)) {
            *r = (r.0.max(low), r.1.min(high));
        }
        last = c;
    }
    kept.push(last);
    kept
}

/// Paints the line from `from` to `to` in the piece's colours.
fn strip(line: &[Column], piece: &Piece, from: f32, to: f32, origin: Point<Pixels>, window: &mut Window) {
    if to - from < 0.05 {
        return;
    }
    // the edge's own soft pixel lies outside of the line
    const SOFT: f32 = 0.75;
    let inside = line.iter().copied().filter(|c| c.x > from && c.x < to);
    let run: Vec<Column> = std::iter::once(between(line, from)).chain(inside).chain(std::iter::once(between(line, to))).collect();
    let run = thinned(&run);
    let at = |x: f32, y: f32| origin + point(px(x), px(y));
    // the shader wants to see it change by more than 0.001 from pixel to pixel
    let lean = 0.003 * window.scale_factor();
    let mut path = Path::new(at(from, run[0].y));
    for pair in run.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for side in [-1.0f32, 1.0] {
            let edge = |c: Column| at(c.x, c.y + side * (c.half + SOFT));
            let (a0, b0, a1, b1) = (at(a.x, a.y), at(b.x, b.y), edge(a), edge(b));
            // the path shader smooths the curve x² = y; with hardly any x that is a
            // straight edge at y = 0, and y the distance from it
            let u = (b.x - a.x) * lean;
            let (sa0, sb0, sa1, sb1) = (point(0.0, a.half), point(u, b.half), point(0.0, -SOFT), point(u, -SOFT));
            path.push_triangle((a0, b0, a1), (sa0, sb0, sa1));
            path.push_triangle((b0, b1, a1), (sb0, sb1, sa1));
        }
    }
    let color = |x: f32| {
        let k = if piece.to > piece.from { (x - piece.from) / (piece.to - piece.from) } else { 0.0 };
        crate::ui::mix(piece.left, piece.right, k)
    };
    if piece.left == piece.right {
        window.paint_path(path, piece.left);
    } else {
        window.paint_path(path, linear_gradient(90.0, linear_color_stop(color(from), 0.0), linear_color_stop(color(to), 1.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1200.0;

    fn run(sea: &mut Sea, seconds: f32, input: Input) -> f32 {
        let mut highest = 0.0f32;
        for _ in 0..(seconds * 60.0) as usize {
            sea.advance(1.0 / 60.0, input, W, true);
            highest = sea.y.iter().fold(highest, |m, y| m.max(y.abs()));
            assert!(sea.y.iter().chain(&sea.v).all(|v| v.is_finite()));
        }
        highest
    }

    fn at(frac: f32, playing: bool) -> Input {
        Input { frac, playing, waves: true, ..Default::default() }
    }

    #[::core::prelude::v1::test]
    fn a_seek_makes_waves_that_calm_down() {
        let mut sea = Sea::new();
        sea.advance(0.0, at(0.2, false), W, true);
        assert_eq!(sea.head.at, 240.0);
        assert!(run(&mut sea, 0.6, at(0.7, false)) > 3.0);
        assert_eq!(sea.motion(), Motion::Waves);
        // the time over the line follows the pointer, so more than the line has to be drawn
        sea.advance(0.016, Input { hover: Some(0.4), ..at(0.7, false) }, W, true);
        assert_eq!(sea.motion(), Motion::Lively);
        run(&mut sea, 8.0, at(0.7, false));
        assert!((sea.head.at - 840.0).abs() < 0.2);
        assert_eq!(sea.motion(), Motion::Still);
    }

    #[::core::prelude::v1::test]
    fn a_wild_drag_stays_stable() {
        let mut sea = Sea::new();
        let mut highest = 0.0f32;
        for i in 0..600 {
            let frac = if i % 7 < 3 { 0.02 } else { 0.98 };
            highest = highest.max(run(&mut sea, 0.034, Input { hover: Some(frac), down: true, ..at(frac, true) }));
        }
        assert!(highest < 200.0, "{highest}");
        run(&mut sea, 12.0, at(0.5, false));
        assert_eq!(sea.motion(), Motion::Still);
    }

    #[::core::prelude::v1::test]
    fn a_hidden_line_takes_over_the_position() {
        let mut sea = Sea::new();
        run(&mut sea, 0.5, at(0.1, true));
        sea.advance(0.016, at(0.9, true), W, false);
        assert_eq!(sea.head.at, 1080.0);
        sea.advance(0.016, at(0.9, true), W, true);
        assert_eq!(sea.motion(), Motion::Calm);
    }

    #[::core::prelude::v1::test]
    fn switched_off_it_is_a_plain_line() {
        let mut sea = Sea::new();
        let input = Input { waves: false, ..at(0.3, true) };
        run(&mut sea, 0.2, input);
        assert_eq!(run(&mut sea, 0.2, Input { frac: 0.8, ..input }), 0.0);
        assert_eq!((sea.head.at, sea.motion()), (960.0, Motion::Still));
    }

    #[::core::prelude::v1::test]
    fn heat_is_read_between_its_points() {
        let heat = [(0.0, 0.0), (0.5, 1.0), (1.0, 0.5)];
        assert_eq!(heat_at(&heat, 0.25), 0.5);
        assert_eq!(heat_at(&heat, 1.0), 0.5);
        assert_eq!(heat_at(&[], 0.5), 0.0);
    }

    #[::core::prelude::v1::test]
    fn a_thinned_line_looks_the_same() {
        let mut sea = Sea::new();
        run(&mut sea, 2.0, at(0.5, true));
        run(&mut sea, 0.3, at(0.6, true));
        for calm in [false, true] {
            if calm {
                run(&mut sea, 9.0, at(0.6, true));
            }
            let body = sea.body();
            let line: Vec<Column> = columns(W, sea.head.at).into_iter().map(|x| sea.line(x, &body, &[])).zip(columns(W, sea.head.at)).map(|((y, half, _), x)| Column { x, y, half }).collect();
            let thin = thinned(&line);
            assert_eq!((thin[0].x, thin.last().unwrap().x), (0.0, W));
            for c in &line {
                let t = between(&thin, c.x);
                assert!((t.y - c.y).abs() < 0.031 && (t.half - c.half).abs() < 0.031, "{} {} {}", c.x, t.y - c.y, t.half - c.half);
            }
            assert!(thin.windows(2).all(|p| p[1].x > p[0].x && p[1].x - p[0].x <= 32.1));
            if calm {
                assert!(thin.len() * 3 < line.len() * 2, "{} of {}", thin.len(), line.len());
            }
        }
    }

    #[::core::prelude::v1::test]
    fn columns_run_from_end_to_end() {
        for head in [0.0, 3.0, 600.0, W] {
            let xs = columns(W, head);
            assert_eq!((xs[0], *xs.last().unwrap()), (0.0, W));
            assert!(xs.windows(2).all(|p| p[1] > p[0] && p[1] - p[0] <= DX + 0.01));
        }
    }
}
