//! The colour themes that come with the app, beside the plain dark and light ones.
use super::Pal;
use crate::store::Settings;
use gpui_kit::*;

#[derive(Clone, Copy)]
pub struct Theme {
    /// the value of the "theme" setting
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    bg: u32,
    surface: u32,
    surface2: u32,
    hover: u32,
    border: u32,
    pub(crate) text: u32,
    pub(crate) text2: u32,
    text3: u32,
    pub accent: u32,
}

macro_rules! themes {
    ($($id:literal $name:literal $dark:literal $bg:literal $surface:literal $surface2:literal $hover:literal $border:literal $text:literal $text2:literal $text3:literal $accent:literal;)*) => {
        &[$(Theme { id: $id, name: $name, dark: $dark, bg: $bg, surface: $surface, surface2: $surface2, hover: $hover, border: $border, text: $text, text2: $text2, text3: $text3, accent: $accent },)*]
    };
}

pub const THEMES: &[Theme] = themes![
    // id               name                dark  bg       surface  surface2 hover    border   text     text2    text3    accent
    "deep-sea"         "Deep sea"          true  0x0a1420 0x122131 0x18293b 0x22394f 0x1f3447 0xe6f0f7 0x9db4c6 0x668097 0x56c2f5;
    "shallows"         "Shallows"          false 0xf2f8fb 0xe3eef4 0xffffff 0xd3e3ec 0xccdee8 0x0f222e 0x48616f 0x7c94a2 0x0b7fa8;
    "black"            "Pure black"        true  0x000000 0x111111 0x181818 0x2a2a2a 0x232323 0xf2f2f2 0xa8a8a8 0x6e6e6e 0x3ea6ff;
    "catppuccin-latte" "Catppuccin Latte"  false 0xeff1f5 0xe3e6ec 0xfafbfc 0xd3d7e0 0xccd0da 0x4c4f69 0x6c6f85 0x9094a6 0x8839ef;
    "catppuccin-mocha" "Catppuccin Mocha"  true  0x1e1e2e 0x282839 0x313244 0x45475a 0x3a3b50 0xcdd6f4 0xa6adc8 0x7f849c 0xcba6f7;
    "rose-pine"        "Rosé Pine"         true  0x191724 0x211f30 0x26233a 0x3a3650 0x312e45 0xe0def4 0xa39fbd 0x6e6a86 0xebbcba;
    "rose-pine-dawn"   "Rosé Pine Dawn"    false 0xfaf4ed 0xf2e9e1 0xfffaf3 0xe6dcd3 0xdfd6cf 0x575279 0x6c6886 0x9893a5 0xb4637a;
    "tokyo-night"      "Tokyo Night"       true  0x1a1b26 0x222433 0x292e42 0x3b4261 0x30354c 0xc0caf5 0xa0a8cd 0x656d92 0x7aa2f7;
    "nord"             "Nord"              true  0x2e3440 0x363d4b 0x3f4758 0x4c566a 0x465063 0xeceff4 0xc3cad8 0x8a94a8 0x88c0d0;
    "gruvbox"          "Gruvbox"           true  0x282828 0x32302f 0x3c3836 0x504945 0x46403c 0xebdbb2 0xbdae93 0x8b7d6e 0xfabd2f;
    "everforest"       "Everforest"        true  0x2d353b 0x343f44 0x3d484d 0x4f585e 0x475258 0xe0d5bc 0xb4bfb0 0x859289 0xa7c080;
    "kanagawa"         "Kanagawa"          true  0x1f1f28 0x272732 0x2f2f3d 0x43435a 0x363646 0xdcd7ba 0xb5ae92 0x7f7c70 0x7e9cd8;
    "dracula"          "Dracula"           true  0x282a36 0x313341 0x3a3c4e 0x4a4d63 0x434659 0xf8f8f2 0xbcc0d4 0x7c86ad 0xbd93f9;
    "sakura"           "Sakura"            false 0xfdf5f7 0xf8e8ed 0xffffff 0xf1d7df 0xebcfd8 0x3d2530 0x7d5a68 0xa58794 0xcf3f74;
];

/// The theme the settings name: one that came with the app, or one of the user's own.
pub fn find(s: &Settings) -> Option<Theme> {
    THEMES.iter().find(|t| t.id == s.theme).copied().or_else(|| own(s).map(OwnTheme::theme))
}

/// The user's own theme that is worn.
pub fn own(s: &Settings) -> Option<&OwnTheme> {
    s.own_themes.iter().find(|t| t.id == s.theme)
}

/// A theme somebody made: three colours, and the rest follows from them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OwnTheme {
    pub id: String,
    pub name: String,
    /// the page
    pub base: u32,
    /// buttons, switches and the seek bar
    pub accent: u32,
    /// the light behind the glass
    pub glow: u32,
}

impl Default for OwnTheme {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), base: 0x0a1420, accent: 0x56c2f5, glow: 0x2b4c9b }
    }
}

/// What the name of a theme's file ends with.
pub const FILE: &str = "iruka-theme";

