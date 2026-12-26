//! The emojis to choose from while writing in a live chat: the channel's own and YouTube's,
//! where a browser session says which there are, and the ordinary ones.
use super::*;
use crate::api::types::{ChatEmoji, EmojiGroup};
use crate::i18n::t;
use gpui_kit::component::tooltip::Tooltip;
use std::rc::Rc;
use std::sync::OnceLock;

const COLUMNS: usize = 9;
const ROW: f32 = 38.;

pub struct EmojiPicker {
    pub open: bool,
    /// the groups that come with a chat, and whether they were asked for
    pub theirs: Vec<EmojiGroup>,
    pub asked: bool,
    pub loading: bool,
    at: usize,
    scroll: UniformListScrollHandle,
}

impl Default for EmojiPicker {
    fn default() -> Self {
        Self { open: false, theirs: Vec::new(), asked: false, loading: false, at: 0, scroll: UniformListScrollHandle::new() }
    }
}

/// The ordinary emojis by group (Unicode 14, without skin tones, families and flags: not every
/// system has letters for the rest).
fn ordinary() -> &'static [(&'static str, Vec<&'static str>)] {
    static ALL: OnceLock<Vec<(&'static str, Vec<&'static str>)>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("../../assets/emoji.txt").lines().filter_map(|l| l.split_once('\t')).map(|(name, list)| (name, list.split(' ').collect())).collect())
}

impl EmojiPicker {
    /// What can be in a message, for `send_live_chat`.
    pub fn sendable(&self) -> Vec<(String, String)> {
        self.theirs.iter().flat_map(|g| &g.emojis).filter(|e| !e.locked).map(|e| (e.code.clone(), e.id.clone())).collect()
    }

    /// The groups arrived: the list stays on the group that is open.
    pub fn arrived(&mut self, groups: Vec<EmojiGroup>) {
        self.loading = false;
        if self.at > 0 {
            self.at += groups.len();
        }
        self.theirs = groups;
    }

