//! Arranging by hand, right on the buttons and entries themselves: they are dragged to
//! where they should be, and the others make room.
use super::app::{Route, UiState, refresh_all_pages};
use super::arrange::{self, Zone};
use super::*;
use crate::i18n::t;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    /// what is dragged: an entry's id, or a place in the queue
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[derive(Clone, PartialEq, Debug)]
enum Held {
    Thing(String),
    Queue(usize),
}

/// The type of every drag that rearranges something.
struct Drag;

/// The others have to arrive before the pointer counts again, or two would change places
/// for ever.
const PAUSE: Duration = Duration::from_millis(110);

pub fn on() -> bool {
    ON.get()
}

pub fn toggle(cx: &mut App) {
    set(!on(), cx);
}

pub fn set(now: bool, cx: &mut App) {
    if ON.replace(now) == now {
        return;
    }
    if now {
        cx.global_mut::<UiState>().sidebar_open = true;
    } else {
        arrange::save();
    }
    refresh_all_pages(cx);
}

fn holds(what: &Held, cx: &App) -> bool {
    cx.has_active_drag() && HELD.with(|h| h.borrow().as_ref() == Some(what))
}

/// What is dragged, as it hangs on the pointer.
struct Ghost {
    icon: SharedString,
    words: SharedString,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(38.))
            .max_w(px(280.))
            .px_3()
            .rounded(look::corner(13.))
            .bg(p.surface2)
            .border_1()
            .border_color(p.accent)
            .shadow(look::shadow(look::Height::Held, &p))
            .font_family(font_family())
            .text_sm()
            .text_color(p.text)
            .child(icon(&self.icon).size_4().text_color(p.accent))
            .child(div().min_w_0().truncate().child(self.words.clone()))
    }
}

fn hold(el: Stateful<Div>, held: Held, icon: SharedString, words: SharedString) -> Stateful<Div> {
    el.cursor_grab().on_drag(Drag, move |_, _, _, cx| {
        HELD.with(|h| *h.borrow_mut() = Some(held.clone()));
        MOVED.set(None);
        cx.new(|_| Ghost { icon: icon.clone(), words: words.clone() })
    })
}

fn may_move() -> bool {
    MOVED.get().is_none_or(|at| at.elapsed() >= PAUSE)
}

/// Lets something be dragged, and others be dropped before or after it. `next` is what
/// follows it in its zone; `across`: they lie side by side.
fn movable(el: Stateful<Div>, id: &str, zone: Zone, next: Option<String>, across: bool, icon: SharedString, words: SharedString, cx: &App) -> Stateful<Div> {
    let me = id.to_string();
    let hidden = holds(&Held::Thing(me.clone()), cx);
    hold(el, Held::Thing(me.clone()), icon, words).when(hidden, |d| d.opacity(0.18)).on_drag_move::<Drag>(move |ev, _, cx| {
        let at = ev.event.position;
        if !ev.bounds.contains(&at) {
            return;
        }
        let first = if across { at.x < ev.bounds.center().x } else { at.y < ev.bounds.center().y };
        drop_at(zone, if first { Some(&me) } else { next.as_deref() }, cx);
    })
}

fn drop_at(zone: Zone, before: Option<&str>, cx: &mut App) {
    let Some(Held::Thing(id)) = HELD.with(|h| h.borrow().clone()) else { return };
    if may_move() && arrange::drag(&id, zone, before) {
        MOVED.set(Some(Instant::now()));
        refresh_all_pages(cx);
    }
}

/// The room behind the last one of a zone.
fn tail(zone: Zone) -> Div {
    div().on_drag_move::<Drag>(move |ev, _, cx| {
        if ev.bounds.contains(&ev.event.position) {
            drop_at(zone, None, cx);
        }
    })
}

/// The frame around a zone while it is arranged.
fn frame(zone: Div, p: &Pal) -> Div {
    zone.rounded(look::corner(14.)).border_1().border_color(p.accent.opacity(0.4)).bg(p.accent.opacity(0.06))
}

/// The little cross that puts something away.
fn away(id: &str, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    let me = id.to_string();
    div()
        .id(SharedString::from(format!("away-{id}")))
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded_full()
        .bg(p.text)
        .cursor_pointer()
        .child(icon("x").size_3().text_color(p.bg))
        // not the beginning of a drag
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            match me.strip_prefix(arrange::PIN) {
                Some(channel) => arrange::pin(channel, "", None),
                None => arrange::flip(&me),
            }
            refresh_all_pages(cx);
        })
}