impl OwnTheme {
    /// The whole palette. The page is pulled out of the middle greys, where neither light
    /// nor dark words can be read, and words and accent go as far from it as they have to.
    pub fn theme(&self) -> Theme {
        let (l, c, h) = lch(self.base);
        let dark = l < 0.62;
        let (l, c) = if dark { (l.min(0.33), c.min(0.06)) } else { (l.max(0.9), c.min(0.03)) };
        let way = if dark { 1. } else { -1. };
        // on black the first steps up cannot be seen, so they begin higher
        let from = if dark { l.max(0.12) } else { l };
        let ground = |by: f32| colour(from + by, c, h);
        let steps = if dark { [0.045, 0.085, 0.15, 0.12] } else { [-0.03, 0.03, -0.09, -0.084] };
        let [surface, surface2, hover, border] = steps.map(ground);
        let bg = colour(l, c, h);
        let words = |from: f32, c: f32, need: f32| {
            let mut l = from;
            // on whichever ground it is hardest
            while [bg, surface, surface2].iter().any(|g| contrast(colour(l, c, h), *g) < need) && (0.0..=1.0).contains(&l) {
                l += 0.01 * way;
            }
            colour(l, c, h)
        };
        let (mut al, ac, ah) = lch(self.accent);
        while contrast(colour(al, ac, ah), bg).min(contrast(colour(al, ac, ah), surface)) < 3.2 && (0.0..=1.0).contains(&al) {
            al += 0.01 * way;
        }
        let near = (al - lch(self.accent).0).abs() < 0.005;
        Theme {
            id: "own",
            name: "",
            dark,
            bg,
            surface,
            surface2,
            hover,
            border,
            text: words(if dark { 0.94 } else { 0.28 }, 0.02, 8.),
            text2: words(if dark { 0.72 } else { 0.52 }, 0.03, 4.6),
            text3: words(if dark { 0.55 } else { 0.66 }, 0.03, 2.8),
            accent: if near { self.accent } else { colour(al, ac, ah) },
        }
    }

    /// Whether the page or the accent had to be changed for the words to be read.
    pub fn bent(&self) -> bool {
        let t = self.theme();
        let far = |a: u32, b: u32| (lch(a).0 - lch(b).0).abs() > 0.02;
        far(t.bg, self.base) || far(t.accent, self.accent)
    }

    pub fn file(&self) -> String {
        let hex = |c: u32| format!("#{c:06x}");
        serde_json::to_string_pretty(&serde_json::json!({ "iruka_theme": 1, "name": self.name, "base": hex(self.base), "accent": hex(self.accent), "glow": hex(self.glow) })).unwrap_or_default()
    }

    /// Reads a theme's file. It came from somebody else: only the colours and a short name count.
    pub fn read(text: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        v.get("iruka_theme")?;
        let part = |key: &str| parse_hex(v.get(key)?.as_str()?);
        let name: String = v.get("name").and_then(|n| n.as_str()).unwrap_or_default().chars().filter(|c| !c.is_control()).take(NAME).collect();
        Some(Self { id: String::new(), name: name.trim().to_string(), base: part("base")?, accent: part("accent")?, glow: part("glow")? })
    }
}

/// Letters in the name of a theme.
pub const NAME: usize = 24;

/// "#56c2f5" or "56C2F5".
pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    (s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(s, 16).ok()).flatten()
}

pub fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Lightness (0 to 1), strength (0 to about 0.3) and hue (0 to 1) as the eye sees them (OKLCh).
pub fn lch(c: u32) -> (f32, f32, f32) {
    let part = |shift: u32| {
        let v = ((c >> shift) & 0xff) as f32 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (part(16), part(8), part(0));
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    let a = 1.9779985 * l - 2.4285922 * m + 0.4505937 * s;
    let bb = 0.025904037 * l + 0.78277177 * m - 0.80867577 * s;
    (0.21045426 * l + 0.7936178 * m - 0.004072047 * s, a.hypot(bb), (bb.atan2(a) / std::f32::consts::TAU).rem_euclid(1.))
}

/// The colour for these, paler where the screen has none so strong.
pub fn colour(l: f32, c: f32, h: f32) -> u32 {
    let l = l.clamp(0., 1.);
    let mut c = c.max(0.);
    let (sin, cos) = (h * std::f32::consts::TAU).sin_cos();
    loop {
        let (a, b) = (c * cos, c * sin);
        let x = (l + 0.39633778 * a + 0.21580376 * b).powi(3);
        let y = (l - 0.105561346 * a - 0.06385417 * b).powi(3);
        let z = (l - 0.08948418 * a - 1.2914855 * b).powi(3);
        let out = [4.0767417 * x - 3.3077116 * y + 0.23096994 * z, -1.268438 * x + 2.6097574 * y - 0.34131938 * z, -0.0041960863 * x - 0.7034186 * y + 1.7076147 * z];
        if c < 0.002 || out.iter().all(|v| (-0.002..1.002).contains(v)) {
            return out.iter().fold(0, |sum, v| {
                let v = v.clamp(0., 1.);
                let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 };
                sum << 8 | (v * 255.).round() as u32
            });
        }
        c *= 0.95;
    }
}

