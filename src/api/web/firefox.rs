//! The youtube.com session of a Firefox-family browser (Floorp, Firefox, Zen,
//! LibreWolf). They can't be driven like Chromium for a sign-in of our own, but the
//! person is usually signed in there already and can let the app use that session.
//!
//! Only when the person picks a browser is its cookie store opened, and only its
//! youtube.com rows are read. A running browser keeps the store locked, so it is read
//! from a copy in a private folder (in memory where the system has one) that is
//! deleted right away.
use anyhow::{Context, Result, anyhow};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Name and the folders its profiles live in: Linux ones under the home folder,
/// Windows ones under %APPDATA%, macOS ones under Application Support.
#[cfg(all(unix, not(target_os = "macos")))]
const BROWSERS: &[(&str, &[&str])] = &[
    ("Floorp", &[".config/floorp", ".floorp", ".var/app/one.ablaze.floorp/.floorp", ".var/app/one.ablaze.floorp/config/floorp"]),
    ("Zen", &[".config/zen", ".zen", ".var/app/app.zen_browser.zen/.zen"]),
    ("LibreWolf", &[".config/librewolf/librewolf", ".librewolf", ".var/app/io.gitlab.librewolf-community/.librewolf"]),
    ("Firefox", &[".config/mozilla/firefox", ".mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox", "snap/firefox/common/.mozilla/firefox"]),
];
#[cfg(any(windows, target_os = "macos"))]
const BROWSERS: &[(&str, &[&str])] = &[
    ("Floorp", &["Floorp/Profiles"]),
    ("Zen", &["zen/Profiles"]),
    ("LibreWolf", &["librewolf/Profiles"]),
    ("Firefox", &["Mozilla/Firefox/Profiles", "Firefox/Profiles"]),
];

fn base() -> Option<PathBuf> {
    if cfg!(any(windows, target_os = "macos")) { dirs::config_dir() } else { dirs::home_dir() }
}

/// The cookie stores of a browser's profiles, the one used last first.
fn stores(base: &Path, folders: &[&str]) -> Vec<PathBuf> {
    let mut found: Vec<(SystemTime, PathBuf)> = folders
        .iter()
        .filter_map(|f| std::fs::read_dir(base.join(f)).ok())
        .flatten()
        .flatten()
        .map(|profile| profile.path().join("cookies.sqlite"))
        .filter_map(|store| Some((touched(&store)?, store)))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, store)| store).collect()
}

/// When a store last changed; new cookies first go to the file beside it.
fn touched(store: &Path) -> Option<SystemTime> {
    let at = |p: &Path| std::fs::metadata(p).ok()?.modified().ok();
    let main = at(store)?;
    Some(at(&beside(store, "-wal")).map_or(main, |wal| wal.max(main)))
}

fn beside(store: &Path, end: &str) -> PathBuf {
    let mut name = store.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// The Firefox-family browsers that have a profile here. Nothing in them is opened.
pub fn browsers() -> Vec<&'static str> {
    let Some(base) = base() else { return Vec::new() };
    BROWSERS.iter().filter(|(_, folders)| !stores(&base, folders).is_empty()).map(|(name, _)| *name).collect()
}

/// The youtube.com cookies of the profile of `browser` that is signed in, newest first.
pub fn cookies(browser: &str) -> Result<BTreeMap<String, String>> {
    let base = base().context("no home folder")?;
    let (_, folders) = BROWSERS.iter().find(|(name, _)| *name == browser).context("unknown browser")?;
    let mut seen = Err(anyhow!("{browser} isn't installed here"));
    for store in stores(&base, folders) {
        match read(&store) {
            Ok(Some(cookies)) => return Ok(cookies),
            Ok(None) => seen = Err(anyhow!("You aren't signed in to YouTube in {browser}. Sign in there first, then try again.")),
            Err(e) => seen = Err(e.context(format!("Couldn't read {browser}'s YouTube session"))),
        }
    }
    seen
}

/// A private folder that is gone when it is dropped.
struct Private(PathBuf);

impl Private {
    fn new() -> Result<Self> {
        let root = dirs::runtime_dir().filter(|d| d.is_dir()).unwrap_or_else(crate::store::data_dir);
        let dir = root.join(format!("iruka-{}-{:016x}", std::process::id(), rand::random::<u64>()));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut make = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            make.mode(0o700);
        }
        make.create(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The signed-in youtube.com cookies in a store, if it has any.
fn read(store: &Path) -> Result<Option<BTreeMap<String, String>>> {
    let dir = Private::new()?;
    let copy = dir.0.join("c.sqlite");
    std::fs::copy(store, &copy)?;
    let wal = beside(store, "-wal");
    if wal.is_file() {
        std::fs::copy(&wal, beside(&copy, "-wal"))?;
    }
    let db = rusqlite::Connection::open(&copy)?;
    // a container tab has a session of its own; the plain one (no attributes) goes first
    let mut rows = db.prepare(
        "SELECT originAttributes, name, value FROM moz_cookies
         WHERE host IN ('.youtube.com', 'www.youtube.com', '.www.youtube.com')
         ORDER BY originAttributes, lastAccessed",
    )?;
    let mut jars: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in rows.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (container, name, value) = row?;
        jars.entry(container).or_default().insert(name, value);
    }
    Ok(jars.into_values().find(super::has_login))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(dir: &Path, rows: &[(&str, &str, &str, &str)]) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("cookies.sqlite");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE moz_cookies(originAttributes TEXT, name TEXT, value TEXT, host TEXT, lastAccessed INTEGER)").unwrap();
        for (attributes, host, name, value) in rows {
            db.execute("INSERT INTO moz_cookies VALUES(?1, ?2, ?3, ?4, 1)", [attributes, name, value, host]).unwrap();
        }
        path
    }

    #[::core::prelude::v1::test]
    fn takes_only_the_signed_in_youtube_session_and_leaves_no_copy() {
        let root = std::env::temp_dir().join(format!("iruka-firefox-{}", std::process::id()));
        let path = store(
            &root.join("profiles/a"),
            &[
                ("", ".youtube.com", "PREF", "x"),
                ("^userContextId=2", ".youtube.com", "SAPISID", "s"),
                ("^userContextId=2", ".youtube.com", "SID", "i"),
                ("^userContextId=2", ".example.com", "SID", "other site"),
            ],
        );
        let jar = read(&path).unwrap().unwrap();
        assert_eq!(jar, BTreeMap::from([("SAPISID".to_string(), "s".to_string()), ("SID".to_string(), "i".to_string())]));
        assert_eq!(stores(&root, &["profiles", "missing"]), [path]);
        let out = store(&root.join("profiles/b"), &[("", ".youtube.com", "PREF", "x")]);
        assert!(read(&out).unwrap().is_none());
        let left = |d: PathBuf| std::fs::read_dir(d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(&format!("iruka-{}-", std::process::id())));
        assert!(!left(dirs::runtime_dir().unwrap_or_else(crate::store::data_dir)));
        std::fs::remove_dir_all(root).unwrap();
    }
}
