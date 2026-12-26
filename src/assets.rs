//! Icon assets: the gpui-kit Lucide subset plus a few icons it lacks.
use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;

const SVG_HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#;

const EXTRA: &[(&str, &str)] = &[
    // the loading ring, Fuka's fin
    ("icons/ring.svg", r#"<circle cx="12" cy="12" r="9.5" stroke-width="1.6" opacity="0.2"/><path d="M12 2.5a9.5 9.5 0 0 1 9.5 9.5" stroke-width="1.6"/>"#),
    ("icons/fuka.svg", r#"<path d="M4.5 16.5C8 14.5 9.5 8.5 9 3.5c5 1.5 8.5 6.5 9.5 13"/><path d="M2 20.5c1.7 0 1.7-1.2 3.4-1.2s1.700 1.200 3.300 1.200 1.700-1.200 3.300-1.200 1.700 1.200 3.300 1.200 1.700-1.200 3.300-1.200 1.700 1.200 3.400 1.200"/>"#),
    // solid versions of Lucide icons, as youtube.com draws them: the player's
    // play / pause feedback and a video you liked or disliked
    ("icons/play-fill.svg", r#"<path fill="currentColor" d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#),
    ("icons/pause-fill.svg", r#"<rect fill="currentColor" x="14" y="3" width="5" height="18" rx="1"/><rect fill="currentColor" x="5" y="3" width="5" height="18" rx="1"/>"#),
    ("icons/thumbs-up-fill.svg", r#"<path fill="currentColor" d="M15 5.88 14 10h5.83a2 2 0 0 1 1.92 2.56l-2.33 8A2 2 0 0 1 17.5 22H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h2.76a2 2 0 0 0 1.79-1.11L12 2a3.13 3.13 0 0 1 3 3.88Z"/>"#),
    ("icons/thumbs-down-fill.svg", r#"<path fill="currentColor" d="M9 18.12 10 14H4.17a2 2 0 0 1-1.92-2.56l2.33-8A2 2 0 0 1 6.5 2H20a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.76a2 2 0 0 0-1.79 1.11L12 22a3.13 3.13 0 0 1-3-3.88Z"/>"#),
    ("icons/users.svg", r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.870"/><path d="M16 3.130a4 4 0 0 1 0 7.750"/>"#),
    ("icons/smile.svg", r#"<circle cx="12" cy="12" r="10"/><path d="M8 14s1.500 2 4 2 4-2 4-2"/><line x1="9" x2="9.010" y1="9" y2="9"/><line x1="15" x2="15.010" y1="9" y2="9"/>"#),
    ("icons/user-plus.svg", r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><line x1="19" x2="19" y1="8" y2="14"/><line x1="22" x2="16" y1="11" y2="11"/>"#),
    ("icons/history.svg", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#),
    ("icons/incognito.svg", r#"<path d="M14 18a2 2 0 0 0-4 0"/><path d="m19 11-2.11-6.657a2 2 0 0 0-2.752-1.148l-1.276.61A2 2 0 0 1 12 4H8.5a2 2 0 0 0-1.925 1.456L5 11"/><path d="M2 11h20"/><circle cx="17" cy="18" r="3"/><circle cx="7" cy="18" r="3"/>"#),
    ("icons/trash-2.svg", r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>"#),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let logo: Option<&'static [u8]> = match path {
            "brand/day.svg" => Some(include_bytes!("../assets/icon/day.svg")),
            "brand/night.svg" => Some(include_bytes!("../assets/icon/night.svg")),
            "brand/day-small.svg" => Some(include_bytes!("../assets/icon/day-small.svg")),
            "brand/night-small.svg" => Some(include_bytes!("../assets/icon/night-small.svg")),
            _ => None,
        };
        if let Some(logo) = logo {
            return Ok(Some(Cow::Borrowed(logo)));
        }
        if let Some((_, body)) = EXTRA.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Owned(format!("{SVG_HEAD}{body}</svg>").into_bytes())));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}
