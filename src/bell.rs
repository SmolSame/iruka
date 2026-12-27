//! What the channels of the user are up to, like the bell on youtube.com.
//!
//! With a browser session these are the account's own notifications, and the bell of a
//! channel is the one the account has there. Without one, Iruka looks itself after the
//! channels whose bell was turned on here.
//!
//! YouTube counts notifications as seen everywhere once their list is asked for. So only
//! their number is asked for as time goes by, and the list when somebody wants to read it
//! or a new one is to show on the desktop.
use crate::api::json::{find, find_all, text};
use crate::api::types::{Item, VideoItem};
use crate::api::{innertube, services, web};
use crate::i18n::{t, tf};
use crate::store::{self, Subscription, kv_get, kv_set};
use crate::ui::{app, blocking, toast};
use anyhow::{Context, Result, anyhow, ensure};
use gpui_kit::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// How often the account's number of new notifications is asked for, and how often the
/// channels are looked at without an account.
const ASK_ACCOUNT: Duration = Duration::from_secs(3 * 60);
const ASK_CHANNELS: Duration = Duration::from_secs(5 * 60);
/// Notifications kept without an account, channels looked at, and videos of each remembered.
const KEEP: usize = 40;
const CHANNELS: usize = 40;
const REMEMBER: usize = 60;
/// What is remembered of the account's notifications, so none is told about twice.
const TOLD: usize = 400;
/// Pages of the account's channels read at most.
const PAGES: usize = 40;
/// More at once than this show as one on the desktop.
const APART: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub text: String,
    /// "3 hours ago" as YouTube says it; from `at` where Iruka found it itself
    pub when: String,
    pub at: i64,
    pub avatar: Option<String>,
    pub picture: Option<String>,
    pub url: String,
    pub read: bool,
    /// tells YouTube that it was opened
    #[serde(skip)]
    opened: Option<String>,
}

#[derive(Default)]
pub struct Bell {
    pub notes: Vec<Note>,
    /// new since the list was last opened
    pub unseen: usize,
    pub loading: bool,
    pub failed: bool,
    /// the number YouTube gave last
    counted: Option<usize>,
    /// seen by YouTube's reckoning, because the list was fetched for the desktop, but not by the user
    held: usize,
    /// the bells of all channels are being asked for
    pub learning: bool,
    /// one per look, so an older one that is still under way doesn't undo a newer one
    turn: u64,
}
impl Global for Bell {}

/// Whether there is a bell at all.
pub fn on() -> bool {
    store::settings_snapshot().notifications && !crate::incognito::active()
}

/// The account's own notifications are there to be read.
fn account() -> bool {
    web::connected() && !web::expired()
}

pub fn start(cx: &mut App) {
    let bell = cx.default_global::<Bell>();
    if !account() {
        bell.notes = kv_get("bell_notes").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        bell.unseen = kv_get("bell_unseen").and_then(|s| s.parse().ok()).unwrap_or(0);
    } else {
        bell.held = kv_get("bell_held").and_then(|s| s.parse().ok()).unwrap_or(0);
        bell.unseen = bell.held;
    }
    cx.spawn(async move |cx| {
        let mut wait = Duration::from_secs(8);
        loop {
            cx.background_executor().timer(wait).await;
            if on() {
                look(cx).await;
            }
            wait = if account() { ASK_ACCOUNT } else { ASK_CHANNELS };
        }
    })
    .detach();
}

/// Looks now, not when it is time again.
pub fn look_soon(cx: &mut App) {
    if on() {
        cx.spawn(async move |cx| look(cx).await).detach();
    }
}

async fn look(cx: &mut AsyncApp) {
    if account() { look_at_account(cx).await } else { look_at_channels(cx).await }
}

