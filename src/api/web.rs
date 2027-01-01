//! Browser sign-in: the YouTube website's own session cookies.
//!
//! The TV sign-in reads the account (feeds, history, likes) and, through the TV
//! client in `streams`, plays videos as the account when a JavaScript runtime is
//! installed. Without one, the website's cookies are the way to report playback
//! the way youtube.com does: the video lands in the account's watch history and
//! the position you stopped at is what other devices resume from.
//!
//! Signing in happens in a real browser (Edge, Chrome, Brave or Chromium) started
//! with its own empty profile. The app reads that profile's youtube.com cookies over
//! the browser's local debugging pipe once sign-in is done, then closes the browser
//! and deletes the profile. Alternatively the person picks a Firefox-family browser
//! they are already signed in with, and its youtube.com cookies are used (`firefox`).
//! Nothing else from the user's browsers is read.
pub mod firefox;
use super::http;
use anyhow::{Context, Result, anyhow};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

/// Fallback WEB client version if the live one can't be fetched; the account's
/// calls prefer `reporting::web_client_version()`.
pub(super) const WEB_VERSION: &str = "2.20261125.00.00";
const REFUSED: &str = "YouTube refused the browser session";
const ORIGIN: &str = "https://www.youtube.com";
const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3Dhttps%253A%252F%252Fwww.youtube.com%252F";

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Session {
    cookies: BTreeMap<String, String>,
    account: Option<String>,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    page_id: Option<String>,
    #[serde(default)]
    history_key: Option<u64>,
    /// The Firefox-family browser this session is shared with. The browser keeps
    /// renewing its cookies, so they are read from it again (see [`renew`]).
    #[serde(default)]
    browser: Option<String>,
    #[serde(skip)]
    identity: Arc<()>,
}

fn session() -> &'static Mutex<Option<Arc<Session>>> {
    static S: OnceLock<Mutex<Option<Arc<Session>>>> = OnceLock::new();
    S.get_or_init(|| {
        let s: Option<Session> = crate::store::kv_get("web_session").and_then(|s| serde_json::from_str(&s).ok());
        let s = s.filter(|s| has_login(&s.cookies)).map(|mut s| {
            if s.history_key.is_none() {
                s.history_key = Some(rand::random());
                save(Some(&s));
            }
            Arc::new(s)
        });
        Mutex::new(s)
    })
}

fn save(s: Option<&Session>) {
    crate::store::kv_set("web_session", &s.map(|s| serde_json::to_string(s).unwrap_or_default()).unwrap_or_default());
}

fn has_login(c: &BTreeMap<String, String>) -> bool {
    (c.contains_key("SAPISID") || c.contains_key("__Secure-3PAPISID")) && (c.contains_key("SID") || c.contains_key("__Secure-3PSID"))
}

/// Whether a browser sign-in is stored (even if temporarily masked by Incognito).
pub fn has_stored_session() -> bool {
    session().lock().is_some()
}

/// The stored browser session's account name (even if temporarily masked by Incognito).
pub fn stored_account_name() -> Option<String> {
    session().lock().as_ref().and_then(|s| s.account.clone())
}

/// Whether the browser sign-in is connected.
pub fn connected() -> bool {
    !crate::incognito::active() && has_stored_session()
}

/// The account name the browser session belongs to.
pub fn account_name() -> Option<String> {
    if crate::incognito::active() {
        return None;
    }
    stored_account_name()
}

/// The @handle of the account the browser session belongs to.
pub fn account_handle() -> Option<String> {
    active_session().and_then(|s| s.handle.clone())
}

/// Asks for the handle of a session stored before handles were kept.
pub fn learn_handle() {
    let Some(old) = active_session().filter(|s| s.handle.is_none()) else { return };
    let Ok((_, Some(handle))) = fetch_account(&old) else { return };
    let mut s = session().lock();
    let Some(now) = s.as_ref().filter(|s| Arc::ptr_eq(&s.identity, &old.identity)) else { return };
    let fresh = Session { handle: Some(handle), ..(**now).clone() };
    save(Some(&fresh));
    *s = Some(Arc::new(fresh));
}

/// YouTube answered the stored browser session as signed out (its cookies expired or
/// were rotated): it still looks connected, but history reporting no longer counts (#519).
static EXPIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Marks the stored browser session as refused by YouTube until it is connected again.
pub fn mark_expired() {
    if has_stored_session() && !EXPIRED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        eprintln!("iruka: YouTube refused the browser session; it needs to be connected again");
    }
}

/// Whether YouTube refused the stored browser session (see [`mark_expired`]).
pub fn expired() -> bool {
    EXPIRED.load(std::sync::atomic::Ordering::SeqCst) && has_stored_session()
}

/// Whether a signed-in response says YouTube saw no signed-in account.
pub fn logged_out(response: &Value) -> bool {
    response.pointer("/responseContext/mainAppWebResponseContext/loggedOut").and_then(Value::as_bool) == Some(true)
}

pub fn disconnect() {
    keep_chips(Vec::new());
    let mut s = session().lock();
    *s = None;
    save(None);
    EXPIRED.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Stores a set of youtube.com cookies and checks they belong to a signed-in account.
fn connect(cookies: BTreeMap<String, String>, page_id: Option<String>) -> Result<String> {
    connect_shared(cookies, page_id, None)
}

/// Uses the YouTube session of a Firefox-family browser the person picked.
pub fn connect_browser(browser: &str) -> Result<String> {
    connect_shared(firefox::cookies(browser)?, None, Some(browser.to_string()))
}

/// The browser on this computer the session is shared with, if it is.
pub fn shared_with() -> Option<&'static str> {
    let browser = session().lock().as_ref()?.browser.clone()?;
    firefox::browsers().into_iter().find(|name| *name == browser)
}

/// When a shared session's cookies were last read from the browser.
static RENEWED: Mutex<Option<Instant>> = Mutex::new(None);
/// Google changes some of a session's cookies every now and then, and the browser
/// gets the new ones. An app left open for long reads them again this often.
const RENEW_AFTER: Duration = Duration::from_secs(20 * 60);

/// Reads a shared session's cookies from its browser again when they are old, or
/// at once with `now` (YouTube just refused them). Whether they changed.
fn renew(now: bool) -> bool {
    let Some(old) = session().lock().clone() else { return false };
    let Some(browser) = &old.browser else { return false };
    let mut last = RENEWED.lock();
    let wait = if now { Duration::from_secs(20) } else { RENEW_AFTER };
    if last.is_some_and(|at| at.elapsed() < wait) {
        return false;
    }
    *last = Some(Instant::now());
    let cookies = match firefox::cookies(browser) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("iruka: {e:#}");
            return false;
        }
    };
    if cookies == old.cookies {
        return false;
    }
    let same = ["SAPISID", "__Secure-3PAPISID"].iter().all(|k| cookies.get(*k) == old.cookies.get(*k));
    let mut fresh = Session { cookies, ..(*old).clone() };
    if !same {
        // signed in anew over there, maybe as someone else: a new session here too
        keep_chips(Vec::new());
        fresh = Session { cookies: fresh.cookies, browser: fresh.browser, history_key: Some(rand::random()), ..Default::default() };
        match fetch_account(&fresh) {
            Ok((name, handle)) => {
                fresh.account = Some(name);
                fresh.handle = handle;
            }
            Err(e) => {
                eprintln!("iruka: {e:#}");
                return false;
            }
        }
    }
    let mut s = session().lock();
    // disconnected or connected anew meanwhile
    if !s.as_ref().is_some_and(|s| Arc::ptr_eq(s, &old)) {
        return false;
    }
    save(Some(&fresh));
    *s = Some(Arc::new(fresh));
    EXPIRED.store(false, std::sync::atomic::Ordering::SeqCst);
    true
}

fn connect_shared(cookies: BTreeMap<String, String>, page_id: Option<String>, browser: Option<String>) -> Result<String> {
    if !has_login(&cookies) {
        return Err(anyhow!("These cookies aren't from a signed-in YouTube session."));
    }
    let mut candidate = Session { cookies, page_id, browser, history_key: Some(rand::random()), ..Default::default() };
    let (name, handle) = fetch_account(&candidate).context("YouTube didn't accept the session")?;
    candidate.account = Some(name.clone());
    candidate.handle = handle;
    keep_chips(Vec::new());
    let mut s = session().lock();
    save(Some(&candidate));
    *s = Some(Arc::new(candidate));
    EXPIRED.store(false, std::sync::atomic::Ordering::SeqCst);
    Ok(name)
}

