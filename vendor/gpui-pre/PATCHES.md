# Patches to `gpui-pre`

Copy of [gpui-pre 0.3.12](https://crates.io/crates/gpui-pre) (Zed's `gpui`
crate, Apache-2.0) with fixes in `src/gestures.rs` and `src/elements/img.rs`.

Animated images asked for a new window frame on every vsync while visible, even
when their next frame was 100 ms away. Each of those frames re-rendered the view
around the image, so one animated emoji in a comment thread redrew the whole
watch page 60 times a second. The element now schedules its next repaint for the
current frame's delay, with a 16 ms floor.

`TouchGestureRecognizer` picked a pan's axis from the first `touch_slop` (8px)
of movement and kept it for the whole pan. On a touchscreen the finger often
wobbles sideways as it lands, so a mostly vertical swipe could lock
horizontal and scroll nothing on a vertical page (seen on a laptop
touchscreen under Wayland).

A pan now switches axis when the finger's travel since the touch started is at
least 1.9 times (and at least 24px) further along the other axis, the same
ratio `OngoingScroll` uses to unlock trackpad scrolls. The content then catches
up with the finger's whole travel along the new axis. Test:
`pan_switches_axis_when_finger_turns`.

Right-to-left lines that wrap (`src/text_system/line_layout.rs`): the Windows and
WGPU text backends hand over right-to-left runs in visual order, so wrapping by glyph
position put the end of the text on the first line. When such a line is wider than its
wrap width, `layout_wrapped_line` now wraps it in logical order (UAX #14 break
opportunities, honouring `max_lines`), shapes every line on its own and joins them with
wrap boundaries. Test: `right_to_left_lines_wrap_in_logical_order`.

Liquid glass (`src/scene.rs`, `src/color.rs`, `src/window.rs`): `BorderStyle::Glass` marks a
quad that shows what was painted below it, bent at the edge. `Window::paint_glass` takes a
`Glass` (tint, rim light, bend, width of the bent edge, blur, rainbow), packed into the quad's
border colour and `Background::glass`. Only the WGPU renderer knows the style; elsewhere the
app draws a plain surface. `Window::paint_hollow_shadows` paints shadows without their middle,
so that glass doesn't show its own shadow.
A `Glass` can also be used wherever a background is taken (`From<Glass> for Background`);
`Window::paint_quad` turns it into a glass quad. `Background::film_light` with the module `film_light` is a film's light on the page around it: the
colours go to the renderer's globals each frame, the quad in a cached page stays as it is.
`Background::water` is the page's backdrop: two
colours in pools and three swells, drawn by one quad. `Window::element_place` numbers the
element being painted by its ids, and `Window::with_element_opacity` is public.

Pictures without their pixels (`src/assets.rs`, `src/window.rs`): once painted, an image's
pixels are in the atlas, and `RenderImage::husk` gives the same image without the copy in
memory. If the atlas doesn't have it after all, nothing is drawn, `husks_lost` turns true and
the window is drawn again, so that whoever holds the image can load it again. Test:
`a_husk_keeps_everything_but_the_pixels`.

`draws_glass`/`set_no_glass` (`src/assets.rs`): glass needs a copy of what lies below it, which a
renderer on OpenGL can't make, so the app draws plain surfaces there.