async fn look_at_account(cx: &mut AsyncApp) {
    let turn = cx.update(|cx| cx.default_global::<Bell>().turn);
    let Ok(count) = blocking(unseen_count).await else { return };
    let popups = store::settings_snapshot().notification_popups;
    let new = cx.update(|cx| {
        let bell = cx.default_global::<Bell>();
        if bell.turn != turn {
            return 0;
        }
        let new = news(bell.counted, count);
        bell.counted = Some(count);
        bell.unseen = bell.held + count;
        cx.refresh_windows();
        new
    });
    if new == 0 || !popups {
        return;
    }
    let Ok(notes) = blocking(account_notes).await else {
        // the next look tells about them
        cx.update(|cx| {
            let bell = cx.default_global::<Bell>();
            if bell.turn == turn {
                bell.counted = Some(count - new);
            }
        });
        return;
    };
    cx.update(|cx| {
        let hide_shorts = store::settings_snapshot().hide_shorts;
        let unknown = learn_notes(&notes);
        let bell = cx.default_global::<Bell>();
        if bell.turn == turn {
            // YouTube starts counting anew
            bell.held += unknown.as_ref().map_or(count, |u| u.len().min(count));
            bell.counted = Some(0);
            bell.unseen = bell.held;
            kv_set("bell_held", &bell.held.to_string());
        }
        let fresh: Vec<Note> = unknown.unwrap_or_default().into_iter().filter(|n| !n.read).take(new).filter(|n| !(hide_shorts && n.is_short())).collect();
        bell.notes = notes;
        pop_up(fresh, cx);
        cx.refresh_windows();
    });
}

/// The notes that were in no list before, or None where no list was remembered yet. The number
/// alone doesn't say which are new: YouTube keeps some that matter at the top for days, and
/// counts anew what was there already.
fn learn_notes(notes: &[Note]) -> Option<Vec<Note>> {
    let known: Option<Vec<String>> = kv_get("bell_told").and_then(|s| serde_json::from_str(&s).ok());
    let (unknown, told) = unknown(notes, known.as_deref());
    kv_set("bell_told", &serde_json::to_string(&told).unwrap_or_default());
    known.map(|_| unknown)
}

/// Which of `notes` are not `known`, and what to know from now on.
fn unknown(notes: &[Note], known: Option<&[String]>) -> (Vec<Note>, Vec<String>) {
    // by its number, and by what it says, should the same one come under another number
    let marks = |n: &Note| [n.id.clone(), format!("{} {}", n.url, n.text)];
    let known = known.unwrap_or_default();
    let old: HashSet<&str> = known.iter().map(String::as_str).collect();
    let new = notes.iter().filter(|n| !marks(n).iter().any(|m| old.contains(m.as_str()))).cloned().collect();
    let mut told: Vec<String> = notes.iter().flat_map(marks).collect();
    let here: HashSet<String> = told.iter().cloned().collect();
    told.extend(known.iter().filter(|m| !here.contains(*m)).cloned());
    told.truncate(TOLD);
    (new, told)
}

/// How many came since the last time. The first number says nothing: those may be days old.
fn news(before: Option<usize>, now: usize) -> usize {
    match before {
        None => 0,
        // the list was opened somewhere else in between
        Some(before) if now < before => now,
        Some(before) => now - before,
    }
}

fn unseen_count() -> Result<usize> {
    let r = web::web_call("notification/get_unseen_count", json!({}))?;
    ensure!(!web::logged_out(&r), "signed out");
    find(&r, "unseenCount").and_then(Value::as_u64).map(|n| n as usize).context("no count")
}

fn account_notes() -> Result<Vec<Note>> {
    let r = web::web_call("notification/get_notification_menu", json!({ "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX" }))?;
    ensure!(!web::logged_out(&r), "signed out");
    Ok(parse_notes(&r))
}

