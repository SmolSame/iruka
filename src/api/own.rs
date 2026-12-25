//! Which channels belong to whoever is signed in: they get no Subscribe button, as on
//! youtube.com. An account is known by its handle, a video or a search result names its
//! channel by id, so the id is looked up once per handle and kept.

use crate::api::innertube::{ResolvedUrl, resolve_url};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const KEY: &str = "own_channels";

/// Channel ids by handle (lowercase, without the @).
fn known() -> &'static Mutex<HashMap<String, String>> {
    static K: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    K.get_or_init(|| Mutex::new(crate::store::kv_get(KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()))
}

fn plain(handle: &str) -> Option<String> {
    let h = handle.trim().trim_start_matches('@').to_lowercase();
    (!h.is_empty()).then_some(h)
}

fn remember(handle: String, id: &str) {
    let mut k = known().lock();
    if k.get(&handle).is_some_and(|old| old == id) {
        return;
    }
    k.insert(handle, id.to_string());
    crate::store::kv_set(KEY, &serde_json::to_string(&*k).unwrap_or_default());
}

/// Asks for the channel behind a handle, once per run.
fn look_up(handle: String) {
    static ASKED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    if !ASKED.get_or_init(Default::default).lock().insert(handle.clone()) {
        return;
    }
    std::thread::spawn(move || {
        if let Ok(ResolvedUrl::Channel(id)) = resolve_url(&format!("https://www.youtube.com/@{handle}")) {
            remember(handle, &id);
        }
    });
}

/// Whether the channel is one of the signed-in accounts' own.
pub fn is_own(id: &str, handle: Option<&str>) -> bool {
    if crate::incognito::active() {
        return false;
    }
    let web = crate::api::web::account_handle();
    if web.is_none() && crate::api::web::connected() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| drop(std::thread::spawn(crate::api::web::learn_handle)));
    }
    let mine = [crate::api::auth::account().and_then(|a| a.handle), web];
    let theirs = handle.and_then(plain);
    mine.iter().flatten().filter_map(|h| plain(h)).any(|h| {
        if theirs.as_ref() == Some(&h) {
            if !id.is_empty() {
                remember(h, id);
            }
            return true;
        }
        let known = known().lock().get(&h).cloned();
        match known {
            Some(own) => own == id,
            None => {
                look_up(h);
                false
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn handles_compare_without_the_at_and_case() {
        assert_eq!(plain("@SameSukii"), plain("samesukii "));
        assert_eq!(plain("@"), None);
    }
}
