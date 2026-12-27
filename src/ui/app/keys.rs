//! The list of keyboard shortcuts, links pasted anywhere, and closed tabs that come back.
use super::*;
use crate::ui::shortcuts;

/// Closed tabs that are remembered.
const CLOSED: usize = 10;

/// Opens the list of shortcuts.
pub fn open_keys(window: &mut Window, cx: &mut App) {
    open_dialog(Dialog::Keys, window, cx);
}

/// The route that brings a closed tab back, its video where it was left.
pub(super) fn where_left(route: Route, at: Option<(&str, f64)>) -> Route {
    match (route, at) {
        (Route::Watch { id, playlist, .. }, Some((video, time))) if video == id && time > 5. => Route::Watch { id, playlist, start: Some(time.floor()) },
        (route, _) => route,
    }
}

/// Something the list of shortcuts waits for.
#[derive(Clone, PartialEq)]
pub(super) enum KeyAsk {
    /// the next key goes to this place of this action
    Press { id: &'static str, slot: usize },
    /// it belongs to another action already
    Taken { id: &'static str, slot: usize, combo: String, owner: &'static str },
}

/// Keys whose job is fixed.
fn fixed_keys() -> [(&'static str, &'static [&'static str]); 6] {
    [
        ("Jump to a tenth of the video", &["0", "…", "9"]),
        ("Hold for 2x speed", &["Space"]),
        ("Switch tabs", &["Ctrl Tab"]),
        ("Interface size", &["Ctrl +", "Ctrl −", "Ctrl 0"]),
        ("Back", &["Alt ←", "Esc"]),
        ("Stats for nerds", &["Shift I"]),
    ]
}

impl AppView {
    /// Remembers a tab that is about to go.
    pub(super) fn keep_closed(&mut self, tab: &Tab, cx: &App) {
        let own = tab.player.as_ref().and_then(|p| {
            let p = p.read(cx);
            p.video.as_ref().map(|v| (v.id.clone(), p.time))
        });
        let at = own.or_else(|| tab.playback.as_ref().map(|(id, _, _, time)| (id.clone(), *time)));
        self.closed.push(where_left(tab.route.clone(), at.as_ref().map(|(id, time)| (id.as_str(), *time))));
        if self.closed.len() > CLOSED {
            self.closed.remove(0);
        }
    }

    pub(super) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // left where it is while no more tabs fit
        if self.tabs.len() >= MAX_TABS {
            toast(cx, tf!("You can have up to {0} tabs open", MAX_TABS));
        } else if let Some(route) = self.closed.pop() {
            self.new_tab(route, true, window, cx);
        }
    }

    /// Opens the YouTube link that was copied somewhere.
    pub(super) fn paste_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        // a link, not a page of text with one in it
        let text = text.trim();
        let link = text.len() < 2000 && !text.contains(char::is_whitespace);
        match link.then(|| route_from_link(text)).flatten() {
            Some(route) => self.go(route, window, cx),
            None if link && crate::links::channel_by_name(text).is_some() => {
                let text = text.to_string();
                window.defer(cx, move |window, cx| {
                    follow_link(&text, window, cx);
                });
            }
            None => toast(cx, t("There is no YouTube link in the clipboard")),
        }
    }

    /// Copies the link of the video that is open, at the second it is at.
    pub(super) fn copy_link_here(&mut self, cx: &mut Context<Self>) {
        let player = player(cx);
        let p = player.read(cx);
        let Some(video) = p.video.as_ref().filter(|v| !v.id.is_empty()) else { return };
        // a live stream has no fixed position to link to
        let at = if video.is_live { String::new() } else { format!("?t={}", p.time.max(0.) as u64) };
        copy_to_clipboard(format!("https://youtu.be/{}{at}", video.id), cx);
    }

    /// Takes the key press the list of shortcuts waits for. False when it waits for none.
    pub(super) fn take_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(KeyAsk::Press { id, slot }) = self.key_ask.clone() else { return false };
        if !matches!(self.dialog, Some(Dialog::Keys)) {
            self.key_ask = None;
            return false;
        }
        let Some(combo) = shortcuts::combo(&ev.keystroke) else { return true };
        self.key_ask = None;
        if combo == "escape" {
        } else if shortcuts::fixed(&combo) {
            toast(cx, tf!("{0} always does the same", shortcuts::pretty(&combo)));
        } else {
            match shortcuts::taken(&combo).filter(|o| o.id != id) {
                Some(owner) => self.key_ask = Some(KeyAsk::Taken { id, slot, combo, owner: owner.name }),
                None => shortcuts::give(id, slot, &combo),
            }
        }
        cx.notify();
        true
    }

