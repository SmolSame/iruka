//! Putting the buttons under the film and the entries of the sidebar where one wants them:
//! what is where, and how a drag moves it.
use crate::store::{self, Arranged, Settings};

/// A button under the film.
pub struct Button {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    /// where it is on a fresh install; None: put away
    home: Option<Zone>,
    /// cannot be put away
    pub stays: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Zone {
    Left,
    Right,
    Main,
    You,
    Pinned,
    Explore,
    /// put away: the buttons, the entries
    BarAway,
    SideAway,
}

impl Zone {
    pub fn is_bar(self) -> bool {
        matches!(self, Zone::Left | Zone::Right | Zone::BarAway)
    }
    pub fn away(self) -> bool {
        matches!(self, Zone::BarAway | Zone::SideAway)
    }
    fn key(self) -> &'static str {
        match self {
            Zone::Left => "left",
            Zone::Right => "right",
            Zone::Main => "main",
            Zone::You => "you",
            Zone::Pinned => "pinned",
            Zone::Explore => "explore",
            Zone::BarAway => "bar-away",
            Zone::SideAway => "side-away",
        }
    }
}

const fn b(id: &'static str, icon: &'static str, name: &'static str, home: Option<Zone>, stays: bool) -> Button {
    Button { id, icon, name, home, stays }
}

pub const BUTTONS: &[Button] = &[
    b("play", "play", "Play / pause", Some(Zone::Left), true),
    b("next", "skip-forward", "Next video", Some(Zone::Left), false),
    b("sound", "volume-2", "Volume", Some(Zone::Left), false),
    b("clock", "clock", "Time", Some(Zone::Left), false),
    b("jump", "fast-forward", "Jump ahead", Some(Zone::Right), false),
    b("speed", "gauge", "Playback speed", Some(Zone::Right), false),
    b("captions", "captions", "Subtitles/CC", Some(Zone::Right), false),
    b("fuka", "fuka", "Continue in Fuka (sound only)", Some(Zone::Right), false),
    // the way to everything that was put away
    b("settings", "settings", "Settings", Some(Zone::Right), true),
    b("pip", "picture-in-picture", "Picture-in-picture", Some(Zone::Right), false),
    b("theater", "rectangle-horizontal", "Theater mode", Some(Zone::Right), false),
    b("full", "maximize", "Full screen", Some(Zone::Right), false),
    b("shot", "camera", "Screenshot", None, false),
    b("ab", "repeat", "Repeat between two points", None, false),
    b("sleep", "moon", "Sleep timer", None, false),
    b("audio", "headphones", "Audio only", None, false),
];

pub fn button(id: &str) -> Option<&'static Button> {
    BUTTONS.iter().find(|b| b.id == id)
}

/// The entries of the sidebar on a fresh install. Which of them there are depends on the
/// account and the settings; that is for the sidebar to say.
pub const ENTRIES: &[(Zone, &[&str])] = &[
    (Zone::Main, &["home", "shorts", "subs"]),
    (Zone::You, &["history", "playlists", "later", "favorites", "liked", "downloads"]),
    (Zone::Explore, &["ex0", "ex1", "ex2", "ex3", "ex4", "ex5", "ex6"]),
];

fn homes() -> impl Iterator<Item = (Zone, &'static str)> {
    BUTTONS
        .iter()
        .map(|b| (b.home.unwrap_or(Zone::BarAway), b.id))
        .chain(ENTRIES.iter().flat_map(|(z, ids)| ids.iter().map(|i| (*z, *i))))
}

/// What lies in a zone, in order. Something the saved order doesn't know yet (it came with
/// an update) is at the end of the zone it belongs to.
pub fn zone(z: Zone, s: &Settings) -> Vec<String> {
    let mut out = s.arranged.get(z.key()).cloned().unwrap_or_default();
    let known = |id: &str| s.arranged.values().any(|ids| ids.iter().any(|i| i == id));
    out.extend(homes().filter(|(home, id)| *home == z && !known(id)).map(|(_, id)| id.to_string()));
    out
}

/// Puts `id` before `before`, or at the end of the zone. False when it is there already or
/// may not go there.
fn put(id: &str, to: Zone, before: Option<&str>, s: &mut Settings) -> bool {
    let bar = button(id);
    if bar.is_some() != to.is_bar() || to.away() && bar.is_some_and(|b| b.stays) || before == Some(id) {
        return false;
    }
    let pin = id.starts_with(PIN);
    // a channel stays among the channels, and only they are there; put away it is gone
    if pin != (to == Zone::Pinned) && !(pin && to.away()) {
        return false;
    }
    let zones: &[Zone] = if to.is_bar() { &[Zone::Left, Zone::Right, Zone::BarAway] } else { &[Zone::Main, Zone::You, Zone::Pinned, Zone::Explore, Zone::SideAway] };
    let mut now: Arranged = zones.iter().map(|z| (z.key().to_string(), zone(*z, s))).collect();
    let was = now.clone();
    for ids in now.values_mut() {
        ids.retain(|i| i != id);
    }
    if !(pin && to.away()) {
        let ids = now.entry(to.key().into()).or_default();
        let at = before.and_then(|b| ids.iter().position(|i| i == b)).unwrap_or(ids.len());
        ids.insert(at, id.into());
    }
    if now == was {
        return false;
    }
    s.arranged.extend(now);
    true
}