fn things(ids: &[String]) -> impl Iterator<Item = (&String, Option<String>)> {
    ids.iter().enumerate().map(|(i, id)| (id, ids.get(i + 1).cloned()))
}

/// The row under the film while it is arranged.
pub fn bar(cx: &App) -> Div {
    let p = pal(cx);
    let s = crate::store::settings_snapshot();
    let zone = |z: Zone| {
        let ids = arrange::zone(z, &s);
        let mut row = frame(div().flex().items_center().h(px(40.)).px_1().gap_1(), &p);
        for (id, next) in things(&ids) {
            let Some(b) = arrange::button(id) else { continue };
            row = row.child(look::slides(
                format!("bar-{id}"),
                movable(div().id(SharedString::from(format!("arrange-{id}"))), id, z, next, true, b.icon.into(), t(b.name).into(), cx)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(38.))
                    .rounded_full()
                    .hover(move |d| d.bg(p.text.opacity(0.1)))
                    .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(t(b.name)).build(window, cx))
                    .child(icon(b.icon).text_color(p.text))
                    .when(!b.stays, |d| d.child(away(id, cx).top(px(-5.)).right(px(-3.)))),
            ));
        }
        row
    };
    div()
        .flex()
        .items_center()
        .gap_3()
        .h(px(40.))
        .child(zone(Zone::Left).flex_1().min_w_0().child(tail(Zone::Left).flex_1().h_full().min_w(px(20.))))
        .child(zone(Zone::Right).flex_none().child(tail(Zone::Right).w(px(14.)).h_full()))
}

/// A row of the sidebar while it is arranged: `row` as it always looks.
pub fn entry(row: Stateful<Div>, id: &str, zone: Zone, next: Option<String>, icon: SharedString, words: SharedString, cx: &App) -> AnyElement {
    look::slides(format!("side-{id}"), movable(row, id, zone, next, false, icon, words, cx).child(away(id, cx).relative())).into_any_element()
}

/// The entries of one zone of the sidebar in their frame.
pub fn entries(zone: Zone, rows: Vec<AnyElement>, cx: &App) -> Div {
    let empty = rows.is_empty();
    frame(div().flex().flex_col().flex_none(), &pal(cx)).children(rows).child(tail(zone).w_full().h(px(if empty { 38. } else { 10. })))
}

/// The panel at the bottom: what is put away, and the way out. `names` tells icon and words
/// of an entry of the sidebar, when it can be there at all.
pub fn panel(route: &Route, side: bool, names: &dyn Fn(&str) -> Option<(SharedString, SharedString)>, cx: &App) -> AnyElement {
    let p = pal(cx);
    let s = crate::store::settings_snapshot();
    let tray = |z: Zone| {
        let ids = arrange::zone(z, &s);
        let mut row = div().flex().flex_wrap().items_center().gap_1p5().min_h(px(40.)).p_1().rounded(look::corner(14.)).border_1().border_dashed().border_color(p.text3.opacity(0.6));
        let mut none = true;
        for (id, next) in things(&ids) {
            let known = arrange::button(id).map(|b| (b.icon.into(), t(b.name).into())).or_else(|| names(id));
            let Some((ic, words)) = known else { continue };
            none = false;
            let me = id.clone();
            row = row.child(look::slides(
                format!("away-{id}"),
                movable(div().id(SharedString::from(format!("tray-{id}"))), id, z, next, true, ic.clone(), words.clone(), cx)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .px_3()
                    .rounded_full()
                    .bg(look::slab(&p))
                    .hover(move |d| d.bg(look::lit(&p)))
                    .text_sm()
                    .text_color(p.text)
                    .child(icon(&ic).size_4().text_color(p.text2))
                    .child(words)
                    .on_click(move |_, _, cx| {
                        arrange::flip(&me);
                        refresh_all_pages(cx);
                    }),
            ));
        }
        // the words are in the way of nothing: an empty tray takes things anywhere
        if none {
            return row.child(tail(z).flex().flex_1().items_center().h(px(30.)).px_2().text_sm().text_color(p.text3).child(t("Drag here what you don't use")));
        }
        row.child(tail(z).flex_1().min_w(px(24.)).h(px(30.)))
    };
    let watching = matches!(route, Route::Watch { .. });
    div()
        .id("arrange-panel")
        .occlude()
        .relative()
        .flex()
        .flex_col()
        .gap_2()
        .w(px(700.))
        .max_w_full()
        .p_4()
        .child(look::ground(look::Kind::Panel, look::corner(22.), cx))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(t("Arrange")))
                        .child(div().text_sm().text_color(p.text2).child(t(if watching {
                            "Drag the buttons under the video. For the sidebar, open the menu"
                        } else {
                            "Drag the entries of the sidebar. For the buttons, open a video"
                        }))),
                )
                .when(!arrange::is_usual(&s), |d| {
                    d.child(pill("arrange-reset", Some("rotate-ccw"), "Usual", cx).on_click(|_, _, cx| {
                        arrange::reset();
                        refresh_all_pages(cx);
                    }))
                })
                .child(pill_in(Some((p.accent, p.on_accent)), "arrange-done", Some("check"), "Done", cx).on_click(|_, _, cx| set(false, cx))),
        )
        .when(watching, |d| d.child(tray(Zone::BarAway).relative()))
        .when(side, |d| d.child(tray(Zone::SideAway).relative()))
        .into_any_element()
}