    pub(super) fn render_keys(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let s = store::settings_snapshot();
        let key = |k: String, waits: bool| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(28.))
                .min_w(px(28.))
                .px(px(9.))
                .rounded(look::corner(8.))
                .map(|d| if waits { d.bg(p.accent).text_color(p.on_accent) } else { d.bg(look::slab(&p)).text_color(p.text) })
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(k)
        };
        let line = |what: SharedString| div().flex().flex_none().items_center().gap_2().min_h(px(38.)).child(div().flex_1().min_w_0().text_sm().text_color(p.text).child(what));
        let mut list = div().id("keys-list").flex().flex_col().min_h_0().overflow_y_scroll().px_6().pb_5();
        for (heading, actions) in shortcuts::ACTIONS {
            list = list.child(div().flex_none().pt_4().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(t(heading)));
            for a in *actions {
                let keys = shortcuts::keys(a, &s);
                let waits = |slot: usize| self.key_ask == Some(KeyAsk::Press { id: a.id, slot });
                let place = |slot: usize, words: String, cx: &mut Context<Self>| {
                    key(if waits(slot) { t("Press a key").into() } else { words }, waits(slot))
                        .id(SharedString::from(format!("key-{}-{slot}", a.id)))
                        .cursor_pointer()
                        .hover(move |d| d.border_1().border_color(p.accent))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let ask = KeyAsk::Press { id: a.id, slot };
                            this.key_ask = (this.key_ask.as_ref() != Some(&ask)).then_some(ask);
                            // the key is to come here, not to whatever had the focus
                            window.focus(&this.focus, cx);
                            cx.notify();
                        }))
                };
                let mut row = line(t(a.name).to_string().into());
                for (slot, k) in keys.iter().enumerate() {
                    row = row.child(place(slot, shortcuts::pretty(k), cx));
                }
                if keys.len() < shortcuts::SLOTS {
                    row = row.child(place(keys.len(), "+".into(), cx).when(!waits(keys.len()), |d| d.opacity(0.55)));
                }
                list = list.child(row);
                if let Some(KeyAsk::Taken { id, slot, combo, owner }) = self.key_ask.clone().filter(|k| matches!(k, KeyAsk::Taken { id, .. } if *id == a.id)) {
                    list = list.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap_2()
                            .my_1()
                            .p_3()
                            .rounded(look::corner(12.))
                            .bg(look::slab(&p))
                            .child(div().flex_1().min_w_0().text_sm().text_color(p.text).child(tf!("{0} is used for \"{1}\"", shortcuts::pretty(&combo), t(owner))))
                            .child(pill("key-leave", None, "Cancel", cx).on_click(cx.listener(|this, _, _, cx| {
                                this.key_ask = None;
                                cx.notify();
                            })))
                            .child(crate::ui::pill_in(Some((p.accent, p.on_accent)), "key-take", None, "Use it here", cx).on_click(cx.listener(move |this, _, _, cx| {
                                shortcuts::give(id, slot, &combo);
                                this.key_ask = None;
                                cx.notify();
                            }))),
                    );
                }
            }
        }
        list = list.child(div().flex_none().pt_4().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(t("Always the same")));
        for (what, keys) in fixed_keys() {
            list = list.child(line(t(what).to_string().into()).children(keys.iter().map(|k| if *k == "…" { div().text_xs().text_color(p.text3).child("…").into_any_element() } else { key(k.to_string(), false).opacity(0.7).into_any_element() })));
        }
        div()
            .flex()
            .flex_col()
            .max_h(px(640.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .pl_6()
                    .pr_4()
                    .pt_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).text_color(p.text).child(t("Keyboard shortcuts")))
                            .child(div().text_sm().text_color(p.text2).child(t("Click a key to change it"))),
                    )
                    .when(!s.keys.is_empty(), |d| {
                        d.child(pill("keys-reset", Some("rotate-ccw"), "Usual", cx).on_click(cx.listener(|this, _, _, cx| {
                            shortcuts::reset();
                            this.key_ask = None;
                            cx.notify();
                        })))
                    })
                    .child(icon_button("keys-close", "x", cx).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        this.key_ask = None;
                        cx.notify();
                    }))),
            )
            .child(list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_closed_tab_comes_back_where_it_was() {
        let watch = |start| Route::Watch { id: "dQw4w9WgXcQ".into(), playlist: Some("PL1".into()), start };
        let start = |r: Route| match r {
            Route::Watch { start, playlist, .. } => (start, playlist),
            _ => panic!("another page"),
        };
        let list = Some("PL1".to_string());
        assert_eq!(start(where_left(watch(None), Some(("dQw4w9WgXcQ", 61.7)))), (Some(61.), list.clone()));
        // hardly begun, and another video than the page's
        assert_eq!(start(where_left(watch(None), Some(("dQw4w9WgXcQ", 2.)))), (None, list.clone()));
        assert_eq!(start(where_left(watch(Some(30.)), Some(("jNQXAC9IVRw", 61.)))), (Some(30.), list));
        assert!(matches!(where_left(Route::History, Some(("dQw4w9WgXcQ", 61.))), Route::History));
    }

    #[::core::prelude::v1::test]
    fn no_key_is_listed_twice() {
        let mut seen = std::collections::HashSet::new();
        let chosen = shortcuts::actions().flat_map(|a| a.usual.iter().map(|k| (a.name, shortcuts::pretty(k))));
        let fixed = fixed_keys().into_iter().flat_map(|(what, keys)| keys.iter().map(move |k| (what, k.to_string())));
        // held down, the space bar does something else than pressed
        for (what, key) in chosen.chain(fixed.filter(|(_, k)| k != "…" && k != "Space")) {
            assert!(seen.insert(key.clone()), "{key} again, for {what}");
        }
        // and a usual key is never one that cannot be chosen
        for key in shortcuts::actions().flat_map(|a| a.usual) {
            assert!(!shortcuts::fixed(key), "{key}");
        }
    }
}
