//! Which keys do what. The code that acts on keys knows only the usual ones; a key the user
//! chose is turned into the usual one of its action before it gets there, and a usual one
//! that was given away does nothing.
use crate::store;
use gpui_kit::{KeyDownEvent, Keystroke, Modifiers};

pub struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub usual: &'static [&'static str],
}

const fn a(id: &'static str, name: &'static str, usual: &'static [&'static str]) -> Action {
    Action { id, name, usual }
}

/// Keys of an action that can be chosen.
pub const SLOTS: usize = 2;

/// (heading, actions). A key is written as `combo` writes it.
pub const ACTIONS: &[(&str, &[Action])] = &[
    (
        "Video",
        &[
            a("play", "Play / pause", &["k", "space"]),
            a("back", "Back a little", &["left"]),
            a("forward", "Forward a little", &["right"]),
            a("back10", "Back 10 seconds", &["j"]),
            a("forward10", "Forward 10 seconds", &["l"]),
            a("chapter-back", "Previous chapter", &["ctrl-left"]),
            a("chapter-next", "Next chapter", &["ctrl-right"]),
            a("frame-back", "Previous frame", &[","]),
            a("frame-next", "Next frame", &["."]),
            a("slower", "Slower", &["<"]),
            a("faster", "Faster", &[">"]),
            a("louder", "Louder", &["up"]),
            a("quieter", "Quieter", &["down"]),
            a("mute", "Mute", &["m"]),
            a("captions", "Subtitles on or off", &["c"]),
            a("fullscreen", "Fullscreen", &["f"]),
            a("theater", "Theater mode", &["t"]),
            a("mini", "Miniplayer", &["i"]),
            a("pip", "Picture-in-picture", &["p"]),
            a("audio", "Audio only", &["a"]),
            a("aspect", "Aspect ratio", &["z"]),
            a("shot", "Screenshot", &["s"]),
            a("link", "Copy video URL at current time", &["ctrl-shift-c"]),
            a("ab-a", "Repeat from here", &["shift-a"]),
            a("ab-b", "Repeat up to here", &["shift-b"]),
            a("ab-off", "Clear A-B repeat", &["shift-x"]),
            a("next", "Next video", &["shift-n"]),
            a("previous", "Previous video", &["shift-p"]),
        ],
    ),
    (
        "Everywhere",
        &[
            a("commands", "Commands", &["ctrl-k"]),
            a("search", "Search or paste a YouTube link", &["/", "ctrl-l"]),
            a("paste", "Open a copied YouTube link", &["ctrl-v"]),
            a("arrange", "Arrange buttons and sidebar", &["ctrl-e"]),
            a("tab", "New tab", &["ctrl-t"]),
            a("tab-close", "Close tab", &["ctrl-w"]),
            a("tab-back", "Reopen closed tab", &["ctrl-shift-t"]),
            a("refresh", "Refresh", &["f5"]),
            a("keys", "Keyboard shortcuts", &["?"]),
        ],
    ),
];

pub fn actions() -> impl Iterator<Item = &'static Action> {
    ACTIONS.iter().flat_map(|(_, a)| a.iter())
}

pub fn action(id: &str) -> Option<&'static Action> {
    actions().find(|a| a.id == id)
}

/// The keys of an action as they are now.
pub fn keys(a: &Action, s: &store::Settings) -> Vec<String> {
    s.keys.get(a.id).cloned().unwrap_or_else(|| a.usual.iter().map(|k| k.to_string()).collect())
}

/// The first key of an action, for a label. None when it has none left.
pub fn label(id: &str) -> Option<String> {
    keys(action(id)?, &store::settings_snapshot()).first().map(|k| pretty(k))
}

fn owner(combo: &str, s: &store::Settings) -> Option<&'static Action> {
    actions().find(|a| keys(a, s).iter().any(|k| k == combo))
}

/// Which action has this key.
pub fn taken(combo: &str) -> Option<&'static Action> {
    owner(combo, &store::settings_snapshot())
}

