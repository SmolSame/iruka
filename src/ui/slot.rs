//! The video players live outside the page and app trees (in `app::Shell`) so that
//! video frames only re-render the player itself, never the (cached) views around
//! it. Pages place a `player_slot()` where the video should appear; `SlotFollower`
//! draws the player over that slot in the same frame (it reads the slot bounds
//! during prepaint, after the views that record them).
use gpui_kit::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Default)]
pub struct PlayerSlot(pub Rc<Cell<Option<Bounds<Pixels>>>>);

impl Global for PlayerSlot {}

/// Height of the controls under the film on the watch page.
pub const DOCK: f32 = 90.;

/// Whether the slot on the page has room for the controls under the film.
#[derive(Clone, Default)]
pub struct Docked(pub Rc<Cell<bool>>);

impl Global for Docked {}

/// Where the mini player's video goes (inside the mini player's frame).
#[derive(Clone, Default)]
pub struct MiniSlot(pub Rc<Cell<Option<Bounds<Pixels>>>>);

impl Global for MiniSlot {}

/// The page area: the main player and previews are clipped to it, as they were
/// when they were drawn inside it.
#[derive(Clone, Default)]
pub struct PageClip(pub Rc<Cell<Option<Bounds<Pixels>>>>);

impl Global for PageClip {}

/// Clears the recorded player slot bounds (call on navigation so the old page's
/// slot size is never briefly drawn on the new page).
pub fn clear_slot(cx: &App) {
    if let Some(s) = cx.try_global::<PlayerSlot>() {
        s.0.set(None);
    }
}

/// Placeholder element that records where the player should be drawn.
pub fn player_slot(cx: &App) -> impl IntoElement {
    main_slot(false, cx)
}

/// A player slot whose last `DOCK` pixels are for the controls.
pub fn docked_player_slot(cx: &App) -> impl IntoElement {
    main_slot(true, cx)
}

fn main_slot(dock: bool, cx: &App) -> impl IntoElement {
    let (slot, docked) = (cx.global::<PlayerSlot>().0.clone(), cx.global::<Docked>().0.clone());
    canvas(
        move |b, _, _| {
            slot.set(Some(b));
            docked.set(dock);
        },
        |_, _, _, _| {},
    )
    .size_full()
}

/// Fills its parent and records its bounds in `slot` while it is drawn.
pub fn slot_canvas(slot: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(move |b, _, _| slot.set(Some(b)), |_, _, _, _| {}).size_full()
}

// ───────────────────────── the film changes place ─────────────────────────

/// How the film is shown. When this changes it goes from the one place to the other.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Docked,
    Wide,
    Full,
    Mini,
}

struct Stage {
    video: String,
    place: Place,
    /// where the picture was last drawn, without the controls below it
    film: Bounds<Pixels>,
    at: Instant,
    /// where it set off, and for how long it has been under way
    flight: Option<(Bounds<Pixels>, f32)>,
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
    static UNDER_WAY: Cell<Option<f32>> = const { Cell::new(None) };
    static PAGE: Cell<f32> = const { Cell::new(1.) };
}

/// How far the film is on its way to a new place; None while it is where it belongs.
pub fn under_way() -> Option<f32> {
    UNDER_WAY.get()
}

/// How much of a page coming in is to be seen: its film comes with it.
pub fn page_shows(share: f32) {
    PAGE.set(share);
}

/// Seconds from one place to the next.
const FLIGHT: f32 = 0.46;

impl Stage {
    /// Takes note that `video` belongs at `film` now and says where to draw it.
    fn go(stage: &mut Option<Stage>, video: &str, place: Place, film: Bounds<Pixels>, now: Instant, still: bool) -> (Bounds<Pixels>, Option<f32>) {
        let mut flight = None;
        if let Some(s) = stage.as_ref().filter(|s| s.video == video && !still) {
            let gone = now.duration_since(s.at).as_secs_f32();
            if s.place == place {
                // the first frames lay the new page out: a slow one doesn't make it leap;
                // after that it keeps to the clock, or a slow computer would see it crawl
                flight = s.flight.map(|(from, age)| (from, age + if age < 0.05 { gone.min(1. / 30.) } else { gone }));
            } else if gone < 0.6 {
                flight = Some((s.film, 0.));
            }
        }
        let long = if crate::ui::look::lively() { FLIGHT } else { FLIGHT * 0.6 };
        let flight = flight.filter(|(_, age)| *age < long);
        let (drawn, share) = match flight {
            Some((from, age)) => {
                let share = crate::ui::look::glide(age / long);
                let between = |a: Pixels, b: Pixels| a + (b - a) * share;
                let corner = |a: Point<Pixels>, b: Point<Pixels>| point(between(a.x, b.x), between(a.y, b.y));
                (Bounds::from_corners(corner(from.origin, film.origin), corner(from.bottom_right(), film.bottom_right())), Some(share))
            }
            None => (film, None),
        };
        *stage = Some(Stage { video: video.into(), place, film: drawn, at: now, flight });
        (drawn, share)
    }
}

pub struct SlotFollower {
    slot: Rc<Cell<Option<Bounds<Pixels>>>>,
    child: AnyElement,
    clip: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    /// the film shown here, and whether this is the mini player
    film: Option<(String, bool)>,
}

