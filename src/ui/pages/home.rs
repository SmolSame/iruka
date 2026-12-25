use crate::ui::look;
use crate::api::innertube::{self, EXPLORE};
use crate::i18n::{t, tf};
use crate::api::types::*;
use crate::store;
use crate::ui::cards::*;
use crate::ui::widgets::*;
use crate::ui::*;
use std::sync::Arc;

/// Marks continuations of the signed-in home feed (they need the TV client).
const ACCOUNT: &str = "acct:";
/// Continuation of the account's music picks.
const MUSIC: &str = "music:";
/// Marks continuations of the home feed loaded with the browser sign-in.
const WEB: &str = "web:";

/// Videos at the top of the last home load. A refresh moves them down so it
/// actually shows something new (YouTube returns much the same first page).
static LAST_TOP: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());

fn freshen(items: Vec<Item>) -> Vec<Item> {
    use rand::seq::SliceRandom;
    let last: std::collections::HashSet<String> = LAST_TOP.lock().iter().cloned().collect();
    let id = |i: &Item| if let Item::Video(v) = i { Some(v.id.clone()) } else { None };
    let (mut fresh, mut seen): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| id(i).map(|x| !last.contains(&x)).unwrap_or(true));
    let mut rng = rand::rng();
    // keep the feed's rough order but mix it within small windows
    for chunk in fresh.chunks_mut(8) {
        chunk.shuffle(&mut rng);
    }
    seen.shuffle(&mut rng);
    fresh.append(&mut seen);
    *LAST_TOP.lock() = fresh.iter().take(24).filter_map(id).collect();
    fresh
}

/// What identifies an item in the feed, so the same video, channel or playlist
/// isn't shown twice.
fn item_key(i: &Item) -> (u8, &str) {
    match i {
        Item::Video(v) => (0, v.id.as_str()),
        Item::Channel(c) => (1, c.id.as_str()),
        Item::Playlist(p) => (2, p.id.as_str()),
    }
}

/// Keeps the first of each item, and drops any already in `shown`. YouTube's
/// next pages often repeat videos from earlier ones, and a feed mixed from
/// several sources can hold the same video twice.
fn unique(items: Vec<Item>, shown: &[Item]) -> Vec<Item> {
    let mut seen: std::collections::HashSet<(u8, String)> =
        shown.iter().map(|i| { let (k, id) = item_key(i); (k, id.to_owned()) }).collect();
    items
        .into_iter()
        .filter(|i| { let (k, id) = item_key(i); id.is_empty() || seen.insert((k, id.to_owned())) })
        .collect()
}

/// Where the home feed comes from, so a cached feed is only shown for the same source.
fn feed_source() -> &'static str {
    if crate::api::web::connected() {
        "web"
    } else if crate::api::auth::signed_in() {
        "account"
    } else {
        "local"
    }
}

/// Bumped when the cached items change shape (a new field, a different reading of a
/// tile), so a feed cached by an older version is not shown.
const CACHE_VERSION: i64 = 2;

/// The home feed from the last session, shown at once when the app starts while
/// the new one loads. Kept for three days.
fn cached_home() -> Option<Vec<Item>> {
    if crate::incognito::active() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&store::kv_get("home_cache")?).ok()?;
    if v.get("version").and_then(serde_json::Value::as_i64) != Some(CACHE_VERSION)
        || v.get("source")?.as_str()? != feed_source()
        || crate::api::json::now() - v.get("at")?.as_i64()? > 3 * 24 * 3600
    {
        return None;
    }
    let items: Vec<Item> = serde_json::from_value(v.get("items")?.clone()).ok()?;
    (!items.is_empty()).then_some(items)
}

fn save_home(items: &[Item]) {
    if crate::incognito::active() {
        return;
    }
    let v = serde_json::json!({
        "version": CACHE_VERSION,
        "source": feed_source(),
        "at": crate::api::json::now(),
        "items": items.iter().take(60).collect::<Vec<_>>(),
    });
    store::kv_set("home_cache", &v.to_string());
}

/// What the page shows: one of the chips over the feed.
#[derive(Clone, Debug, PartialEq)]
pub enum Tab {
    All,
    /// "Recently uploaded", put together here
    Recent,
    /// one of the account's own tabs on youtube.com, by its name there
    Own(String),
    /// one of [`EXPLORE`], the same for everybody
    Explore(usize),
}