fn parse_notes(r: &Value) -> Vec<Note> {
    let mut found = Vec::new();
    find_all(r, "notificationRenderer", &mut found);
    let picture = |v: &Value, key: &str| Some(v.get(key)?.get("thumbnails")?.as_array()?.last()?.get("url")?.as_str()?.to_string());
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter_map(|n| {
            let end = n.get("navigationEndpoint")?;
            let video = |key: &str| end.get(key).and_then(|e| e.get("videoId")).and_then(Value::as_str);
            let url = if let Some(id) = video("reelWatchEndpoint") {
                format!("/shorts/{id}")
            } else if let Some(id) = video("watchEndpoint") {
                format!("/watch?v={id}")
            } else if let Some(url) = end.pointer("/commandMetadata/webCommandMetadata/url").and_then(Value::as_str).filter(|u| u.len() > 1) {
                url.to_string()
            } else {
                // somebody's comment: the video it is under
                format!("/watch?v={}", find(end, "videoId")?.as_str()?)
            };
            Some(Note {
                id: n.get("notificationId").and_then(Value::as_str)?.to_string(),
                text: n.get("shortMessage").map(text)?,
                when: n.get("sentTimeText").map(text).unwrap_or_default(),
                at: 0,
                avatar: picture(n, "thumbnail"),
                picture: picture(n, "videoThumbnail"),
                url: format!("https://www.youtube.com{url}"),
                read: n.get("read").and_then(Value::as_bool).unwrap_or(false),
                opened: n.pointer("/recordClickEndpoint/recordNotificationInteractionsEndpoint/serializedInteractionsRequest").and_then(Value::as_str).map(str::to_string),
            })
        })
        .filter(|n| seen.insert(n.id.clone()))
        .collect()
}

impl Note {
    pub fn is_short(&self) -> bool {
        self.url.contains("/shorts/")
    }

    pub fn when(&self) -> String {
        if self.at > 0 { crate::api::json::relative_from_ts(self.at) } else { self.when.clone() }
    }

    /// "X uploaded" and "the title", for the two lines a desktop has.
    fn halves(&self) -> (String, String) {
        match self.text.split_once(": ") {
            Some((who, what)) if !what.trim().is_empty() => (who.to_string(), what.to_string()),
            _ => ("Iruka".into(), self.text.clone()),
        }
    }
}

/// Shows new ones on the desktop, a few at most.
fn pop_up(fresh: Vec<Note>, cx: &mut App) {
    if fresh.is_empty() || !store::settings_snapshot().notification_popups {
        return;
    }
    let Some(main) = crate::ui::pip::main_window(cx) else { return };
    if fresh.len() > APART {
        let (title, body) = (tf!("{0} new notifications", fresh.len()), fresh[0].text.clone());
        show(title, body, t("Open"), None, main, cx);
        return;
    }
    for note in fresh {
        let (title, body) = note.halves();
        show(title, body, t("Watch"), Some(note), main, cx);
    }
}

/// A click opens the note, or the whole list.
fn show(title: String, body: String, button: &'static str, note: Option<Note>, main: AnyWindowHandle, cx: &mut App) {
    // later: this may be in the middle of an update of that window
    cx.spawn(async move |cx| {
        let Ok(clicked) = main.update(cx, |_, window, _| crate::notify::show(title, body, button, window)) else { return };
        if clicked.await.is_err() {
            return;
        }
        let _ = main.update(cx, |_, window, cx| {
            app::restore_window(window);
            window.activate_window();
            match &note {
                Some(note) => follow(note, window, cx),
                None => app::open_bell(cx),
            }
        });
    })
    .detach();
}

