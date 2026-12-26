//! What a blocked keyword stands for. A title rarely says "kpop" when it says
//! "BLACKPINK", so each keyword is looked up on YouTube once: the words and names
//! that keep turning up around it are tried out one by one, and those that belong
//! to it are blocked along with it.
//!
//! A name belongs when searching for it with and without the keyword finds the same
//! videos ("aespa" and "aespa kpop" do, "chicken" and "chicken kpop" don't), or when
//! the videos it finds mostly say the keyword themselves. The searches carry no
//! account, and what they taught is kept on this computer.
use crate::api::innertube;
use crate::api::types::{Item, VideoItem};
use crate::store::Settings;
use anyhow::Result;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

/// Names change (new characters, new groups), so a keyword is looked up again after this.
const KEEP_DAYS: i64 = 30;
/// Words tried per keyword; each takes two searches.
const TRIED: usize = 44;
/// Searches under way at a time.
const AT_ONCE: usize = 4;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Topic {
    pub words: Vec<String>,
    /// Channels that had nothing but this among the videos found.
    pub channels: Vec<String>,
    /// The videos YouTube itself gives for the keyword.
    pub videos: Vec<String>,
    /// Words the user took out; looking the keyword up again doesn't bring them back.
    pub dropped: Vec<String>,
    pub at: i64,
}

type Topics = HashMap<String, Topic>;

static TOPICS: RwLock<Option<Arc<Topics>>> = RwLock::new(None);
static BUSY: Mutex<Option<String>> = Mutex::new(None);

fn topics() -> Arc<Topics> {
    if let Some(t) = TOPICS.read().as_ref() {
        return t.clone();
    }
    let mut slot = TOPICS.write();
    slot.get_or_insert_with(|| {
        Arc::new(crate::store::kv_get("keyword_topics").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    })
    .clone()
}

fn change(f: impl FnOnce(&mut Topics)) {
    let mut all = (*topics()).clone();
    f(&mut all);
    if let Ok(j) = serde_json::to_string(&all) {
        crate::store::kv_set("keyword_topics", &j);
    }
    *TOPICS.write() = Some(Arc::new(all));
}

fn key(keyword: &str) -> String {
    words(keyword).join(" ")
}

pub fn of(keyword: &str) -> Option<Topic> {
    topics().get(&key(keyword)).cloned()
}

/// The keyword being looked up right now.
pub fn learning() -> Option<String> {
    BUSY.lock().clone()
}

pub fn is_learning(keyword: &str) -> bool {
    learning().is_some_and(|k| k == key(keyword))
}

/// "That word has nothing to do with it."
pub fn drop_word(keyword: &str, word: &str) {
    change(|all| {
        if let Some(t) = all.get_mut(&key(keyword)) {
            t.words.retain(|w| w != word);
            t.dropped.push(word.to_string());
            // these were gathered with that word's help
            t.channels.clear();
        }
    });
}

/// Looks up the keywords that haven't been yet, and forgets those no longer blocked.
/// Takes a while: not for the interface's thread. True when something was learned.
pub fn catch_up() -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let mut learned = false;
    let mut tried = HashSet::new();
    loop {
        let s = crate::store::settings_snapshot();
        if !s.block_topics {
            return learned;
        }
        let wanted: Vec<String> = s.blocked_keywords.iter().map(|k| key(k)).filter(|k| !k.is_empty()).collect();
        let known = topics();
        if known.keys().any(|k| !wanted.contains(k)) {
            change(|all| all.retain(|k, _| wanted.contains(k)));
        }
        let old = chrono::Utc::now().timestamp() - KEEP_DAYS * 86400;
        let Some(k) = wanted.into_iter().find(|k| !tried.contains(k) && known.get(k).is_none_or(|t| t.at < old)) else {
            return learned;
        };
        *BUSY.lock() = Some(k.clone());
        match learn(&k) {
            Ok(mut t) => {
                change(|all| {
                    // read here, not before: a word may have been taken out meanwhile
                    t.dropped = all.get(&k).map(|o| o.dropped.clone()).unwrap_or_default();
                    t.words.retain(|w| !t.dropped.contains(w));
                    all.insert(k.clone(), t);
                });
                learned = true;
            }
            Err(e) => eprintln!("iruka: a blocked keyword could not be looked up: {e}"),
        }
        *BUSY.lock() = None;
        tried.insert(k);
    }
}

