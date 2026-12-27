//! Commands in the search box: Ctrl+K, a few letters, Enter.
use super::*;
use crate::ui::pages::settings::{Section, open_at};
use crate::ui::{shortcuts, themes};

/// Rows that are shown at most.
const SHOWN: usize = 9;

pub(super) struct Palette {
    pub(super) hits: Vec<Command>,
    pub(super) sel: usize,
    /// what was in the search box before
    before: String,
}

#[derive(Clone)]
pub(super) struct Command {
    pub(super) icon: &'static str,
    pub(super) label: String,
    /// the heading it is under
    kind: &'static str,
    /// other words it is found by, already plain
    words: String,
    run: Run,
}

#[derive(Clone)]
enum Run {
    /// a keyboard shortcut's action
    Key(&'static str),
    Go(Route),
    Section(Section),
    Theme(String),
    Speed(f64),
    Sleep(u32),
    SleepEnd,
    SleepOff,
    Incognito(bool),
    Room,
    Search(String),
}

/// Lower case without accents, so "ngu" finds "ngủ". One letter stays one letter.
pub(super) fn plain(s: &str) -> String {
    s.chars()
        .map(|c| {
            let c = c.to_lowercase().next().unwrap_or(c);
            match c {
                'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' | 'ä' | 'å' | 'ą' => 'a',
                'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' | 'ë' | 'ę' | 'ə' => 'e',
                'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' | 'î' | 'ï' | 'ı' => 'i',
                'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ' | 'ở' | 'ỡ' | 'ö' | 'ø' => 'o',
                'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' | 'û' | 'ü' => 'u',
                'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
                'đ' => 'd',
                'ç' | 'ć' => 'c',
                'ş' | 'ś' => 's',
                'ğ' => 'g',
                'ł' => 'l',
                'ń' | 'ñ' => 'n',
                'ź' | 'ż' => 'z',
                ',' => '.',
                c => c,
            }
        })
        .collect()
}

/// How well a command answers `q` (plain): 0 is not at all.
fn fits(label: &str, words: &str, q: &str) -> u8 {
    let label = plain(label);
    if label.starts_with(q) {
        return 4;
    }
    if label.split_whitespace().any(|w| w.starts_with(q)) {
        return 3;
    }
    if label.contains(q) {
        return 2;
    }
    let every = |mut parts: std::str::SplitWhitespace| parts.all(|part| label.contains(part) || words.split_whitespace().any(|w| w.starts_with(part)));
    u8::from(every(q.split_whitespace()))
}

fn command(icon: &'static str, name: &str, kind: &'static str, words: &str, run: Run) -> Command {
    let label = t(name).to_string();
    // the English name finds it too
    Command { icon, words: plain(&format!("{name} {words}")), label, kind, run }
}

/// Everything that can be done now. `film`: a video is open; `timer`: it will be put to sleep.
fn all(film: bool, timer: bool, subs: &[store::Subscription]) -> Vec<Command> {
    let key = |icon, id: &'static str, words: &str| command(icon, shortcuts::action(id).map_or(id, |a| a.name), "Commands", words, Run::Key(id));
    let mut out = vec![
        key("pencil", "arrange", "edit move hide sap xep nut giao dien"),
        command("palette", "Make a theme", "Commands", "color colour mau giao dien", Run::Section(Section::Appearance)),
        key("keyboard", "keys", "hotkey phim tat ban phim"),
    ];
    if film {
        out.extend([
            key("headphones", "audio", "sound music nghe nhac"),
            key("captions", "captions", "cc sub phu de"),
            key("camera", "shot", "picture chup hinh anh"),
            key("rectangle-horizontal", "theater", "theatre wide rap"),
            key("maximize", "fullscreen", "full toan man hinh"),
            key("picture-in-picture", "pip", "pip small window cua so nho"),
            key("link", "link", "share chia se"),
            key("skip-forward", "next", "ke tiep"),
            key("skip-back", "previous", "truoc"),
            key("repeat", "ab-a", "loop lap doan"),
            key("repeat", "ab-b", "loop lap doan"),
        ]);
        for speed in [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2., 3.] {
            out.push(Command { icon: "gauge", label: tf!("Speed {0}x", speed), kind: "Playback speed", words: format!("speed {speed}x toc do"), run: Run::Speed(speed) });
        }
    }
    for n in [15, 30, 45, 60, 90] {
        out.push(Command { icon: "moon", label: tf!("Sleep in {0} min", n), kind: "Sleep timer", words: format!("sleep timer {n} hen gio ngu tat"), run: Run::Sleep(n) });
    }
    out.push(command("moon", "Sleep at the end of the video", "Sleep timer", "sleep timer hen gio ngu", Run::SleepEnd));
    if timer {
        out.push(command("moon", "Turn the sleep timer off", "Sleep timer", "sleep timer huy hen gio ngu", Run::SleepOff));
    }
    let hidden = crate::incognito::active();
    out.push(command("eye-off", if hidden { "Turn off Incognito" } else { "Turn on Incognito" }, "Commands", "private an danh", Run::Incognito(!hidden)));
    out.push(command("users", "Watch together", "Commands", "room friends phong xem chung ban", Run::Room));
    out.push(key("plus", "tab", "new"));
    out.push(key("undo-2", "tab-back", "undo"));
    out.push(key("link", "paste", "dan"));
    out.push(key("rotate-cw", "refresh", "reload tai lai"));
    for (icon, name, route) in [
        ("house", "Home", Route::Home),
        ("zap", "Shorts", Route::Shorts(None)),
        ("tv", "Subscriptions", Route::Subscriptions),
        ("history", "History", Route::History),
        ("list-video", "Playlists", Route::Library),
        ("download", "Downloads", Route::Downloads),
        ("settings", "Settings", Route::Settings),
    ] {
        out.push(command(icon, name, "Pages", "open go mo trang", Run::Go(route)));
    }
    for (i, (name, _)) in innertube::EXPLORE.iter().enumerate() {
        out.push(command("compass", name, "Pages", "open explore mo trang kham pha", Run::Go(Route::Explore(i))));
    }
    for (section, name, icon) in crate::ui::pages::settings::SECTIONS {
        out.push(command(icon, name, "Settings", "settings cai dat", Run::Section(*section)));
    }
    let theme = |name: String, id: String| Command { icon: "palette", words: "theme mau giao dien".into(), label: name, kind: "Theme", run: Run::Theme(id) };
    for t2 in store::settings_snapshot().own_themes.iter() {
        out.push(theme(t2.name.clone(), t2.id.clone()));
    }
    for (name, id) in [("Dark", "dark"), ("Light", "light"), ("System", "system")] {
        out.push(theme(t(name).into(), id.into()));
    }
    if crate::ui::caelestia::available() {
        out.push(theme("Caelestia".into(), crate::ui::caelestia::THEME.into()));
    }
    out.extend(themes::THEMES.iter().map(|t2| theme(t(t2.name).into(), t2.id.into())));
    out.extend(subs.iter().map(|s| Command { icon: "circle-user", label: s.name.clone(), kind: "Channels", words: String::new(), run: Run::Go(Route::Channel(s.channel_id.clone())) }));
    out
}

/// The best answers to `typed`, and the search for it on YouTube last.
fn answers(all: Vec<Command>, typed: &str) -> Vec<Command> {
    let q = plain(typed.trim());
    if q.is_empty() {
        return all.into_iter().take(SHOWN).collect();
    }
    let mut found: Vec<(u8, Command)> = all.into_iter().map(|c| (fits(&c.label, &c.words, &q), c)).filter(|(fit, _)| *fit > 0).collect();
    found.sort_by_key(|(fit, _)| std::cmp::Reverse(*fit));
    let mut out: Vec<Command> = found.into_iter().take(SHOWN - 1).map(|(_, c)| c).collect();
    let typed = typed.trim().to_string();
    out.push(Command { icon: "search", label: tf!("Search YouTube for \"{0}\"", typed), kind: "YouTube", words: String::new(), run: Run::Search(typed) });
    out
}

impl AppView {
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return self.close_palette(true, window, cx);
        }
        if cx.global::<UiState>().fullscreen {
            exit_fullscreen(window, cx);
        }
        let before = self.search.read(cx).value().to_string();
        self.palette = Some(Palette { hits: Vec::new(), sel: 0, before });
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        let focus = self.search.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.ask_palette(cx);
    }

    /// Looks up what is in the box now.
    pub(super) fn ask_palette(&mut self, cx: &mut Context<Self>) {
        if self.palette.is_none() {
            return;
        }
        let film = player(cx).read(cx).video.is_some();
        let subs = if crate::incognito::active() { Vec::new() } else { self.sidebar_data().subs };
        let hits = answers(all(film, crate::sleep::timer(cx) != crate::sleep::Timer::Off, &subs), &self.search.read(cx).value());
        if let Some(p) = &mut self.palette {
            (p.hits, p.sel) = (hits, 0);
        }
        cx.notify();
    }

    pub(super) fn close_palette(&mut self, leave: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.palette.take() else { return };
        self.show_suggestions = false;
        if self.search.read(cx).value() != p.before.as_str() {
            self.ignore_search_change = true;
            self.search.update(cx, |s, cx| s.set_value(p.before, window, cx));
        }
        if leave {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub(super) fn step_palette(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(p) = self.palette.as_mut().filter(|p| !p.hits.is_empty()) {
            let n = p.hits.len();
            p.sel = (p.sel + if down { 1 } else { n - 1 }) % n;
            cx.notify();
        }
    }

    /// Does what is chosen, or the row `at`.
    pub(super) fn run_palette(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.palette.as_ref().and_then(|p| p.hits.get(at.unwrap_or(p.sel))).map(|c| c.run.clone()) else { return };
        self.close_palette(true, window, cx);
        match run {
            Run::Key(id) => {
                if let Some(ev) = shortcuts::press(id) {
                    self.act_on_key(&ev, window, cx);
                }
            }
            Run::Go(route) => self.go(route, window, cx),
            Run::Section(section) => {
                open_at(section);
                self.go(Route::Settings, window, cx);
            }
            Run::Theme(id) => {
                store::update_settings(|s| {
                    s.theme = id;
                    s.own_accent = false;
                });
                window.defer(cx, |window, cx| crate::ui::pages::settings::theme_changed(window, cx));
            }
            Run::Speed(v) => player(cx).update(cx, |p, cx| {
                p.set_speed(v);
                p.show_keyboard_feedback(KeyboardFeedback::Speed(p.speed), cx);
                cx.notify();
            }),
            Run::Sleep(n) => {
                crate::sleep::in_minutes(n, cx);
                toast(cx, tf!("Sleep in {0} min", n));
            }
            Run::SleepEnd => {
                crate::sleep::at_the_end(cx);
                toast(cx, t("Sleep at the end of the video"));
            }
            Run::SleepOff => crate::sleep::off(cx),
            Run::Incognito(on) => window.defer(cx, move |_, cx| set_incognito(on, cx)),
            Run::Room => self.show_room(true, cx),
            Run::Search(q) => self.submit_search(q, window, cx),
        }
    }

    /// The rows under the search box.
    pub(super) fn render_palette(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = self.palette.as_ref()?;
        let p = pal(cx);
        let settings = store::settings_snapshot();
        let q = plain(self.search.read(cx).value().trim());
        let mut kind = "";
        let mut list = div().relative().flex().flex_col().px_2().child(look::glider("palette", p.text.opacity(0.1), look::corner(11.)));
        for (i, c) in palette.hits.iter().enumerate() {
            // sorted by how well they fit, headings would jump about
            if q.is_empty() && c.kind != kind {
                kind = c.kind;
                list = list.child(div().px_3().pt_2().pb_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.text2).child(t(c.kind)));
            }
            let on = i == palette.sel;
            let keys = match c.run {
                Run::Key(id) => shortcuts::action(id).and_then(|a| shortcuts::keys(a, &settings).into_iter().next()),
                _ => None,
            };
            let label = c.label.clone();
            // the letters that were typed, in the accent colour
            let at = plain(&label).find(&q).filter(|_| !q.is_empty()).map(|b| plain(&label)[..b].chars().count());
            let label = match at {
                Some(at) => {
                    let place = |n: usize| label.char_indices().nth(n).map_or(label.len(), |(i, _)| i);
                    let range = place(at)..place(at + q.chars().count());
                    let mark = HighlightStyle { color: Some(p.accent), font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() };
                    StyledText::new(label).with_highlights([(range, mark)]).into_any_element()
                }
                None => label.into_any_element(),
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("cmd-{i}")))
                    .relative()
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(rems(2.5))
                    .px_3()
                    .rounded(look::corner(11.))
                    .cursor_pointer()
                    .when(on, |d| d.child(look::glider_mark("palette")))
                    .child(icon(c.icon).size_4().text_color(if on { p.accent } else { p.text2 }))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.text).child(label))
                    .when(!q.is_empty() && !matches!(c.run, Run::Search(_)), |d| d.child(div().flex_none().text_xs().text_color(p.text2).child(t(c.kind))))
                    .when_some(keys, |d, k| {
                        d.child(div().flex_none().px_2().py_0p5().rounded(look::corner(6.)).bg(look::slab(&p)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(p.text2).child(shortcuts::pretty(&k)))
                    })
                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
                        if let Some(p) = this.palette.as_mut().filter(|p| p.sel != i) {
                            p.sel = i;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.run_palette(Some(i), window, cx);
                    })),
            );
        }
        Some(list.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(q: &str) -> Vec<String> {
        answers(all(true, false, &[]), q).into_iter().map(|c| c.label).collect()
    }

    #[::core::prelude::v1::test]
    fn letters_without_accents_find_words_with_them() {
        assert_eq!(plain("Hẹn GIỜ ngủ, Đêm"), "hen gio ngu. dem");
        assert!(fits("Hẹn giờ ngủ 30 phút", "", "ngu 30") > 0 && fits("Hẹn giờ ngủ 30 phút", "", "ngu 45") == 0);
        assert!(fits("Tốc độ 1,5x", "speed 1.5x", &plain("1,5")) > 0);
        assert!(fits("Theater mode", "", "theater") > fits("Default theater", "", "theater"));
        // a letter that is several when lower case doesn't move the marks
        assert_eq!(plain("İx").chars().count(), 2);
    }

    #[::core::prelude::v1::test]
    fn the_best_answer_is_first_and_the_search_last() {
        let hits = labels("theater");
        assert_eq!(hits[0], "Theater mode");
        assert!(hits.last().unwrap().contains("theater") && hits.len() <= SHOWN);
        // nothing fits: still something to do with it
        assert_eq!(labels("qqqq zzz").len(), 1);
        assert_eq!(labels("").len(), SHOWN);
        // other languages' words work as well
        assert!(labels("hen gio").iter().any(|l| l.contains("30")));
    }

    #[::core::prelude::v1::test]
    fn without_a_video_there_is_nothing_to_do_to_one() {
        assert!(!labels("hen gio")[0].starts_with("Turn the"));
        assert!(all(true, true, &[]).iter().any(|c| matches!(c.run, Run::SleepOff)));
        assert!(all(false, false, &[]).iter().all(|c| !matches!(c.run, Run::Speed(_) | Run::Key("captions" | "shot"))));
    }
}
