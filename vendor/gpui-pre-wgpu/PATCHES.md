# Patches to `gpui-pre-wgpu`

Copy of [gpui-pre-wgpu 0.3.12](https://crates.io/crates/gpui-pre-wgpu)
(Zed's `gpui_wgpu` crate, Apache-2.0) with one fix in `src/cosmic_text_system.rs`:
right-to-left lines (Arabic, Hebrew, ...) need visual left-to-right glyph ordering.

- `CosmicTextSystem::layout_line_no_separators`: `cosmic-text` lays out RTL
  paragraphs (`line.rtl == true`) from `start_x = line_width` leftwards, so
  `layout.glyphs` is ordered right-to-left with `glyph.x` decreasing down to `0`.
  GPUI's `LineLayout` wrapper and `paint_line` expect glyphs in visual
  left-to-right order (`position.x` non-decreasing from `0` to `layout.width`).
  Without this, wrapped RTL lines compute negative widths and paint subsequent
  lines to the left of `origin.x`, clipping Arabic and Hebrew titles in card views.
  Iterating `layout.glyphs.iter().rev()` when `line.rtl` is `true` emits the
  glyphs in visual left-to-right order.

## Japanese and Korean CJK fallback

- `CosmicTextSystem::new`: cosmic-text 0.19 chooses the Han fallback face by an
  exact locale match (`"ja"`, `"ko"`), so a system locale with a region such as
  `ja-JP` fell through to Noto Sans CJK SC and kanji were drawn with Simplified
  Chinese glyph shapes. The locale is reduced to `ja` / `ko` before the font
  system is built. Fixed upstream in pop-os/cosmic-text#522 (not yet released).

## Liquid glass

- `WgpuRenderer`: quads with `BorderStyle::Glass` are drawn one at a time. The pass is broken,
  the pixels below the quad are copied (the surface gets `COPY_SRC` when it can), shrunk to a
  quarter when the blur is wider than 3 px, and drawn back by `fs_glass`: bent at the edge,
  tinted, with a rim light, and evened out so that text on it can be read. The textures are
  made with the first piece of glass; a scene without any costs nothing.
- `shaders.wgsl`: `vs_glass`, `fs_glass`, `fs_glass_shrink`, and shadows with a hollow middle.
- Test: `glass_shows_what_lies_below`.
- `shaders.wgsl`: background tag 6 (`film_light`), colours from `GlobalParams::film_light`.
- `shaders.wgsl`: background tag 5 (`water`), one pass of arithmetic over the quad.

## Memory

- `WgpuRenderer::path_strip`: the two textures curves are drawn into are only as high as the
  strip of the window that holds the curves of the frame, not the whole window (41 MB at
  1920x1080 with 4x MSAA), and they go when no curve was drawn for 120 frames.
  `GlobalParams::path_top` and `path_size` say where the strip is.

## Emojis

- `cosmic_text_system.rs`, `ColorEmojiFirst`: letters the font lacks are looked for in Noto
  Color Emoji before DejaVu Sans, which has outline drawings of the older emojis.