/// Writes the browser sign-in's youtube.com cookies as a Netscape cookies.txt for
/// yt-dlp, in the private profile folder under a name of its own. The caller
/// deletes it when yt-dlp is done. None when the browser sign-in isn't connected.
pub fn write_cookies_file() -> Option<PathBuf> {
    if crate::incognito::active() {
        return None;
    }
    use std::sync::atomic::AtomicU64;
    static N: AtomicU64 = AtomicU64::new(0);
    let text = {
        let s = session().lock();
        let s = s.as_ref()?;
        let mut t = String::from("# Netscape HTTP Cookie File\n");
        for (k, v) in &s.cookies {
            // domain, include subdomains, path, secure, expiry, name, value
            t.push_str(&format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{k}\t{v}\n"));
        }
        t
    };
    let path = crate::store::data_dir().join(format!("yt-dlp-cookies-{}-{}.txt", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    use std::io::Write;
    if opts.open(&path).ok()?.write_all(text.as_bytes()).is_err() {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(path)
}

/// Deletes cookie files a crashed run left behind (they hold the sign-in).
pub fn sweep_cookie_files() {
    let Ok(dir) = std::fs::read_dir(crate::store::data_dir()) else { return };
    for e in dir.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        let Some(rest) = name.strip_prefix("yt-dlp-cookies-").filter(|_| name.ends_with(".txt")) else { continue };
        // a file of another window that is still running stays
        let pid = rest.split('-').next().and_then(|p| p.parse::<u32>().ok());
        if pid.is_none_or(|p| p == std::process::id() || !crate::links::process_alive(p)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn cookie_header(session: &Session) -> String {
    session.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

fn sha1_hex(s: &str) -> String {
    use sha1::{Digest, Sha1};
    Sha1::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The `Authorization` header youtube.com sends with its API calls.
fn sapisid_auth(session: &Session) -> Option<String> {
    let c = &session.cookies;
    let ts = chrono::Utc::now().timestamp();
    let parts: Vec<String> = [("SAPISIDHASH", "SAPISID"), ("SAPISID1PHASH", "__Secure-1PAPISID"), ("SAPISID3PHASH", "__Secure-3PAPISID")]
        .iter()
        .filter_map(|(scheme, name)| {
            let v = c.get(*name).or_else(|| if *name == "SAPISID" { c.get("__Secure-3PAPISID") } else { None })?;
            Some(format!("{scheme} {ts}_{}", sha1_hex(&format!("{ts} {v} {ORIGIN}"))))
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// A call to the YouTube website's API as the signed-in user.
pub(crate) fn session_identity() -> Option<Arc<()>> {
    if crate::incognito::active() {
        return None;
    }
    session().lock().as_ref().map(|connected| connected.identity.clone())
}

pub(crate) fn is_current_session(identity: &Arc<()>) -> bool {
    session_identity().is_some_and(|current| Arc::ptr_eq(&current, identity))
}

pub(crate) fn web_call_for_session(identity: &Arc<()>, endpoint: &str, body: Value) -> Result<Value> {
    if crate::incognito::active() {
        return Err(anyhow!("browser sign-in not connected"));
    }
    let connected = session().lock().clone().filter(|connected| Arc::ptr_eq(&connected.identity, identity))
        .ok_or_else(|| anyhow!("browser session changed"))?;
    web_call_with_session(&connected, endpoint, body)
}

pub fn web_call(endpoint: &str, body: Value) -> Result<Value> {
    call_renewed(active_session, endpoint, body)
}

/// Asks as the session `current` gives, with cookies as new as its browser has them.
fn call_renewed(current: impl Fn() -> Option<Arc<Session>>, endpoint: &str, body: Value) -> Result<Value> {
    renew(false);
    let connected = current().ok_or_else(|| anyhow!("browser sign-in not connected"))?;
    let answer = web_call_with_session(&connected, endpoint, body.clone());
    // Only an answer that says YouTube didn't know the account is asked again (anything
    // else may have been carried out, like a chat message): a shared session may have
    // moved on in its browser, or another call has just read it again.
    if refused(&answer) {
        renew(true);
        if let Some(now) = current().filter(|s| !Arc::ptr_eq(s, &connected)) {
            let answer = web_call_with_session(&now, endpoint, body);
            known_again(&answer);
            return answer;
        }
    }
    known_again(&answer);
    answer
}

fn refused(answer: &Result<Value>) -> bool {
    answer.as_ref().map_or_else(|e| e.to_string().contains(REFUSED), logged_out)
}

/// YouTube knows the account in this answer, so the session is not expired after all.
fn known_again(answer: &Result<Value>) {
    if answer.as_ref().is_ok_and(|r| r.pointer("/responseContext/mainAppWebResponseContext/loggedOut").and_then(Value::as_bool) == Some(false)) {
        EXPIRED.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

fn web_call_with_session(session: &Session, endpoint: &str, mut body: Value) -> Result<Value> {
    let cookie = cookie_header(session);
    let auth = sapisid_auth(session).ok_or_else(|| anyhow!("browser sign-in not connected"))?;
    let st = crate::store::settings_snapshot();
    let cver = reporting::web_client_version();
    // No country: YouTube then takes the one youtube.com itself is shown for. With the Region
    // setting (US unless changed) half of the home feed was other videos than over there.
    body["context"] = json!({ "client": { "clientName": "WEB", "clientVersion": cver, "hl": st.language } });
    let mut headers: Vec<(&str, &str)> = vec![
        ("Cookie", &cookie),
        ("Authorization", &auth),
        ("Origin", ORIGIN),
        ("X-Origin", ORIGIN),
        ("Referer", "https://www.youtube.com/"),
        ("X-Goog-AuthUser", "0"),
        ("X-Youtube-Bootstrap-Logged-In", "true"),
        ("X-Youtube-Client-Name", "1"),
        ("X-Youtube-Client-Version", cver),
    ];
    add_page_id(&mut headers, session);
    let (status, v) = http::post_session_json(
        &format!("https://www.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false"), &body, &headers,
    )?;
    if status == 401 || status == 403 {
        return Err(anyhow!("{REFUSED} (HTTP {status}). Connect it again."));
    }
    if !(200..300).contains(&status) {
        return Err(anyhow!("HTTP {status}"));
    }
    anyhow::ensure!(v.is_object(), "invalid YouTube response");
    Ok(v)
}

fn valid_page_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn add_page_id<'a>(headers: &mut Vec<(&'static str, &'a str)>, session: &'a Session) {
    if let Some(id) = session.page_id.as_deref().filter(|id| valid_page_id(id)) {
        headers.push(("X-Goog-PageId", id));
    }
}

/// The account's name and, when it has a channel, its @handle.
fn fetch_account(session: &Session) -> Result<(String, Option<String>)> {
    let r = web_call_with_session(session, "account/account_menu", json!({}))?;
    let header = crate::api::json::find(&r, "activeAccountHeaderRenderer").ok_or_else(|| anyhow!("not signed in"))?;
    let name = header.get("accountName").map(crate::api::json::text).filter(|s| !s.is_empty());
    let handle = header.get("channelHandle").map(crate::api::json::text).filter(|s| !s.is_empty());
    let shown = name.or_else(|| handle.clone()).ok_or_else(|| anyhow!("not signed in"))?;
    Ok((shown, handle))
}

/// A channel of the account. History and recommendations belong to one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub name: String,
    pub handle: Option<String>,
    pub picture: Option<String>,
    /// None for the one the account starts with
    page_id: Option<String>,
}

impl Channel {
    pub fn in_use(&self) -> bool {
        active_session().is_some_and(|s| s.page_id == self.page_id)
    }
}

fn parse_channels(r: &Value) -> Vec<Channel> {
    let mut found = Vec::new();
    for kind in ["accountItemRenderer", "accountItem"] {
        crate::api::json::find_all(r, kind, &mut found);
    }
    let mut channels: Vec<Channel> = Vec::new();
    for item in found {
        let name = item.get("accountName").map(crate::api::json::text).unwrap_or_default();
        if name.is_empty() || item.get("isDisabled").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let page_id = crate::api::json::find(item, "pageIdToken").and_then(|t| t.get("pageId")).and_then(Value::as_str);
        if page_id.is_some_and(|id| !valid_page_id(id)) || channels.iter().any(|c| c.page_id.as_deref() == page_id) {
            continue;
        }
        let handle = item.get("channelHandle").map(crate::api::json::text).filter(|s| !s.is_empty());
        let picture = item.get("accountPhoto").and_then(crate::api::json::best_thumb);
        channels.push(Channel { name, handle, picture, page_id: page_id.map(str::to_string) });
    }
    channels
}

/// The channels of the connected account.
pub fn channels() -> Result<Vec<Channel>> {
    let r = web_call("account/accounts_list", json!({ "requestType": "ACCOUNTS_LIST_REQUEST_TYPE_CHANNEL_SWITCHER", "callCircumstance": "SWITCHING_USERS_FULL" }))?;
    Ok(parse_channels(&r))
}

/// Goes on as another channel of the connected account. Its name.
pub fn use_channel(channel: &Channel) -> Result<String> {
    let old = active_session().ok_or_else(|| anyhow!("browser sign-in not connected"))?;
    if old.page_id == channel.page_id {
        return Ok(channel.name.clone());
    }
    connect_shared(old.cookies.clone(), channel.page_id.clone(), old.browser.clone())
}

fn active_session() -> Option<Arc<Session>> {
    if crate::incognito::active() {
        return None;
    }
    session().lock().clone()
}

pub(super) fn if_disconnected<T>(f: impl FnOnce() -> T) -> Option<T> {
    let active = session().lock();
    active.is_none().then(f)
}

#[derive(Clone)]
pub(super) struct HistorySession(Arc<Session>);

impl HistorySession {
    pub(super) fn current() -> Option<Self> {
        active_session().map(Self)
    }

    pub(super) fn key(&self) -> u64 {
        self.0.history_key.expect("connected browser session has a history key")
    }

    pub(super) fn if_current<T>(&self, f: impl FnOnce() -> T) -> Option<T> {
        if crate::incognito::active() {
            return None;
        }
        let active = session().lock();
        // the same sign-in, also after its cookies were renewed
        active.as_ref().filter(|s| Arc::ptr_eq(&s.identity, &self.0.identity)).map(|_| f())
    }

    pub(super) fn call(&self, endpoint: &str, body: Value) -> Result<Value> {
        anyhow::ensure!(self.if_current(|| ()).is_some(), "YouTube history account changed");
        let ours = || active_session().filter(|s| Arc::ptr_eq(&s.identity, &self.0.identity));
        call_renewed(ours, endpoint, body)
    }

    pub(super) fn cookie_header(&self) -> String {
        cookie_header(&self.latest())
    }

    /// The session with the cookies it has now.
    fn latest(&self) -> Arc<Session> {
        session().lock().as_ref().filter(|s| Arc::ptr_eq(&s.identity, &self.0.identity)).unwrap_or(&self.0).clone()
    }
}

/// Regular videos and mixes of a page, without the Shorts shelf (its items carry no channel or length).
fn long_videos(p: crate::api::types::Page) -> crate::api::types::Page {
    use crate::api::types::Item;
    let mut seen = std::collections::HashSet::new();
    let mut keep = |i: &Item| match i {
        Item::Video(v) => !v.is_short && !v.channel_name.is_empty() && seen.insert(v.id.clone()),
        Item::Playlist(p) => !p.title.is_empty() && seen.insert(p.id.clone()),
        Item::Channel(_) => false,
    };
    crate::api::types::Page { items: p.items.into_iter().filter(|i| keep(i)).collect(), continuation: p.continuation }
}

/// One of the tabs youtube.com puts over the account's home feed: its name and what asks for its videos.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chip {
    pub name: String,
    token: String,
}

/// The tabs in a home feed's answer. "All" is the feed itself, so it isn't among them.
fn parse_chips(r: &Value) -> Vec<Chip> {
    let mut found = Vec::new();
    crate::api::json::find_all(r, "chipCloudChipRenderer", &mut found);
    let mut chips: Vec<Chip> = Vec::new();
    for c in found {
        let name = c.get("text").map(crate::api::json::text).unwrap_or_default().trim().to_string();
        let token = crate::api::json::find(c, "continuationCommand").and_then(|c| c.get("token")).and_then(Value::as_str);
        let Some(token) = token.filter(|_| c.get("isSelected").and_then(Value::as_bool) != Some(true)) else { continue };
        if !name.is_empty() && chips.iter().all(|c| c.name != name) {
            chips.push(Chip { name, token: token.to_string() });
        }
    }
    chips
}

const CHIPS: &str = "home_chips";

/// The tabs of the last home feed, kept across launches so that they are there at the start.
fn known_chips() -> &'static Mutex<Arc<Vec<Chip>>> {
    static C: OnceLock<Mutex<Arc<Vec<Chip>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Arc::new(crate::store::kv_get(CHIPS).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())))
}

fn keep_chips(chips: Vec<Chip>) {
    let mut known = known_chips().lock();
    if **known != chips {
        crate::store::kv_set(CHIPS, &serde_json::to_string(&chips).unwrap_or_default());
        *known = Arc::new(chips);
    }
}

/// The account's own tabs over its home feed, in YouTube's order. Empty when there is no browser session.
pub fn chips() -> Arc<Vec<Chip>> {
    if connected() { known_chips().lock().clone() } else { Arc::default() }
}

/// The account's own home feed, the same one youtube.com shows. Its tabs are then in [`chips`].
pub fn home() -> Result<crate::api::types::Page> {
    let identity = session_identity();
    let r = web_call("browse", json!({ "browseId": "FEwhat_to_watch" }))?;
    let chips = parse_chips(&r);
    // not those of an account that was left meanwhile
    if !chips.is_empty() && !logged_out(&r) && identity.is_some_and(|i| is_current_session(&i)) {
        keep_chips(chips);
    }
    Ok(long_videos(crate::api::innertube::collect_items(&r)))
}

/// The feed of one of the account's tabs.
pub fn chip_feed(name: &str) -> Result<crate::api::types::Page> {
    let ask = || chips().iter().find(|c| c.name == name).map(|c| browse_continue(&c.token));
    if let Some(Ok(page)) = ask()
        && !page.items.is_empty()
    {
        return Ok(page);
    }
    // what asks for a tab gets old: a new home feed brings new ones
    home()?;
    ask().unwrap_or_else(|| Ok(Default::default()))
}

/// Next page of a feed loaded with the browser session.
pub fn browse_continue(token: &str) -> Result<crate::api::types::Page> {
    let r = web_call("browse", json!({ "continuation": token }))?;
    Ok(long_videos(crate::api::innertube::collect_items(&r)))
}

/// What youtube.com puts beside a video for this account. None without a browser session,
/// or when YouTube didn't know the account.
pub fn related(video_id: &str, playlist_id: Option<&str>) -> Option<crate::api::types::Page> {
    let mut body = json!({ "videoId": video_id, "contentCheckOk": true, "racyCheckOk": true });
    if let Some(p) = playlist_id {
        body["playlistId"] = json!(p);
    }
    active_session()?;
    let r = web_call("next", body).ok().filter(|r| !logged_out(r))?;
    let page = crate::api::innertube::collect_items(r.pointer("/contents/twoColumnWatchNextResults/secondaryResults")?);
    (!page.items.is_empty()).then_some(page)
}

/// Next page of [`related`].
pub fn related_continue(token: &str) -> Result<crate::api::types::Page> {
    Ok(crate::api::innertube::collect_items(&web_call("next", json!({ "continuation": token }))?))
}

// ───────────── sign-in through a browser ─────────────

/// Identifies a supported Chromium-based browser from an executable path.
#[cfg(any(windows, test))]
fn known_chromium_browser(path: &std::path::Path) -> Option<&'static str> {
    let full = path.to_string_lossy().to_ascii_lowercase();
    let file = full.rsplit(['/', '\\']).next()?;
    match file {
        "brave.exe" | "brave-browser" | "brave" => Some("Brave"),
        "msedge.exe" | "microsoft-edge" | "microsoft-edge-stable" => Some("Microsoft Edge"),
        "vivaldi.exe" | "vivaldi" | "vivaldi-stable" => Some("Vivaldi"),
        "chromium.exe" | "chromium" | "chromium-browser" => Some("Chromium"),
        "chrome.exe" if full.contains("chromium") => Some("Chromium"),
        "chrome.exe" | "google-chrome" | "google-chrome-stable" => Some("Google Chrome"),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", test))]
fn desktop_id_to_browser(desktop_id: &str) -> Option<(&'static str, &'static [&'static str])> {
    let id = desktop_id.trim().to_ascii_lowercase();
    if id.contains("brave") {
        Some(("Brave", &["brave-browser", "brave"]))
    } else if id.contains("google-chrome") || id.contains("com.google.chrome") {
        Some(("Google Chrome", &["google-chrome", "google-chrome-stable"]))
    } else if id.contains("chromium") {
        Some(("Chromium", &["chromium", "chromium-browser"]))
    } else if id.contains("edge") {
        Some(("Microsoft Edge", &["microsoft-edge", "microsoft-edge-stable"]))
    } else if id.contains("vivaldi") {
        Some(("Vivaldi", &["vivaldi", "vivaldi-stable"]))
    } else {
        None
    }
}

#[cfg(windows)]
fn default_browser_exe() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW};
    use windows::core::{PCWSTR, PWSTR, w};
    let mut len: u32 = 0;
    // SAFETY: standard Win32 two-call buffer query for the default `https` handler.
    let hr = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, w!("https"), PCWSTR::null(), None, &mut len) };
    if hr.is_err() || len <= 1 || len > 32_768 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            w!("https"),
            PCWSTR::null(),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    };
    if hr.is_err() {
        return None;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..nul]));
    path.is_file().then_some(path)
}

/// Chromium-based browsers the sign-in can use, preferring the system default when supported.
fn find_browser() -> Option<(String, PathBuf)> {
    #[cfg(windows)]
    {
        if let Some(exe) = default_browser_exe()
            && let Some(name) = known_chromium_browser(&exe)
        {
            return Some((name.to_string(), exe));
        }
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let candidates = [
            ("Google Chrome", format!(r"{pf}\Google\Chrome\Application\chrome.exe")),
            ("Google Chrome", format!(r"{pf86}\Google\Chrome\Application\chrome.exe")),
            ("Google Chrome", format!(r"{local}\Google\Chrome\Application\chrome.exe")),
            ("Microsoft Edge", format!(r"{pf86}\Microsoft\Edge\Application\msedge.exe")),
            ("Microsoft Edge", format!(r"{pf}\Microsoft\Edge\Application\msedge.exe")),
            ("Brave", format!(r"{pf}\BraveSoftware\Brave-Browser\Application\brave.exe")),
            ("Brave", format!(r"{local}\BraveSoftware\Brave-Browser\Application\brave.exe")),
            ("Vivaldi", format!(r"{local}\Vivaldi\Application\vivaldi.exe")),
            ("Vivaldi", format!(r"{pf}\Vivaldi\Application\vivaldi.exe")),
            ("Chromium", format!(r"{local}\Chromium\Application\chrome.exe")),
        ];
        candidates.into_iter().map(|(n, p)| (n.to_string(), PathBuf::from(p))).find(|(_, p)| p.is_file())
    }
    #[cfg(not(windows))]
    {
        let path = std::env::var_os("PATH")?;
        let find_in_path = |bin: &str| {
            std::env::split_paths(&path).map(|dir| dir.join(bin)).find(|p| p.is_file())
        };
        #[cfg(target_os = "linux")]
        if let Ok(out) = std::process::Command::new("xdg-settings").args(["get", "default-web-browser"]).output() {
            if out.status.success() {
                if let Some((name, bins)) = desktop_id_to_browser(&String::from_utf8_lossy(&out.stdout)) {
                    for bin in bins {
                        if let Some(p) = find_in_path(bin) {
                            return Some((name.to_string(), p));
                        }
                    }
                }
            }
        }
        let names = [
            ("Google Chrome", "google-chrome"),
            ("Google Chrome", "google-chrome-stable"),
            ("Chromium", "chromium"),
            ("Chromium", "chromium-browser"),
            ("Brave", "brave-browser"),
            ("Brave", "brave"),
            ("Microsoft Edge", "microsoft-edge"),
            ("Microsoft Edge", "microsoft-edge-stable"),
            ("Vivaldi", "vivaldi"),
            ("Vivaldi", "vivaldi-stable"),
        ];
        for (n, bin) in names {
            if let Some(p) = find_in_path(bin) {
                return Some((n.to_string(), p));
            }
        }
        None
    }
}

/// Name of the browser the sign-in will open, if there is one.
pub fn browser_name() -> Option<String> {
    find_browser().map(|(n, _)| n)
}

/// The sign-in browser's DevTools connection. It runs over a pair of pipes that
/// only this process holds (`--remote-debugging-pipe`), not a loopback port that
/// any local process could connect to and read the fresh Google cookies from.
struct Cdp {
    to_browser: std::io::PipeWriter,
    replies: mpsc::Receiver<Value>,
    next_id: i64,
}

impl Cdp {
    /// Adds the pipe flags to the browser's command line. Call `spawn` on the
    /// command, then `Cdp::started` with what this returns.
    fn attach(cmd: &mut std::process::Command) -> Result<(Self, ChildEnds)> {
        // the browser reads commands from the first pipe and writes replies to the second
        let (browser_in, to_browser) = std::io::pipe()?;
        let (from_browser, browser_out) = std::io::pipe()?;
        cmd.arg("--remote-debugging-pipe");
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            use std::os::unix::process::CommandExt;
            let (r, w) = (browser_in.as_raw_fd(), browser_out.as_raw_fd());
            unsafe extern "C" {
                fn dup(fd: i32) -> i32;
                fn dup2(from: i32, to: i32) -> i32;
                fn fcntl(fd: i32, cmd: i32, ...) -> i32;
            }
            const F_SETFD: i32 = 2;
            // SAFETY: only async-signal-safe calls between fork and exec. Chromium
            // expects its input on fd 3 and its output on fd 4.
            unsafe {
                cmd.pre_exec(move || {
                    let (mut r, mut w) = (r, w);
                    if w == 3 {
                        w = dup(w);
                    }
                    if r == 4 {
                        r = dup(r);
                    }
                    if r < 0 || w < 0 || dup2(r, 3) < 0 || dup2(w, 4) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    // dup2 onto the same number keeps close-on-exec; clear it
                    fcntl(3, F_SETFD, 0);
                    fcntl(4, F_SETFD, 0);
                    Ok(())
                });
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
            }
            const HANDLE_FLAG_INHERIT: u32 = 1;
            let (r, w) = (browser_in.as_raw_handle(), browser_out.as_raw_handle());
            // SAFETY: plain Win32 calls on handles this process owns. Only the
            // browser's ends become inheritable; ours stay private.
            unsafe {
                if SetHandleInformation(r, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) == 0
                    || SetHandleInformation(w, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) == 0
                {
                    return Err(std::io::Error::last_os_error().into());
                }
            }
            cmd.arg(format!("--remote-debugging-io-pipes={},{}", r as usize, w as usize));
        }
        let (tx, replies) = mpsc::channel();
        std::thread::Builder::new().name("signin-devtools".into()).spawn(move || {
            use std::io::BufRead;
            let mut reader = std::io::BufReader::new(from_browser);
            let mut buf = Vec::new();
            // messages are JSON, each ended by a NUL byte
            while reader.read_until(0, &mut buf).is_ok_and(|n| n > 0) {
                if buf.last() == Some(&0) {
                    buf.pop();
                }
                if let Ok(v) = serde_json::from_slice::<Value>(&buf) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
                buf.clear();
            }
        })?;
        Ok((Self { to_browser, replies, next_id: 0 }, ChildEnds(browser_in, browser_out)))
    }

    fn call(&mut self, method: &str) -> Result<Value> {
        self.request(method, json!({}), None)
    }

    fn request(&mut self, method: &str, params: Value, session_id: Option<&str>) -> Result<Value> {
        use std::io::Write;
        self.next_id += 1;
        let id = self.next_id;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session_id) = session_id {
            message["sessionId"] = json!(session_id);
        }
        let mut msg = message.to_string().into_bytes();
        msg.push(0);
        self.to_browser.write_all(&msg)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.checked_duration_since(Instant::now()).ok_or_else(|| anyhow!("devtools: no reply"))?;
            let v = self.replies.recv_timeout(left).map_err(|_| anyhow!("devtools: no reply"))?;
            if v.get("id").and_then(Value::as_i64) == Some(id) {
                anyhow::ensure!(v.get("error").is_none(), "DevTools rejected {method}");
                return Ok(v);
            }
        }
    }

    /// Asks the browser for its cookies.
    fn cookies(&mut self) -> Result<Vec<Value>> {
        let v = self.call("Storage.getCookies")?;
        Ok(v.pointer("/result/cookies").and_then(Value::as_array).cloned().unwrap_or_default())
    }

    /// The selected channel comes from the YouTube page in this temporary profile.
    fn selected_page_id(&mut self) -> Result<Option<String>> {
        let tabs = self.call("Target.getTargets")?;
        let target = tabs.pointer("/result/targetInfos").and_then(Value::as_array)
            .and_then(|tabs| tabs.iter().find(|tab| {
                tab.get("type").and_then(Value::as_str) == Some("page")
                    && tab.get("url").and_then(Value::as_str).is_some_and(|url| url == ORIGIN || url.starts_with("https://www.youtube.com/"))
            }))
            .and_then(|tab| tab.get("targetId")).and_then(Value::as_str)
            .ok_or_else(|| anyhow!("Waiting for the YouTube page"))?;
        let attached = self.request("Target.attachToTarget", json!({ "targetId": target, "flatten": true }), None)?;
        let target_session = attached.pointer("/result/sessionId").and_then(Value::as_str).ok_or_else(|| anyhow!("YouTube page closed"))?;
        let evaluated = self.request("Runtime.evaluate", json!({
            "expression": "(location.origin === 'https://www.youtube.com' && window.ytcfg?.get('LOGGED_IN') === true) ? (window.ytcfg.get('DELEGATED_SESSION_ID') || '') : null",
            "returnByValue": true,
        }), Some(target_session));
        let _ = self.request("Target.detachFromTarget", json!({ "sessionId": target_session }), None);
        let evaluated = evaluated?;
        let id = evaluated.pointer("/result/result/value").and_then(Value::as_str)
            .ok_or_else(|| anyhow!("Waiting for the signed-in YouTube page"))?;
        anyhow::ensure!(id.is_empty() || valid_page_id(id), "Invalid YouTube page ID");
        Ok((!id.is_empty()).then(|| id.to_string()))
    }

    fn close_browser(&mut self) {
        let _ = self.call("Browser.close");
    }
}

