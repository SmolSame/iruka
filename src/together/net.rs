//! The line between the computers of a room. The six digits are all a guest needs: both sides
//! make the same key out of them, the host answers under it, and iroh finds the way there,
//! straight where the networks let it and else over a relay that cannot read along.
//!
//! All of it lives on one thread that starts with a room and ends with it.
use super::{Room, State};
use anyhow::{Result, anyhow};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, SecretKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::mpsc;

const ALPN: &[u8] = b"iruka/together/1";
/// The longest line anyone may send, and how many people fit in.
const LINE: u64 = 16 * 1024;
const SEATS: usize = 24;
/// A guest that lost the host looks for it this long.
const LOST: Duration = Duration::from_secs(40);

/// What goes over the line, one JSON object a line.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Word {
    /// guest: who knocks. The token is made up for this room and lets them back in.
    Hello { name: String, token: String },
    /// host: come in, this is your number
    Welcome { you: u64 },
    Refused,
    /// host: how things are
    Room(Room),
    /// guest: they paused, moved or changed the film
    Move(State),
    /// the guest's clock, and the host's answer to it
    Ping(i64),
    Pong(i64, i64),
}

/// From the app to the thread.
pub enum Order {
    Admit(u64),
    Refuse(u64),
    /// to everybody who is in; from a guest that is the host
    Say(Word),
}

/// From the thread to the app.
#[derive(Debug)]
pub enum News {
    /// the room can be found
    Open,
    Knock { id: u64, name: String, token: String },
    Heard { from: u64, word: Word },
    Left(u64),
    /// the host is gone for the moment
    Lost,
    Over(End),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    NoRoom,
    Refused,
    Closed,
    Offline,
}

/// The host's time in milliseconds, on every computer of the room.
#[derive(Clone)]
pub struct Clock {
    born: Instant,
    ahead: Arc<AtomicI64>,
}

impl Clock {
    fn new() -> Self {
        Self { born: Instant::now(), ahead: Default::default() }
    }

    fn own(&self) -> i64 {
        self.born.elapsed().as_millis() as i64
    }

    pub fn now(&self) -> i64 {
        self.own() + self.ahead.load(Ordering::Relaxed)
    }
}

/// How far the host's clock is ahead: taken from the quickest of the last answers, which had
/// the least time to be held up on one of its two ways.
#[derive(Default)]
struct Ahead(std::collections::VecDeque<(i64, i64)>);

impl Ahead {
    fn hear(&mut self, sent: i64, host: i64, now: i64) -> i64 {
        self.0.push_back((now - sent, host - (sent + now) / 2));
        if self.0.len() > 10 {
            self.0.pop_front();
        }
        self.0.iter().min_by_key(|(took, _)| *took).map_or(0, |(_, ahead)| *ahead)
    }
}

pub struct Line {
    pub orders: mpsc::UnboundedSender<Order>,
    pub clock: Clock,
}

fn key(code: &str) -> SecretKey {
    let mut h: [u8; 32] = Sha256::digest(format!("iruka room {code}").as_bytes()).into();
    // slow on purpose: whoever tries all the codes has to do this a million times
    for _ in 0..400_000 {
        h = Sha256::digest(h).into();
    }
    SecretKey::from_bytes(&h)
}

fn start<F: Future<Output = Result<End>>>(run: impl FnOnce(mpsc::UnboundedReceiver<Order>, UnboundedSender<News>, Clock) -> F + Send + 'static) -> (Line, UnboundedReceiver<News>) {
    let (orders, taken) = mpsc::unbounded_channel();
    let (send, news) = unbounded();
    let clock = Clock::new();
    let line = Line { orders, clock: clock.clone() };
    let _ = std::thread::Builder::new().name("together".into()).spawn(move || {
        let end = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(anyhow::Error::from).and_then(|rt| {
            let end = rt.block_on(run(taken, send.clone(), clock));
            rt.shutdown_timeout(Duration::from_secs(1));
            end
        });
        let end = end.unwrap_or_else(|e| {
            eprintln!("iruka: watching together: {e:#}");
            End::Offline
        });
        let _ = send.unbounded_send(News::Over(end));
    });
    (line, news)
}

/// Opens the room `code`. It closes when the `Line` is dropped.
pub fn host(code: String) -> (Line, UnboundedReceiver<News>) {
    start(move |orders, news, clock| serve(code, orders, news, clock))
}

/// Knocks at the room `code`. Dropping the `Line` leaves it.
pub fn join(code: String, name: String, token: String) -> (Line, UnboundedReceiver<News>) {
    start(move |orders, news, clock| visit(code, Word::Hello { name, token }, orders, news, clock))
}

async fn say(to: &mut SendStream, word: &Word) -> Result<()> {
    let mut line = serde_json::to_vec(word)?;
    line.push(b'\n');
    to.write_all(&line).await?;
    Ok(())
}

