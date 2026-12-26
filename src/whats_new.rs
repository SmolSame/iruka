//! "What's new": what each version brought, shown once after an update and on
//! request in Settings > About. The words are in `whats-new/whats-new.json`, which
//! the Android app reads too.
use crate::i18n::{AppLanguage, language};
use crate::store;
use crate::updater::{current_version, is_newer};
use serde::Deserialize;
use std::sync::OnceLock;

const SEEN: &str = "whats_new_seen";
/// The version that was here before the last update.
const BEFORE: &str = "whats_new_before";
const PLATFORM: &str = if cfg!(windows) { "windows" } else { "linux" };

#[derive(Deserialize)]
struct File {
    versions: Vec<Version>,
}

/// One version, with only the changes that touch this platform.
#[derive(Clone, Debug, Deserialize)]
pub struct Version {
    pub version: String,
    pub date: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    /// a Lucide icon both apps have
    pub icon: String,
    on: Vec<String>,
    en: (String, String),
    vi: (String, String),
}

impl Item {
    /// Title and text in the interface's language, or in English.
    pub fn words(&self) -> &(String, String) {
        if language() == AppLanguage::Vietnamese { &self.vi } else { &self.en }
    }
}

/// Every version up to this one that changed something here, newest first.
pub fn versions() -> &'static [Version] {
    static ALL: OnceLock<Vec<Version>> = OnceLock::new();
    ALL.get_or_init(|| on_platform(PLATFORM, current_version()))
}

fn on_platform(platform: &str, current: &str) -> Vec<Version> {
    let file: File = serde_json::from_str(include_str!("../whats-new/whats-new.json")).expect("valid what's new file");
    for_platform(file, platform, current)
}

fn for_platform(file: File, platform: &str, current: &str) -> Vec<Version> {
    let mut all = file.versions;
    all.retain_mut(|v| {
        v.items.retain(|i| i.on.iter().any(|p| p == platform));
        !v.items.is_empty() && !is_newer(&v.version, current)
    });
    all
}

/// What the versions after this one bring, up to `newest`, newest first. `file` is the
/// what's new file of that version.
pub fn ahead(file: serde_json::Value, newest: &str) -> Vec<Version> {
    let Ok(file) = serde_json::from_value::<File>(file) else { return Vec::new() };
    between(for_platform(file, PLATFORM, newest), current_version())
}

fn between(mut versions: Vec<Version>, had: &str) -> Vec<Version> {
    versions.retain(|v| is_newer(&v.version, had));
    versions
}

/// How many of `versions` came after `seen`: those are the news for this person.
fn news(versions: &[Version], seen: &str) -> usize {
    versions.iter().take_while(|v| is_newer(&v.version, seen)).count()
}

/// The number of versions to tell about now. Counts as told, so it is not zero only
/// once after each update. A first start has nothing to tell.
pub fn take_news() -> usize {
    // Versions before this page only noted which one was installed first ("iruka").
    let seen = store::kv_get(SEEN).or_else(|| store::kv_get("iruka")).unwrap_or_else(|| current_version().to_string());
    if seen != current_version() || store::kv_get(SEEN).is_none() {
        store::kv_set(SEEN, current_version());
    }
    let count = news(versions(), &seen);
    if count > 0 {
        store::kv_set(BEFORE, &seen);
    }
    count
}

/// The version that was here before the last update, and how many brought something since.
pub fn last_update() -> Option<(String, usize)> {
    let before = store::kv_get(BEFORE)?;
    let count = news(versions(), &before);
    (count > 0).then_some((before, count))
}

#[cfg(test)]
mod tests {
    use super::{between, news, on_platform};

    #[test]
    fn every_version_is_complete_and_in_order() {
        for platform in ["windows", "linux", "android"] {
            let all = on_platform(platform, "999.0.0");
            assert!(!all.is_empty(), "{platform}");
            assert!(all.windows(2).all(|v| crate::updater::is_newer(&v[0].version, &v[1].version)), "{platform}: newest first");
            for v in &all {
                assert!(v.date.len() == 10, "{}", v.version);
                for i in &v.items {
                    assert!([&i.en.0, &i.en.1, &i.vi.0, &i.vi.1].iter().all(|s| !s.trim().is_empty()), "{}: {}", v.version, i.en.0);
                    assert!(i.on.iter().all(|p| ["windows", "linux", "android"].contains(&p.as_str())), "{}: {:?}", v.version, i.on);
                }
            }
        }
    }

    #[test]
    fn this_version_has_something_to_tell() {
        assert_eq!(on_platform("linux", env!("CARGO_PKG_VERSION"))[0].version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn news_are_the_versions_since_the_last_look() {
        let all = on_platform("linux", "0.2.0");
        assert_eq!(news(&all, "0.1.0"), 1);
        assert_eq!(news(&all, "0.2.0"), 0);
        assert_eq!(news(&all, "0.3.0"), 0, "after going back to an older version");
        // notes for a version that is not installed yet stay hidden
        assert!(on_platform("linux", "0.1.0").iter().all(|v| v.version == "0.1.0"));
    }

    #[test]
    fn an_update_over_several_versions_tells_of_all_of_them() {
        let names = |had: &str| between(on_platform("linux", "0.2.2"), had).into_iter().map(|v| v.version).collect::<Vec<_>>();
        assert_eq!(names("0.2.0"), ["0.2.2", "0.2.1"]);
        assert_eq!(names("0.2.1"), ["0.2.2"]);
        assert!(names("0.2.2").is_empty());
        // a file from the network that is no what's new file
        assert!(super::ahead(serde_json::json!({ "message": "Not Found" }), "9.0.0").is_empty());
    }

    #[test]
    fn told_once_after_an_update_and_never_on_a_first_start() {
        crate::store::init();
        crate::store::kv_set(super::SEEN, "0.1.0");
        assert!(super::take_news() > 0);
        assert_eq!(super::take_news(), 0);
        // and still known when somebody asks in the settings
        assert_eq!(super::last_update().unwrap().0, "0.1.0");
    }
}
