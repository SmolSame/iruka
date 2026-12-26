//! Watching together: everybody's Iruka plays the film itself, and the room only says which
//! one, where it is and whether it runs. One player leads, the one that was last paused, moved
//! or changed by hand; the others keep to it, a little faster or slower where that is enough.
pub mod net;

use crate::i18n::{t, tf};
use crate::player::controller::player;
use crate::store;
use crate::ui::app::{self, Route};
use crate::ui::{toast, toast_with_actions_for};
use futures::StreamExt;
use gpui_kit::*;
use net::{End, Line, News, Order, Word};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(400);
/// The host says how things are this often, also when nothing happened.
const REMIND: Duration = Duration::from_secs(4);
/// The host is number 0 in its room.
const HOST: u64 = 0;

/// What plays, as the leader has it. `when` is the host's time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub video: String,
    pub title: String,
    pub live: bool,
    /// seconds into the film; of a live stream, seconds behind its newest picture
    pub at: f64,
    pub when: i64,
    pub playing: bool,
    pub speed: f64,
}

impl State {
    /// Where the film should be by now.
    fn at(&self, now: i64) -> f64 {
        let gone = (now - self.when) as f64 / 1000.;
        match (self.live, self.playing) {
            (false, true) => self.at + gone * self.speed,
            (true, false) => self.at + gone,
            _ => self.at,
        }
    }