/// The browser's ends of the pipes. Dropped once it has started, so that only the
/// browser holds them.
struct ChildEnds(#[allow(dead_code)] std::io::PipeReader, #[allow(dead_code)] std::io::PipeWriter);

fn youtube_cookies(list: &[Value]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for c in list {
        let domain = c.get("domain").and_then(Value::as_str).unwrap_or("");
        if !(domain == "youtube.com" || domain.ends_with(".youtube.com")) {
            continue;
        }
        if let (Some(n), Some(v)) = (c.get("name").and_then(Value::as_str), c.get("value").and_then(Value::as_str)) {
            out.insert(n.to_string(), v.to_string());
        }
    }
    out
}

/// Opens a browser window for the user to sign in to YouTube and waits until they
/// have. Returns the account name. `cancel` stops waiting and closes the browser.
///
/// Google refuses to sign in a browser that is controlled over DevTools ("This
/// browser or app may not be secure"), so this is done in two steps on the same
/// temporary profile: the user signs in in a plain browser window, which closes by
/// itself once YouTube opens in it (`ready`), and then a hidden (headless) copy of the
/// browser reads the cookies and the selected channel over the private DevTools pipes.
pub fn browser_sign_in(cancel: Arc<AtomicBool>, ready: Arc<AtomicBool>) -> Result<String> {
    let (_, exe) = find_browser().ok_or_else(|| {
        anyhow!("No supported browser found. Install Google Chrome, Microsoft Edge, Brave, Vivaldi or Chromium, or import a cookies.txt file instead.")
    })?;
    // the profile folder older versions used
    let _ = std::fs::remove_dir_all(crate::store::data_dir().join("signin-browser"));
    let profile = crate::store::data_dir().join(format!("signin-browser-{:016x}", rand::random::<u64>()));
    let mut dir = std::fs::DirBuilder::new();
    dir.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir.mode(0o700);
    }
    dir.create(&profile)?;
    let result = sign_in_window(&exe, &profile, &cancel, &ready, SIGN_IN_URL).and_then(|()| read_signed_in_profile(&exe, &profile, &cancel));
    for _ in 0..8 {
        if std::fs::remove_dir_all(&profile).is_ok() || !profile.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let (cookies, page_id) = result?;
    anyhow::ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
    connect(cookies, page_id)
}

fn sign_in_command(exe: &std::path::Path, profile: &std::path::Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg(format!("--user-data-dir={}", profile.display()))
        .args(["--no-first-run", "--no-default-browser-check", "--disable-sync", "--disable-background-mode"]);
    // the window and the headless copy must encrypt cookies with the same key
    #[cfg(target_os = "linux")]
    cmd.arg("--password-store=basic");
    #[cfg(target_os = "macos")]
    cmd.arg("--use-mock-keychain");
    if let Some(p) = crate::store::proxy_setting() {
        cmd.arg(format!("--proxy-server={}", proxy_without_login(&p)));
    }
    cmd
}

/// Chrome refuses a proxy address with a user name and password in it, and asks for
/// them in the window instead (#676).
fn proxy_without_login(proxy: &str) -> String {
    let proxy = proxy.trim();
    let (scheme, rest) = proxy.split_once("://").map_or(("", proxy), |(s, r)| (s, r));
    let host = rest.split('/').next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    if scheme.is_empty() { host.to_string() } else { format!("{scheme}://{host}") }
}

#[cfg(test)]
mod proxy_tests {
    #[test]
    fn the_browser_gets_the_proxy_without_its_login() {
        let f = super::proxy_without_login;
        assert_eq!(f("http://user:p@ss@10.0.0.1:9788"), "http://10.0.0.1:9788");
        assert_eq!(f("socks5://127.0.0.1:1080/"), "socks5://127.0.0.1:1080");
        assert_eq!(f("user:pass@proxy.example:80"), "proxy.example:80");
    }
}

fn profile_in_use(profile: &std::path::Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let lock = profile.join("lockfile");
        if !lock.exists() {
            return false;
        }
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&lock)
            .is_err()
    }
    #[cfg(unix)]
    {
        // the lock can outlive the browser, so it counts only while its process runs
        profile_process(profile).is_some()
    }
}