async fn hear(from: &mut BufReader<RecvStream>) -> Result<Option<Word>> {
    loop {
        let mut line = Vec::new();
        let n = (&mut *from).take(LINE).read_until(b'\n', &mut line).await?;
        if n == 0 {
            return Ok(None);
        }
        anyhow::ensure!(line.ends_with(b"\n"), "a line too long");
        // a newer Iruka may say what this one does not know
        if let Ok(word) = serde_json::from_slice(&line) {
            return Ok(Some(word));
        }
    }
}

// ───────────────────────── the host ─────────────────────────

struct Seat {
    say: mpsc::Sender<Word>,
    line: Connection,
    inside: bool,
}

enum Event {
    Came(u64, Seat, String, String),
    Said(u64, Word),
    Gone(u64),
}

async fn serve(code: String, mut orders: mpsc::UnboundedReceiver<Order>, news: UnboundedSender<News>, clock: Clock) -> Result<End> {
    let end = Endpoint::builder(presets::N0).secret_key(key(&code)).alpns(vec![ALPN.to_vec()]).bind().await.map_err(|e| anyhow!("{e:#}"))?;
    if tokio::time::timeout(Duration::from_secs(20), end.online()).await.is_err() {
        end.close().await;
        return Ok(End::Offline);
    }
    let _ = news.unbounded_send(News::Open);
    let (tell, mut events) = mpsc::channel::<Event>(64);
    let mut seats: HashMap<u64, Seat> = HashMap::new();
    let mut next = 1u64;
    loop {
        tokio::select! {
            order = orders.recv() => match order {
                None => break,
                Some(Order::Admit(id)) => if let Some(seat) = seats.get_mut(&id) {
                    seat.inside = true;
                    let _ = seat.say.try_send(Word::Welcome { you: id });
                },
                Some(Order::Refuse(id)) => if let Some(seat) = seats.remove(&id) {
                    let _ = seat.say.try_send(Word::Refused);
                },
                // someone too slow to hear one hears the next: each says all there is
                Some(Order::Say(word)) => for seat in seats.values().filter(|s| s.inside) {
                    let _ = seat.say.try_send(word.clone());
                },
            },
            event = events.recv() => match event {
                None => break,
                Some(Event::Came(id, seat, name, token)) => {
                    if seats.len() >= SEATS {
                        seat.line.close(1u8.into(), b"full");
                        continue;
                    }
                    seats.insert(id, seat);
                    let _ = news.unbounded_send(News::Knock { id, name, token });
                }
                Some(Event::Said(id, word)) => if seats.get(&id).is_some_and(|s| s.inside) {
                    let _ = news.unbounded_send(News::Heard { from: id, word });
                },
                Some(Event::Gone(id)) => {
                    seats.remove(&id);
                    let _ = news.unbounded_send(News::Left(id));
                }
            },
            guest = end.accept() => {
                let Some(guest) = guest else { break };
                let (id, tell, clock) = (next, tell.clone(), clock.clone());
                next += 1;
                tokio::spawn(async move {
                    if let Err(e) = receive(id, guest, &tell, clock).await {
                        eprintln!("iruka: a guest left: {e:#}");
                    }
                    let _ = tell.send(Event::Gone(id)).await;
                });
            }
        }
    }
    for seat in seats.values() {
        seat.line.close(0u8.into(), b"closed");
    }
    end.close().await;
    Ok(End::Closed)
}