/// The list was opened: everything in it is seen, and it is fetched anew.
pub fn opened(cx: &mut App) {
    let bell = cx.default_global::<Bell>();
    bell.turn += 1;
    let turn = bell.turn;
    (bell.unseen, bell.held, bell.failed) = (0, 0, false);
    kv_set("bell_held", "0");
    kv_set("bell_unseen", "0");
    if !account() {
        return;
    }
    bell.loading = true;
    cx.spawn(async move |cx| {
        let notes = blocking(account_notes).await;
        cx.update(|cx| {
            let bell = cx.default_global::<Bell>();
            if bell.turn == turn {
                bell.loading = false;
                bell.counted = Some(0);
                match notes {
                    Ok(notes) => {
                        learn_notes(&notes);
                        bell.notes = notes;
                    }
                    Err(e) => {
                        eprintln!("iruka: no notifications: {e:#}");
                        bell.failed = true;
                    }
                }
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

/// Goes where a notification leads.
pub fn follow(note: &Note, window: &mut Window, cx: &mut App) {
    let bell = cx.default_global::<Bell>();
    if let Some(n) = bell.notes.iter_mut().find(|n| n.id == note.id) {
        n.read = true;
    }
    match note.opened.clone() {
        Some(token) => {
            std::thread::spawn(move || {
                let _ = web::web_call("notification/record_interactions", json!({ "serializedRecordNotificationInteractionsRequest": token }));
            });
        }
        None => keep(cx.default_global::<Bell>()),
    }
    let short = note.url.split("/shorts/").nth(1).and_then(|r| r.split(['?', '/']).next()).filter(|id| !id.is_empty());
    match short.map(|id| app::Route::Shorts(Some(id.to_string()))).or_else(|| app::route_from_link(&note.url)) {
        Some(route) => app::navigate(route, window, cx),
        None => crate::browser::open(&note.url),
    }
}

// ───────────────────────── the bell of one channel ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Level {
    All,
    /// what YouTube thinks matters; without an account, only live streams
    Some,
    None,
}

impl Level {
    pub fn icon(self) -> &'static str {
        match self {
            Level::All => "bell-ring",
            Level::Some => "bell",
            Level::None => "bell-off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::All => t("All"),
            Level::Some if account() => t("Personalized"),
            Level::Some => t("Live streams only"),
            Level::None => t("None"),
        }
    }
}

pub const LEVELS: [Level; 3] = [Level::All, Level::Some, Level::None];

/// The bells turned on here, and what is known of the account's.
fn table() -> &'static str {
    if account() { "bells_account" } else { "bells" }
}

static LEVELS_READ: Mutex<Option<(&'static str, HashMap<String, Level>)>> = Mutex::new(None);

fn with_levels<T>(f: impl FnOnce(&mut HashMap<String, Level>) -> T) -> T {
    let mut read = LEVELS_READ.lock();
    let table = table();
    if read.as_ref().is_none_or(|(name, _)| *name != table) {
        *read = Some((table, kv_get(table).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()));
    }
    f(&mut read.as_mut().unwrap().1)
}

/// None where it isn't known: the account's bells are looked up when they are asked for.
pub fn level(channel: &str) -> Option<Level> {
    with_levels(|l| l.get(channel).copied()).or((!account()).then_some(Level::None))
}

fn remember(channel: &str, level: Level) {
    remember_all(vec![(channel.to_string(), level)]);
}

fn remember_all(levels: Vec<(String, Level)>) {
    let (name, json) = with_levels(|l| {
        l.extend(levels);
        (table(), serde_json::to_string(l).unwrap_or_default())
    });
    kv_set(name, &json);
}

/// What the account's bell for a channel is, and what sets it to each level.
fn account_bell(channel: &str) -> Result<(Level, HashMap<String, String>)> {
    let r = web::web_call("browse", json!({ "browseId": channel }))?;
    parse_bell(&r).ok_or_else(|| anyhow!("no bell on this channel"))
}

fn parse_bell(page: &Value) -> Option<(Level, HashMap<String, String>)> {
    let options = find(find(page, "subscribeButtonViewModel")?, "onShowSubscriptionOptions")?;
    let mut rows = Vec::new();
    find_all(options, "listItemViewModel", &mut rows);
    let mut now = None;
    let mut set = HashMap::new();
    for row in rows {
        let level = match find(row, "imageName").and_then(Value::as_str) {
            Some("NOTIFICATIONS_ACTIVE") => Level::All,
            Some("NOTIFICATIONS_NONE") => Level::Some,
            Some("NOTIFICATIONS_OFF") => Level::None,
            _ => continue,
        };
        let params = find(row, "modifyChannelNotificationPreferenceEndpoint").and_then(|e| e.get("params")).and_then(Value::as_str)?;
        set.insert(format!("{level:?}"), params.to_string());
        if row.get("isSelected").and_then(Value::as_bool) == Some(true) {
            now = Some(level);
        }
    }
    Some((now?, set))
}

/// Finds out how the account's bell for a channel stands, and calls back when that is news.
pub fn learn(channel: String, cx: &mut App, changed: impl FnOnce(&mut App) + 'static) {
    if !account() {
        return;
    }
    let id = channel.clone();
    cx.spawn(async move |cx| {
        if let Ok((now, _)) = blocking(move || account_bell(&id)).await {
            if level(&channel) != Some(now) {
                remember(&channel, now);
                cx.update(changed);
            }
        }
    })
    .detach();
}

/// The bells of the channels on one page of the account's list of them.
fn parse_bells(page: &Value) -> Vec<(String, Level)> {
    let mut channels = Vec::new();
    find_all(page, "channelRenderer", &mut channels);
    channels
        .into_iter()
        .filter_map(|c| {
            let bell = find(c, "subscriptionNotificationToggleButtonRenderer")?;
            let now = bell.get("currentStateId")?;
            let state = bell.get("states")?.as_array()?.iter().find(|s| s.get("stateId") == Some(now))?;
            let level = match find(state, "iconType")?.as_str()? {
                "NOTIFICATIONS_ACTIVE" => Level::All,
                "NOTIFICATIONS_NONE" => Level::Some,
                "NOTIFICATIONS_OFF" => Level::None,
                _ => return None,
            };
            Some((c.get("channelId")?.as_str()?.to_string(), level))
        })
        .collect()
}

/// Finds out how the account's bells for all of its channels stand.
pub fn learn_all(cx: &mut App) {
    let bell = cx.default_global::<Bell>();
    if !account() || std::mem::replace(&mut bell.learning, true) {
        return;
    }
    cx.spawn(async move |cx| {
        let mut body = json!({ "browseId": "FEchannels" });
        for _ in 0..PAGES {
            let Ok(page) = blocking(move || web::web_call("browse", body)).await else { break };
            // signed out, or in as somebody else, in between
            if web::logged_out(&page) || !account() {
                break;
            }
            let found = parse_bells(&page);
            remember_all(found);
            cx.update(|cx| cx.refresh_windows());
            let Some(next) = innertube::collect_items(&page).continuation else { break };
            body = json!({ "continuation": next });
        }
        cx.update(|cx| {
            cx.default_global::<Bell>().learning = false;
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn set_level(channel: String, name: String, to: Level, cx: &mut App) {
    let said = match to {
        Level::None => tf!("No notifications from {0}", name),
        _ => tf!("Notifications from {0}: {1}", name, to.label()),
    };
    if !account() {
        remember(&channel, to);
        // with other things to look for, what is there already is not news
        let mut known: HashMap<String, Vec<String>> = kv_get("bell_known").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        known.remove(&channel);
        kv_set("bell_known", &serde_json::to_string(&known).unwrap_or_default());
        toast(cx, said);
        cx.refresh_windows();
        look_soon(cx);
        return;
    }
    let id = channel.clone();
    cx.spawn(async move |cx| {
        let done = blocking(move || {
            let (_, set) = account_bell(&id)?;
            let params = set.get(&format!("{to:?}")).context("no such level")?;
            let r = web::web_call("notification/modify_channel_preference", json!({ "params": params }))?;
            ensure!(!web::logged_out(&r), "signed out");
            Ok(())
        })
        .await;
        cx.update(|cx| {
            match done {
                Ok(()) => {
                    remember(&channel, to);
                    toast(cx, said);
                }
                Err(e) => toast(cx, tf!("Couldn't change the notifications: {0}", format!("{e:#}"))),
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

// ───────────────────────── without an account ─────────────────────────

fn keep(bell: &Bell) {
    if account() {
        return;
    }
    kv_set("bell_notes", &serde_json::to_string(&bell.notes).unwrap_or_default());
    kv_set("bell_unseen", &bell.unseen.to_string());
}

async fn look_at_channels(cx: &mut AsyncApp) {
    let fresh = blocking(|| {
        let subs: Vec<(Subscription, Level)> = store::subscriptions()
            .into_iter()
            .filter_map(|s| {
                let l = level(&s.channel_id).filter(|l| *l != Level::None)?;
                Some((s, l))
            })
            .take(CHANNELS)
            .collect();
        if subs.is_empty() {
            return Vec::new();
        }
        let known: HashMap<String, Vec<String>> = kv_get("bell_known").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut now = HashMap::new();
        let mut fresh = Vec::new();
        for some in subs.chunks(3) {
            let looked: Vec<_> = std::thread::scope(|s| {
                let looks: Vec<_> = some.iter().map(|(sub, level)| {
                    let known = known.get(&sub.channel_id);
                    s.spawn(move || (sub, look_at(sub, *level, known)))
                }).collect();
                looks.into_iter().filter_map(|l| l.join().ok()).collect()
            });
            for (sub, (notes, seen)) in looked {
                // nothing at all on the first look: it failed, and the next one is the first
                if seen.is_empty() && !known.contains_key(&sub.channel_id) {
                    continue;
                }
                fresh.extend(notes);
                now.insert(sub.channel_id.clone(), seen);
            }
        }
        kv_set("bell_known", &serde_json::to_string(&now).unwrap_or_default());
        fresh
    })
    .await;
    if fresh.is_empty() {
        return;
    }
    cx.update(|cx| {
        let bell = cx.default_global::<Bell>();
        bell.unseen += fresh.len();
        bell.notes.splice(0..0, fresh.iter().cloned());
        bell.notes.truncate(KEEP);
        keep(bell);
        pop_up(fresh, cx);
        cx.refresh_windows();
    });
}

/// What is new on a channel, and what to remember of it.
fn look_at(sub: &Subscription, level: Level, known: Option<&Vec<String>>) -> (Vec<Note>, Vec<String>) {
    let streams = innertube::channel(&sub.channel_id, Some(crate::feed::LIVE_TAB)).map(|p| p.page.items).unwrap_or_default();
    let streams: Vec<VideoItem> = streams.into_iter().filter_map(|i| if let Item::Video(v) = i { Some(v) } else { None }).collect();
    let uploads = if level == Level::All { services::channel_rss(&sub.channel_id).map(|r| r.1).unwrap_or_default() } else { Vec::new() };
    let (new, seen) = sift(&streams, &uploads, known);
    let now = crate::api::json::now();
    let notes = new
        .into_iter()
        .map(|(v, live)| Note {
            id: v.id.clone(),
            text: if live { tf!("{0} is live: {1}", sub.name, v.title) } else { tf!("{0} uploaded: {1}", sub.name, v.title) },
            at: if live { now } else { v.published_ts.unwrap_or(now) },
            avatar: sub.avatar.clone(),
            picture: Some(format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", v.id)),
            url: format!("https://www.youtube.com/{}{}", if v.is_short { "shorts/" } else { "watch?v=" }, v.id),
            ..Default::default()
        })
        .collect();
    (notes, seen)
}

/// The videos nobody was told of yet, and whether each is live, with all to remember now.
/// `streams` are the channel's streams, `uploads` everything it put out.
fn sift<'a>(streams: &'a [VideoItem], uploads: &'a [VideoItem], known: Option<&Vec<String>>) -> (Vec<(&'a VideoItem, bool)>, Vec<String>) {
    let live = |v: &&VideoItem| v.is_live && !v.is_upcoming;
    let of_streams: HashSet<&str> = streams.iter().map(|v| v.id.as_str()).collect();
    // a stream is in the uploads from the day it was announced, and is no upload
    let uploads = uploads.iter().filter(|v| !of_streams.contains(v.id.as_str()) && !v.is_live && !v.is_upcoming);
    let all: Vec<(&VideoItem, bool)> = streams.iter().filter(live).map(|v| (v, true)).chain(uploads.map(|v| (v, false))).collect();
    let mut seen: Vec<String> = all.iter().map(|(v, _)| v.id.clone()).collect();
    let new = match known {
        // the first look at a channel only learns what is there
        None => Vec::new(),
        Some(known) => {
            let new = all.into_iter().filter(|(v, _)| !known.contains(&v.id)).collect();
            // what a look that failed did not see stays known
            seen.extend(known.iter().filter(|id| !seen.contains(id)).cloned().collect::<Vec<_>>());
            new
        }
    };
    seen.truncate(REMEMBER);
    (new, seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(id: &str, live: bool, upcoming: bool) -> VideoItem {
        VideoItem { id: id.into(), is_live: live, is_upcoming: upcoming, ..Default::default() }
    }

    #[::core::prelude::v1::test]
    fn a_stream_is_told_of_when_it_begins() {
        let ids = |new: &[(&VideoItem, bool)]| new.iter().map(|(v, live)| (v.id.clone(), *live)).collect::<Vec<_>>();
        // announced: in the feed already, but nothing to watch
        let (streams, uploads) = ([video("s", false, true), video("old", false, false)], [video("s", false, false), video("u", false, false)]);
        let (new, seen) = sift(&streams, &uploads, None);
        assert!(new.is_empty());
        let (new, seen) = sift(&streams, &uploads, Some(&seen));
        assert!(new.is_empty());
        // begins
        let streams = [video("s", true, false), video("old", false, false)];
        let (new, seen) = sift(&streams, &uploads, Some(&seen));
        assert_eq!(ids(&new), [("s".to_string(), true)]);
        // and is over: neither news nor an upload
        let streams = [video("s", false, false), video("old", false, false)];
        let more = [video("n", false, false), video("s", false, false), video("u", false, false)];
        let (new, seen) = sift(&streams, &more, Some(&seen));
        assert_eq!(ids(&new), [("n".to_string(), false)]);
        // a look that saw nothing at all forgets nothing
        let (_, seen) = sift(&[], &[], Some(&seen));
        assert!(sift(&streams, &more, Some(&seen)).0.is_empty());
    }

    #[::core::prelude::v1::test]
    fn only_what_came_since_is_news() {
        assert_eq!(news(None, 19), 0);
        assert_eq!(news(Some(19), 21), 2);
        assert_eq!(news(Some(19), 1), 1);
        assert_eq!(news(Some(0), 0), 0);
    }

    #[::core::prelude::v1::test]
    fn nothing_is_told_twice() {
        let note = |id: &str, text: &str| Note { id: id.into(), text: text.into(), url: format!("https://www.youtube.com/watch?v={text}"), ..Default::default() };
        let ids = |notes: &[Note]| notes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let (_, told) = unknown(&[note("pinned", "a"), note("2", "b")], None);
        // one more came, under the one YouTube keeps at the top
        let list = [note("pinned", "a"), note("3", "c"), note("2", "b")];
        let (new, told) = unknown(&list, Some(&told));
        assert_eq!(ids(&new), ["3"]);
        // counted again though nothing came, also under another number or with another title
        assert!(unknown(&list, Some(&told)).0.is_empty());
        assert!(unknown(&[note("9", "a"), note("3", "c, renamed")], Some(&told)).0.is_empty());
        // what left the list is still known when it is back, and the memory has an end
        let (_, told) = unknown(&[note("4", "d")], Some(&told));
        assert!(unknown(&list, Some(&told)).0.is_empty());
        let many: Vec<Note> = (0..TOLD).map(|i| note(&format!("n{i}"), &format!("t{i}"))).collect();
        assert_eq!(unknown(&many, Some(&told)).1.len(), TOLD);
    }

    #[::core::prelude::v1::test]
    fn the_list_of_an_account() {
        let note = |id: &str, end: Value| json!({ "notificationRenderer": {
            "notificationId": id, "read": false, "shortMessage": { "simpleText": "Some Channel is live: A stream: part 2" }, "sentTimeText": { "simpleText": "2 hours ago" },
            "thumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/a" }] }, "videoThumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/x/hq.jpg" }] },
            "navigationEndpoint": end,
            "recordClickEndpoint": { "recordNotificationInteractionsEndpoint": { "serializedInteractionsRequest": "tok" } }
        } });
        let r = json!({ "items": [
            note("1", json!({ "watchEndpoint": { "videoId": "aaaaaaaaaaa" } })),
            note("2", json!({ "reelWatchEndpoint": { "videoId": "bbbbbbbbbbb" } })),
            note("3", json!({ "commandMetadata": { "webCommandMetadata": { "url": "/post/xyz" } }, "browseEndpoint": {} })),
            note("4", json!({ "getCommentsFromInboxCommand": { "videoId": "ccccccccccc" } })),
            note("1", json!({ "watchEndpoint": { "videoId": "aaaaaaaaaaa" } })),
            note("5", json!({})),
        ] });
        let notes = parse_notes(&r);
        let urls: Vec<_> = notes.iter().map(|n| n.url.trim_start_matches("https://www.youtube.com")).collect();
        assert_eq!(urls, ["/watch?v=aaaaaaaaaaa", "/shorts/bbbbbbbbbbb", "/post/xyz", "/watch?v=ccccccccccc"]);
        assert_eq!(notes[0].halves(), ("Some Channel is live".into(), "A stream: part 2".into()));
        assert_eq!((notes[0].when(), notes[0].opened.as_deref()), ("2 hours ago".into(), Some("tok")));
    }

    #[::core::prelude::v1::test]
    fn the_bell_of_a_channel() {
        let row = |image: &str, on: bool| json!({ "listItemViewModel": {
            "leadingImage": { "sources": [{ "clientResource": { "imageName": image } }] }, "isSelected": on,
            "rendererContext": { "commandContext": { "onTap": { "innertubeCommand": { "modifyChannelNotificationPreferenceEndpoint": { "params": image.to_lowercase() } } } } }
        } });
        let page = json!({ "header": { "subscribeButtonViewModel": { "onShowSubscriptionOptions": { "listItems": [
            row("NOTIFICATIONS_ACTIVE", false), row("NOTIFICATIONS_NONE", true), row("NOTIFICATIONS_OFF", false),
            { "listItemViewModel": { "leadingImage": { "sources": [{ "clientResource": { "imageName": "PERSON_MINUS" } }] } } }
        ] } } } });
        let (now, set) = parse_bell(&page).unwrap();
        assert_eq!((now, set.len(), set["All"].as_str()), (Level::Some, 3, "notifications_active"));
        assert!(parse_bell(&json!({})).is_none());
    }

    #[::core::prelude::v1::test]
    fn the_bells_of_all_channels() {
        let channel = |id: &str, now: u64| json!({ "channelRenderer": { "channelId": id, "subscribeButton": { "subscribeButtonRenderer": { "notificationPreferenceButton": {
            "subscriptionNotificationToggleButtonRenderer": { "currentStateId": now, "states": [
                { "stateId": 3, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_NONE" } } } },
                { "stateId": 2, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_ACTIVE" } } } },
                { "stateId": 0, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_OFF" } } } },
            ] }
        } } } } });
        let page = json!({ "contents": [channel("a", 2), channel("b", 3), channel("c", 0), channel("d", 9), { "channelRenderer": { "channelId": "e" } }] });
        assert_eq!(parse_bells(&page), [("a".to_string(), Level::All), ("b".to_string(), Level::Some), ("c".to_string(), Level::None)]);
    }

    /// Whether YouTube still says how the bells stand in the list of channels. Only reads, and
    /// prints numbers: `IRUKA_BROWSER=Floorp`, with a data folder of its own.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn bells_of_a_browser() {
        let page = web::call_as_browser("browse", json!({ "browseId": "FEchannels" }));
        let mut channels = Vec::new();
        find_all(&page, "channelRenderer", &mut channels);
        let bells = parse_bells(&page);
        println!("{} channels, {} with a bell that is understood", channels.len(), bells.len());
        println!("all {}, some {}, none {}", bells.iter().filter(|b| b.1 == Level::All).count(), bells.iter().filter(|b| b.1 == Level::Some).count(), bells.iter().filter(|b| b.1 == Level::None).count());
        if let Some(Value::Object(c)) = channels.first() {
            println!("fields: {:?}", c.keys().collect::<Vec<_>>());
            println!("in the button: {:?}", c.get("subscribeButton").and_then(|b| b.pointer("/subscribeButtonRenderer")).and_then(Value::as_object).map(|b| b.keys().cloned().collect::<Vec<_>>()));
        }
        assert!(!bells.is_empty());
    }
}