impl Tab {
    /// An Explore page, as the account's own tab of that name if it has one.
    pub fn explore(index: usize) -> Self {
        let name = EXPLORE[index].0;
        if crate::api::web::chips().iter().any(|c| c.name == name) { Self::Own(name.into()) } else { Self::Explore(index) }
    }

    fn is_music(&self) -> bool {
        match self {
            Self::Own(name) => name == EXPLORE[0].0,
            Self::Explore(i) => *i == 0,
            _ => false,
        }
    }
}

/// How far back "Recently uploaded" reaches.
const RECENT_DAYS: i64 = 14;

/// Videos from the Home feed and the subscriptions uploaded in the last two
/// weeks, newest first, like youtube.com's "Recently uploaded" chip.
fn recently_uploaded() -> anyhow::Result<Vec<Item>> {
    let mut videos: Vec<VideoItem> = Vec::new();
    let mut add = |p: anyhow::Result<Page>| {
        if let Ok(p) = p {
            videos.extend(p.items.into_iter().filter_map(|i| if let Item::Video(v) = i { Some(v) } else { None }));
        }
    };
    // the personal Home feed, two pages of it, from whichever sign-in there is
    if crate::api::web::connected() {
        let first = crate::api::web::home();
        let next = first.as_ref().ok().and_then(|p| p.continuation.clone());
        add(first);
        if let Some(t) = next {
            add(crate::api::web::browse_continue(&t));
        }
    } else if crate::api::auth::signed_in() {
        let first = crate::api::auth::home();
        let next = first.as_ref().ok().and_then(|p| p.continuation.clone());
        add(first);
        if let Some(t) = next {
            add(crate::api::auth::browse_continue(&t));
        }
    } else if crate::recommend::available() {
        add(Ok(Page { items: crate::recommend::for_you(), continuation: None }));
    }
    // new uploads from the subscriptions
    if crate::api::auth::signed_in() {
        add(crate::api::auth::subscriptions_feed());
    }
    if !crate::incognito::active() && !store::subscriptions().is_empty() {
        let (feed, _) = crate::feed::cached_feed(None);
        videos.extend(feed.into_iter().take(150));
    }
    let since = crate::api::json::now() - RECENT_DAYS * 86400;
    let mut seen = std::collections::HashSet::new();
    let mut recent: Vec<(i64, VideoItem)> = videos
        .into_iter()
        .filter(|v| !v.is_short && !v.is_upcoming && !v.is_live)
        .filter_map(|v| {
            let ts = v.published_ts.or_else(|| v.published_text.as_deref().and_then(crate::api::json::parse_relative_time))?;
            (ts >= since && seen.insert(v.id.clone())).then_some((ts, v))
        })
        .collect();
    if recent.is_empty() {
        anyhow::bail!("{}", tf!("No videos from the last {0} days in your feed yet. Sign in or subscribe to some channels to fill this up.", RECENT_DAYS));
    }
    recent.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(recent
        .into_iter()
        .take(120)
        .map(|(ts, mut v)| {
            // a saved feed keeps the "2 days ago" it was fetched with; say it from
            // the upload time instead, so the dates match the order
            v.published_text = Some(crate::api::json::relative_from_ts(ts));
            Item::Video(v)
        })
        .collect())
}

/// Only the first home load of a session starts from the cache.
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct HomePage {
    turn: look::Turn,
    tab: Tab,
    items: Load<Arc<Vec<Item>>>,
    continuation: Option<String>,
    loading_more: bool,
    scroll: ListState,
    chip_scroll: ScrollHandle,
    rows: Arc<Vec<FeedRow>>,
    row_size: (Pixels, Pixels),
    serial: u64,
    feed_hidden: bool,
    extras: Arc<Extras>,
    /// where the feed was when last drawn, and whether the tabs are out
    last_at: Pixels,
    chips_shown: bool,
    /// redraws the music mode button when the mode changes elsewhere
    _music: Subscription,
}

