//! The colour themes that come with the app, beside the plain dark and light ones.
use super::Pal;
use gpui_kit::*;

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
    text: u32,
    text2: u32,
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

pub fn find(id: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.id == id)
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

    fn contrast(a: u32, b: u32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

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
    fn ids_are_different() {
        for (i, t) in THEMES.iter().enumerate() {
            assert!(THEMES[i + 1..].iter().all(|o| o.id != t.id));
            assert!(!["dark", "light", "system", super::super::caelestia::THEME].contains(&t.id));
        }
    }
}