/// The process of a browser that runs on `profile`, when it isn't the one started here.
/// The profile's name is made up for this sign-in, so no other browser is ever found.
fn profile_process(profile: &std::path::Path) -> Option<u32> {
    #[cfg(unix)]
    {
        // "<computer>-<process>"
        let lock = std::fs::read_link(profile.join("SingletonLock")).ok()?;
        let pid: u32 = lock.to_string_lossy().rsplit('-').next()?.parse().ok()?;
        #[cfg(target_os = "linux")]
        let command = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        #[cfg(not(target_os = "linux"))]
        let command = std::process::Command::new("ps").args(["-ww", "-o", "command=", "-p", &pid.to_string()]).output().ok()?.stdout;
        // by now the number may belong to something else
        String::from_utf8_lossy(&command).contains(profile.file_name()?.to_str()?).then_some(pid)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let name = profile.file_name()?.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))?;
        // the browser's other processes carry the profile's name too, but with a type
        let ask = format!("Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*user-data-dir=*{name}*' -and $_.CommandLine -notlike '*--type=*' -and $_.ProcessId -ne $PID }} | ForEach-Object ProcessId");
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &ask]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
        String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.trim().parse().ok())
    }
}

/// Asks a process to close its windows, or with `force` ends it.
fn end_process(pid: u32, force: bool) {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string()]).creation_flags(CREATE_NO_WINDOW);
        if force {
            cmd.args(["/F", "/T"]);
        }
        cmd
    };
    #[cfg(unix)]
    let mut cmd = {
        let mut cmd = std::process::Command::new("kill");
        cmd.args([if force { "-KILL" } else { "-TERM" }, &pid.to_string()]);
        cmd
    };
    let _ = cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// How long YouTube may load in the window before it is closed.