#[derive(PartialEq)]
enum FeedRow {
    /// the first video, large, with its story beside it
    Lead { index: usize, gap: Pixels },
    Title { text: &'static str, gap: Pixels },
    /// videos that go with the last song in Fuka (indices into `Extras::fuka`)
    Fuka { indices: Vec<usize>, gap: Pixels },
    Cards { indices: Vec<usize>, gap: Pixels },
    Shorts { indices: Vec<usize>, gap: Pixels },
    Loading { gap: Pixels },
}

/// What the home page shows beside the feed, each filled in when it arrives.
#[derive(Default)]
struct Extras {
    /// the lead video's id and the start of its description
    story: Option<(String, String)>,
    song: String,
    fuka: Vec<Item>,
}

/// The start of a description as a short paragraph: up to the first links and credits.
fn story(description: &str) -> String {
    let line = |l: &&str| !l.is_empty() && !l.contains("http") && !l.contains("www.") && !l.starts_with('#');
    let text = description.lines().map(str::trim).skip_while(|l| !line(l)).take_while(line).collect::<Vec<_>>().join(" ");
    text.chars().take(400).collect()
}

/// The widest the lead video's picture gets, or none where a plain grid fits better.
fn lead_width(width: Pixels, window: &Window) -> Option<Pixels> {
    (width >= px(820.)).then(|| (width * 0.58).min(window.viewport_size().height * (0.46 * 16. / 9.)))
}

fn feed_rows(items: &[Item], extras: Option<&Extras>, settings: &store::Settings, columns: usize, width: Pixels, rem: Pixels, cx: &App) -> Vec<FeedRow> {
    let shorts_count = ((f32::from(width + rem) / f32::from(px(200.) + rem)).ceil() as usize).clamp(1, 8);
    let row_gap = grid_row_gap();
    let section_gap = rem * 2.0;
    let mut cards = Vec::new();
    let mut shorts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if let Item::Video(video) = item {
            if store::is_filtered(video, settings) || (settings.hide_watched_in_feed && is_watched(&video.id, cx)) {
                continue;
            }
            if video.is_short {
                if !settings.hide_shorts && shorts.len() < shorts_count {
                    shorts.push(index);
                }
                continue;
            }
        }
        // a blocked channel's card leaves the feed like its videos do (#267)
        if matches!(item, Item::Channel(c) if store::is_blocked_channel(&c.id, settings)) {
            continue;
        }
        cards.push(index);
    }

    let mut rows = Vec::new();
    let columns = columns.max(1);
    // the first video leads, one row of the feed follows, then what goes with the music
    if let Some(extras) = extras
        && let Some(at) = cards.iter().take(4).position(|&i| matches!(&items[i], Item::Video(v) if !v.is_upcoming))
    {
        rows.push(FeedRow::Lead { index: cards.remove(at), gap: section_gap });
        if !cards.is_empty() {
            rows.push(FeedRow::Title { text: "Suggested for you", gap: rem });
        }
        let shown: std::collections::HashSet<(u8, &str)> = items.iter().map(item_key).collect();
        let songs: Vec<usize> = extras
            .fuka
            .iter()
            .enumerate()
            .filter(|(_, i)| !shown.contains(&item_key(i)) && !matches!(i, Item::Video(v) if store::is_filtered(v, settings)))
            .map(|(i, _)| i)
            .take(columns)
            .collect();
        if songs.len() == columns && cards.len() > columns {
            rows.push(FeedRow::Cards { indices: cards.drain(..columns).collect(), gap: section_gap });
            rows.push(FeedRow::Fuka { indices: songs, gap: section_gap });
        }
    }

    // about 12 cards before the Shorts shelf, in whole rows: 12 leaves a ragged
    // third row at 5 or 7 columns (#480)
    let split = cards.len().min(12usize.div_ceil(columns) * columns);
    let (first, rest) = cards.split_at(split);
    for (index, row) in first.chunks(columns).enumerate() {
        let gap = if index + 1 < first.len().div_ceil(columns) {
            row_gap
        } else if !shorts.is_empty() || !rest.is_empty() {
            section_gap
        } else {
            px(0.)
        };
        rows.push(FeedRow::Cards { indices: row.to_vec(), gap });
    }
    if !shorts.is_empty() {
        rows.push(FeedRow::Shorts { indices: shorts, gap: if rest.is_empty() { px(0.) } else { section_gap } });
    }
    for (index, row) in rest.chunks(columns).enumerate() {
        let gap = if index + 1 < rest.len().div_ceil(columns) { row_gap } else { px(0.) };
        rows.push(FeedRow::Cards { indices: row.to_vec(), gap });
    }
    rows
}

