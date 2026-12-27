//! The chat of a stream that is over, said again at the second it was written.
use crate::api::types::ChatMessage;
use std::collections::VecDeque;

/// Asked for this long before the last message that is known, in seconds of the video.
const AHEAD: f64 = 12.;
/// A leap further than this past what is known asks anew instead of reading up to it.
const LEAP: f64 = 45.;
/// YouTube adds a few from long ago to what was said around a moment.
const OLD_MS: u64 = 180_000;

/// What to ask YouTube for next.
#[derive(Debug, PartialEq)]
pub enum Ask {
    /// what was said around this moment (ms), forgetting everything else
    At(u64),
    /// what comes after the messages that are known
    More(String),
}

#[derive(Default)]
pub struct Replay {
    /// known, not said yet, oldest first
    coming: VecDeque<ChatMessage>,
    more: Option<String>,
    /// the stretch of the video that is known, in ms
    from: u64,
    to: u64,
    known: bool,
    /// a question is under way
    pub asking: bool,
    /// the token of the view with every message, once YouTube told it
    pub all: Option<String>,
}

impl Replay {
    pub fn new(all: Option<String>) -> Self {
        Self { all, ..Default::default() }
    }

    /// What is needed to go on from `time` (seconds).
    pub fn ask(&self, time: f64, speed: f64) -> Option<Ask> {
        if self.asking {
            return None;
        }
        let now = ms(time);
        if !self.known || now < self.from || now > self.to.saturating_add(ms(LEAP)) && self.more.is_some() {
            return Some(Ask::At(now));
        }
        (now + ms(AHEAD * speed.max(1.)) >= self.to).then(|| self.more.clone().map(Ask::More)).flatten()
    }

    /// Everything around `at` came; what was known before is forgotten.
    pub fn begin(&mut self, at: u64, mut messages: Vec<ChatMessage>, more: Option<String>) {
        messages.retain(|m| m.at_ms + OLD_MS >= at);
        self.from = messages.first().map_or(at, |m| m.at_ms.min(at));
        self.to = messages.last().map_or(at, |m| m.at_ms.max(at));
        self.coming = messages.into();
        self.more = more;
        self.known = true;
    }

    pub fn append(&mut self, messages: Vec<ChatMessage>, more: Option<String>) {
        // the same token once more would go round in circles
        self.more = more.filter(|m| Some(m) != self.more.as_ref());
        for m in messages {
            if m.at_ms >= self.to || self.coming.is_empty() {
                self.to = self.to.max(m.at_ms);
                self.coming.push_back(m);
            }
        }
    }

    /// The messages whose moment has come.
    pub fn due(&mut self, time: f64) -> Vec<ChatMessage> {
        let now = ms(time);
        let n = self.coming.partition_point(|m| m.at_ms <= now);
        self.coming.drain(..n).collect()
    }

    /// Takes back what is not said yet at `time`, after a small step back: how many of
    /// `shown` were taken from its end.
    pub fn unsay(&mut self, shown: &mut Vec<ChatMessage>, time: f64) -> usize {
        let keep = shown.partition_point(|m| m.at_ms <= ms(time));
        let back = shown.split_off(keep);
        let n = back.len();
        for m in back.into_iter().rev() {
            self.coming.push_front(m);
        }
        n
    }

    /// Nothing before this moment (ms) is at hand any more.
    pub fn forget_before(&mut self, at: u64) {
        self.from = self.from.max(at);
    }

    /// Whether the first answer is still to come.
    pub fn waiting(&self) -> bool {
        !self.known || self.asking && self.coming.is_empty()
    }
}

fn ms(seconds: f64) -> u64 {
    (seconds.max(0.) * 1000.) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(at: &[u64]) -> Vec<ChatMessage> {
        at.iter().map(|s| ChatMessage { id: format!("m{s}"), at_ms: s * 1000, ..Default::default() }).collect()
    }
    fn secs(m: &[ChatMessage]) -> Vec<u64> {
        m.iter().map(|m| m.at_ms / 1000).collect()
    }

    #[test]
    fn messages_come_at_their_moment() {
        let mut r = Replay::default();
        assert_eq!(r.ask(600., 1.), Some(Ask::At(600_000)));
        // the one from the very beginning is left out
        r.begin(600_000, said(&[0, 590, 600, 605, 611]), Some("b".into()));
        assert_eq!(secs(&r.due(600.2)), [590, 600]);
        assert!(r.due(604.).is_empty());
        // asks for more in time, and only once
        assert_eq!(r.ask(598., 1.), None);
        assert_eq!(r.ask(600.2, 1.), Some(Ask::More("b".into())));
        r.asking = true;
        assert_eq!(r.ask(600.2, 1.), None);
        r.asking = false;
        r.append(said(&[611, 612, 640]), Some("c".into()));
        assert_eq!(secs(&r.due(612.)), [605, 611, 611, 612]);
        assert_eq!(r.ask(612., 1.), None);
        // twice as fast needs it sooner
        assert_eq!(r.ask(620., 2.), Some(Ask::More("c".into())));
    }

    #[test]
    fn seeking_takes_messages_back_or_asks_anew() {
        let mut r = Replay::default();
        r.begin(100_000, said(&[95, 100, 105, 110, 160]), Some("b".into()));
        let mut shown = r.due(110.);
        assert_eq!(r.unsay(&mut shown, 102.), 2);
        assert_eq!(secs(&shown), [95, 100]);
        assert_eq!(secs(&r.due(110.)), [105, 110]);
        // before what is known, and far behind it
        assert_eq!(r.ask(50., 1.), Some(Ask::At(50_000)));
        assert_eq!(r.ask(900., 1.), Some(Ask::At(900_000)));
        // what scrolled out of the list cannot be taken back
        r.forget_before(100_000);
        assert_eq!(r.ask(97., 1.), Some(Ask::At(97_000)));
    }

    #[test]
    fn the_end_is_the_end() {
        let mut r = Replay::default();
        r.begin(10_000, said(&[9]), Some("b".into()));
        r.append(Vec::new(), Some("b".into()));
        r.due(10.);
        assert!(!r.waiting());
        assert_eq!(r.ask(500., 1.), None);
        // but going back still works
        assert_eq!(r.ask(2., 1.), Some(Ask::At(2_000)));
    }
}