/// Keys with a fixed job: tabs, sizes, tenths of the video, leaving.
pub fn fixed(combo: &str) -> bool {
    let bare = combo.strip_prefix("ctrl-").unwrap_or(combo);
    bare.len() == 1 && bare.chars().all(|c| c.is_ascii_digit())
        || matches!(bare, "tab" | "shift-tab" | "+" | "-" | "=" | "shift-=" | "pageup" | "pagedown") && combo != bare
        || matches!(combo, "escape" | "enter" | "tab" | "shift-tab" | "alt-left" | "alt-right" | "alt-f4" | "ctrl-c" | "ctrl-a" | "ctrl-x")
}

/// Puts `combo` in place `slot` of an action, away from whichever had it.
pub fn give(id: &str, slot: usize, combo: &str) {
    store::update_settings(|s| give_in(s, id, slot, combo));
}

fn give_in(s: &mut store::Settings, id: &str, slot: usize, combo: &str) {
    let Some(new) = action(id) else { return };
    if let Some(old) = owner(combo, s).filter(|o| o.id != id) {
        let left: Vec<String> = keys(old, s).into_iter().filter(|k| k != combo).collect();
        s.keys.insert(old.id.into(), left);
    }
    let mut own = keys(new, s);
    match own.get_mut(slot) {
        Some(k) => *k = combo.into(),
        None => own.push(combo.into()),
    }
    let mut seen = Vec::new();
    own.retain(|k| !seen.contains(k) && { seen.push(k.clone()); true });
    own.truncate(SLOTS);
    s.keys.insert(id.into(), own);
    s.keys.retain(|id, own| action(id).is_some_and(|a| a.usual != own.as_slice()));
}

/// The usual keys again.
pub fn reset() {
    store::update_settings(|s| s.keys.clear());
}

/// How a key press is written here: "ctrl-shift-c", "space", "?". None for a modifier alone.
pub fn combo(k: &Keystroke) -> Option<String> {
    let m = &k.modifiers;
    let key = super::app::shortcut_key(&k.key);
    if m.platform || key.is_empty() || matches!(key, "shift" | "control" | "ctrl" | "alt" | "platform" | "function" | "fn" | "capslock" | "super" | "meta") {
        return None;
    }
    // a sign is what was typed, wherever the layout has it
    let typed = k.key_char.as_deref().map(super::app::shortcut_key).filter(|c| c.chars().count() == 1 && c.chars().all(|c| c.is_ascii_punctuation()));
    if let Some(sign) = typed.filter(|_| !m.control && !m.alt) {
        return Some(sign.to_string());
    }
    let mut out = String::new();
    for (on, name) in [(m.control, "ctrl-"), (m.alt, "alt-"), (m.shift, "shift-")] {
        if on {
            out.push_str(name);
        }
    }
    out.push_str(&key.to_lowercase());
    Some(out)
}

/// A key as it is shown: "Ctrl Shift C", "←", "Space".
pub fn pretty(combo: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut rest = combo;
    for (tag, name) in [("ctrl-", "Ctrl"), ("alt-", "Alt"), ("shift-", "Shift")] {
        if let Some(r) = rest.strip_prefix(tag).filter(|r| !r.is_empty()) {
            out.push(name.into());
            rest = r;
        }
    }
    out.push(match rest {
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        r if r.chars().count() == 1 => r.to_uppercase(),
        r => r[..1].to_uppercase() + &r[1..],
    });
    out.join(" ")
}

/// The key press that stands for a key written as `combo` does.
fn stroke(combo: &str) -> Keystroke {
    let mut modifiers = Modifiers::default();
    let mut key = combo;
    for (tag, on) in [("ctrl-", &mut modifiers.control), ("alt-", &mut modifiers.alt), ("shift-", &mut modifiers.shift)] {
        if let Some(rest) = key.strip_prefix(tag).filter(|r| !r.is_empty()) {
            (*on, key) = (true, rest);
        }
    }
    let sign = key.chars().count() == 1 && key.chars().all(|c| c.is_ascii_punctuation());
    Keystroke { modifiers, key: key.into(), key_char: sign.then(|| key.into()) }
}

/// The usual key press of an action.
pub fn press(id: &str) -> Option<KeyDownEvent> {
    let usual = action(id)?.usual;
    // Space waits for its release, to be held for 2x
    let key = usual.iter().find(|k| **k != "space")?;
    Some(KeyDownEvent { keystroke: stroke(key), is_held: false, prefer_character_input: false })
}