// ───────────────────────── the queue ─────────────────────────

/// The number in front of a video of the queue; under the pointer it shows that the row can
/// be dragged.
pub fn queue_grip(i: usize, now: bool, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    let group = SharedString::from(format!("queue-row-{i}"));
    div()
        .id(("grip", i))
        .cursor_grab()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w_5()
        .h(px(56.))
        .text_xs()
        .text_color(p.text2)
        .child(div().group_hover(group.clone(), |d| d.opacity(0.)).child(if now { "▶".to_string() } else { (i + 1).to_string() }))
        .child(div().absolute().inset_0().flex().items_center().justify_center().opacity(0.).group_hover(group, |d| d.opacity(1.)).child(icon("grip-vertical").size_4().text_color(p.text)))
}

/// Lets a whole row of the queue be dragged.
pub fn queue_hold(row: Stateful<Div>, i: usize, title: &str) -> Stateful<Div> {
    hold(row, Held::Queue(i), "list-video".into(), title.to_string().into()).cursor_pointer().group(SharedString::from(format!("queue-row-{i}")))
}

/// Names for the rows of the queue: the video's id, and which one of it when it is there
/// more than once.
pub fn queue_names<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = std::collections::HashMap::new();
    ids.map(|id| {
        let n = seen.entry(id).and_modify(|n| *n += 1).or_insert(0);
        format!("queue-{id}-{n}")
    })
    .collect()
}

/// A row of the queue that makes room for the one that is dragged. `name` tells it from the
/// others wherever it is.
pub fn queue_row<E: InteractiveElement + Styled + IntoElement + gpui_kit::prelude::FluentBuilder>(row: E, i: usize, name: String, player: Entity<crate::player::controller::Player>, moved: impl Fn(&mut App) + 'static, cx: &App) -> look::Slides {
    let row = row.when(holds(&Held::Queue(i), cx), |d| d.opacity(0.25)).on_drag_move::<Drag>(move |ev, _, cx| {
        let at = ev.event.position;
        let Some(Held::Queue(from)) = HELD.with(|h| h.borrow().clone()) else { return };
        if from == i || !ev.bounds.contains(&at) || !may_move() {
            return;
        }
        // past the middle of the row, so it stays put once they changed places
        let past = if from < i { at.y > ev.bounds.center().y } else { at.y < ev.bounds.center().y };
        if past {
            HELD.with(|h| *h.borrow_mut() = Some(Held::Queue(i)));
            MOVED.set(Some(Instant::now()));
            player.update(cx, |p, cx| p.move_queue_item(from, i, cx));
            moved(cx);
        }
    });
    look::slides(name, row)
}

#[cfg(test)]
mod tests {
    #[::core::prelude::v1::test]
    fn a_video_twice_in_the_queue_has_two_names() {
        assert_eq!(super::queue_names(["a", "b", "a", "a"].into_iter()), ["queue-a-0", "queue-b-0", "queue-a-1", "queue-a-2"]);
    }
}