/// Black or white, whichever reads better on `colour`.
pub fn ink_on(colour: u32) -> Hsla {
    if luminance(colour) > 0.36 { rgb(0x101418).into() } else { white() }
}

fn luminance(c: u32) -> f32 {
    let part = |shift: u32| {
        let v = ((c >> shift) & 0xff) as f32 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
}

impl Theme {
    pub fn pal(&self) -> Pal {
        let c = |v: u32| -> Hsla { rgb(v).into() };
        Pal {
            bg: c(self.bg),
            surface: c(self.surface),
            surface2: c(self.surface2),
            hover: c(self.hover),
            border: c(self.border),
            text: c(self.text),
            text2: c(self.text2),
            text3: c(self.text3),
            on_accent: ink_on(self.accent),
            link: c(self.accent),
            chip: c(self.surface),
            chip_active_bg: c(self.text),
            chip_active_fg: c(self.bg),
            ..Pal::new(self.dark, self.accent)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn every_theme_can_be_read() {
        for t in THEMES {
            for ground in [t.bg, t.surface, t.surface2] {
                assert!(contrast(t.text, ground) >= 5.5, "{} text {:.1}", t.id, contrast(t.text, ground));
                assert!(contrast(t.text2, ground) >= 3.9, "{} text2 {:.1}", t.id, contrast(t.text2, ground));
            }
            assert!(contrast(t.accent, t.bg) >= 3., "{} accent {:.1}", t.id, contrast(t.accent, t.bg));
            assert_eq!(luminance(t.bg) < 0.2, t.dark, "{}", t.id);
        }
    }

    #[::core::prelude::v1::test]
    fn any_three_colours_make_a_theme_that_can_be_read() {
        let mut n = 0x1234_5678u32;
        let mut any = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            n >> 8
        };
        let mut own: Vec<OwnTheme> = (0..600).map(|_| OwnTheme { base: any(), accent: any(), glow: any(), ..Default::default() }).collect();
        own.extend([0x000000, 0xffffff, 0x808080, 0xff0000, 0xffff00, 0x0000ff].into_iter().flat_map(|base| [0x000000, 0xffffff, 0x808080, 0x0000ff, 0xffff00].map(|accent| OwnTheme { base, accent, ..Default::default() })));
        for o in own {
            let t = o.theme();
            for ground in [t.bg, t.surface, t.surface2] {
                assert!(contrast(t.text, ground) >= 7.5, "{o:?} text {:.1}", contrast(t.text, ground));
                assert!(contrast(t.text2, ground) >= 4.4, "{o:?} text2 {:.1}", contrast(t.text2, ground));
            }
            assert!(contrast(t.accent, t.bg) >= 3., "{o:?} accent {:.1}", contrast(t.accent, t.bg));
            assert!(t.surface != t.bg && t.hover != t.surface, "{o:?} is flat");
        }
        // good colours are left alone
        let nice = OwnTheme::default();
        assert!(!nice.bent() && nice.theme().accent == nice.accent);
    }

    #[::core::prelude::v1::test]
    fn colours_come_back_from_their_parts() {
        for c in [0x000000, 0xffffff, 0x56c2f5, 0xcf3f74, 0xfabd2f, 0x0a1420, 0x00ff00] {
            let (l, ch, h) = lch(c);
            let back = colour(l, ch, h);
            for shift in [16, 8, 0] {
                assert!(((c >> shift & 0xff) as i32 - (back >> shift & 0xff) as i32).abs() <= 2, "{c:06x} {back:06x}");
            }
        }
    }

    #[::core::prelude::v1::test]
    fn a_theme_travels_as_a_file() {
        let mine = OwnTheme { id: "own:3".into(), name: "Đêm".into(), base: 0x101820, accent: 0x0000ff, glow: 0xabcdef };
        let read = OwnTheme::read(&mine.file()).unwrap();
        assert_eq!(OwnTheme { id: mine.id.clone(), ..read }, mine);
        for bad in ["", "{}", "[]", r##"{"iruka_theme":1,"base":"#12","accent":"#ffffff","glow":"#ffffff"}"##, r##"{"base":"#121212","accent":"#ffffff","glow":"#ffffff"}"##, r##"{"iruka_theme":1,"base":"#é1212","accent":"#ffffff","glow":"#ffffff"}"##] {
            assert!(OwnTheme::read(bad).is_none(), "{bad}");
        }
        let long = OwnTheme::read(&OwnTheme { name: "a\n".repeat(300), ..mine }.file()).unwrap();
        assert!(long.name.chars().count() <= NAME && !long.name.contains('\n'));
    }

    #[::core::prelude::v1::test]
    fn ids_are_different() {
        for (i, t) in THEMES.iter().enumerate() {
            assert!(THEMES[i + 1..].iter().all(|o| o.id != t.id));
            assert!(!["dark", "light", "system", super::super::caelestia::THEME].contains(&t.id));
        }
    }
}