    fn group(&mut self, at: usize) {
        if self.at != at {
            self.at = at;
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
    }
}

/// The picker. `pick` gets what goes into the text, `get` finds the picker again in its view.
pub fn render<V: 'static>(picker: &EmojiPicker, get: fn(&mut V) -> Option<&mut EmojiPicker>, pick: impl Fn(&mut V, String, &mut Window, &mut Context<V>) + 'static, cx: &mut Context<V>) -> AnyElement {
    let p = pal(cx);
    let theirs = picker.theirs.len();
    let at = picker.at.min(theirs + ordinary().len() - 1);
    let tab = |i: usize, name: SharedString, face: AnyElement| {
        div()
            .id(("emoji-tab", i))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(32.))
            .rounded(look::corner(9.))
            .cursor_pointer()
            .when(i == at, |d| d.bg(p.text.opacity(0.14)))
            .hover(move |s| s.bg(p.text.opacity(0.09)))
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .child(face)
            .on_click(cx.listener(move |v, _, _, cx| {
                if let Some(picker) = get(v) {
                    picker.group(i);
                }
                cx.notify();
            }))
    };
    let mut tabs = div().id("emoji-tabs").flex().flex_none().gap(px(2.)).px_2().py_1().overflow_x_scroll().border_b_1().border_color(p.border);
    for (i, g) in picker.theirs.iter().enumerate() {
        tabs = tabs.child(tab(i, g.name.clone().into(), img(g.emojis[0].picture.clone()).size(px(20.)).into_any_element()));
    }
    for (i, (name, list)) in ordinary().iter().enumerate() {
        tabs = tabs.child(tab(theirs + i, t(name).into(), div().text_size(px(17.)).child(list[0]).into_any_element()));
    }
    let count = match picker.theirs.get(at) {
        Some(g) => g.emojis.len(),
        None => ordinary()[at - theirs].1.len(),
    };
    let view = cx.entity().downgrade();
    let pick = Rc::new(pick);
    let rows = uniform_list("emoji-rows", count.div_ceil(COLUMNS), move |range, _, cx| {
        let Some(view) = view.upgrade() else { return Vec::new() };
        range
            .map(|r| {
                let cells = (r * COLUMNS..(r + 1) * COLUMNS).map(|i| {
                    if i >= count {
                        return div().flex_1().into_any_element();
                    }
                    let theirs: Option<ChatEmoji> = view.update(cx, |v, _| get(v).and_then(|p| p.theirs.get(at)?.emojis.get(i).cloned()));
                    let cell = div()
                        .id(("emoji", i))
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .h(px(ROW - 2.))
                        .rounded(look::corner(9.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.text.opacity(0.1)));
                    let (cell, text) = match theirs {
                        Some(e) => {
                            let locked = e.locked;
                            let says: SharedString = if locked { t("For members of the channel").into() } else { e.code.clone().into() };
                            let cell = cell
                                .relative()
                                .tooltip(move |window, cx| Tooltip::new(says.clone()).build(window, cx))
                                .child(img(e.picture).size(px(26.)).when(locked, |d| d.opacity(0.35)))
                                .when(locked, |d| d.child(div().absolute().right(px(4.)).bottom(px(3.)).child(icon("lock").size_3().text_color(p.text2))));
                            (cell, (!locked).then_some(e.code))
                        }
                        None => {
                            let face = ordinary()[at.saturating_sub(theirs_len(&view, get, cx)).min(ordinary().len() - 1)].1.get(i).copied().unwrap_or_default();
                            (cell.text_size(px(22.)).child(face), Some(face.to_string()))
                        }
                    };
                    let (view, pick) = (view.downgrade(), pick.clone());
                    cell.on_click(move |_, window, cx| {
                        let _ = view.update(cx, |v, cx| match &text {
                            Some(text) => pick(v, text.clone(), window, cx),
                            None => toast(cx, t("Only members of this channel can send it")),
                        });
                    })
                    .into_any_element()
                });
                div().flex().w_full().h(px(ROW)).items_center().children(cells)
            })
            .collect::<Vec<_>>()
    })
    .track_scroll(&picker.scroll)
    .flex_1()
    .min_h_0()
    .px_2()
    .py_1();
    div()
        .id("emoji-picker")
        .flex()
        .flex_col()
        .flex_none()
        .h(px(236.))
        .border_t_1()
        .border_color(p.border)
        .child(tabs)
        .when(picker.loading, |d| d.child(div().flex_none().px_3().py_1().text_xs().text_color(p.text2).child(t("Loading the channel's emojis…"))))
        .child(rows)
        // the wheel stays in here
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .with_animation("emoji-in", look::anim(180), |d, t| d.opacity(t))
        .into_any_element()
}

fn theirs_len<V: 'static>(view: &Entity<V>, get: fn(&mut V) -> Option<&mut EmojiPicker>, cx: &mut App) -> usize {
    view.update(cx, |v, _| get(v).map_or(0, |p| p.theirs.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn every_ordinary_group_has_its_emojis() {
        let names: Vec<_> = ordinary().iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ["Smileys", "Nature", "Food", "Travel", "Activities", "Objects", "Symbols"]);
        assert!(ordinary().iter().all(|(_, list)| list.len() > 50 && list.iter().all(|e| !e.is_empty() && !e.is_ascii())));
    }

    #[::core::prelude::v1::test]
    fn locked_ones_are_not_sent() {
        let e = |code: &str, locked| ChatEmoji { id: format!("id{code}"), code: code.into(), locked, ..Default::default() };
        let mut p = EmojiPicker::default();
        p.group(2);
        p.arrived(vec![EmojiGroup { name: "a".into(), emojis: vec![e(":x:", true), e(":y:", false)] }]);
        assert_eq!(p.sendable(), [(":y:".to_string(), "id:y:".to_string())]);
        assert_eq!(p.at, 3);
    }
}