fn render_feed_row(row: &FeedRow, items: &[Item], extras: &Extras, card_width: Pixels, window: &Window, cx: &mut App) -> AnyElement {
    match row {
        FeedRow::Lead { index, gap } => {
            let Some(video) = items[*index].as_video() else { return div().into_any_element() };
            let width = content_width(cx);
            let picture = lead_width(width, window).unwrap_or(width * 0.58);
            let story = extras.story.as_ref().filter(|(id, _)| *id == video.id).map_or("", |(_, text)| text);
            div().pb(*gap).child(lead_card(video, width, picture, story, cx)).into_any_element()
        }
        FeedRow::Title { text, gap } => div().pb(*gap).child(row_title(t(text), cx)).into_any_element(),
        FeedRow::Fuka { indices, gap } => {
            let p = pal(cx);
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap_4()
                .pb(*gap)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(row_title(t("Goes with what you just heard in Fuka"), cx))
                        .child(icon("fuka").size_4().text_color(p.text2))
                        .child(div().min_w_0().truncate().text_sm().text_color(p.text2).child(extras.song.clone())),
                )
                .child(grid(indices.iter().map(|&i| grid_item(&extras.fuka[i], card_width, true, cx)).collect(), card_width).flex_nowrap())
                .into_any_element()
        }
        FeedRow::Cards { indices, gap } => grid(
            indices.iter().map(|&index| grid_item(&items[index], card_width, true, cx)).collect(),
            card_width,
        ).flex_nowrap().pb(*gap).into_any_element(),
        FeedRow::Shorts { indices, gap } => {
            let p = pal(cx);
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap_4()
                .pb(*gap)
                .child(div().flex().items_center().gap_2().child(icon("zap").text_color(p.accent)).child(section_title("Shorts", cx)))
                .child(div().flex().gap_4().overflow_hidden().children(
                    indices.iter().filter_map(|&index| items[index].as_video()).map(|video| shorts_card(video, px(200.), cx)),
                ))
                .into_any_element()
        }
        FeedRow::Loading { gap } => div().pb(*gap).child(spinner(cx)).into_any_element(),
    }
}

fn row_title(text: impl Into<SharedString>, cx: &App) -> Div {
    div().flex_none().text_size(px(17.)).font_weight(FontWeight::MEDIUM).text_color(pal(cx).text).child(text.into())
}