const SETTLE: Duration = Duration::from_secs(3);

/// Step one: a plain browser window, with nothing attached to it, for the user to
/// sign in. Returns once YouTube has opened in it after that (or they closed the
/// window after signing in); the window is closed so the browser saves its cookies.
fn sign_in_window(exe: &std::path::Path, profile: &std::path::Path, cancel: &AtomicBool, ready: &AtomicBool, url: &str) -> Result<()> {
    let mut child = sign_in_command(exe, profile).args(["--new-window", url]).spawn().context("couldn't start the browser")?;
    let started = Instant::now();
    let mut detached = false;
    let mut there: Option<Instant> = None;
    let result = loop {
        std::thread::sleep(Duration::from_millis(500));
        if cancel.load(Ordering::Relaxed) {
            break Err(anyhow!("cancelled"));
        }
        let signed_in = profile_has_login(profile);
        // On Windows, Chromium locks Default/Network/Cookies exclusively while running (#348),
        // so fall back to detecting that the empty sign-in profile has reached youtube.com.
        if signed_in || profile_reached_youtube(profile) {
            ready.store(true, Ordering::Relaxed);
            if there.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                break Ok(());
            }
        }
        if !detached {
            if let Ok(Some(_)) = child.try_wait() {
                // Some browsers (e.g. Edge with Startup Boost or wrapper launchers)
                // hand off to a background process and exit the initial PID right
                // after opening the window (#436).
                if started.elapsed() < Duration::from_secs(6) {
                    std::thread::sleep(Duration::from_millis(500));
                }
                if profile_in_use(profile) {
                    detached = true;
                    continue;
                }
                break if signed_in || wait_for_profile_login(profile) {
                    Ok(())
                } else {
                    Err(anyhow!("The browser was closed before sign-in finished."))
                };
            }
        } else if !profile_in_use(profile) {
            break if signed_in || wait_for_profile_login(profile) {
                Ok(())
            } else {
                Err(anyhow!("The browser was closed before sign-in finished."))
            };
        }
        if started.elapsed() > Duration::from_secs(20 * 60) {
            break Err(anyhow!("Sign-in timed out."));
        }
    };
    if !detached {
        close_gracefully(&mut child);
        wait_for_profile_release(profile);
    }
    // it went on as another process, or left one behind: the profile has to be free
    for force in [false, true] {
        if profile_in_use(profile)
            && let Some(pid) = profile_process(profile)
        {
            end_process(pid, force);
            wait_for_profile_release(profile);
        }
    }
    // youtube.com can open without a signed-in account, so check the real cookies once the
    // browser has let go of them.
    if result.is_ok() && !profile_in_use(profile) && !wait_for_profile_login(profile) {
        return Err(anyhow!("YouTube opened without a signed-in account. Sign in to Google in the browser window, then try again."));
    }
    result
}

