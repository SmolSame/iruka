//! Rooms to watch together in, for the phone app. The line between the people of a room is
//! the computer's own (`src/together/net.rs`), so phones and computers meet in one room; this
//! only hands it to Kotlin, as JSON. The other side is `data/together/RoomLine.kt`.
#[path = "../../../src/together/net.rs"]
mod net;
#[path = "../../../src/together/state.rs"]
#[allow(dead_code)]
mod state;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use jni::objects::{JClass, JObject, JString};
use jni::sys::{jint, jlong, jstring};
use jni::{EnvUnowned, Outcome};
use net::{Clock, Line, News, Order, Word};
use serde_json::{Value, json};
use state::{Room, State};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

struct Held {
    orders: tokio::sync::mpsc::UnboundedSender<Order>,
    clock: Clock,
}

type Heard = Arc<Mutex<UnboundedReceiver<News>>>;

/// Lines by the number Kotlin knows them by. Closing one takes its sender out, which ends
/// the line's thread, which ends what `next` waits for.
#[derive(Default)]
struct Lines {
    last: i64,
    held: HashMap<i64, Held>,
    news: HashMap<i64, Heard>,
}

static LINES: LazyLock<Mutex<Lines>> = LazyLock::new(Default::default);

fn lines() -> std::sync::MutexGuard<'static, Lines> {
    LINES.lock().unwrap_or_else(|e| e.into_inner())
}

fn keep((line, news): (Line, UnboundedReceiver<News>)) -> i64 {
    let mut l = lines();
    l.last += 1;
    let id = l.last;
    l.held.insert(id, Held { orders: line.orders, clock: line.clock });
    l.news.insert(id, Arc::new(Mutex::new(news)));
    id
}

fn order(text: &str) -> Option<Order> {
    let v: Value = serde_json::from_str(text).ok()?;
    let (what, with) = v.as_object()?.iter().next()?;
    Some(match what.as_str() {
        "Admit" => Order::Admit(with.as_u64()?),
        "Refuse" => Order::Refuse(with.as_u64()?),
        "Say" => Order::Say(serde_json::from_value::<Word>(with.clone()).ok()?),
        _ => return None,
    })
}

fn told(news: News) -> Value {
    match news {
        News::Open => json!({ "Open": true }),
        News::Knock { id, name, token } => json!({ "Knock": { "id": id, "name": name, "token": token } }),
        News::Heard { from, word } => json!({ "Heard": { "from": from, "word": word } }),
        News::Left(id) => json!({ "Left": id }),
        News::Lost => json!({ "Lost": true }),
        News::Over(end) => json!({ "Over": format!("{end:?}") }),
    }
}

/// The next thing that happened, waiting for it; None once the line is over.
fn next(id: i64) -> Option<String> {
    let news = lines().news.get(&id)?.clone();
    let heard = futures::executor::block_on(news.lock().unwrap_or_else(|e| e.into_inner()).next());
    if heard.is_none() {
        lines().news.remove(&id);
    }
    heard.map(|n| told(n).to_string())
}

// ───────────────────────── what Kotlin calls ─────────────────────────

fn text(env: &mut EnvUnowned, s: &JString) -> String {
    match env.with_env(|env| s.try_to_string(env)).into_outcome() {
        Outcome::Ok(s) => s,
        _ => String::new(),
    }
}

/// Names are looked up through the system's own servers, which only Android can name.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_init<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, app: JObject<'a>) -> jint {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let done = env.with_env(|env| -> jni::errors::Result<()> {
        let vm = env.get_java_vm()?;
        // kept for as long as the app runs, as the lookup wants it
        let app = env.new_global_ref(&app)?;
        ONCE.call_once(|| {
            #[cfg(target_os = "android")]
            unsafe {
                iroh::dns::install_android_jni_context(vm.get_raw().cast(), app.as_raw().cast());
            }
            let _ = &vm;
            std::mem::forget(app);
        });
        Ok(())
    });
    matches!(done.into_outcome(), Outcome::Ok(())) as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_host<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, code: JString<'a>) -> jlong {
    let code = text(&mut env, &code);
    keep(net::host(code))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_join<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, code: JString<'a>, name: JString<'a>, token: JString<'a>) -> jlong {
    let (code, name, token) = (text(&mut env, &code), text(&mut env, &name), text(&mut env, &token));
    keep(net::join(code, name, token))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_say<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, id: jlong, what: JString<'a>) {
    let what = text(&mut env, &what);
    if let (Some(line), Some(order)) = (lines().held.get(&id), order(&what)) {
        let _ = line.orders.send(order);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_next<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, id: jlong) -> jstring {
    let Some(news) = next(id) else { return std::ptr::null_mut() };
    match env.with_env(|env| env.new_string(&news).map(|s| s.into_raw())).into_outcome() {
        Outcome::Ok(s) => s,
        _ => std::ptr::null_mut(),
    }
}

/// The host's clock in milliseconds; 0 where there is no such line.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_now<'a>(_: EnvUnowned<'a>, _: JClass<'a>, id: jlong) -> jlong {
    lines().held.get(&id).map_or(0, |l| l.clock.now())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_streamtube_app_data_together_RoomLine_close<'a>(_: EnvUnowned<'a>, _: JClass<'a>, id: jlong) {
    lines().held.remove(&id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_read_as_kotlin_writes_them() {
        assert!(matches!(order(r#"{"Admit":3}"#), Some(Order::Admit(3))));
        assert!(matches!(order(r#"{"Refuse":4}"#), Some(Order::Refuse(4))));
        let state = r#"{"video":"dQw4w9WgXcQ","title":"a","live":false,"at":1.5,"when":9,"playing":true,"speed":1.0}"#;
        assert!(matches!(order(&format!(r#"{{"Say":{{"Move":{state}}}}}"#)), Some(Order::Say(Word::Move(s))) if s.at == 1.5 && s.playing));
        let room = format!(r#"{{"Say":{{"Room":{{"state":{state},"leader":0,"everyone":true,"people":[{{"id":0,"name":"Leo"}}]}}}}}}"#);
        assert!(matches!(order(&room), Some(Order::Say(Word::Room(r))) if r.people[0].name == "Leo"));
        assert!(order("{}").is_none() && order("no").is_none());
    }

    #[test]
    fn news_say_what_kotlin_reads() {
        assert_eq!(told(News::Over(net::End::NoRoom)).to_string(), r#"{"Over":"NoRoom"}"#);
        assert_eq!(told(News::Heard { from: 0, word: Word::Welcome { you: 2 } }).to_string(), r#"{"Heard":{"from":0,"word":{"Welcome":{"you":2}}}}"#);
    }
}