/// Moves something while it is dragged; `save` writes it down when it is let go.
pub fn drag(id: &str, to: Zone, before: Option<&str>) -> bool {
    let mut moved = false;
    store::preview_settings(|s| moved = put(id, to, before, s));
    moved
}

pub fn save() {
    store::update_settings(forget);
}

/// A channel that was dragged out of the sidebar isn't pinned any more.
fn forget(s: &mut Settings) {
    let there = zone(Zone::Pinned, s);
    s.pins.retain(|p| there.iter().any(|i| i.strip_prefix(PIN) == Some(&p.id)));
}

/// Puts something away, or back where it was on a fresh install.
pub fn flip(id: &str) {
    store::update_settings(|s| {
        let bar = button(id).is_some();
        let away = if bar { Zone::BarAway } else { Zone::SideAway };
        let to = if zone(away, s).iter().any(|i| i == id) {
            homes().find(|(_, i)| *i == id).map(|(z, _)| z).filter(|z| !z.away()).unwrap_or(Zone::Right)
        } else {
            away
        };
        put(id, to, None, s);
    });
}

/// Everything where it was on a fresh install. Pinned channels stay.
pub fn reset() {
    store::update_settings(|s| s.arranged.retain(|k, _| k == Zone::Pinned.key()));
}

pub fn is_usual(s: &Settings) -> bool {
    s.arranged.iter().all(|(k, _)| k == Zone::Pinned.key())
}

/// What a pinned channel's id starts with here.
pub const PIN: &str = "pin:";

pub fn pinned(channel: &str) -> bool {
    store::settings_snapshot().pins.iter().any(|p| p.id == channel)
}

/// Pins a channel to the sidebar, or takes it off.
pub fn pin(channel: &str, name: &str, picture: Option<String>) {
    let id = format!("{PIN}{channel}");
    store::update_settings(|s| {
        if s.pins.iter().any(|p| p.id == channel) {
            s.pins.retain(|p| p.id != channel);
            put(&id, Zone::SideAway, None, s);
        } else {
            s.pins.push(store::Pin { id: channel.into(), name: name.into(), picture });
            put(&id, Zone::Pinned, None, s);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_fresh_install_has_everything_in_its_place() {
        let s = Settings::default();
        assert_eq!(zone(Zone::Left, &s), ["play", "next", "sound", "clock"]);
        assert_eq!(zone(Zone::BarAway, &s), ["shot", "ab", "sleep", "audio"]);
        assert_eq!(zone(Zone::Main, &s), ["home", "shorts", "subs"]);
        assert!(zone(Zone::Pinned, &s).is_empty() && is_usual(&s));
    }

    #[::core::prelude::v1::test]
    fn things_go_where_they_are_dragged() {
        let mut s = Settings::default();
        assert!(put("full", Zone::Left, Some("sound"), &mut s));
        assert_eq!(zone(Zone::Left, &s), ["play", "next", "full", "sound", "clock"]);
        assert!(!zone(Zone::Right, &s).contains(&"full".to_string()));
        // already there: nothing to draw anew
        assert!(!put("full", Zone::Left, Some("sound"), &mut s));
        assert!(put("next", Zone::BarAway, None, &mut s) && !is_usual(&s));
        // not everything may go everywhere
        assert!(!put("play", Zone::BarAway, None, &mut s));
        assert!(!put("full", Zone::You, None, &mut s));
        assert!(!put("home", Zone::Right, None, &mut s));
        assert!(!put("home", Zone::Pinned, None, &mut s));
        // the sidebar was not touched by all that
        assert!(!s.arranged.contains_key("main"));
        assert!(put("history", Zone::Main, Some("home"), &mut s));
        assert_eq!(zone(Zone::Main, &s), ["history", "home", "shorts", "subs"]);
        // nothing is lost or there twice
        let mut all: Vec<String> = [Zone::Left, Zone::Right, Zone::BarAway].iter().flat_map(|z| zone(*z, &s)).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), BUTTONS.len());
    }

    #[::core::prelude::v1::test]
    fn what_an_update_brings_shows_up_in_a_saved_order() {
        let mut s = Settings::default();
        put("clock", Zone::Left, Some("play"), &mut s);
        s.arranged.get_mut("right").unwrap().retain(|i| i != "theater");
        assert_eq!(zone(Zone::Right, &s).last().unwrap(), "theater");
    }

    #[::core::prelude::v1::test]
    fn a_channel_dragged_out_of_the_sidebar_is_not_pinned_any_more() {
        let mut s = Settings::default();
        for id in ["UCa", "UCb"] {
            s.pins.push(store::Pin { id: id.into(), name: id.into(), picture: None });
            put(&format!("{PIN}{id}"), Zone::Pinned, None, &mut s);
        }
        assert!(put("pin:UCa", Zone::SideAway, None, &mut s));
        forget(&mut s);
        assert_eq!(s.pins.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["UCb"]);
        assert_eq!(zone(Zone::Pinned, &s), ["pin:UCb"]);
        assert!(!zone(Zone::SideAway, &s).iter().any(|i| i.starts_with(PIN)));
    }
}