    /// What came over the line, if it can be played.
    fn checked(mut self) -> Option<Self> {
        let id = self.video.len() == 11 && self.video.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !id || !self.at.is_finite() || !self.speed.is_finite() {
            return None;
        }
        self.at = self.at.clamp(0., 1e6);
        self.speed = self.speed.clamp(0.1, 5.);
        self.title = short(&self.title, 200);
        Some(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub state: State,
    /// whose player the others keep to
    pub leader: u64,
    /// everybody may pause and move the film, not only the host
    pub everyone: bool,
    pub people: Vec<Person>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Out,
    /// the host's room is being set up
    Opening,
    /// a guest waits to be let in
    Knocking,
    In,
}

#[derive(Default)]
pub struct Together {
    pub stage: Stage,
    pub code: String,
    pub room: Room,
    /// at the door of the host's room
    pub waiting: Vec<Person>,
    /// the guest looks for the host, whose line broke
    pub lost: bool,
    /// went to another film than the room's
    pub away: bool,
    me: u64,
    line: Option<Line>,
    /// guests by their tokens: who was let in once may come back
    tokens: HashMap<u64, String>,
    known: HashSet<String>,
    /// one per room, so what belongs to an older one stops
    turn: u64,
    /// `Player::moves` as this module knows it: more of them were made by hand
    moves: u64,
    /// paused for oneself where only the host may pause the film
    held: bool,
    /// when this player last led, reminded or was put right
    said: Option<Instant>,
    reminded: Option<Instant>,
    sought: Option<Instant>,
    /// the film opened last to keep up
    opened: String,
    told: bool,
}
impl Global for Together {}

impl Together {
    pub fn hosting(&self) -> bool {
        self.me == HOST && matches!(self.stage, Stage::Opening | Stage::In)
    }

    pub fn is_me(&self, id: u64) -> bool {
        self.me == id
    }

    /// May pause, move and change the film for everybody.
    pub fn may(&self) -> bool {
        self.me == HOST || self.room.everyone
    }

    fn say(&self, order: Order) {
        if let Some(line) = &self.line {
            let _ = line.orders.send(order);
        }
    }

    fn tell(&mut self) {
        self.reminded = Some(Instant::now());
        self.say(Order::Say(Word::Room(self.room.clone())));
    }
}

/// For trying it out with two of them on one computer: `IRUKA_ROOM=host:123456` opens that
/// room and lets everybody in, `IRUKA_ROOM=join:123456` goes there; both say how they keep up.
fn trial() -> Option<(bool, String)> {
    let v = std::env::var("IRUKA_ROOM").ok()?;
    let (side, code) = v.split_once(':')?;
    Some((side == "host", code_of(code)?))
}

pub fn start(cx: &mut App) {
    if let Some((hosts, code)) = trial() {
        if hosts { open_as(code, cx) } else { enter(code, cx) }
    }
}

/// This player keeps to another one: nothing skips or follows a film by itself then.
static LED: AtomicBool = AtomicBool::new(false);

pub fn led() -> bool {
    LED.load(Ordering::Relaxed)
}

fn short(text: &str, most: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().to_string()
}

fn named(name: &str) -> String {
    let name = short(name, 32);
    if name.is_empty() { t("Guest").into() } else { name }
}

/// Six digits, whatever was typed between them.
pub fn code_of(text: &str) -> Option<String> {
    let code: String = text.chars().filter(char::is_ascii_digit).collect();
    (code.len() == 6).then_some(code)
}

/// "482 913", easier to read out.
pub fn spaced(code: &str) -> String {
    if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.to_string() }
}

// ───────────────────────── in and out ─────────────────────────

fn begin(stage: Stage, code: String, me: u64, cx: &mut App) -> bool {
    if store::proxy_setting().is_some() {
        toast(cx, t("Watching together does not work through a proxy yet"));
        return false;
    }
    let moves = player(cx).read(cx).moves;
    let old = cx.default_global::<Together>();
    let turn = old.turn + 1;
    *old = Together { stage, code, me, turn, moves, ..Default::default() };
    true
}

pub fn open(cx: &mut App) {
    open_as(format!("{:06}", rand::random_range(0..1_000_000)), cx);
}

fn open_as(code: String, cx: &mut App) {
    if !begin(Stage::Opening, code.clone(), HOST, cx) {
        return;
    }
    let me = Person { id: HOST, name: named(&store::settings_snapshot().room_name) };
    let (line, news) = net::host(code);
    let room = cx.default_global::<Together>();
    room.room = Room { everyone: true, people: vec![me], ..Default::default() };
    room.line = Some(line);
    listen(news, cx);
}

pub fn enter(code: String, cx: &mut App) {
    // no number yet: the host gives it with the welcome
    if !begin(Stage::Knocking, code.clone(), u64::MAX, cx) {
        return;
    }
    let token = format!("{:032x}", rand::random::<u128>());
    let (line, news) = net::join(code, named(&store::settings_snapshot().room_name), token);
    cx.default_global::<Together>().line = Some(line);
    listen(news, cx);
}

pub fn leave(cx: &mut App) {
    let old = cx.default_global::<Together>();
    let turn = old.turn + 1;
    // dropping the line closes the room or leaves it
    *old = Together { turn, ..Default::default() };
    LED.store(false, Ordering::Relaxed);
    player(cx).update(cx, |p, _| p.nudge(1.));
}

fn listen(mut news: futures::channel::mpsc::UnboundedReceiver<News>, cx: &mut App) {
    let turn = cx.default_global::<Together>().turn;
    cx.spawn(async move |cx| {
        while let Some(news) = news.next().await {
            if !cx.update(|cx| cx.default_global::<Together>().turn == turn && { hear(news, cx); true }) {
                return;
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            if !cx.update(|cx| cx.default_global::<Together>().turn == turn && { tick(cx); true }) {
                return;
            }
        }
    })
    .detach();
}

fn hear(news: News, cx: &mut App) {
    let room = cx.default_global::<Together>();
    match news {
        News::Open => room.stage = Stage::In,
        News::Knock { id, name, token } => {
            let name = named(&name);
            room.waiting.push(Person { id, name: name.clone() });
            let back = room.known.contains(&token);
            room.tokens.insert(id, short(&token, 64));
            if back || trial().is_some() {
                return admit(id, cx);
            }
            let act = |yes: bool| -> Arc<dyn Fn(&mut Window, &mut App)> { Arc::new(move |_, cx| if yes { admit(id, cx) } else { refuse(id, cx) }) };
            toast_with_actions_for(cx, tf!("{0} wants to watch with you", name), vec![(t("Let in").into(), act(true)), (t("Refuse").into(), act(false))], Duration::from_secs(45));
        }
        News::Heard { from, word } => match word {
            Word::Welcome { you } => {
                room.me = you;
                room.stage = Stage::In;
                room.lost = false;
            }
            Word::Room(new) if room.me != HOST => {
                room.lost = false;
                // what this player just did is still on its way to the host
                let early = room.said.is_some_and(|s| s.elapsed() < Duration::from_millis(1500));
                let mine = room.room.leader == room.me && (new.leader == room.me || early);
                let old = std::mem::replace(&mut room.room, new);
                if mine {
                    (room.room.state, room.room.leader) = (old.state, old.leader);
                } else {
                    room.room.state = std::mem::take(&mut room.room.state).checked().unwrap_or_default();
                }
                room.room.people.truncate(32);
                for p in &mut room.room.people {
                    p.name = named(&p.name);
                }
                tick(cx);
            }
            Word::Move(state) if room.me == HOST && room.room.people.iter().any(|p| p.id == from) => {
                let now = room.line.as_ref().map_or(0, |l| l.clock.now());
                if let Some(state) = state.checked().filter(|_| room.room.everyone) {
                    // said just now, whatever their clock is
                    room.room.state = State { when: state.when.clamp(now - 3000, now), ..state };
                    room.room.leader = from;
                }
                // also where it was not allowed: that puts them right again
                room.tell();
                tick(cx);
            }
            _ => {}
        },
        News::Left(id) => {
            room.waiting.retain(|p| p.id != id);
            room.tokens.remove(&id);
            if let Some(i) = room.room.people.iter().position(|p| p.id == id) {
                let gone = room.room.people.remove(i);
                if room.room.leader == id {
                    room.room.leader = HOST;
                }
                room.tell();
                toast(cx, tf!("{0} left the room", gone.name));
            }
        }
        News::Lost => room.lost = true,
        News::Over(end) => {
            let hosted = room.me == HOST;
            leave(cx);
            let line = match end {
                End::NoRoom => t("There is no room with this code"),
                End::Refused => t("The host did not let you in"),
                End::Closed if hosted => return,
                End::Closed => t("The room was closed"),
                End::Offline => t("Could not reach the network"),
            };
            toast(cx, line);
        }
    }
}

pub fn admit(id: u64, cx: &mut App) {
    let room = cx.default_global::<Together>();
    let Some(i) = room.waiting.iter().position(|p| p.id == id) else { return };
    let guest = room.waiting.remove(i);
    if let Some(token) = room.tokens.get(&id) {
        room.known.insert(token.clone());
    }
    room.say(Order::Admit(id));
    room.room.people.push(guest);
    room.tell();
}

/// At the door, or out of the room.
pub fn refuse(id: u64, cx: &mut App) {
    let room = cx.default_global::<Together>();
    room.waiting.retain(|p| p.id != id);
    room.room.people.retain(|p| p.id != id || id == HOST);
    if let Some(token) = room.tokens.remove(&id) {
        room.known.remove(&token);
    }
    if room.room.leader == id {
        room.room.leader = HOST;
    }
    room.say(Order::Refuse(id));
    room.tell();
}

pub fn set_everyone(on: bool, cx: &mut App) {
    let room = cx.default_global::<Together>();
    room.room.everyone = on;
    if !on {
        room.room.leader = HOST;
    }
    room.tell();
}

/// Back to the film of the room.
pub fn come_back(cx: &mut App) {
    let room = cx.default_global::<Together>();
    (room.away, room.held) = (false, false);
    room.opened.clear();
    tick(cx);
}

// ───────────────────────── keeping together ─────────────────────────

/// What to do about being this many seconds ahead (or behind, below 0).
#[derive(Debug, PartialEq)]
enum Step {
    Keep,
    /// play this much faster or slower for a while
    Pace(f64),
    Jump,
}

fn step(ahead: f64) -> Step {
    match ahead.abs() {
        a if a > 1. => Step::Jump,
        a if a > 0.12 => Step::Pace(1. - (ahead * 0.25).clamp(-0.1, 0.1)),
        a if a > 0.04 => Step::Keep,
        _ => Step::Pace(1.),
    }
}

fn tick(cx: &mut App) {
    let p = player(cx);
    let (moves, video, title, live, loading, paused, held_up, seeking, eof, time, duration, speed, failed) = {
        let p = p.read(cx);
        (
            p.moves,
            p.video.as_ref().map(|v| v.id.clone()),
            p.video.as_ref().map(|v| v.title.clone()).unwrap_or_default(),
            p.is_live(),
            p.loading,
            p.paused,
            p.buffering,
            p.seeking,
            p.eof,
            p.time,
            p.duration,
            p.speed,
            p.error.is_some(),
        )
    };
    let room = cx.default_global::<Together>();
    let Some(line) = room.line.as_ref().filter(|_| room.stage == Stage::In) else { return };
    let now = line.clock.now();
    let moved = std::mem::replace(&mut room.moves, moves) != moves;
    let state = room.room.state.clone();
    if room.me == HOST && room.reminded.is_none_or(|r| r.elapsed() > REMIND) {
        room.tell();
    }

    // by hand: from now on the others keep to this player
    if moved && room.may() && video.is_some() {
        room.room.leader = room.me;
        room.away = false;
    }
    let leads = room.room.leader == room.me;
    LED.store(!leads && !room.away, Ordering::Relaxed);
    if leads {
        let Some(video) = video else { return };
        let at = if live { (duration - time).max(0.) } else { time };
        let mine = State { video, title, live, at, when: now, playing: !(paused || loading || held_up || eof || failed), speed };
        let off = (mine.at - state.at(now)).abs() > if live { 4. } else { 0.6 };
        if moved || off || (&mine.video, mine.playing, mine.speed) != (&state.video, state.playing, state.speed) {
            room.room.state = mine.clone();
            room.said = Some(Instant::now());
            if room.me == HOST { room.tell() } else { room.say(Order::Say(Word::Move(mine))) }
        }
        p.update(cx, |p, _| p.nudge(1.));
        return;
    }

    if state.video.is_empty() {
        return;
    }
    let same = video.as_deref() == Some(&state.video);
    if moved {
        if !same {
            room.away = true;
        } else {
            room.held = paused;
            if !paused && !std::mem::replace(&mut room.told, true) {
                toast(cx, t("Only the host moves the film in this room"));
            }
        }
    }
    let room = cx.default_global::<Together>();
    if room.away && same {
        room.away = false;
    }
    if !same && !room.away {
        // closed after it was opened for the room
        if room.opened == state.video {
            room.away = video.is_none();
        }
        if !room.away {
            let again = room.opened == state.video && room.sought.is_some_and(|s| s.elapsed() < Duration::from_secs(8));
            if !again {
                room.opened = state.video.clone();
                room.sought = Some(Instant::now());
                show(&state, now, cx);
            }
            return;
        }
    }
    if room.away || room.held || loading || failed {
        p.update(cx, |p, _| p.nudge(1.));
        return;
    }
    room.opened = state.video.clone();
    let want = state.at(now);
    let rested = |wait: u64| room.sought.is_none_or(|s| s.elapsed() > Duration::from_secs(wait));
    if trial().is_some() {
        eprintln!("room: {:+.3} s, playing {}, theirs {}", if live { duration - time - want } else { time - want }, !paused, state.playing);
    }
    let mut seek = None;
    let mut pace = Some(1.);
    if state.live || live {
        // the newest picture is not the same second everywhere, so only roughly
        if state.live && live && duration > 0. && !seeking && ((duration - time) - want).abs() > 5. && rested(10) {
            seek = Some(duration - want);
        }
    } else if !state.playing {
        if (time - want).abs() > 0.3 && !seeking {
            seek = Some(want);
        }
    } else if duration <= 0. || want < duration - 0.5 {
        match step(time - want) {
            _ if seeking || held_up => pace = None,
            Step::Keep => pace = None,
            Step::Pace(by) => pace = Some(by),
            // a little further, for the time it takes
            Step::Jump if rested(4) => seek = Some(want + 0.3),
            Step::Jump => {}
        }
    }
    if seek.is_some() && state.playing {
        room.sought = Some(Instant::now());
    }
    let over = eof && seek.is_none();
    let moves = p.update(cx, |p, cx| {
        if (p.speed - state.speed).abs() > 0.001 && p.at_pace() {
            p.set_speed_live(state.speed);
        }
        if let Some(to) = seek {
            p.seek_to(to);
        }
        if paused == state.playing && !over {
            p.eof = false;
            p.set_paused(!state.playing, cx);
            cx.notify();
        }
        if let Some(pace) = pace {
            p.nudge(pace);
        }
        p.moves
    });
    cx.default_global::<Together>().moves = moves;
}

/// Opens the film of the room in the main window.
fn show(state: &State, now: i64, cx: &mut App) {
    let start = if state.live { None } else { Some(state.at(now)) };
    let id = state.video.clone();
    let turn = cx.default_global::<Together>().turn;
    cx.defer(move |cx| {
        let Some(main) = crate::updater::main_window(cx) else { return };
        let _ = main.update(cx, |_, window, cx| app::navigate_in_current_tab(Route::Watch { id, playlist: None, start }, window, cx));
        // that was not done by hand
        let moves = player(cx).read(cx).moves;
        let room = cx.default_global::<Together>();
        if room.turn == turn {
            room.moves = moves;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_film_goes_on_between_two_words() {
        let s = State { at: 10., when: 1000, playing: true, speed: 1.5, ..Default::default() };
        assert_eq!(s.at(3000), 13.);
        assert_eq!(State { playing: false, ..s.clone() }.at(3000), 10.);
        // behind the newest picture: the same while it runs, more and more while it rests
        assert_eq!(State { live: true, ..s.clone() }.at(3000), 10.);
        assert_eq!(State { live: true, playing: false, ..s }.at(3000), 12.);
    }

    #[::core::prelude::v1::test]
    fn small_gaps_are_closed_without_a_jump() {
        assert_eq!(step(0.02), Step::Pace(1.));
        assert_eq!(step(-0.08), Step::Keep);
        assert!(matches!(step(0.2), Step::Pace(p) if p < 1. && p > 0.9));
        assert!(matches!(step(-0.9), Step::Pace(p) if (p - 1.1).abs() < 1e-9));
        assert_eq!(step(1.5), Step::Jump);
    }

    #[::core::prelude::v1::test]
    fn only_what_can_be_played_is_taken_from_the_line() {
        let s = State { video: "dQw4w9WgXcQ".into(), at: 5., speed: 1., ..Default::default() };
        assert_eq!(s.clone().checked(), Some(s.clone()));
        assert!(State { video: "../../etc/pw".into(), ..s.clone() }.checked().is_none());
        assert!(State { at: f64::NAN, ..s.clone() }.checked().is_none());
        assert_eq!(State { speed: 1000., ..s }.checked().unwrap().speed, 5.);
    }

    #[::core::prelude::v1::test]
    fn a_code_is_read_as_it_is_written() {
        assert_eq!(code_of(" 482 913").as_deref(), Some("482913"));
        assert_eq!(code_of("48291"), None);
        assert_eq!(spaced("482913"), "482 913");
    }
}