/// Asks the browser to close its windows, as clicking X would, so it writes its
/// cookies to disk; it is killed if it hasn't gone after a few seconds.
fn close_gracefully(child: &mut std::process::Child) {
    if !matches!(child.try_wait(), Ok(Some(_))) {
        end_process(child.id(), false);
    }
    wait_for_browser_exit(child);
}

fn wait_for_browser_exit(child: &mut std::process::Child) {
    for _ in 0..40 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Waits briefly for Chromium's background/network subprocesses to release the profile
/// lock after the main browser window closes, so cookies are flushed and readable.
fn wait_for_profile_release(profile: &std::path::Path) {
    for _ in 0..35 {
        if !profile_in_use(profile) {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Retries reading the cookie store briefly after browser exit while the Network Service
/// finishes flushing and unlocking `Default/Network/Cookies`.
fn wait_for_profile_login(profile: &std::path::Path) -> bool {
    for i in 0..15 {
        if profile_has_login(profile) {
            return true;
        }
        if i + 1 < 15 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    false
}

/// Whether the temporary sign-in profile has landed on `https://www.youtube.com/`.
///
/// The browser starts on `accounts.google.com/ServiceLogin` in an empty profile and only
/// navigates to `www.youtube.com` once sign-in redirects there. Unlike `Cookies`, these
/// storage markers remain readable on Windows while the browser is open (#348).
fn profile_reached_youtube(profile: &std::path::Path) -> bool {
    if profile.join("Default/IndexedDB/https_www.youtube.com_0.indexeddb.leveldb").is_dir() {
        return true;
    }
    let sw_dir = profile.join("Default/Service Worker/Database");
    let Ok(entries) = std::fs::read_dir(sw_dir) else { return false };
    const NEEDLE: &[u8] = b"https://www.youtube.com/";
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name == "LOCK" {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
            continue;
        }
        if let Ok(bytes) = std::fs::read(entry.path())
            && bytes.windows(NEEDLE.len()).any(|w| w == NEEDLE)
        {
            return true;
        }
    }
    false
}

/// Whether the profile's cookie store holds a signed-in YouTube session. Only the
/// cookie names are read; the values stay encrypted on disk.
fn profile_has_login(profile: &std::path::Path) -> bool {
    ["Default/Network/Cookies", "Default/Cookies"].iter().any(|file| {
        let path = profile.join(file);
        if !path.is_file() {
            return false;
        }
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let Ok(db) = rusqlite::Connection::open_with_flags(&path, flags) else { return false };
        let _ = db.busy_timeout(Duration::from_millis(200));
        let Ok(mut query) = db.prepare("SELECT name FROM cookies WHERE host_key IN ('.youtube.com', 'youtube.com', 'www.youtube.com')") else {
            return false;
        };
        let Ok(rows) = query.query_map([], |r| r.get::<_, String>(0)) else { return false };
        let names: Vec<String> = rows.filter_map(Result::ok).collect();
        cookie_names_signed_in(&names)
    })
}

fn cookie_names_signed_in(names: &[String]) -> bool {
    let has = |name: &str| names.iter().any(|n| n == name);
    has("LOGIN_INFO") && (has("SAPISID") || has("__Secure-3PAPISID")) && (has("SID") || has("__Secure-3PSID"))
}

/// Step two: the same profile in a headless browser, which DevTools may control,
/// reads the cookies and the channel the user picked on youtube.com.
fn read_signed_in_profile(exe: &std::path::Path, profile: &std::path::Path, cancel: &AtomicBool) -> Result<(BTreeMap<String, String>, Option<String>)> {
    let mut cmd = sign_in_command(exe, profile);
    cmd.args(["--headless=new", ORIGIN]);
    let (mut cdp, browser_ends) = Cdp::attach(&mut cmd)?;
    let mut child = cmd.spawn().context("couldn't start the browser")?;
    drop(browser_ends);
    let started = Instant::now();
    let mut found: Option<BTreeMap<String, String>> = None;
    let result = loop {
        std::thread::sleep(Duration::from_millis(500));
        if cancel.load(Ordering::Relaxed) {
            break Err(anyhow!("cancelled"));
        }
        if let Ok(Some(_)) = child.try_wait() {
            break Err(anyhow!("The browser closed before the sign-in could be read."));
        }
        if found.is_none() {
            if let Ok(list) = cdp.cookies() {
                let cookies = youtube_cookies(&list);
                if has_login(&cookies) && cookies.contains_key("LOGIN_INFO") {
                    found = Some(cookies);
                }
            }
        }
        if let Some(cookies) = &found {
            // the channel picked in the window; the account's default if the page won't say
            match cdp.selected_page_id() {
                Ok(page_id) => break Ok((cookies.clone(), page_id)),
                Err(_) if started.elapsed() > Duration::from_secs(25) => break Ok((cookies.clone(), None)),
                Err(_) => {}
            }
        }
        if started.elapsed() > Duration::from_secs(30) {
            break Err(anyhow!("Couldn't read the YouTube sign-in from the browser. Try again, or import a cookies.txt file instead."));
        }
    };
    cdp.close_browser();
    wait_for_browser_exit(&mut child);
    result
}

#[cfg(test)]
mod sign_in_cookie_tests {
    use std::path::Path;

    #[test]
    fn needs_login_info_and_both_session_cookies() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(super::cookie_names_signed_in(&names(&["LOGIN_INFO", "SAPISID", "SID", "PREF"])));
        assert!(super::cookie_names_signed_in(&names(&["LOGIN_INFO", "__Secure-3PAPISID", "__Secure-3PSID"])));
        assert!(!super::cookie_names_signed_in(&names(&["SAPISID", "SID"])));
        assert!(!super::cookie_names_signed_in(&names(&["LOGIN_INFO", "PREF", "VISITOR_INFO1_LIVE"])));
    }

    #[test]
    fn detects_youtube_navigation_in_profile_markers() {
        let base = std::env::temp_dir().join(format!("st-yt-marker-{}-{:016x}", std::process::id(), rand::random::<u64>()));
        std::fs::create_dir_all(&base).unwrap();
        assert!(!super::profile_reached_youtube(&base));

        // Service Worker database referencing YouTube
        let sw = base.join("Default/Service Worker/Database");
        std::fs::create_dir_all(&sw).unwrap();
        std::fs::write(sw.join("000003.log"), b"origin: https://accounts.google.com/").unwrap();
        assert!(!super::profile_reached_youtube(&base));
        std::fs::write(sw.join("000004.log"), b"scope: https://www.youtube.com/sw.js").unwrap();
        assert!(super::profile_reached_youtube(&base));
        let _ = std::fs::remove_dir_all(&sw);
        assert!(!super::profile_reached_youtube(&base));

        // IndexedDB directory for www.youtube.com
        std::fs::create_dir_all(base.join("Default/IndexedDB/https_www.youtube.com_0.indexeddb.leveldb")).unwrap();
        assert!(super::profile_reached_youtube(&base));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reads_signed_in_cookie_names_from_temp_profile() {
        let base = std::env::temp_dir().join(format!("st-cookies-{}-{:016x}", std::process::id(), rand::random::<u64>()));
        let net = base.join("Default/Network");
        std::fs::create_dir_all(&net).unwrap();
        let db = rusqlite::Connection::open(net.join("Cookies")).unwrap();
        db.execute("CREATE TABLE cookies (host_key TEXT, name TEXT)", []).unwrap();
        db.execute("INSERT INTO cookies VALUES ('.youtube.com', 'PREF')", []).unwrap();
        assert!(!super::profile_has_login(&base));
        db.execute("INSERT INTO cookies VALUES ('.youtube.com', 'LOGIN_INFO')", []).unwrap();
        db.execute("INSERT INTO cookies VALUES ('.youtube.com', '__Secure-3PAPISID')", []).unwrap();
        db.execute("INSERT INTO cookies VALUES ('.youtube.com', '__Secure-3PSID')", []).unwrap();
        drop(db);
        assert!(super::profile_has_login(&base));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn identifies_supported_chromium_browsers_only() {
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe")), Some("Brave"));
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe")), Some("Google Chrome"));
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Users\me\AppData\Local\Chromium\Application\chrome.exe")), Some("Chromium"));
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")), Some("Microsoft Edge"));
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Users\me\AppData\Local\Vivaldi\Application\vivaldi.exe")), Some("Vivaldi"));
        assert_eq!(super::known_chromium_browser(Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe")), None);
        assert_eq!(super::desktop_id_to_browser("brave-browser.desktop").map(|(n, _)| n), Some("Brave"));
        assert_eq!(super::desktop_id_to_browser("firefox.desktop"), None);
    }
}

/// Reads a Netscape-format cookies.txt (as saved by "Get cookies.txt" style
/// browser extensions) and connects with its youtube.com cookies.
pub fn import_cookies_txt(path: &std::path::Path) -> Result<String> {
    let text = std::fs::read_to_string(path)?;
    let mut cookies = BTreeMap::new();
    for line in text.lines() {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 {
            continue;
        }
        let domain = f[0].trim_start_matches('.');
        if domain == "youtube.com" || domain.ends_with(".youtube.com") {
            cookies.insert(f[5].to_string(), f[6].trim_end_matches('\r').to_string());
        }
    }
    if cookies.is_empty() {
        return Err(anyhow!("No youtube.com cookies in that file."));
    }
    connect(cookies, None)
}

#[cfg(test)]
mod page_id_tests {
    use super::*;
    #[test]
    fn devtools_uses_the_youtube_tab_and_keeps_its_page_id() {
        use std::io::{BufRead, BufReader};

        let (input, output) = std::io::pipe().unwrap();
        let (send, replies) = mpsc::channel();
        let mut cdp = Cdp { to_browser: output, replies, next_id: 0 };
        let browser = std::thread::spawn(move || {
            let mut reader = BufReader::new(input);
            for step in 0..4 {
                let mut bytes = Vec::new();
                reader.read_until(0, &mut bytes).unwrap();
                assert_eq!(bytes.pop(), Some(0));
                let request: Value = serde_json::from_slice(&bytes).unwrap();
                let result = match step {
                    0 => {
                        assert_eq!(request["method"], "Target.getTargets");
                        json!({"targetInfos": [
                            {"type": "page", "url": "https://www.youtube.com.example.org/", "targetId": "unrelated"},
                            {"type": "page", "url": "https://www.youtube.com/", "targetId": "youtube"}
                        ]})
                    }
                    1 => {
                        assert_eq!(request["params"]["targetId"], "youtube");
                        json!({"sessionId": "tube-tab"})
                    }
                    2 => {
                        assert_eq!(request["sessionId"], "tube-tab");
                        let expression = request["params"]["expression"].as_str().unwrap();
                        assert!(expression.contains("DELEGATED_SESSION_ID"));
                        json!({"result": { "value": "12345678901234567890" }})
                    }
                    _ => {
                        assert_eq!(request["method"], "Target.detachFromTarget");
                        json!({})
                    }
                };
                send.send(json!({"id": request["id"], "result": result})).unwrap();
            }
        });
        let page_id = cdp.selected_page_id().unwrap();
        let connected = Session { page_id, ..Default::default() };
        let mut headers = Vec::new();
        add_page_id(&mut headers, &connected);
        assert_eq!(headers, vec![("X-Goog-PageId", "12345678901234567890")]);
        browser.join().unwrap();
    }

    #[::core::prelude::v1::test]
    fn old_session_without_a_page_id_remains_valid() {
        let old: Session = serde_json::from_value(json!({"cookies": {}, "account": "Test"})).unwrap();
        let mut headers = Vec::new();
        add_page_id(&mut headers, &old);
        assert!(headers.is_empty());
    }
}
pub(in crate::api) mod reporting;
pub use reporting::{PlaybackReport, pending_reports};

/// Live tests: a request with the session of a browser on this computer.
#[cfg(test)]
pub(crate) fn call_as_browser(endpoint: &str, body: Value) -> Value {
    let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
    let s = Session { cookies: firefox::cookies(&browser).unwrap(), ..Default::default() };
    let r = web_call_with_session(&s, endpoint, body).unwrap();
    assert!(!logged_out(&r));
    r
}

#[cfg(test)]
mod devtools_pipe_tests {
    /// A window that gets to YouTube closes by itself and leaves the profile free. Nobody
    /// signs in here, so it has to say that. Every browser there is gets its turn.
    #[test]
    #[ignore = "opens windows of Chrome, Edge, Brave or Chromium"]
    fn the_window_closes_by_itself() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let browsers: Vec<std::path::PathBuf> = match std::env::var_os("IRUKA_CHROMIUM") {
            Some(list) => std::env::split_paths(&list).collect(),
            None => vec![super::find_browser().expect("a browser").1],
        };
        for exe in browsers {
            let profile = std::env::temp_dir().join(format!("signin-browser-{:016x}", rand::random::<u64>()));
            std::fs::create_dir_all(&profile).unwrap();
            // the sign-in page itself is no reason to close
            let (ready, cancel) = (AtomicBool::new(false), AtomicBool::new(false));
            std::thread::scope(|s| {
                s.spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    cancel.store(true, Ordering::Relaxed);
                });
                let result = super::sign_in_window(&exe, &profile, &cancel, &ready, super::SIGN_IN_URL);
                assert_eq!(result.unwrap_err().to_string(), "cancelled");
            });
            assert!(!ready.load(Ordering::Relaxed) && !super::profile_in_use(&profile));
            let start = std::time::Instant::now();
            let result = super::sign_in_window(&exe, &profile, &AtomicBool::new(false), &ready, super::ORIGIN);
            println!("{}: {:?} after {:?}", exe.display(), result.as_ref().map_err(|e| e.to_string()), start.elapsed());
            assert!(ready.load(Ordering::Relaxed) && !super::profile_in_use(&profile) && super::profile_process(&profile).is_none());
            assert!(result.unwrap_err().to_string().contains("without a signed-in account"));
            std::fs::remove_dir_all(&profile).unwrap();
        }
    }

    /// Starts the real browser (headless) and talks to it over the private pipes.
    #[test]
    #[ignore = "needs Chrome, Edge, Brave or Chromium installed"]
    fn talks_to_the_browser_over_pipes() {
        let (_, exe) = super::find_browser().expect("a browser");
        let profile = std::env::temp_dir().join(format!("st-cdp-test-{}", std::process::id()));
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg(format!("--user-data-dir={}", profile.display()))
            .args(["--headless=new", "--no-first-run", "--no-default-browser-check", "about:blank"]);
        let (mut cdp, ends) = super::Cdp::attach(&mut cmd).unwrap();
        let mut child = cmd.spawn().unwrap();
        drop(ends);
        let mut ok = None;
        for _ in 0..20 {
            if let Ok(c) = cdp.cookies() {
                ok = Some(c);
                break;
            }
        }
        cdp.close_browser();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&profile);
        assert!(ok.is_some(), "no reply over the DevTools pipe");
    }
}

#[cfg(test)]
mod home_tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn tabs_of_the_home_feed() {
        let chip = |name: &str, token: &str, on: bool| {
            json!({ "chipCloudChipRenderer": { "text": { "runs": [{ "text": name }] }, "isSelected": on,
                "navigationEndpoint": { "continuationCommand": { "token": token } } } })
        };
        let r = json!({ "header": { "feedFilterChipBarRenderer": { "contents": [
            chip("All", "a", true), chip("Live", "l", false), chip("Blue Archive", "b", false), chip("Live", "again", false),
            { "chipCloudChipRenderer": { "text": { "simpleText": "No way in" } } },
        ] } } });
        let names: Vec<_> = parse_chips(&r).into_iter().map(|c| (c.name, c.token)).collect();
        assert_eq!(names, [("Live".to_string(), "l".to_string()), ("Blue Archive".into(), "b".into())]);
    }

    #[::core::prelude::v1::test]
    fn mixes_stay_in_the_feed_and_shorts_do_not() {
        use crate::api::types::*;
        let video = |id: &str, short, channel: &str| Item::Video(VideoItem { id: id.into(), is_short: short, is_live: true, channel_name: channel.into(), ..Default::default() });
        let mix = Item::Playlist(PlaylistItem { id: "RDx".into(), title: "Mix".into(), ..Default::default() });
        let page = Page { items: vec![video("a", false, "c"), video("b", true, "c"), video("d", false, ""), mix.clone(), mix], continuation: None };
        assert_eq!(long_videos(page).items.len(), 2);
    }

    /// The history of an account whose cookies went stale here while its browser got new ones.
    /// Only reads. Needs a data folder of its own: `IRUKA_BROWSER=Floorp XDG_DATA_HOME=<empty>`.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn history_takes_new_cookies_from_the_browser() {
        let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
        assert!(!has_stored_session(), "not with somebody's own data");
        let mut cookies = firefox::cookies(&browser).unwrap();
        for name in ["SID", "__Secure-1PSID", "__Secure-3PSID"] {
            cookies.insert(name.into(), "stale".into());
        }
        let stale = Session { cookies, browser: Some(browser), history_key: Some(1), ..Default::default() };
        assert!(web_call_with_session(&stale, "browse", json!({ "browseId": "FEhistory" })).map_or(true, |r| logged_out(&r)));
        *session().lock() = Some(Arc::new(stale));
        // read a moment ago, so only the refusal makes it look again
        *RENEWED.lock() = Instant::now().checked_sub(Duration::from_secs(30));
        let page = HistorySession::current().unwrap().call("browse", json!({ "browseId": "FEhistory" }));
        let (ok, told) = (page.is_ok_and(|r| !logged_out(&r)), expired());
        disconnect();
        assert!(ok && !told);
    }

    /// How many channels the account follows, page by page, for the Android app's sync:
    /// `IRUKA_BROWSER=Floorp`. Prints counts only.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn channels_of_a_browser() {
        use crate::api::types::Item;
        let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
        let s = Session { cookies: firefox::cookies(&browser).unwrap(), ..Default::default() };
        let mut seen = std::collections::HashSet::new();
        let mut body = json!({ "browseId": "FEchannels" });
        for _ in 0..30 {
            let page = crate::api::innertube::collect_items(&web_call_with_session(&s, "browse", body).unwrap());
            let before = seen.len();
            seen.extend(page.items.iter().filter_map(|i| if let Item::Channel(c) = i { Some(c.id.clone()) } else { None }));
            println!("{} new, {} in all, more: {}", seen.len() - before, seen.len(), page.continuation.is_some());
            let Some(next) = page.continuation else { break };
            body = json!({ "continuation": next });
        }
        assert!(!seen.is_empty());
    }

    #[::core::prelude::v1::test]
    fn channels_of_an_account() {
        let item = |name: &str, token: Value| json!({ "accountItemRenderer": { "accountName": { "simpleText": name }, "channelHandle": { "simpleText": "@a" },
            "serviceEndpoint": { "selectActiveIdentityEndpoint": { "supportedTokens": [{ "accountStateToken": { "hasChannel": true } }, token] } } } });
        let r = json!({ "contents": [item("Me", json!({})), item("Band", json!({ "pageIdToken": { "pageId": "123" } })), item("Odd", json!({ "pageIdToken": { "pageId": "1;x" } }))] });
        let found = parse_channels(&r);
        assert_eq!(found.iter().map(|c| (c.name.as_str(), c.page_id.as_deref())).collect::<Vec<_>>(), [("Me", None), ("Band", Some("123"))]);
    }

    #[::core::prelude::v1::test]
    #[ignore = "asks YouTube"]
    fn gaming_for_everybody() {
        let page = crate::api::auth::topic_for_everybody("gaming").unwrap();
        println!("{} videos", page.items.len());
        assert!(page.items.len() > 10);
    }

    /// What is under the tabs for everybody against what the account gets, and its channels:
    /// `IRUKA_BROWSER=Floorp`. Prints counts only.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn tabs_of_a_browser() {
        use std::collections::HashSet;
        let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
        let s = Session { cookies: firefox::cookies(&browser).unwrap(), ..Default::default() };
        let ids = |p: &crate::api::types::Page| p.items.iter().filter_map(|i| i.as_video()).map(|v| v.id.clone()).collect::<HashSet<_>>();
        let list = web_call_with_session(&s, "account/accounts_list", json!({ "requestType": "ACCOUNTS_LIST_REQUEST_TYPE_CHANNEL_SWITCHER", "callCircumstance": "SWITCHING_USERS_FULL" })).unwrap();
        let channels = parse_channels(&list);
        println!("channels: {}, with a page id: {}", channels.len(), channels.iter().filter(|c| c.page_id.is_some()).count());
        let chips = parse_chips(&web_call_with_session(&s, "browse", json!({ "browseId": "FEwhat_to_watch" })).unwrap());
        for (name, id) in crate::api::innertube::EXPLORE {
            let everybody = ids(&crate::api::innertube::explore(id).unwrap());
            let own = chips.iter().find(|c| c.name == *name).map(|c| ids(&long_videos(crate::api::innertube::collect_items(&web_call_with_session(&s, "browse", json!({ "continuation": c.token })).unwrap()))));
            println!("{name}: {} for everybody, own tab {:?}, the same {:?}", everybody.len(), own.as_ref().map(HashSet::len), own.as_ref().map(|o| o.intersection(&everybody).count()));
        }
        assert!(!channels.is_empty());
    }

    /// The home feed and its tabs with the session of a browser on this computer:
    /// `IRUKA_BROWSER=Floorp`. Prints names and counts only.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn home_of_a_browser() {
        let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
        let s = Session { cookies: firefox::cookies(&browser).unwrap(), ..Default::default() };
        let ask = |body| web_call_with_session(&s, "browse", body).unwrap();
        let home = ask(json!({ "browseId": "FEwhat_to_watch" }));
        assert!(!logged_out(&home));
        let chips = parse_chips(&home);
        assert!(!chips.is_empty());
        for c in chips {
            let page = long_videos(crate::api::innertube::collect_items(&ask(json!({ "continuation": c.token }))));
            println!("{}: {} items, more: {}", c.name, page.items.len(), page.continuation.is_some());
        }
        // the column beside a video: the account's own, not everybody's
        let column = |r: &Value| crate::api::innertube::collect_items(r.pointer("/contents/twoColumnWatchNextResults/secondaryResults").unwrap());
        let ids = |p: &crate::api::types::Page| p.items.iter().filter_map(|i| i.as_video()).map(|v| v.id.clone()).collect::<std::collections::HashSet<_>>();
        let ask = |body| web_call_with_session(&s, "next", body).unwrap();
        let own = column(&ask(json!({ "videoId": "aqz-KE-bpKQ" })));
        let everybody = crate::api::innertube::watch_next("aqz-KE-bpKQ", None).unwrap().related;
        let everybody = ids(&crate::api::types::Page { items: everybody, continuation: None });
        let more = crate::api::innertube::collect_items(&ask(json!({ "continuation": own.continuation.clone().unwrap() })));
        println!("beside a video: {} items, {} of them shown to everybody, {} more", own.items.len(), ids(&own).intersection(&everybody).count(), more.items.len());
        assert!(own.items.len() > 5 && !more.items.is_empty());
    }

    /// Whether comments come with the commands for both thumbs. Only looks, rates nothing.
    #[::core::prelude::v1::test]
    #[ignore = "needs a browser signed in to YouTube"]
    fn comments_can_be_rated() {
        let browser = std::env::var("IRUKA_BROWSER").expect("IRUKA_BROWSER");
        let s = Session { cookies: firefox::cookies(&browser).unwrap(), ..Default::default() };
        let token = crate::api::innertube::watch_next("aqz-KE-bpKQ", None).unwrap().comments_token.unwrap();
        let answer = web_call_with_session(&s, "next", json!({ "continuation": token })).unwrap();
        let page = crate::api::innertube::parse_comments(&answer);
        let with = |f: fn(&crate::api::types::CommentActions) -> bool| page.comments.iter().filter(|c| f(&c.actions)).count();
        println!("{} comments: like {}, unlike {}, dislike {}, undislike {}", page.comments.len(), with(|a| !a.like.is_empty()), with(|a| !a.unlike.is_empty()), with(|a| !a.dislike.is_empty()), with(|a| !a.undislike.is_empty()));
        assert!(!page.comments.is_empty() && with(|a| !a.dislike.is_empty() && !a.undislike.is_empty()) == page.comments.len());
    }
}
