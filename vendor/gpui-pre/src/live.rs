//! Painting one place of a drawn frame again, without drawing the whole window (Iruka).
//!
//! A playing film changes one picture 60 times a second, and nothing around it. What is
//! painted within [`Window::paint_live`] can later be exchanged in the frame that is on
//! screen, by [`Window::repaint_live`]. That only ever replaces: when the new paint isn't
//! made of the same kinds of things in the same order, it does nothing and says so, and
//! the caller has the window drawn as usual.
use crate::{ContentMask, Pixels, Window, window::DrawPhase};
use std::{cell::RefCell, mem, ops::Range, rc::Rc};

/// Remembers where something was painted by [`Window::paint_live`].
#[derive(Clone, Default)]
pub struct Live(Rc<RefCell<Option<Spot>>>);

#[derive(Clone)]
struct Spot {
    /// the draw it belongs to; it is worth nothing in the next one
    draw: u64,
    operations: Range<usize>,
    mask: ContentMask<Pixels>,
    opacity: f32,
}

impl Window {
    /// Paints, and keeps the place of it. Only in the paint phase, and only for what goes
    /// into the picture: listeners and the like belong outside of it.
    pub fn paint_live<R>(&mut self, live: &Live, paint: impl FnOnce(&mut Self) -> R) -> R {
        let start = self.next_frame.scene.len();
        let result = paint(self);
        *live.0.borrow_mut() = Some(Spot {
            draw: self.draws,
            operations: start..self.next_frame.scene.len(),
            mask: self.content_mask(),
            opacity: self.element_opacity,
        });
        result
    }

    /// Whether it is part of the frame on screen.
    pub fn is_live(&self, live: &Live) -> bool {
        live.0
            .borrow()
            .as_ref()
            .is_some_and(|spot| spot.draw == self.draws && !spot.operations.is_empty())
    }

    /// Whether the window is going to be drawn anyway.
    pub fn draw_pending(&self) -> bool {
        self.invalidator.is_dirty()
    }

    /// Paints it again in the frame on screen and presents that. False when it can't be
    /// done this way; the window has to be drawn then.
    pub fn repaint_live(&mut self, live: &Live, paint: impl FnOnce(&mut Self)) -> bool {
        if !self.is_live(live) || !self.invalidator.not_drawing() {
            return false;
        }
        let Some(spot) = live.0.borrow().clone() else {
            return false;
        };
        let scene = mem::take(&mut self.next_frame.scene);
        let masks = mem::replace(&mut self.content_mask_stack, vec![spot.mask]);
        let opacity = mem::replace(&mut self.element_opacity, spot.opacity);
        self.invalidator.set_phase(DrawPhase::Paint);
        paint(self);
        self.invalidator.set_phase(DrawPhase::None);
        self.element_opacity = opacity;
        self.content_mask_stack = masks;
        let painted = mem::replace(&mut self.next_frame.scene, scene);
        if !self.rendered_frame.scene.exchange(spot.operations, painted) {
            return false;
        }
        self.needs_present.set(true);
        self.platform_window.schedule_frame();
        self.invalidator.wake_platform();
        true
    }
}
