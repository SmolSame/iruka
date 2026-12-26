//! The bell in the top bar and the list it opens.
use super::*;
use crate::bell::{self, Bell, Level, Note};

/// Opens the list, wherever the wish for it came from.
pub fn open_bell(cx: &mut App) {
    if let Some(app) = cx.try_global::<AppHandle>().and_then(|h| h.0.upgrade()) {
        app.update(cx, |a, cx| a.show_bell(true, cx));
    }
}

/// Opens the list of channels with the bell of each.
pub fn open_bells(window: &mut Window, cx: &mut App) {
    bell::learn_all(cx);
    open_dialog(Dialog::Bells, window, cx);
}

/// Rows of that list are all this high.
const ROW: f32 = 60.;

impl AppView {
    pub(super) fn render_bells(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let learning = cx.try_global::<Bell>().is_some_and(|b| b.learning);
        let all: Vec<(store::Subscription, Option<Level>)> = store::subscriptions().into_iter().map(|s| { let l = bell::level(&s.channel_id); (s, l) }).collect();
        let wanted = self.dialog_input.read(cx).value().trim().to_lowercase();
        let only = self.bell_only;
        let mut tabs = div().flex().flex_none().flex_wrap().gap_2().px_6().pb_3();
        for level in [None, Some(Level::All), Some(Level::Some), Some(Level::None)] {
            let count = all.iter().filter(|(_, l)| level.is_none() || *l == level).count();
            let on = only == level;
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("bells-{level:?}")))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .h(px(32.))
                    .px_3()
                    .rounded_full()
                    .cursor_pointer()
                    .text_sm()
                    .map(|d| if on { d.bg(p.accent).text_color(p.on_accent) } else { d.bg(look::pane(&p)).text_color(p.text).hover(move |s| s.bg(look::lit(&p))) })
                    .children(level.map(|l| icon(l.icon()).size_4().text_color(if on { p.on_accent } else { p.text })))
                    .child(level.map_or(t("Every channel"), |l| l.label()))
                    .child(div().opacity(0.7).child(count.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.bell_only = level;
                        cx.notify();
                    })),
            );
        }
        let none_at_all = all.is_empty();
        let shown: std::rc::Rc<Vec<_>> = std::rc::Rc::new(all.into_iter().filter(|(s, l)| (only.is_none() || *l == only) && (wanted.is_empty() || s.name.to_lowercase().contains(&wanted))).collect());
        let list = if shown.is_empty() {
            let line = if none_at_all { t("You don't subscribe to any channel yet") } else { t("No channel here") };
            div().flex().items_center().justify_center().h(px(180.)).px_6().text_sm().text_color(p.text2).child(line).into_any_element()
        } else {
            let height = (shown.len() as f32 * ROW).min(400.);
            let rows = shown.clone();
            uniform_list("bells", shown.len(), move |range, _, cx| range.map(|i| bell_row(&rows[i].0, rows[i].1, cx)).collect::<Vec<_>>()).h(px(height)).into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .max_h(px(640.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .pl_6()
                    .pr_4()
                    .pt_4()
                    .child(div().flex_1().text_xl().font_weight(FontWeight::BOLD).text_color(p.text).child(t("Who may notify you")))
                    .when(learning, |d| d.child(div().text_xs().text_color(p.text3).child(t("Asking YouTube…"))))
                    .child(icon_button("bells-close", "x", cx).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .flex_none()
                    .px_6()
                    .pb_4()
                    .text_sm()
                    .text_color(p.text2)
                    .child(if crate::api::web::connected() { t("These are the bells of your YouTube account, so a change here counts on your phone too") } else { t("Iruka looks after these channels itself while it runs, 40 at most") }),
            )
            .child(div().flex_none().mx_6().mb_3().px_3().py_1().rounded(look::corner(12.)).bg(look::well(&p)).child(Input::new(&self.dialog_input).appearance(false).cleanable(true)))
            .child(tabs)
            .child(div().px_3().pb_4().child(list))
            .into_any_element()
    }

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
                    .child(div().text_sm().text_center().text_color(p.text2).child(line))
                    .when(!loading && !failed, |d| {
                        d.child(pill("bell-choose", Some("bell-ring"), "Choose channels", cx).on_click(cx.listener(|this, _, window, cx| {
                            this.show_bell(false, cx);
                            window.defer(cx, open_bells);
                        })))
                    }),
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
                                    .child(div().flex_1())
                                    .child(
                                        icon_button("bell-channels", "bell-ring", cx)
                                            .tooltip(|window, cx| component::tooltip::Tooltip::new(t("Who may notify you")).build(window, cx))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.show_bell(false, cx);
                                                // later: the dialog updates the app again
                                                window.defer(cx, open_bells);
                                            })),
                                    )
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

/// A channel and its three bells, the one that is set lit.
fn bell_row(sub: &store::Subscription, now: Option<Level>, cx: &App) -> AnyElement {
    let p = pal(cx);
    let mut bells = div().flex().flex_none().gap(px(2.)).p(px(3.)).rounded(look::corner(13.)).bg(look::pane(&p));
    for level in bell::LEVELS {
        let on = now == Some(level);
        let (channel, name) = (sub.channel_id.clone(), sub.name.clone());
        bells = bells.child(
            div()
                .id(SharedString::from(format!("bell-{}-{level:?}", sub.channel_id)))
                .flex()
                .items_center()
                .justify_center()
                .w(px(38.))
                .h(px(30.))
                .rounded(look::corner(10.))
                .cursor_pointer()
                .map(|d| if on { d.bg(p.accent) } else { d.hover(move |s| s.bg(look::lit(&p))) })
                .child(icon(level.icon()).size_4().text_color(if on { p.on_accent } else { p.text2 }))
                .tooltip(move |window, cx| component::tooltip::Tooltip::new(level.label()).build(window, cx))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if now != Some(level) {
                        bell::set_level(channel.clone(), name.clone(), level, cx);
                    }
                }),
        );
    }
    div()
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .h(px(ROW))
        .px_3()
        .child(avatar(sub.avatar.as_deref(), px(38.), &sub.name, cx))
        .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.text).child(sub.name.clone()))
        .child(bells)
        .into_any_element()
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