/// What a key press means with the keys the user chose. None: nothing any more.
pub fn meant(ev: &KeyDownEvent, typing: bool) -> Option<KeyDownEvent> {
    meant_in(ev, typing, &store::settings_snapshot())
}

fn meant_in(ev: &KeyDownEvent, typing: bool, s: &store::Settings) -> Option<KeyDownEvent> {
    if s.keys.is_empty() {
        return Some(ev.clone());
    }
    let m = &ev.keystroke.modifiers;
    // letters belong to the text field
    if typing && !m.control && !m.alt {
        return Some(ev.clone());
    }
    let Some(combo) = combo(&ev.keystroke) else { return Some(ev.clone()) };
    match owner(&combo, s) {
        Some(a) if a.usual.contains(&combo.as_str()) => Some(ev.clone()),
        Some(a) => press(a.id).map(|p| KeyDownEvent { is_held: ev.is_held, ..p }),
        None => (!actions().any(|a| a.usual.contains(&combo.as_str()))).then(|| ev.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use store::Settings;

    fn down(combo: &str) -> KeyDownEvent {
        KeyDownEvent { keystroke: stroke(combo), is_held: false, prefer_character_input: false }
    }
    fn means(key: &str, s: &Settings) -> Option<String> {
        meant_in(&down(key), false, s).and_then(|e| combo(&e.keystroke))
    }

    #[::core::prelude::v1::test]
    fn every_key_has_one_action_and_survives_the_way_there_and_back() {
        let mut seen = std::collections::HashSet::new();
        for a in actions() {
            assert!(a.usual.len() <= SLOTS && press(a.id).is_some());
            for k in a.usual {
                assert!(seen.insert(*k), "{k} is there twice");
                assert!(!fixed(k), "{k} has a fixed job");
                assert_eq!(combo(&stroke(k)).as_deref(), Some(*k));
            }
        }
    }

    #[::core::prelude::v1::test]
    fn a_chosen_key_does_what_the_usual_one_did() {
        let mut s = Settings::default();
        assert_eq!(means("m", &s).as_deref(), Some("m"));
        give_in(&mut s, "mute", 0, "ctrl-m");
        assert_eq!(means("ctrl-m", &s).as_deref(), Some("m"));
        // the usual one was replaced
        assert_eq!(means("m", &s), None);
        // others stay as they were, and so do keys nobody knows
        assert_eq!(means("f", &s).as_deref(), Some("f"));
        assert_eq!(means("ctrl-9", &s).as_deref(), Some("ctrl-9"));
        // a letter typed into a text field stays one
        assert!(meant_in(&down("m"), true, &s).is_some());
    }

    #[::core::prelude::v1::test]
    fn a_key_moves_from_one_action_to_another() {
        let mut s = Settings::default();
        give_in(&mut s, "fullscreen", 1, "m");
        assert_eq!(means("m", &s).as_deref(), Some("f"));
        assert_eq!(means("f", &s).as_deref(), Some("f"));
        assert!(keys(action("mute").unwrap(), &s).is_empty());
        // Space stands for the tap of the other key of play
        give_in(&mut s, "play", 1, "x");
        assert_eq!(means("space", &s), None);
        assert_eq!(means("x", &s).as_deref(), Some("k"));
        // back to the usual ones, nothing is kept about them
        give_in(&mut s, "play", 1, "space");
        give_in(&mut s, "mute", 0, "m");
        give_in(&mut s, "fullscreen", 0, "f");
        assert!(s.keys.is_empty(), "{:?}", s.keys);
    }

    #[::core::prelude::v1::test]
    fn keys_are_shown_as_on_the_keyboard() {
        assert_eq!(pretty("ctrl-shift-c"), "Ctrl Shift C");
        assert_eq!(pretty("ctrl-left"), "Ctrl ←");
        assert_eq!((pretty("space"), pretty("-"), pretty("f5")), ("Space".into(), "-".into(), "F5".into()));
        assert!(fixed("5") && fixed("ctrl-5") && fixed("ctrl-tab") && fixed("escape") && !fixed("ctrl-b") && !fixed("-"));
    }
}