impl HomePage {
    pub fn new(tab: Tab, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut s = Self {
            tab,
            items: Load::Loading,
            continuation: None,
            loading_more: false,
            scroll: ListState::new(0, ListAlignment::Top, px(0.)),
            chip_scroll: ScrollHandle::new(),
            rows: Arc::default(),
            row_size: (px(0.), px(0.)),
            serial: 0,
            feed_hidden: false,
            turn: Default::default(),
            extras: Arc::default(),
            last_at: px(0.),
            chips_shown: true,
            _music: cx.observe_global::<crate::ui::music::MusicMode>(|this, cx| {
                if this.tab.is_music() {
                    cx.notify();
                }
            }),
        };
        s.load(cx);
        s
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.items = Load::Loading;
        self.continuation = None;
        self.loading_more = false;
        self.scroll.reset(0);
        self.rows = Arc::default();
        self.serial += 1;
        let serial = self.serial;
        let tab = self.tab.clone();
        let all = tab == Tab::All;
        self.feed_hidden = all && store::settings_snapshot().hide_home_feed;
        if self.feed_hidden {
            cx.notify();
            return;
        }
        // at startup, show the last feed right away instead of a spinner
        let mut from_cache = false;
        if all && !crate::incognito::active() && !STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            if let Some(items) = cached_home() {
                self.items = Load::Ready(Arc::new(unique(items, &[])));
                from_cache = true;
            }
        }
        if all {
            if from_cache {
                self.load_story(cx);
            }
            self.load_fuka(cx);
        }
        let shown_at = std::time::Instant::now();
        cx.spawn(async move |this, cx| {
            let res = blocking(move || -> anyhow::Result<(Vec<Item>, Option<String>)> {
                if let Tab::Own(name) = &tab {
                    let p = crate::api::web::chip_feed(name)?;
                    return Ok((p.items, p.continuation.map(|c| format!("{WEB}{c}"))));
                }
                if all && crate::api::web::connected() {
                    // the account's home feed exactly as youtube.com builds it, in its order
                    for _ in 0..2 {
                        match crate::api::web::home() {
                            Ok(p) if !p.items.is_empty() => return Ok((p.items, p.continuation.map(|c| format!("{WEB}{c}")))),
                            _ => std::thread::sleep(std::time::Duration::from_millis(400)),
                        }
                    }
                }
                if all && crate::api::auth::signed_in() {
                    // YouTube's own recommendations for the account (a failed request is
                    // retried once before falling back, so the feed stays personal)
                    let home = crate::api::auth::home().ok().filter(|p| !p.items.is_empty()).or_else(|| {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        crate::api::auth::home().ok()
                    });
                    if let Some(p) = home {
                        if !p.items.is_empty() {
                            // shown as soon as the first page is in; the next page loads
                            // when scrolling, instead of making the start wait for it
                            return Ok((freshen(p.items), p.continuation.map(|c| format!("{ACCOUNT}{c}"))));
                        }
                    }
                }
                if all && crate::recommend::available() {
                    // no account: videos related to what was watched and searched here,
                    // with new uploads from local subscriptions mixed in
                    let mut picks = crate::recommend::for_you();
                    if !picks.is_empty() {
                        if !store::subscriptions().is_empty() {
                            let (feed, _) = crate::feed::cached_feed(None);
                            let mut subs = feed.into_iter().take(30).map(Item::Video);
                            let mut out = Vec::new();
                            for (i, it) in picks.drain(..).enumerate() {
                                out.push(it);
                                if i % 3 == 2 {
                                    out.extend(subs.next());
                                }
                            }
                            picks = out;
                        }
                        return Ok((freshen(picks), None));
                    }
                }
                if tab == Tab::Recent {
                    return Ok((recently_uploaded()?, None));
                }
                if all {
                    if !crate::incognito::active() {
                        let subs = store::subscriptions();
                        if !subs.is_empty() {
                            let (mut feed, oldest) = crate::feed::cached_feed(None);
                            let stale = oldest.map(|o| crate::api::json::now() - o > 3600).unwrap_or(true);
                            if feed.is_empty() || stale {
                                feed = crate::feed::refresh(None, |_, _| {}).0;
                            }
                            // only the subscriptions: popular videos from unrelated channels mixed
                            // in here read as random videos in the feed
                            let items: Vec<Item> = feed.into_iter().take(80).map(Item::Video).collect();
                            // newest first, but one channel that uploads a lot doesn't fill the screen (#309)
                            return Ok((freshen(crate::recommend::spread_by_channel(items)), None));
                        }
                    }
                    // no subscriptions: popular from several categories, interleaved
                    let lists: Vec<Vec<Item>> = std::thread::scope(|s| {
                        let hs: Vec<_> = EXPLORE
                            .iter()
                            .take(4)
                            .map(|(_, id)| s.spawn(move || innertube::explore(id).map(|p| p.items).unwrap_or_default()))
                            .collect();
                        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
                    });
                    let mut out = Vec::new();
                    let mut iters: Vec<_> = lists.into_iter().map(|l| l.into_iter().filter(|i| matches!(i, Item::Video(_)))).collect();
                    let mut seen = std::collections::HashSet::new();
                    loop {
                        let mut any = false;
                        for it in iters.iter_mut() {
                            if let Some(x) = it.next() {
                                any = true;
                                if let Item::Video(v) = &x {
                                    if seen.insert(v.id.clone()) {
                                        out.push(x);
                                    }
                                }
                            }
                        }
                        if !any {
                            break;
                        }
                    }
                    Ok((freshen(out), None))
                } else {
                    if tab.is_music() && crate::api::auth::signed_in() {
                        // the account's own music picks, each opening as a mix
                        if let Ok(p) = crate::api::auth::music() {
                            if !p.items.is_empty() {
                                return Ok((p.items, p.continuation.map(|c| format!("{MUSIC}{c}"))));
                            }
                        }
                    }
                    let Tab::Explore(i) = tab else { return Ok((Vec::new(), None)) };
                    let p = innertube::explore(EXPLORE[i].1)?;
                    Ok((p.items, p.continuation))
                }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                crate::perf::mark("home feed fetched");
                match res {
                    Ok((items, cont)) => {
                        let items = unique(items, &[]);
                        if all && !items.is_empty() {
                            save_home(&items);
                        }
                        // the cached feed stays if the user is already scrolling through it,
                        // or has been looking at it for a while: a slow fetch must not swap the
                        // videos under the pointer (the new feed is saved for the next start)
                        let scrolled = this.scroll.scroll_px_offset_for_scrollbar().y < px(-40.);
                        let settled = shown_at.elapsed() > std::time::Duration::from_secs(8);
                        if !(from_cache && (scrolled || settled)) {
                            this.items = Load::Ready(Arc::new(items));
                            this.continuation = cont;
                        }
                    }
                    Err(_) if from_cache => {}
                    Err(e) => this.items = Load::Error(e.to_string()),
                }
                if all {
                    this.load_story(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The text beside the lead video: a feed has no descriptions, so it is asked for.
    fn load_story(&mut self, cx: &mut Context<Self>) {
        let settings = store::settings_snapshot();
        let Some(rows) = self.items.ready().map(|items| feed_rows(items, Some(&Extras::default()), &settings, 4, px(1200.), px(16.), cx)) else { return };
        let Some(FeedRow::Lead { index, .. }) = rows.first() else { return };
        let Some(id) = self.items.ready().and_then(|i| i[*index].as_video()).map(|v| v.id.clone()) else { return };
        if self.extras.story.as_ref().is_some_and(|(of, _)| *of == id) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let of = id.clone();
            let Ok(info) = blocking(move || innertube::watch_next(&of, None)).await else { return };
            let _ = this.update(cx, |this, cx| {
                let old = &this.extras;
                this.extras = Arc::new(Extras { story: Some((id, story(&info.description))), song: old.song.clone(), fuka: old.fuka.clone() });
                cx.notify();
            });
        })
        .detach();
    }

    /// Videos YouTube puts beside the song Fuka played last.
    fn load_fuka(&mut self, cx: &mut Context<Self>) {
        if !crate::fuka::available() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = blocking(|| {
                let (id, title) = crate::fuka::last_song()?;
                let related = innertube::watch_next(&id, None).ok()?.related;
                let videos = related.into_iter().filter(|i| matches!(i, Item::Video(v) if !v.is_short && !v.is_live && !v.is_upcoming)).take(14).collect::<Vec<_>>();
                Some((title, unique(videos, &[])))
            })
            .await;
            let Some((song, fuka)) = found else { return };
            let _ = this.update(cx, |this, cx| {
                this.extras = Arc::new(Extras { story: this.extras.story.clone(), song, fuka });
                cx.notify();
            });
        })
        .detach();
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        let Some(tok) = self.continuation.clone() else {
            self.loading_more = false;
            return;
        };
        let serial = self.serial;
        cx.spawn(async move |this, cx| {
            let res = blocking(move || {
                if let Some(t) = tok.strip_prefix(WEB) {
                    return crate::api::web::browse_continue(t).map(|mut p| {
                        p.continuation = p.continuation.map(|c| format!("{WEB}{c}"));
                        p
                    });
                }
                if let Some(t) = tok.strip_prefix(MUSIC) {
                    return crate::api::auth::music_continue(t).map(|mut p| {
                        p.continuation = p.continuation.map(|c| format!("{MUSIC}{c}"));
                        p
                    });
                }
                match tok.strip_prefix(ACCOUNT) {
                    Some(t) => crate::api::auth::browse_continue(t).map(|mut p| {
                        p.continuation = p.continuation.map(|c| format!("{ACCOUNT}{c}"));
                        p
                    }),
                    None => innertube::browse_continue(&tok),
                }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if this.serial != serial {
                    return;
                }
                this.loading_more = false;
                if let Ok(p) = res {
                    if let Some(items) = this.items.ready_mut() {
                        let more = unique(p.items, items);
                        Arc::make_mut(items).extend(more);
                    }
                    this.continuation = p.continuation;
                } else {
                    this.continuation = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn sync_rows(&mut self, rows: Vec<FeedRow>, card_width: Pixels, rem: Pixels, window: &Window, cx: &Context<Self>) -> bool {
        let geometry_changed = self.row_size != (card_width, rem);
        if !geometry_changed && self.rows.as_ref() == &rows {
            return false;
        }

        let old_count = self.scroll.item_count();
        let new_count = rows.len();
        let shared = old_count.min(new_count);
        if new_count != old_count {
            self.scroll.splice(shared..old_count, new_count - shared);
        }
        if geometry_changed {
            self.scroll.remeasure();
        } else if let Some(first_changed) = self.rows.iter().zip(&rows).position(|(old, new)| old != new) {
            self.scroll.remeasure_items(first_changed..shared);
        }
        self.rows = Arc::new(rows);
        self.row_size = (card_width, rem);

        // Width changes clear the list's estimates during layout. Seed any still
        // unmeasured rows after that layout so the scrollbar can reach the end.
        let state = self.scroll.clone();
        let entity = cx.entity_id();
        let estimate = card_width * (9. / 16.) + rem * 7.0 + grid_row_gap();
        window.on_next_frame(move |_, cx| {
            state.with_uniform_item_height(estimate);
            cx.notify(entity);
        });
        true
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let s = store::settings_snapshot();
        if self.feed_hidden != (self.tab == Tab::All && s.hide_home_feed) {
            self.load(cx);
        }
        let rem = window.rem_size();
        let width = content_width(cx);
        let (columns, card_width) = grid_columns(width, 300.0, rem);
        let all = if !crate::incognito::active() && (crate::api::auth::signed_in() || crate::api::web::connected() || !store::subscriptions().is_empty()) {
            t("All")
        } else if crate::recommend::available() {
            t("For you")
        } else {
            t("Popular")
        };
        // the account's own tabs where there are any, the ones for everybody where not
        let own = crate::api::web::chips();
        let mut tabs: Vec<(SharedString, SharedString, Tab)> = vec![("chip-all".into(), all.into(), Tab::All)];
        tabs.extend(own.iter().map(|c| (format!("chip-own-{}", c.name).into(), c.name.clone().into(), Tab::Own(c.name.clone()))));
        let recent = t("Recently uploaded");
        if !crate::incognito::active() && !own.iter().any(|c| c.name == recent || c.name == "Recently uploaded") {
            let at = if own.is_empty() { 1 } else { tabs.len() };
            tabs.insert(at, ("chip-recent".into(), recent.into(), Tab::Recent));
        }
        if own.is_empty() && !s.hide_explore {
            tabs.extend(EXPLORE.iter().enumerate().map(|(i, (name, _))| (format!("chip-{i}").into(), t(name).into(), Tab::Explore(i))));
        }
        // opened from the sidebar, or gone from YouTube's row meanwhile
        if !tabs.iter().any(|(_, _, tab)| *tab == self.tab) {
            let name: SharedString = match &self.tab {
                Tab::Explore(i) => t(EXPLORE[*i].0).into(),
                Tab::Own(name) => name.clone().into(),
                Tab::All | Tab::Recent => recent.into(),
            };
            tabs.insert(1, ("chip-here".into(), name, self.tab.clone()));
        }
        self.turn.to(tabs.iter().position(|(_, _, tab)| *tab == self.tab).unwrap_or(0));
        let mut chips: Vec<AnyElement> = tabs
            .into_iter()
            .map(|(id, label, tab)| {
                row_chip("home-chips", id, label, self.tab == tab, cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab.clone();
                        this.load(cx);
                    }))
                    .into_any_element()
            })
            .collect();
        if self.tab.is_music() {
            let on = crate::ui::music::on(cx);
            chips.push(div().flex_none().w(px(1.)).h_5().mx_1().bg(p.border).into_any_element());
            chips.push(
                chip("chip-music-mode", t(if on { "Leave music mode" } else { "Music mode" }), on, cx)
                    .on_click(move |_, _, cx| crate::ui::music::set(!on, cx))
                    .into_any_element(),
            );
        }
        // the bars and the chips float over the feed
        let inset = cx.global::<crate::ui::app::UiState>().top_inset;
        let top = inset + rem * 3.75;
        let message = |content: AnyElement| {
            div().absolute().inset_0().px_6().pt(top).pb_24().child(content).into_any_element()
        };
        let body: AnyElement = match &self.items {
            _ if self.feed_hidden => div().into_any_element(),
            Load::Loading => message(spinner(cx).into_any_element()),
            Load::Error(e) => message(error_state(e, cx).into_any_element()),
            Load::Ready(items) => {
                let items = items.clone();
                let extras = self.extras.clone();
                let lead = (self.tab == Tab::All && lead_width(width, window).is_some()).then_some(&*extras);
                let mut rows = feed_rows(&items, lead, &s, columns, width, rem, cx);
                if rows.is_empty() && self.continuation.is_none() {
                    message(empty_state("tv", "Nothing here yet", "", cx).into_any_element())
                } else {
                    if self.loading_more {
                        rows.push(FeedRow::Loading { gap: rem * 6.0 });
                    } else if let Some(FeedRow::Cards { gap, .. } | FeedRow::Shorts { gap, .. } | FeedRow::Lead { gap, .. }) = rows.last_mut() {
                        // Include the bottom margin in the last item's measured height
                        // so jumping to the end also reveals the last card's metadata.
                        *gap += rem * 6.0;
                    }
                    let changed = self.sync_rows(rows, card_width, rem, window, cx);
                    if !changed && !self.loading_more && self.continuation.is_some() && near_bottom(&self.scroll, 900.0) {
                        self.loading_more = true;
                        cx.defer_in_entity(|page, cx| page.load_more(cx));
                        cx.notify();
                    }
                    let rows = self.rows.clone();
                    list(self.scroll.clone(), move |index, window, cx| render_feed_row(&rows[index], &items, &extras, card_width, window, cx))
                        .absolute().inset_0().px_6().pt(top).into_any_element()
                }
            }
        };
        // the tabs leave when scrolling down and are back on the way up
        let at = self.scroll.scroll_px_offset_for_scrollbar().y;
        if at > px(-90.) || at > self.last_at + px(3.) {
            self.chips_shown = true;
        } else if at < self.last_at - px(3.) {
            self.chips_shown = false;
        }
        self.last_at = at;
        let here = look::shown("home-chips", self.chips_shown, window, cx);
        div()
            .size_full()
            .relative()
            .child(look::come_in(
                div().size_full().child(scroll_viewport("home-scroll", &self.scroll, body, window, cx)),
                SharedString::from(format!("feed-{}-{}", self.turn.count, matches!(self.items, Load::Ready(_)))),
                self.turn.way,
            ))
            .child(
                deferred(
                    div()
                        .absolute()
                        .top(inset + px(4.) - rem * 3.5 * (1. - here))
                        .left_6()
                        .right_6()
                        .flex()
                        .opacity(here)
                        .when(here > 0.02, |d| d.child(chip_row("home-chips", &self.chip_scroll, chips, cx.entity_id(), cx))),
                )
                // over a preview playing in the feed, under the bars
                .with_priority(0),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{item_key, story, unique};
    use crate::api::types::{Item, VideoItem};

    fn video(id: &str) -> Item {
        Item::Video(VideoItem { id: id.into(), ..Default::default() })
    }

    fn ids(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| item_key(i).1).collect()
    }

    #[test]
    fn unique_drops_repeats_within_and_across_pages() {
        let first = unique(vec![video("a"), video("b"), video("a")], &[]);
        assert_eq!(ids(&first), ["a", "b"]);
        let next = unique(vec![video("b"), video("c"), video("c")], &first);
        assert_eq!(ids(&next), ["c"]);
    }

    #[test]
    fn a_story_stops_at_the_links() {
        assert_eq!(story("\nhttps://a.b\nA film about\na sheep.\n\nMusic: x"), "A film about a sheep.");
        assert_eq!(story("#shorts\nwww.a.b"), "");
    }

    #[test]
    fn unique_keeps_items_without_an_id() {
        assert_eq!(unique(vec![video(""), video("")], &[]).len(), 2);
    }
}