async fn receive(id: u64, guest: iroh::endpoint::Incoming, tell: &mpsc::Sender<Event>, clock: Clock) -> Result<()> {
    let patience = Duration::from_secs(15);
    let line = tokio::time::timeout(patience, guest).await??;
    let (mut to, from) = tokio::time::timeout(patience, line.accept_bi()).await??;
    let mut from = BufReader::new(from);
    let Some(Word::Hello { name, token }) = tokio::time::timeout(patience, hear(&mut from)).await?? else { return Ok(()) };
    let (say_to, mut words) = mpsc::channel::<Word>(32);
    let answers = say_to.clone();
    tell.send(Event::Came(id, Seat { say: say_to, line: line.clone(), inside: false }, name, token)).await?;
    let writer = async move {
        while let Some(word) = words.recv().await {
            say(&mut to, &word).await?;
            if word == Word::Refused {
                // read before the line goes
                let _ = to.finish();
                let _ = tokio::time::timeout(Duration::from_secs(3), to.stopped()).await;
                break;
            }
        }
        Ok::<_, anyhow::Error>(())
    };
    let reader = async move {
        while let Some(word) = hear(&mut from).await? {
            match word {
                Word::Ping(sent) => {
                    let _ = answers.try_send(Word::Pong(sent, clock.now()));
                }
                word => tell.send(Event::Said(id, word)).await?,
            }
            // nobody has more to say than this
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        Ok::<_, anyhow::Error>(())
    };
    let done = tokio::select! { r = writer => r, r = reader => r };
    line.close(0u8.into(), b"");
    done
}

// ───────────────────────── a guest ─────────────────────────

async fn visit(code: String, hello: Word, mut orders: mpsc::UnboundedReceiver<Order>, news: UnboundedSender<News>, clock: Clock) -> Result<End> {
    let end = Endpoint::builder(presets::N0).bind().await.map_err(|e| anyhow!("{e:#}"))?;
    let host = key(&code).public();
    let mut inside = false;
    let mut since = Instant::now();
    let over = loop {
        let mut dial = Box::pin(tokio::time::timeout(Duration::from_secs(12), end.connect(host, ALPN)));
        let line = loop {
            tokio::select! {
                line = &mut dial => break Some(line),
                // nothing is said before the door is open; none: the app let go of the line
                order = orders.recv() => if order.is_none() { break None },
            }
        };
        drop(dial);
        let Some(line) = line else { break End::Closed };
        match line {
            Ok(Ok(line)) => {
                let stay = stay(&line, &hello, &mut orders, &news, &clock, &mut inside).await;
                let bye = line.close_reason();
                line.close(0u8.into(), b"");
                match stay {
                    Ok(Some(end)) => break end,
                    // closed by the host, not cut off
                    _ if matches!(bye, Some(iroh::endpoint::ConnectionError::ApplicationClosed(_))) => break if inside { End::Closed } else { End::Refused },
                    Ok(None) => {}
                    Err(e) => eprintln!("iruka: lost the room: {e:#}"),
                }
                since = Instant::now();
                let _ = news.unbounded_send(News::Lost);
            }
            _ if !inside => break End::NoRoom,
            _ if since.elapsed() > LOST => break End::Closed,
            _ => {}
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    end.close().await;
    Ok(over)
}

async fn stay(line: &Connection, hello: &Word, orders: &mut mpsc::UnboundedReceiver<Order>, news: &UnboundedSender<News>, clock: &Clock, inside: &mut bool) -> Result<Option<End>> {
    let (mut to, from) = line.open_bi().await?;
    say(&mut to, hello).await?;
    let (tell, mut words) = mpsc::channel::<Word>(32);
    let mut from = BufReader::new(from);
    // a line that is half read must not be dropped: it gets a task of its own
    let reader = tokio::spawn(async move {
        while let Ok(Some(word)) = hear(&mut from).await {
            if tell.send(word).await.is_err() {
                break;
            }
        }
    });
    let mut ahead = Ahead::default();
    let mut pings = 0u32;
    let mut ping = Box::pin(tokio::time::sleep(Duration::ZERO));
    let over = loop {
        tokio::select! {
            word = words.recv() => match word {
                None => break None,
                Some(Word::Pong(sent, host)) => clock.ahead.store(ahead.hear(sent, host, clock.own()), Ordering::Relaxed),
                Some(Word::Refused) => break Some(End::Refused),
                Some(word) => {
                    *inside |= matches!(word, Word::Welcome { .. });
                    let _ = news.unbounded_send(News::Heard { from: 0, word });
                }
            },
            order = orders.recv() => match order {
                None => break Some(End::Closed),
                Some(Order::Say(word)) => say(&mut to, &word).await?,
                Some(_) => {}
            },
            // a few at once to set the clock, then now and then
            _ = &mut ping => {
                say(&mut to, &Word::Ping(clock.own())).await?;
                pings += 1;
                ping.as_mut().reset(tokio::time::Instant::now() + if pings < 6 { Duration::from_millis(250) } else { Duration::from_secs(8) });
            }
        }
    };
    reader.abort();
    Ok(over)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn the_quickest_answer_sets_the_clock() {
        let mut a = Ahead::default();
        // the host is 5000 ahead; the first answer was held up on its way back
        assert_eq!(a.hear(0, 5010, 420), 4800);
        assert_eq!(a.hear(1000, 6010, 1020), 5000);
        assert_eq!(a.hear(2000, 7200, 2210), 5000);
    }

    #[::core::prelude::v1::test]
    fn a_code_is_one_room() {
        assert_eq!(key("123456").public(), key("123456").public());
        assert_ne!(key("123456").public(), key("123457").public());
    }

    /// Over the real network: `cargo test a_room_over -- --ignored`
    #[::core::prelude::v1::test]
    #[ignore]
    fn a_room_over_the_network() {
        use futures::StreamExt;
        let code = format!("{:06}", rand::random_range(0..1_000_000));
        let (host, mut at_host) = host(code.clone());
        futures::executor::block_on(async {
            assert!(matches!(at_host.next().await, Some(News::Open)));
            let (guest, mut at_guest) = join(code, "Suisei".into(), "t".into());
            let Some(News::Knock { id, name, .. }) = at_host.next().await else { panic!("nobody knocked") };
            assert_eq!(name, "Suisei");
            host.orders.send(Order::Admit(id)).ok().unwrap();
            assert!(matches!(at_guest.next().await, Some(News::Heard { word: Word::Welcome { .. }, .. })));
            host.orders.send(Order::Say(Word::Room(Room::default()))).ok().unwrap();
            assert!(matches!(at_guest.next().await, Some(News::Heard { word: Word::Room(_), .. })));
            std::thread::sleep(Duration::from_secs(2));
            assert!((host.clock.now() - guest.clock.now()).abs() < 20, "{} {}", host.clock.now(), guest.clock.now());
            drop(host);
            assert!(matches!(at_guest.next().await, Some(News::Over(End::Closed))));
        });
    }
}
