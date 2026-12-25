//! The Caelestia desktop shell's colours. It derives them from the wallpaper and
//! writes them to a small file; with the theme "Caelestia" the app wears them and
//! changes along when the wallpaper does. On systems without that file the theme
//! isn't offered.
use super::{Pal, pal};
use gpui_kit::*;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The value of the "theme" setting.
pub const THEME: &str = "caelestia";

#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    pub dark: bool,
    colours: HashMap<String, u32>,
}

static CURRENT: RwLock<Option<Arc<Scheme>>> = RwLock::new(None);

fn file() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(dirs::home_dir()?.join(".local/state")))?;
    Some(state.join("caelestia/scheme.json"))
}

/// Whether the desktop has a Caelestia colour scheme to follow.
pub fn available() -> bool {
    file().is_some_and(|f| f.is_file())
}

/// The scheme in use, read from the file the first time.
pub fn current() -> Option<Arc<Scheme>> {
    if let Some(scheme) = CURRENT.read().clone() {
        return Some(scheme);
    }
    let scheme = Arc::new(parse(&std::fs::read_to_string(file()?).ok()?)?);
    *CURRENT.write() = Some(scheme.clone());
    Some(scheme)
}

fn parse(text: &str) -> Option<Scheme> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let colours: HashMap<String, u32> = v
        .get("colours")?
        .as_object()?
        .iter()
        .filter_map(|(name, c)| Some((name.clone(), u32::from_str_radix(c.as_str()?.trim_start_matches('#').get(..6)?, 16).ok()?)))
        .collect();
    let scheme = Scheme { dark: v.get("mode").and_then(|m| m.as_str()) != Some("light"), colours };
    // half a scheme would leave text and background from different themes
    ["background", "onSurface", "primary"].iter().all(|c| scheme.colours.contains_key(*c)).then_some(scheme)
}

impl Scheme {
    pub fn accent(&self) -> u32 {
        self.colours["primary"]
    }

    pub fn pal(&self) -> Pal {
        let plain = Pal::new(self.dark, self.accent());
        let c = |name: &str, or: Hsla| self.colours.get(name).map_or(or, |c| rgb(*c).into());
        Pal {
            dark: self.dark,
            bg: c("background", plain.bg),
            surface: c("surfaceContainer", plain.surface),
            surface2: c("surfaceContainerHigh", plain.surface2),
            hover: c("surfaceContainerHighest", plain.hover),
            border: c("outlineVariant", plain.border),
            text: c("onSurface", plain.text),
            text2: c("onSurfaceVariant", plain.text2),
            text3: c("outline", plain.text3),
            link: c("primary", plain.link),
            chip: c("surfaceContainerHigh", plain.chip),
            chip_active_bg: c("onSurface", plain.chip_active_bg),
            chip_active_fg: c("background", plain.chip_active_fg),
            on_accent: c("onPrimary", plain.on_accent),
            ..plain
        }
    }
}

/// Follows the file for as long as the app runs. Its time is looked at once a
/// second, and only while the theme is in use.
pub fn watch(cx: &mut App) {
    let Some(file) = file() else { return };
    let changed = |file: &PathBuf| -> Option<SystemTime> { std::fs::metadata(file).ok()?.modified().ok() };
    let mut last = changed(&file);
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            if crate::store::settings_snapshot().theme != THEME {
                continue;
            }
            let now = changed(&file);
            if now == last {
                continue;
            }
            let Some(scheme) = std::fs::read_to_string(&file).ok().and_then(|t| parse(&t)) else {
                // caught half-written: read it again on the next round
                continue;
            };
            last = now;
            if current().as_deref() == Some(&scheme) {
                continue;
            }
            *CURRENT.write() = Some(Arc::new(scheme));
            let (from, to) = cx.update(|cx| {
                let from = pal(cx);
                super::apply_theme(None, cx);
                (from, pal(cx))
            });
            const STEPS: u32 = 14;
            for step in 1..=STEPS {
                cx.update(|cx| {
                    cx.set_global(from.towards(&to, step as f32 / STEPS as f32));
                    redraw(cx);
                });
                cx.background_executor().timer(Duration::from_millis(28)).await;
            }
            cx.update(|cx| {
                super::apply_theme(None, cx);
                redraw(cx);
            });
        }
    })
    .detach();
}

fn redraw(cx: &mut App) {
    super::app::refresh_all_pages(cx);
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn reads_a_scheme_and_refuses_half_of_one() {
        let s = parse(r##"{"mode":"light","colours":{"background":"faf9fd","onSurface":"1a1b1f","primary":"#005ab4","tertiary":"6d5676"}}"##).unwrap();
        assert!(!s.dark);
        assert_eq!(s.accent(), 0x005ab4);
        assert_eq!(s.pal().text, rgb(0x1a1b1f).into());
        // a colour the scheme lacks comes from the plain theme
        assert_eq!(s.pal().border, Pal::new(false, 0x005ab4).border);
        assert!(parse(r#"{"mode":"dark","colours":{"primary":"005ab4"}}"#).is_none());
        assert!(parse(r#"{"mode":"da"#).is_none());
    }
}