/// Whether one of the blocked keywords is in the title or, with `block_topics`, is what the video is about.
pub fn blocks(v: &VideoItem, s: &Settings) -> bool {
    if s.blocked_keywords.is_empty() {
        return false;
    }
    let seen = Seen::new(v);
    let known = s.block_topics.then(topics);
    s.blocked_keywords.iter().any(|k| {
        let k = k.trim().to_lowercase();
        !k.is_empty() && (seen.says(&k) || known.as_ref().and_then(|t| t.get(&key(&k))).is_some_and(|t| seen.is_about(&k, t)))
    })
}

/// A video's title and channel, ready for many words to be looked for in it.
struct Seen<'a> {
    v: &'a VideoItem,
    title: String,
    /// " like this " so that whole words can be found
    flat: String,
}

impl<'a> Seen<'a> {
    fn new(v: &'a VideoItem) -> Self {
        let flat = format!(" {} ", words(&format!("{} | {}", v.title, v.channel_name)).join(" "));
        Seen { v, title: v.title.to_lowercase(), flat }
    }

    /// The keyword itself. A very short one ("ai") only counts as a word of its own, not inside "said".
    fn says(&self, k: &str) -> bool {
        if k.chars().count() <= 3 && !unspaced(k) { self.has(&key(k)) } else { self.title.contains(k) }
    }

    fn has(&self, word: &str) -> bool {
        !word.is_empty() && (if unspaced(word) { self.flat.contains(word) } else { holds(&self.flat, word) })
    }

    fn is_about(&self, k: &str, t: &Topic) -> bool {
        let v = self.v;
        if t.videos.contains(&v.id) || self.has(&key(k)) || t.words.iter().any(|w| self.has(w)) {
            return true;
        }
        if v.channel_id.as_ref().is_some_and(|c| t.channels.contains(c)) {
            return true;
        }
        let tag = format!("#{}", k.replace(' ', ""));
        v.description_snippet.as_ref().is_some_and(|d| words_after_hash(&d.to_lowercase()).any(|h| h == tag))
    }
}

fn words_after_hash(d: &str) -> impl Iterator<Item = &str> {
    d.split_whitespace().filter(|w| w.starts_with('#')).map(|w| w.trim_end_matches([',', '.', ';']))
}

/// `word` as a whole word (or its plural) in a text made by `Seen`.
fn holds(flat: &str, word: &str) -> bool {
    flat.match_indices(word).any(|(i, _)| {
        flat[..i].ends_with(' ') && {
            let rest = &flat[i + word.len()..];
            rest.starts_with(' ') || rest.starts_with("s ")
        }
    })
}

/// Written without spaces between the words: Japanese, Chinese, Korean endings.
fn unspaced(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}'))
}

fn words(s: &str) -> Vec<String> {
    let s = s.to_lowercase().replace('’', "'");
    s.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(|w| w.trim_matches('\'')).filter(|w| !w.is_empty()).map(String::from).collect()
}

// ───────────────────────── learning ─────────────────────────

/// How often words turn up in titles of all kinds: a word common there says nothing about a topic.
static COMMON: LazyLock<(f64, HashMap<&'static str, u32>)> = LazyLock::new(|| {
    let mut lines = include_str!("../topics/common.tsv").lines();
    let of = lines.next().and_then(|n| n.parse().ok()).unwrap_or(1.0);
    (of, lines.filter_map(|l| l.split_once('\t')).filter_map(|(w, n)| Some((w, n.parse().ok()?))).collect())
});

fn times(g: &str) -> u32 {
    COMMON.1.get(g).copied().unwrap_or(0)
}

/// The same, give or take a plural.
fn commonness(g: &str) -> u32 {
    let single = g.strip_suffix('s').map(times).unwrap_or(0);
    times(g).max(times(&format!("{g}s"))).max(single)
}

const FILLER: &str = "the a an and or of to in on for with is are was were be my your you i we it this that how why what from at by vs ft feat \
official video full new hd 4k part ep tập phần của là và cho với một những các có không khi này đã được trong người về ra đi lại như";

