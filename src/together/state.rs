//! What a room says about itself. The phone app is built with this file and `net.rs` as well,
//! so both speak the same.
use serde::{Deserialize, Serialize};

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
    pub fn at(&self, now: i64) -> f64 {
        let gone = (now - self.when) as f64 / 1000.;
        match (self.live, self.playing) {
            (false, true) => self.at + gone * self.speed,
            (true, false) => self.at + gone,
            _ => self.at,
        }
    }

    /// What came over the line, if it can be played.
    pub fn checked(mut self) -> Option<Self> {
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

pub fn short(text: &str, most: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().to_string()
}
