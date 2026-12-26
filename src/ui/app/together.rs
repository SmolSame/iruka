//! The panel of a room to watch together in, and its button in the top bar.
use super::*;
use crate::together::{self, Person, Stage, Together};

impl AppView {
    pub(super) fn room_inputs(window: &mut Window, cx: &mut Context<Self>) -> (Entity<InputState>, Entity<InputState>) {
        let name = store::settings_snapshot().room_name.clone();
        (
            cx.new(|cx| InputState::new(window, cx).placeholder(t("Your name")).default_value(name)),
            cx.new(|cx| InputState::new(window, cx).placeholder("000 000")),
        )
    }

    pub(super) fn show_room(&mut self, open: bool, cx: &mut Context<Self>) {
        self.room_panel = open;
        if open {
            self.dl_panel = false;
            self.bell_panel = false;
        }
        cx.notify();
    }

    /// The room says more every few seconds than there is to see.
    pub(super) fn room_changed(&mut self, cx: &mut Context<Self>) {
        let seen = cx.try_global::<Together>().map(|r| (r.stage, r.room.people.len(), r.waiting.len(), r.lost, r.away, r.room.everyone, r.room.leader));
        if seen != self.room_seen {
            self.room_seen = seen;
            cx.notify();
        }
    }

    fn keep_room_name(&self, cx: &App) {
        let name = self.room_name.read(cx).value().trim().to_string();
        if store::settings_snapshot().room_name != name {
            store::update_settings(|s| s.room_name = name);
        }
    }

    pub(super) fn enter_room(&mut self, cx: &mut Context<Self>) {
        match together::code_of(&self.room_code.read(cx).value()) {
            Some(code) => {
                self.keep_room_name(cx);
                together::enter(code, cx);
            }
            None => toast(cx, t("A code has 6 digits")),
        }
        cx.notify();
    }

    pub(super) fn render_room_button(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let empty = Together::default();
        let room = cx.try_global::<Together>().unwrap_or(&empty);
        let (inside, knocks) = (room.stage != Stage::Out, room.waiting.len());
        icon_button("room", "users", cx)
            .relative()
            .when(self.room_panel, |d| d.bg(p.hover))
            .tooltip(|window, cx| component::tooltip::Tooltip::new(t("Watch together")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| this.show_room(!this.room_panel, cx)))
            .when(inside, |d| {
                // someone at the door shows bigger than the room itself
                let size = if knocks > 0 { 10. } else { 6. };
                d.child(div().absolute().top(px(5.)).right(px(5.)).size(px(size)).rounded_full().bg(p.accent))
            })
            .into_any_element()
    }