/// Every run of one to three words that stands on its own in a title.
fn phrases(title: &str) -> HashSet<String> {
    static FILL: LazyLock<HashSet<&str>> = LazyLock::new(|| FILLER.split_whitespace().collect());
    let mut out = HashSet::new();
    for piece in title.split(|c: char| "|:-–—!?.,()[]/\"“”•#【】「」".contains(c)) {
        let w = words(piece);
        for n in 1..=3 {
            for g in w.windows(n) {
                let number = |x: &String| x.chars().all(|c| c.is_ascii_digit());
                let short = n == 1 && g[0].len() < 3 && g[0].is_ascii();
                if FILL.contains(g[0].as_str()) || FILL.contains(g[n - 1].as_str()) || short || g.iter().all(number) {
                    continue;
                }
                out.insert(g.join(" "));
            }
        }
    }
    out
}

fn channel(v: &VideoItem) -> &str {
    v.channel_id.as_deref().unwrap_or(&v.channel_name)
}

/// Words that titles from several channels share here, but titles in general don't; best first.
fn shared(videos: &[VideoItem], k: &str) -> Vec<String> {
    let mut by: HashMap<String, HashSet<&str>> = HashMap::new();
    for v in videos {
        for g in phrases(&v.title) {
            by.entry(g).or_default().insert(channel(v));
        }
    }
    let channels = videos.iter().map(channel).collect::<HashSet<_>>().len().max(1) as f64;
    let mut found: Vec<(f64, usize, String)> = by
        .into_iter()
        .filter(|(g, c)| c.len() >= 2 && !part_of(k, g))
        .filter_map(|(g, c)| {
            let lift = (c.len() as f64 / channels) / ((times(&g) as f64 + 0.5) / COMMON.0);
            (lift >= 8.0).then(|| (c.len() as f64 * lift.ln(), c.len(), g))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    // "đình" says nothing that "đình bắc", just as frequent, doesn't
    let inside = |(_, n, g): &(f64, usize, String)| found.iter().any(|(_, m, h)| h != g && m == n && holds(&format!(" {h} "), g));
    found.iter().filter(|f| !inside(f)).map(|(_, _, g)| g.clone()).collect()
}

/// Whether `g` holds the keyword, or is only a piece of it.
fn part_of(k: &str, g: &str) -> bool {
    let kw: HashSet<&str> = k.split(' ').collect();
    holds(&format!(" {g} "), k) || g.split(' ').all(|w| kw.contains(w))
}

/// What to try: shared words, then the names YouTube completes the keyword with.
fn to_try(k: &str, base: &[VideoItem], completions: &[(char, Vec<String>)]) -> Vec<String> {
    let mut score: HashMap<String, i32> = HashMap::new();
    for (n, g) in shared(base, k).into_iter().take(24).enumerate() {
        *score.entry(g).or_default() += 30 - n as i32;
    }
    let mut met = HashSet::new();
    let mut per: HashMap<char, i32> = HashMap::new();
    for (_, list) in completions {
        for s in list.iter().take(10) {
            let s = format!(" {} ", words(s).join(" "));
            if !holds(&s, k) {
                continue;
            }
            let g = s.replacen(&format!(" {k} "), " ", 1).trim().to_string();
            let Some(first) = g.chars().next() else { continue };
            let n = per.entry(first).or_default();
            if *n >= 3 || g.split(' ').count() > 2 || commonness(&g) > 12 || !met.insert(g.clone()) {
                continue;
            }
            *n += 1;
            let name = times(&g) == 0 && !g.contains(' ');
            *score.entry(g).or_default() += 16 - 3 * *n + if name { 6 } else { 0 };
        }
    }
    let mut order: Vec<(String, i32)> = score.into_iter().collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut out: Vec<String> = Vec::new();
    for (g, _) in order {
        let number = g.chars().all(|c| c.is_ascii_digit() || c == ' ');
        if commonness(&g) > 12 || (g.len() < 3 && g.is_ascii()) || number || part_of(k, &g) {
            continue;
        }
        let like = |h: &&String| holds(&format!(" {h} "), &g) || holds(&format!(" {g} "), h);
        if out.iter().filter(like).count() < 2 {
            out.push(g);
        }
        if out.len() == TRIED {
            break;
        }
    }
    out
}

/// Whether a word belongs: `says` is the share of its videos with the keyword on
/// them, `same` how many of twenty stay when the keyword is added to the search.
fn belongs(g: &str, says: f32, same: usize) -> bool {
    match commonness(g) {
        // met now and then in any titles: the match has to be a strong one
        5.. => same >= 8 || (says >= 0.7 && same >= 6),
        n => says >= 0.6 || (says >= 0.3 && same >= 3) || same >= if n == 0 { 4 } else { 6 },
    }
}

fn mentions(v: &VideoItem, k: &str) -> bool {
    let text = format!("{} | {} | {}", v.title, v.channel_name, v.description_snippet.as_deref().unwrap_or(""));
    let flat = format!(" {} ", words(&text).join(" "));
    if unspaced(k) { flat.contains(k) } else { holds(&flat, k) }
}

/// A search without an account, so it leaves no trace in one.
fn found(query: &str) -> Result<Vec<VideoItem>> {
    let page = innertube::search(query, &Default::default())?;
    Ok(only_videos(page.items))
}

fn only_videos(items: Vec<Item>) -> Vec<VideoItem> {
    items
        .into_iter()
        .filter_map(|i| match i {
            Item::Video(v) if !v.is_short && v.playlist_id.is_none() => Some(v),
            _ => None,
        })
        .collect()
}

/// Does `f` to each, a few at a time, keeping their order.
fn each<T: Sync, R: Send>(all: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(all.len()));
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE.min(all.len()) {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(x) = all.get(n) else { return };
                let r = f(x);
                done.lock().push((n, r));
            });
        }
    });
    let mut done = done.into_inner();
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, r)| r).collect()
}

