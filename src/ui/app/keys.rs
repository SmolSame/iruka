//! The list of keyboard shortcuts, links pasted anywhere, and closed tabs that come back.
use super::*;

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

/// What the keys do: a heading, then what they are for and the keys. "…" in front is held down.
fn shortcuts() -> Vec<(&'static str, Vec<(String, &'static [&'static str])>)> {
    let t = |s: &'static str| t(s).to_string();
    let step = store::settings_snapshot().seek_step as i64;
    vec![
        (
            "Video",
            vec![
                (t("Play / pause"), &["Space", "K"]),
                (tf!("{0} seconds back or forward", step), &["←", "→"]),
                (tf!("{0} seconds back or forward", 10), &["J", "L"]),
                (t("Chapters"), &["Ctrl ←", "Ctrl →"]),
                (t("Jump to a tenth of the video"), &["0", "…", "9"]),
                (format!("{} / {}", t("Previous frame"), t("Next frame")), &[",", "."]),
                (t("Playback speed"), &["<", ">"]),
                (tf!("Hold for {0}x speed", 2), &["Space"]),
                (t("Volume"), &["↑", "↓"]),
                (t("Mute"), &["M"]),
                (t("Subtitles on or off"), &["C"]),
                (t("Fullscreen"), &["F"]),
                (t("Theater mode"), &["T"]),
                (t("Miniplayer"), &["I"]),
                (t("Picture-in-picture"), &["P"]),
                (t("Audio only"), &["A"]),
                (t("Aspect ratio"), &["Z"]),
                (t("Screenshot"), &["S"]),
                (t("Copy video URL at current time"), &["Ctrl Shift C"]),
                (t("Repeat between two points"), &["Shift A", "Shift B"]),
                (t("Clear A-B repeat"), &["Shift X"]),
                (t("Next or previous video"), &["Shift N", "Shift P"]),
            ],
        ),
        (
            "Everywhere",
            vec![
                (t("Search or paste a YouTube link"), &["/", "Ctrl L"]),
                (t("Open a copied YouTube link"), &["Ctrl V"]),
                (t("New tab"), &["Ctrl T"]),
                (t("Close tab"), &["Ctrl W"]),
                (t("Reopen closed tab"), &["Ctrl Shift T"]),
                (t("Switch tabs"), &["Ctrl Tab"]),
                (t("Interface size"), &["Ctrl +", "Ctrl −", "Ctrl 0"]),
                (t("Back"), &["Alt ←", "Esc"]),
                (t("Refresh"), &["F5"]),
                (t("Keyboard shortcuts"), &["?"]),
            ],
        ),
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
        match (text.len() < 2000 && !text.contains(char::is_whitespace)).then(|| route_from_link(text)).flatten() {
            Some(route) => self.go(route, window, cx),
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

    pub(super) fn render_keys(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let key = |k: &'static str| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(26.))
                .px(px(9.))
                .rounded(look::corner(8.))
                .bg(look::slab(&p))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(k)
        };
        let mut list = div().id("keys-list").flex().flex_col().min_h_0().overflow_y_scroll().px_6().pb_5();
        for (heading, rows) in shortcuts() {
            list = list.child(div().flex_none().pt_4().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(t(heading)));
            for (what, keys) in rows {
                list = list.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_2()
                        .min_h(px(36.))
                        .child(div().flex_1().min_w_0().text_sm().text_color(p.text).child(what))
                        .children(keys.iter().map(|k| if *k == "…" { div().text_xs().text_color(p.text3).child("…") } else { key(k) })),
                );
            }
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
                    .pl_6()
                    .pr_4()
                    .pt_4()
                    .child(div().flex_1().text_xl().font_weight(FontWeight::BOLD).text_color(p.text).child(t("Keyboard shortcuts")))
                    .child(icon_button("keys-close", "x", cx).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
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
        for (what, keys) in shortcuts().into_iter().flat_map(|s| s.1) {
            for k in keys.iter().filter(|k| **k != "…" && **k != "Space") {
                assert!(seen.insert(*k), "{k} again, for {what}");
            }
        }
    }
}