impl SlotFollower {
    pub fn new(cx: &App, content: impl IntoElement) -> Self {
        Self::with_slot(cx.global::<PlayerSlot>().0.clone(), content)
    }

    /// Follows any slot (e.g. the thumbnail being previewed).
    pub fn with_slot(slot: Rc<Cell<Option<Bounds<Pixels>>>>, content: impl IntoElement) -> Self {
        let child = div().size_full().child(content).into_any_element();
        Self { slot, child, clip: None, film: None }
    }

    /// Draws only inside the bounds `clip` holds (when it holds any).
    pub fn clip(mut self, clip: Rc<Cell<Option<Bounds<Pixels>>>>) -> Self {
        self.clip = Some(clip);
        self
    }

    /// This is the film `video`: it travels here from where it was shown before.
    pub fn film(mut self, video: Option<String>, mini: bool) -> Self {
        self.film = video.map(|v| (v, mini));
        self
    }

    fn mask(&self) -> Option<ContentMask<Pixels>> {
        self.clip.as_ref().and_then(|c| c.get()).map(|bounds| ContentMask { bounds })
    }
}

impl IntoElement for SlotFollower {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for SlotFollower {
    type RequestLayoutState = ();
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.position = Position::Absolute;
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Some(slot) = self.slot.get() else {
            window.request_animation_frame();
            return false;
        };
        let mut slot = slot;
        UNDER_WAY.set(None);
        if let Some((video, mini)) = &self.film {
            let ui = cx.global::<crate::ui::app::UiState>();
            let place = if *mini {
                Place::Mini
            } else if ui.fullscreen || ui.windowed {
                Place::Full
            } else if cx.global::<Docked>().0.get() {
                Place::Docked
            } else {
                Place::Wide
            };
            let below = if place == Place::Docked { px(DOCK) } else { px(0.) };
            slot.size.height -= below;
            let (drawn, share) = STAGE.with(|s| Stage::go(&mut s.borrow_mut(), video, place, slot, Instant::now(), cx.reduce_motion()));
            slot = drawn;
            slot.size.height += below;
            UNDER_WAY.set(share);
            if share.is_some() {
                window.request_animation_frame();
            }
        }
        // The page records the slot during prepaint, so lay out the player
        // against that size in the same frame.
        let mask = self.mask();
        window.with_content_mask(mask, |window| {
            self.child.prepaint_as_root(slot.origin, slot.size.map(AvailableSpace::Definite), window, cx);
        });
        true
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        ready: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *ready {
            let mask = self.mask();
            // it comes in with its page, unless it is on its way from another one
            let shown = match &self.film {
                Some((_, false)) if UNDER_WAY.get().is_none() => PAGE.get(),
                _ => 1.,
            };
            window.with_content_mask(mask, |window| window.with_element_opacity(Some(shown), |window| self.child.paint(window, cx)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(x: f32, w: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(0.)), size(px(w), px(w / 2.)))
    }

    #[::core::prelude::v1::test]
    fn a_film_travels_when_its_place_changes() {
        let (mut stage, start) = (None, Instant::now());
        let later = |ms: u64| start + Duration::from_millis(ms);
        assert_eq!(Stage::go(&mut stage, "a", Place::Docked, at(20., 100.), start, false), (at(20., 100.), None));
        // scrolling and resizing are followed at once
        assert_eq!(Stage::go(&mut stage, "a", Place::Docked, at(30., 100.), later(16), false), (at(30., 100.), None));
        assert_eq!(Stage::go(&mut stage, "a", Place::Wide, at(0., 200.), later(32), false).0, at(30., 100.));
        let mut last = px(100.);
        for i in 3..40 {
            let (drawn, _) = Stage::go(&mut stage, "a", Place::Wide, at(0., 200.), later(i * 16), false);
            assert!(drawn.size.width >= last);
            last = drawn.size.width;
        }
        assert_eq!(Stage::go(&mut stage, "a", Place::Wide, at(0., 200.), later(700), false), (at(0., 200.), None));
    }

    #[::core::prelude::v1::test]
    fn a_slow_computer_sees_it_arrive_in_time() {
        let (mut stage, start) = (None, Instant::now());
        let mut go = |ms: u64, place| Stage::go(&mut stage, "a", place, at(if place == Place::Wide { 0. } else { 20. }, 100.), start + Duration::from_millis(ms), false).1;
        go(0, Place::Docked);
        // five frames a second
        assert!(go(200, Place::Wide).is_some());
        assert!(go(400, Place::Wide).is_some_and(|share| share < 0.5));
        assert_eq!((3..6).filter(|i| go(i * 200, Place::Wide).is_none()).count(), 1);
    }

    #[::core::prelude::v1::test]
    fn another_film_or_no_motion_is_there_at_once() {
        let (mut stage, now) = (None, Instant::now());
        Stage::go(&mut stage, "a", Place::Mini, at(900., 50.), now, false);
        assert_eq!(Stage::go(&mut stage, "b", Place::Docked, at(0., 200.), now, false).1, None);
        assert_eq!(Stage::go(&mut stage, "b", Place::Wide, at(5., 200.), now, true).1, None);
    }
}