    pub(super) fn render_room_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.room_panel {
            return None;
        }
        let p = pal(cx);
        let stage = cx.try_global::<Together>().map_or(Stage::Out, |r| r.stage);
        let body = match stage {
            Stage::Out => self.render_no_room(cx),
            Stage::Opening => waits(t("Opening a room…"), cx),
            Stage::Knocking => waits(t("Waiting for the host to let you in…"), cx),
            Stage::In => self.render_in_room(cx),
        };
        Some(
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .id("room-scrim")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.show_room(false, cx))),
                    )
                    .child(
                        div()
                            .id("room-panel")
                            .occlude()
                            .absolute()
                            .top(rems(3.625))
                            .right_2()
                            .w(px(360.))
                            .max_w(relative(0.96))
                            .flex()
                            .flex_col()
                            .child(look::ground(look::Kind::Panel, look::corner(20.), cx))
                            .child(
                                div()
                                    .px_4()
                                    .py_3()
                                    .border_b_1()
                                    .border_color(p.border)
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(t("Watch together")),
                            )
                            .child(div().flex().flex_col().gap_3().p_4().child(body))
                            .with_animation("room-in", look::anim(200), |d, t| d.opacity(t).mt(px((1. - t) * -10.))),
                    ),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }

    fn render_no_room(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let field = || div().px_3().py_1().rounded(look::corner(12.)).border_1().border_color(p.border).bg(look::well(&p));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_sm().text_color(p.text2).child(t("Everybody plays the video on their own computer. Iruka keeps them at the same second")))
            .child(field().child(Input::new(&self.room_name).appearance(false)))
            .child(wide(pill_in(Some((p.accent, p.on_accent)), "room-open", Some("users"), t("Open a room"), cx)).on_click(cx.listener(|this, _, _, cx| {
                this.keep_room_name(cx);
                together::open(cx);
                cx.notify();
            })))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(field().flex_1().child(Input::new(&self.room_code).appearance(false)))
                    .child(pill("room-enter", None, t("Join"), cx).on_click(cx.listener(|this, _, _, cx| this.enter_room(cx)))),
            )
            .child(div().text_xs().text_color(p.text3).child(t("People in a room connect to each other directly and can see each other's IP address, so share the code only with friends")))
            .into_any_element()
    }

    fn render_in_room(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal(cx);
        let empty = Together::default();
        let room = cx.try_global::<Together>().unwrap_or(&empty);
        let (hosting, lost, away, everyone, leader) = (room.hosting(), room.lost, room.away, room.room.everyone, room.room.leader);
        let code = room.code.clone();
        let people: Vec<(Person, bool)> = room.room.people.iter().map(|p| (p.clone(), room.is_me(p.id))).collect();
        let waiting = room.waiting.clone();
        let copied = code.clone();
        let line = |text: &'static str| div().text_sm().text_color(p.text2).child(t(text));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .id("room-code")
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .py_3()
                    .rounded(look::corner(14.))
                    .bg(look::well(&p))
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.text.opacity(0.09)))
                    .tooltip(|window, cx| component::tooltip::Tooltip::new(t("Copy")).build(window, cx))
                    .child(div().text_size(px(30.)).font_weight(FontWeight::BOLD).text_color(p.text).child(together::spaced(&code)))
                    .child(icon("copy").size_4().text_color(p.text2))
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                        toast(cx, t("Code copied"));
                    }),
            )
            .when(lost, |d| d.child(line("Lost the room, looking for it…")))
            .when(away, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(line("You are watching something else").flex_1().min_w_0())
                        .child(pill("room-back", None, t("Back to the room"), cx).flex_none().on_click(|_, _, cx| together::come_back(cx))),
                )
            })
            .children(waiting.into_iter().map(|w| {
                let id = w.id;
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.text).child(tf!("{0} wants to watch with you", w.name)))
                    .child(pill_in(Some((p.accent, p.on_accent)), ("room-admit", id), None, t("Let in"), cx).on_click(move |_, _, cx| together::admit(id, cx)))
                    .child(icon_button(("room-refuse", id), "x", cx).on_click(move |_, _, cx| together::refuse(id, cx)))
            }))
            .child(div().flex().flex_col().children(people.into_iter().map(|(who, me)| {
                let id = who.id;
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(36.))
                    .child(avatar(None, px(26.), &who.name, cx))
                    .child(div().min_w_0().truncate().text_sm().text_color(p.text).child(who.name))
                    .child(div().flex_1().text_xs().text_color(p.text3).when(me, |d| d.child(t("you"))).when(!me && id == 0, |d| d.child(t("host"))))
                    // whose player the others keep to
                    .when(id == leader, |d| d.child(icon("play").size_4().text_color(p.accent)))
                    .when(hosting && !me, |d| {
                        d.child(
                            icon_button(("room-out", id), "x", cx)
                                .tooltip(|window, cx| component::tooltip::Tooltip::new(t("Remove from the room")).build(window, cx))
                                .on_click(move |_, _, cx| together::refuse(id, cx)),
                        )
                    })
            })))
            .when(hosting, |d| {
                d.child(
                    div()
                        .id("room-everyone")
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .cursor_pointer()
                        .child(div().flex_1().min_w_0().text_sm().text_color(p.text).child(t("Everybody may pause, seek and change the video")))
                        .child(div().flex_none().w(px(40.)).h(px(22.)).child(look::toggle("room-everyone", everyone, cx)))
                        .on_click(move |_, _, cx| together::set_everyone(!everyone, cx)),
                )
            })
            .when(!hosting && !everyone, |d| d.child(line("Only the host moves the film in this room")))
            .child(wide(pill("room-leave", None, t(if hosting { "Close the room" } else { "Leave the room" }), cx)).on_click(|_, _, cx| together::leave(cx)))
            .into_any_element()
    }
}

fn wide(d: Stateful<Div>) -> Stateful<Div> {
    d.w_full().justify_center()
}

fn waits(text: &'static str, cx: &App) -> AnyElement {
    let p = pal(cx);
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().py_4().text_sm().text_center().text_color(p.text2).child(text))
        .child(wide(pill("room-stop", None, t("Cancel"), cx)).on_click(|_, _, cx| together::leave(cx)))
        .into_any_element()
}