fn learn(k: &str) -> Result<Topic> {
    let first = innertube::search(k, &Default::default())?;
    let more = first.continuation.as_deref().and_then(|t| innertube::search_continue(t).ok());
    let mut base = only_videos(first.items);
    base.extend(more.map(|m| only_videos(m.items)).unwrap_or_default());
    let letters: Vec<char> = ('a'..='z').collect();
    let completions = each(&letters, |a| (*a, innertube::suggestions(&format!("{k} {a}")).unwrap_or_default()));
    let tried = to_try(k, &base, &completions);
    let results = each(&tried, |g| {
        let alone = found(g).ok()?;
        let with = found(&format!("{g} {k}")).ok()?;
        Some((alone, with))
    });
    if !tried.is_empty() && results.iter().all(Option::is_none) {
        anyhow::bail!("no answer from YouTube");
    }
    Ok(conclude(k, base, tried.into_iter().zip(results).filter_map(|(g, r)| Some((g, r?))).collect()))
}

fn conclude(k: &str, base: Vec<VideoItem>, results: Vec<(String, (Vec<VideoItem>, Vec<VideoItem>))>) -> Topic {
    let mut good: Vec<String> = Vec::new();
    for (g, (alone, with)) in &results {
        let alone = &alone[..alone.len().min(20)];
        if alone.len() < 8 {
            continue;
        }
        let says = alone.iter().filter(|v| mentions(v, k)).count() as f32 / alone.len() as f32;
        let with: HashSet<&str> = with.iter().take(20).map(|v| v.id.as_str()).collect();
        let same = alone.iter().map(|v| v.id.as_str()).collect::<HashSet<_>>().intersection(&with).count();
        if belongs(g, says, same) {
            good.push(g.clone());
        }
    }
    let all = good.clone();
    good.retain(|g| !all.iter().any(|h| h != g && holds(&format!(" {g} "), h)));
    let videos: Vec<String> = base.iter().map(|v| v.id.clone()).collect();
    let mut topic = Topic { words: good, videos, at: chrono::Utc::now().timestamp(), ..Default::default() };

    // channels with several videos here and every one of them about it
    let mut met = HashSet::new();
    let mut count: HashMap<String, (usize, usize)> = HashMap::new();
    for v in base.iter().chain(results.iter().flat_map(|(_, (alone, _))| alone)) {
        let Some(c) = v.channel_id.clone().filter(|c| !c.is_empty()) else { continue };
        if met.insert(v.id.as_str()) {
            let seen = Seen::new(v);
            let n = count.entry(c).or_default();
            n.0 += 1;
            n.1 += (seen.has(k) || topic.words.iter().any(|w| seen.has(w))) as usize;
        }
    }
    // a short keyword is a vague one: a news channel says "ai" three times in a row easily
    let enough = if k.chars().count() > 3 { 3 } else { 5 };
    topic.channels = count.into_iter().filter(|(_, (n, on))| *n >= enough && on == n).map(|(c, _)| c).collect();
    topic.channels.sort();
    topic
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: &str, title: &str, channel: &str) -> VideoItem {
        VideoItem { id: id.into(), title: title.into(), channel_id: Some(channel.into()), ..Default::default() }
    }

    #[test]
    fn a_topic_is_found_without_its_keyword_and_words_only_count_whole() {
        let t = Topic { words: vec!["blackpink".into(), "dona".into(), "에스파".into()], channels: vec!["UCk".into()], videos: vec!["seen".into()], ..Default::default() };
        let about = |x: &VideoItem| Seen::new(x).is_about("kpop", &t);
        assert!(about(&v("1", "BLACKPINK - 'Shut Down' M/V", "UCa")));
        assert!(about(&v("2", "aespa 에스파의 하루", "UCa")));
        assert!(about(&v("3", "A quiet day", "UCk")));
        assert!(about(&v("seen", "A quiet day", "UCa")));
        assert!(about(&VideoItem { description_snippet: Some("my trip #Kpop, #seoul".into()), ..v("4", "A quiet day", "UCa") }));
        assert!(!about(&v("5", "Donald Duck", "UCa")));
        assert!(!about(&v("6", "A quiet day", "UCa")));
    }

    #[test]
    fn a_short_keyword_is_a_word_of_its_own() {
        let s = |t: &str| Seen::new(&v("1", t, "UCa")).says("ai");
        assert!(s("The AI race") && s("AI: what now?"));
        assert!(!s("What she said again"));
        assert!(Seen::new(&v("1", "Reactions", "UCa")).says("react"));
    }

    #[test]
    fn names_belong_and_ordinary_words_do_not() {
        // from real searches: keyword mentions and videos in common
        assert!(belongs("aespa", 0.0, 9) && belongs("tsaritsa", 0.7, 9) && belongs("zibai", 0.6, 1));
        assert!(!belongs("weapons", 0.0, 0) && !belongs("chicken", 0.1, 4) && !belongs("highlights", 0.2, 5));
    }

    #[test]
    fn what_was_found_decides() {
        let same: Vec<_> = (0..12).map(|n| v(&format!("a{n}"), "TWICE dance", if n < 4 { "UCtwice" } else { "UCx" })).collect();
        let other: Vec<_> = (0..12).map(|n| v(&format!("b{n}"), "fried chicken", "UCfood")).collect();
        let away: Vec<_> = (0..12).map(|n| v(&format!("c{n}"), "kpop idols eat", "UCy")).collect();
        let t = conclude("kpop", vec![v("k", "kpop mix", "UCz")], vec![("twice".into(), (same.clone(), same)), ("fried".into(), (other, away))]);
        assert_eq!(t.words, ["twice"]);
        assert_eq!(t.channels, ["UCtwice", "UCx"]);
        assert_eq!(t.videos, ["k"]);
    }

    #[test]
    fn completions_give_names_to_try() {
        let c = vec![('a', vec!["kpop aespa".into(), "kpop".into(), "genshin a".into()]), ('m', vec!["kpop music".into()])];
        assert_eq!(to_try("kpop", &[], &c), ["aespa"]);
    }

    /// `IRUKA_TOPIC=kpop`: what is learned from YouTube today.
    #[test]
    #[ignore]
    fn live() {
        let k = std::env::var("IRUKA_TOPIC").unwrap_or("kpop".into());
        let at = std::time::Instant::now();
        let t = learn(&k).unwrap();
        println!("{k}: {:?}\n{} channels, {} videos, {:?}", t.words, t.channels.len(), t.videos.len(), at.elapsed());
        assert!(t.words.len() > 3);
    }
}
