//! The bell in the top bar and the list it opens.
use super::*;
use crate::bell::{self, Bell, Note};

/// Opens the list, wherever the wish for it came from.
pub fn open_bell(cx: &mut App) {
    if let Some(app) = cx.try_global::<AppHandle>().and_then(|h| h.0.upgrade()) {
        app.update(cx, |a, cx| a.show_bell(true, cx));
    }
}

impl AppView {
    pub(super) fn show_bell(&mut self, open: bool, cx: &mut Context<Self>) {
        self.bell_panel = open;
        if open {
            self.dl_panel = false;
            bell::opened(cx);
        }
        cx.notify();
    }

    pub(super) fn render_bell(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !bell::on() {
            return None;
        }
        let p = pal(cx);
        let unseen = cx.try_global::<Bell>().map_or(0, |b| b.unseen);
        let open = self.bell_panel;
        let btn = icon_button("bell", "bell", cx)
            .relative()
            .when(open, |d| d.bg(p.hover))
            .tooltip(|window, cx| component::tooltip::Tooltip::new(t("Notifications")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| this.show_bell(!this.bell_panel, cx)))
            .when(unseen > 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .right(px(0.))
                        .min_w(px(16.))
                        .h(px(16.))
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(p.accent)
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.on_accent)
                        .child(if unseen > 9 { "9+".to_string() } else { unseen.to_string() })
                        .with_animation(SharedString::from(format!("bell-badge-{unseen}")), look::anim(350), |d, t| d.opacity(t)),
                )
            });
        Some(btn.into_any_element())
    }

    pub(super) fn render_bell_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.bell_panel || !bell::on() {
            return None;
        }
        let p = pal(cx);
        let hide_shorts = store::settings_snapshot().hide_shorts;
        let b = cx.try_global::<Bell>()?;
        let (loading, failed) = (b.loading, b.failed);
        let notes: Vec<Note> = b.notes.iter().filter(|n| !(hide_shorts && n.is_short())).cloned().collect();
        let mut list = div().id("bell-list").flex().flex_col().max_h(px(520.)).overflow_y_scroll().py_1().px_1();
        if notes.is_empty() {
            let line = if loading {
                t("Loading…")
            } else if failed {
                t("Could not load your notifications")
            } else if crate::api::web::connected() {
                t("Nothing new yet")
            } else {
                t("Turn on the bell of a channel you subscribe to, and what it brings shows here")
            };
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .px_6()
                    .py_8()
                    .child(icon("bell").size_8().text_color(p.text3))
                    .child(div().text_sm().text_center().text_color(p.text2).child(line)),
            );
        }
        let entity = cx.entity().downgrade();
        list = list.children(notes.into_iter().map(|n| note_row(n, entity.clone(), cx)));
        Some(
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .id("bell-scrim")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.show_bell(false, cx))),
                    )
                    .child(
                        div()
                            .id("bell-panel")
                            .occlude()
                            .absolute()
                            .top(rems(3.625))
                            .right_2()
                            .w(px(440.))
                            .max_w(relative(0.96))
                            .flex()
                            .flex_col()
                            .child(look::ground(look::Kind::Panel, look::corner(20.), cx))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .pl_4()
                                    .pr_2()
                                    .pt_2()
                                    .pb_1()
                                    .border_b_1()
                                    .border_color(p.border)
                                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(t("Notifications")))
                                    .child(icon_button("bell-settings", "settings", cx).on_click(cx.listener(|this, _, window, cx| {
                                        this.show_bell(false, cx);
                                        this.go(Route::Settings, window, cx);
                                    }))),
                            )
                            .child(list)
                            .with_animation("bell-in", look::anim(200), |d, t| d.opacity(t).mt(px((1. - t) * -10.))),
                    ),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}

/// One notification: whose, what and when, with the picture of the video.
fn note_row(n: Note, app: WeakEntity<AppView>, cx: &App) -> impl IntoElement {
    let p = pal(cx);
    let radius = rems(0.5 * thumbnail_corner_scale());
    let opened = n.clone();
    div()
        .id(SharedString::from(format!("note-{}", n.id)))
        .flex()
        .flex_none()
        .items_start()
        .gap_3()
        .pl_1()
        .pr_3()
        .py_2p5()
        .rounded(look::corner(12.))
        .cursor_pointer()
        .hover(move |s| s.bg(p.text.opacity(0.09)))
        // the dot of one that was not opened yet
        .child(div().flex_none().w(px(6.)).h(px(40.)).flex().items_center().child(div().size(px(5.)).rounded_full().when(!n.read, |d| d.bg(p.accent))))
        .child(avatar(n.avatar.as_deref(), px(40.), &n.text, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().text_sm().text_color(if n.read { p.text2 } else { p.text }).line_clamp(3).child(n.text.clone()))
                .child(div().text_xs().text_color(p.text2).child(n.when())),
        )
        .when_some(n.picture.clone(), |d, url| {
            d.child(
                div()
                    .flex_none()
                    .w(px(88.))
                    .h(px(50.))
                    .rounded(radius)
                    .overflow_hidden()
                    .bg(p.chip)
                    .child(img(url).size_full().aspect_ratio(88. / 50.).rounded(radius).object_fit(ObjectFit::Cover)),
            )
        })
        .on_click(move |_, window, cx| {
            let _ = app.update(cx, |a, cx| a.show_bell(false, cx));
            // later: going somewhere updates the app again
            let note = opened.clone();
            window.defer(cx, move |window, cx| bell::follow(&note, window, cx));
        })
}
