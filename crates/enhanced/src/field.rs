//! A lightweight single-line shaped text field stored as a transparent 4-bit coverage mask.
use crate::{
    Editor, Glyph, ShapingFont,
    glyphs::{GlyphCache, GlyphError, raster_glyph},
    shape_paragraph,
};
use alloc::{string::String, sync::Arc, vec::Vec};
use liuli_core::{
    bitmap::OwnedBitmap,
    capacity::BuildError,
    geometry::{Point, Rect, Rgb565},
    input::{PointerEvent, PointerPhase, TextInput},
    paint::WidgetCanvas,
    time::{InstantMs, NextWakeup},
    view::{Key, LayoutContext, LayoutDir, TextGamma},
};
use liuli_text::a4_pixel;
use unicode_segmentation::UnicodeSegmentation;

const BLINK_PERIOD_MS: u64 = 530;
const GLYPH_CACHE_BYTES: usize = 16_384;

#[derive(Clone, Copy)]
pub struct FieldStyle {
    pub width: u16,
    pub height: u16,
    pub px: u16,
    pub foreground: Rgb565,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    Size,
    TextBudget,
    Glyph(GlyphError),
    NoFonts,
    Multiline,
}

struct ShapedLine {
    text: String,
    px: u16,
    glyphs: Vec<(usize, Glyph, i32)>,
    clusters: Vec<usize>,
    carets: Vec<(usize, i32)>,
}

pub struct TextField<'a> {
    fonts: Vec<ShapingFont<'a>>,
    editor: Editor,
    style: FieldStyle,
    start_edge: LayoutDir,
    gamma: TextGamma,
    max_bytes: usize,
    image: Arc<OwnedBitmap>,
    revision: u16,
    cache: GlyphCache,
    shaped: Option<ShapedLine>,
    mask_scratch: Vec<u8>,
    caret_x: i32,
    scroll: i32,
    focused: bool,
    cursor_visible: bool,
    next_blink_ms: Option<InstantMs>,
}

impl<'a> TextField<'a> {
    pub fn new(
        text: String,
        fonts: Vec<ShapingFont<'a>>,
        style: FieldStyle,
        max_bytes: usize,
    ) -> Result<Self, FieldError> {
        if fonts.is_empty() {
            return Err(FieldError::NoFonts);
        }
        if text.len() > max_bytes {
            return Err(FieldError::TextBudget);
        }
        if text.contains(['\r', '\n']) {
            return Err(FieldError::Multiline);
        }
        let editor = Editor::new(text);
        let gamma = TextGamma::Linear;
        let mut cache = GlyphCache::new(GLYPH_CACHE_BYTES);
        let mut shaped = None;
        let mut mask_scratch = Vec::new();
        let (caret_x, scroll) = render_mask_scratch(
            &editor,
            &fonts,
            style,
            LayoutDir::Ltr,
            &mut cache,
            &mut shaped,
            &mut mask_scratch,
        )?;
        let image = Arc::new(
            OwnedBitmap::new_mask_a4(
                style.width,
                style.height,
                style.foreground,
                gamma == TextGamma::Perceptual,
                mask_scratch.clone().into_boxed_slice(),
            )
            .ok_or(FieldError::Size)?,
        );
        Ok(Self {
            fonts,
            editor,
            style,
            start_edge: LayoutDir::Ltr,
            gamma,
            max_bytes,
            image,
            revision: 0,
            cache,
            shaped,
            mask_scratch,
            caret_x,
            scroll,
            focused: true,
            cursor_visible: true,
            next_blink_ms: None,
        })
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn revision(&self) -> u16 {
        self.revision
    }

    /// Borrow the visual revision for a view that subscribes to this field.
    pub fn revision_ref(&self) -> &u16 {
        &self.revision
    }

    pub fn gamma(&self) -> TextGamma {
        self.gamma
    }

    pub fn cache_hits(&self) -> u64 {
        self.cache.hits()
    }

    pub fn image(&self) -> &OwnedBitmap {
        &self.image
    }

    pub fn style(&self) -> FieldStyle {
        self.style
    }

    #[inline]
    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// Updates focus and resets the caret blink phase (`BLINK_PERIOD_MS`). Returns `true` if visibility changed.
    pub fn set_focused(&mut self, focused: bool, now: InstantMs) -> bool {
        let was_visible = self.cursor_visible;
        self.focused = focused;
        self.cursor_visible = focused;
        self.next_blink_ms = focused.then(|| InstantMs(now.0.saturating_add(BLINK_PERIOD_MS)));
        was_visible != self.cursor_visible
    }

    /// Advances caret blinking without re-rasterizing glyphs. Returns `true` if caret visibility flipped.
    pub fn tick_blink(&mut self, now: InstantMs) -> bool {
        if !self.focused {
            return false;
        }
        let Some(next) = self.next_blink_ms else {
            let initial = if now.0 < BLINK_PERIOD_MS {
                InstantMs(BLINK_PERIOD_MS)
            } else {
                InstantMs(now.0.saturating_add(BLINK_PERIOD_MS))
            };
            self.next_blink_ms = Some(initial);
            return false;
        };
        if now < next {
            return false;
        }
        let elapsed = now.0.saturating_sub(next.0);
        let steps = elapsed / BLINK_PERIOD_MS + 1;
        self.next_blink_ms = Some(InstantMs(
            next.0.saturating_add(steps.saturating_mul(BLINK_PERIOD_MS)),
        ));
        let changed = steps % 2 == 1;
        if changed {
            self.cursor_visible = !self.cursor_visible;
        }
        changed
    }

    pub fn next_blink_wakeup(&self, now: InstantMs) -> NextWakeup {
        if !self.focused {
            NextWakeup::OnEvent
        } else if let Some(next) = self.next_blink_ms {
            if now >= next {
                NextWakeup::Now
            } else {
                NextWakeup::At(next)
            }
        } else {
            let initial = if now.0 < BLINK_PERIOD_MS {
                InstantMs(BLINK_PERIOD_MS)
            } else {
                InstantMs(now.0.saturating_add(BLINK_PERIOD_MS))
            };
            NextWakeup::At(initial)
        }
    }

    /// Canonical horizontal padding (px) matching standard padded `paint_at` callers.
    pub const DEFAULT_PAD_X: i32 = 8;

    pub fn set_size(&mut self, width: u16, height: u16) -> Result<bool, FieldError> {
        self.set_viewport(width.max(1), height.max(1), self.start_edge)
    }

    /// Synchronize the shaped bitmap dimensions from `layout.current_rect(key)` in `App::resolve_layout`.
    pub fn sync_layout(
        &mut self,
        layout: &LayoutContext<'_>,
        key: Key,
    ) -> Result<bool, FieldError> {
        let Some(rect) = layout.current_rect(key) else {
            return Ok(false);
        };
        if rect.w == 0 || rect.h == 0 {
            return Ok(false);
        }
        let w = rect.w.min(u32::from(u16::MAX)) as u16;
        let h = rect.h.min(u32::from(u16::MAX)) as u16;
        self.set_size(w, h)
    }

    /// Align a fitting line to the leading physical edge of its surrounding layout.
    /// The Unicode bidirectional algorithm still determines the order within the line.
    /// Longer lines scroll to keep the visual caret visible in either direction.
    pub fn set_start_edge(&mut self, direction: LayoutDir) -> Result<bool, FieldError> {
        self.set_viewport(self.style.width, self.style.height, direction)
    }

    fn set_viewport(&mut self, w: u16, h: u16, direction: LayoutDir) -> Result<bool, FieldError> {
        if self.style.width == w && self.style.height == h && self.start_edge == direction {
            return Ok(false);
        }
        let next_style = FieldStyle {
            width: w,
            height: h,
            ..self.style
        };
        let (caret_x, scroll) = render_mask_scratch(
            &self.editor,
            &self.fonts,
            next_style,
            direction,
            &mut self.cache,
            &mut self.shaped,
            &mut self.mask_scratch,
        )?;
        self.commit_scratch(next_style, self.gamma)?;
        self.style = next_style;
        self.start_edge = direction;
        self.caret_x = caret_x;
        self.scroll = scroll;
        self.revision = self.revision.wrapping_add(1);
        Ok(true)
    }

    fn commit_scratch(&mut self, style: FieldStyle, gamma: TextGamma) -> Result<(), FieldError> {
        let perceptual = gamma == TextGamma::Perceptual;
        if let Some(bmp) = Arc::get_mut(&mut self.image)
            && bmp.width() == style.width
            && bmp.height() == style.height
            && let Some(dst) = bmp.mask_a4_mut()
            && dst.len() == self.mask_scratch.len()
        {
            dst.copy_from_slice(&self.mask_scratch);
            bmp.set_mask_style(style.foreground, perceptual);
        } else {
            self.image = Arc::new(
                OwnedBitmap::new_mask_a4(
                    style.width,
                    style.height,
                    style.foreground,
                    perceptual,
                    self.mask_scratch.clone().into_boxed_slice(),
                )
                .ok_or(FieldError::Size)?,
            );
        }
        Ok(())
    }

    pub fn set_gamma(&mut self, gamma: TextGamma) -> Result<(), FieldError> {
        if self.gamma == gamma {
            return Ok(());
        }
        if let Some(bmp) = Arc::get_mut(&mut self.image) {
            bmp.set_mask_style(self.style.foreground, gamma == TextGamma::Perceptual);
        } else {
            self.commit_scratch(self.style, gamma)?;
        }
        self.gamma = gamma;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Updates foreground tint in O(1) without re-rasterizing any glyph coverage.
    pub fn set_foreground(&mut self, foreground: Rgb565) {
        if self.style.foreground == foreground {
            return;
        }
        self.style.foreground = foreground;
        if let Some(bmp) = Arc::get_mut(&mut self.image) {
            bmp.set_mask_style(foreground, self.gamma == TextGamma::Perceptual);
        } else {
            let _ = self.commit_scratch(self.style, self.gamma);
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// Place the caret from a pointer event using explicit horizontal padding `pad_x`.
    pub fn place_caret_from_pointer(&mut self, event: PointerEvent, pad_x: i32) -> bool {
        if event.phase != PointerPhase::Down {
            return false;
        }
        self.place_caret_at_x(event.local.x.saturating_sub(pad_x))
    }

    /// Place the caret from a pointer event using [`Self::DEFAULT_PAD_X`].
    #[inline]
    pub fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.place_caret_from_pointer(event, Self::DEFAULT_PAD_X)
    }

    /// Hit the visible shaped line, then dismiss any preedit. Hits inside preedit
    /// resolve to its insertion point in the committed text.
    pub fn place_caret_at_x(&mut self, local_x: i32) -> bool {
        let Some(shaped) = &self.shaped else {
            return false;
        };
        let target_x = local_x.saturating_add(self.scroll);
        let Some((index, &(offset, x))) = shaped
            .carets
            .iter()
            .enumerate()
            .min_by_key(|(_, (_, x))| i64::from(*x).abs_diff(i64::from(target_x)))
        else {
            return false;
        };

        let (offset, index) = if let Some(preedit) = self.editor.preedit() {
            committed_caret(&self.editor, &shaped.carets, index, preedit.len())
        } else {
            if self.editor.cursor() == offset && self.caret_x == x {
                self.editor.set_visual_cursor(offset, index);
                return false;
            }
            (offset, index)
        };
        let mut next = self.editor.clone();
        if !next.set_visual_cursor(offset, index) {
            return false;
        }
        let Ok((caret_x, scroll)) = render_mask_scratch(
            &next,
            &self.fonts,
            self.style,
            self.start_edge,
            &mut self.cache,
            &mut self.shaped,
            &mut self.mask_scratch,
        ) else {
            return false;
        };
        if self.commit_scratch(self.style, self.gamma).is_err() {
            return false;
        }
        self.editor = next;
        self.caret_x = caret_x;
        self.scroll = scroll;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn paint(&self, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
        self.paint_with(canvas, self.style.foreground, self.cursor_visible)
    }

    pub fn paint_with(
        &self,
        canvas: &mut WidgetCanvas<'_>,
        foreground: Rgb565,
        show_caret: bool,
    ) -> Result<(), BuildError> {
        self.paint_at(canvas, Point::new(0, 0), foreground, show_caret)
    }

    /// Draw the shaped field and caret at the same padded origin used for hit testing.
    pub fn paint_at(
        &self,
        canvas: &mut WidgetCanvas<'_>,
        origin: Point,
        foreground: Rgb565,
        show_caret: bool,
    ) -> Result<(), BuildError> {
        canvas.surface(
            Rect::new(
                origin.x,
                origin.y,
                self.style.width.into(),
                self.style.height.into(),
            ),
            self.image.clone(),
            0,
            15,
        )?;
        if show_caret {
            let max_x = i32::from(self.style.width).saturating_sub(1).max(0);
            let col = (self.caret_x - self.scroll).clamp(0, max_x);
            let ch = u32::from(self.style.height);
            canvas.fill(
                Rect::new(origin.x.saturating_add(col), origin.y, 1, ch),
                foreground,
            )?;
        }
        Ok(())
    }

    pub fn apply(&mut self, input: TextInput<'_>) -> Result<(), FieldError> {
        // IME hosts may resend the current preedit, or cancel an already completed edit.
        let same_preedit = match input {
            TextInput::Compose(text) => self.editor.preedit() == Some(text),
            TextInput::Cancel => self.editor.preedit().is_none(),
            _ => false,
        };
        if same_preedit {
            if self.focused && !self.cursor_visible {
                self.cursor_visible = true;
                self.revision = self.revision.wrapping_add(1);
            }
            return Ok(());
        }
        let mut next = self.editor.clone();
        match input {
            TextInput::Compose(s) | TextInput::Commit(s) => {
                if s.contains(['\r', '\n']) {
                    return Err(FieldError::Multiline);
                }
                if next.text().len().saturating_add(s.len()) > self.max_bytes {
                    return Err(FieldError::TextBudget);
                }
                if matches!(input, TextInput::Compose(_)) {
                    next.compose(s);
                } else {
                    next.commit(s);
                }
            }
            TextInput::Cancel => next.cancel(),
            TextInput::Backspace => next.backspace(),
            TextInput::Left => next.move_visual(false),
            TextInput::Right => next.move_visual(true),
        }
        let (caret_x, scroll) = render_mask_scratch(
            &next,
            &self.fonts,
            self.style,
            self.start_edge,
            &mut self.cache,
            &mut self.shaped,
            &mut self.mask_scratch,
        )?;
        self.commit_scratch(self.style, self.gamma)?;
        self.editor = next;
        self.caret_x = caret_x;
        self.scroll = scroll;
        if self.focused {
            self.cursor_visible = true;
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
}

#[inline]
fn set_mask_nibble_max(mask: &mut [u8], idx: usize, a: u8) {
    let a = a.min(15);
    let slot = &mut mask[idx >> 1];
    if (idx & 1) == 0 {
        let cur = *slot & 0x0F;
        if a > cur {
            *slot = (*slot & 0xF0) | a;
        }
    } else {
        let cur = (*slot >> 4) & 0x0F;
        if a > cur {
            *slot = (*slot & 0x0F) | (a << 4);
        }
    }
}

// Removing the preedit collapses its byte range. At a bidirectional run edge
// the same committed byte can have two positions; preserve the adjacent visual grapheme.
fn committed_caret(
    editor: &Editor,
    visible: &[(usize, i32)],
    hit: usize,
    preedit_len: usize,
) -> (usize, usize) {
    let map = |pos: usize| pos - pos.saturating_sub(editor.cursor()).min(preedit_len);
    let mapped = map(visible[hit].0);
    let stops = crate::visual_carets(editor.text());
    // Removing composition can join graphemes, e.g. a previously split regional-indicator pair.
    let offset = stops
        .iter()
        .copied()
        .filter(|&pos| pos >= mapped)
        .min()
        .unwrap_or(editor.text().len());
    let left = visible[..hit]
        .iter()
        .rev()
        .map(|&(pos, _)| map(pos))
        .find(|&pos| pos != mapped);
    let right = visible[hit + 1..]
        .iter()
        .map(|&(pos, _)| map(pos))
        .find(|&pos| pos != mapped);
    let index = stops
        .iter()
        .enumerate()
        .filter(|&(_, &pos)| pos == offset)
        .min_by_key(|&(i, _)| {
            let prev = i.checked_sub(1).and_then(|j| stops.get(j)).copied();
            let next = stops.get(i + 1).copied();
            (
                u8::from(left != prev) + u8::from(right != next),
                Some(i) != editor.visual_stop(),
            )
        })
        .map_or(0, |(i, _)| i);
    (offset, index)
}

fn shaped_carets(
    text: &str,
    glyphs: &[(usize, Glyph, i32)],
    clusters: &[usize],
) -> Vec<(usize, i32)> {
    // Shaping may merge several graphemes into a ligature or omit bidi formatting controls.
    let mut widths: Vec<_> = text
        .grapheme_indices(true)
        .map(|(offset, g)| {
            let bidi_control = matches!(
                g.chars().next(),
                Some(
                    '\u{061c}'
                    | '\u{200e}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}',
                )
            );
            (offset, !bidi_control, 0i32)
        })
        .collect();
    for group in glyphs.chunk_by(|a, b| a.1.cluster == b.1.cluster) {
        let start = group[0].1.cluster;
        let end = clusters[clusters.partition_point(|&c| c <= start)];
        // A grapheme can span several shaping clusters, as in Devanagari conjuncts.
        let lo = widths
            .partition_point(|&(offset, _, _)| offset <= start)
            .saturating_sub(1);
        let hi = widths.partition_point(|&(offset, _, _)| offset < end);
        let slice = &mut widths[lo..hi];
        let count = slice.iter().filter(|(_, advances, _)| *advances).count() as i64;
        let advance = group
            .iter()
            .fold(0i32, |sum, (_, g, _)| sum.saturating_add(g.advance));
        if count > 0 {
            for (i, (_, _, width)) in slice
                .iter_mut()
                .filter(|(_, advances, _)| *advances)
                .enumerate()
            {
                let i = i as i64;
                let share =
                    ((i + 1) * i64::from(advance) / count - i * i64::from(advance) / count) as i32;
                *width = width.saturating_add(share);
            }
        }
    }
    let mut x = 0i32;
    let mut stops = Vec::new();
    crate::text::visit_visual_carets(text, |pos, crossed| {
        if let Some(i) = crossed {
            x = x.saturating_add(widths[i].2);
        }
        stops.push((pos, x));
    });
    stops
}

fn render_mask_scratch(
    editor: &Editor,
    fonts: &[ShapingFont<'_>],
    style: FieldStyle,
    direction: LayoutDir,
    cache: &mut GlyphCache,
    shaped_cache: &mut Option<ShapedLine>,
    mask: &mut Vec<u8>,
) -> Result<(i32, i32), FieldError> {
    let (w, h) = (usize::from(style.width), usize::from(style.height));
    if w == 0
        || h == 0
        || style.px == 0
        || w.checked_mul(h).is_none_or(|pixels| pixels > 1024 * 1024)
    {
        return Err(FieldError::Size);
    }
    let pre_start = editor.cursor();
    let composition = editor.preedit().unwrap_or("");
    let pre_end = pre_start + composition.len();

    let mut text = String::from(editor.text());
    text.insert_str(pre_start, composition);
    let cursor = pre_end;

    let reuse = shaped_cache
        .as_ref()
        .is_some_and(|c| c.px == style.px && c.text == text);
    let next_shaped = if reuse {
        None
    } else {
        let mut glyphs: Vec<(usize, Glyph, i32)> = Vec::new();
        let mut pen = 0i32;
        shape_paragraph(&text, fonts, i32::from(style.px), |f, g| {
            let x = pen;
            pen = pen.saturating_add(g.advance);
            glyphs.push((f, g, x));
        });
        let mut clusters: Vec<_> = glyphs.iter().map(|(_, g, _)| g.cluster).collect();
        clusters.push(text.len());
        clusters.sort_unstable();
        clusters.dedup();
        let carets = shaped_carets(&text, &glyphs, &clusters);
        Some(ShapedLine {
            text,
            px: style.px,
            glyphs,
            clusters,
            carets,
        })
    };
    let shaped = next_shaped
        .as_ref()
        .or(shaped_cache.as_ref())
        .expect("shaped cache initialized");
    let caret = editor
        .visual_stop()
        .and_then(|i| shaped.carets.get(i))
        .filter(|&&(offset, _)| offset == cursor)
        .or_else(|| {
            shaped
                .carets
                .iter()
                .filter(|&&(offset, _)| offset >= cursor)
                .min_by_key(|&&(offset, _)| offset)
        })
        .map_or(0, |&(_, x)| x);
    // A signed viewport origin maps glyphs, underline and caret to local pixels.
    // Hit-testing applies the inverse. Reserve the same trailing pixel for the caret
    // on short aligned text and when scrolling a longer line.
    let last_visible = (w as i32 - 2).max(0);
    let line_end = shaped.carets.last().map_or(0, |&(_, x)| x);
    let scroll = if direction == LayoutDir::Rtl && line_end <= last_visible {
        line_end - last_visible
    } else {
        (caret - last_visible).max(0)
    };
    let byte_len = (w * h).div_ceil(2);
    let mut next_mask = alloc::vec![0u8; byte_len];
    let baseline = (i32::from(style.height) + i32::from(style.px)) / 2 - 2;
    // A preedit mark or ligature may share its first shaped cluster with committed text.
    let first_pre_cluster = shaped.clusters.partition_point(|&start| start <= pre_start);
    let underline_start = shaped.clusters[first_pre_cluster.saturating_sub(1)];
    let underline_y = (baseline + 2).clamp(0, h as i32 - 1) as usize;

    for &(f, ref g, x) in &shaped.glyphs {
        if !composition.is_empty() && (underline_start..pre_end).contains(&g.cluster) {
            let left = x.saturating_sub(scroll).clamp(0, w as i32);
            let right = x
                .saturating_add(g.advance)
                .saturating_sub(scroll)
                .clamp(0, w as i32);
            for px in left..right {
                set_mask_nibble_max(&mut next_mask, underline_y * w + px as usize, 15);
            }
        }
        let gx_base = x.saturating_add(g.x_offset).saturating_sub(scroll);
        let gy_base = baseline.saturating_sub(g.y_offset);
        if let Some(cached) = cache
            .raster_glyph_cached(f, &fonts[f], g.id, style.px, 65536)
            .map_err(FieldError::Glyph)?
        {
            let x0 = gx_base.saturating_add(i32::from(cached.left));
            let y0 = gy_base.saturating_sub(i32::from(cached.top));
            for sy in 0..cached.height {
                let py = y0.saturating_add(i32::from(sy));
                if py < 0 || (py as usize) >= h {
                    continue;
                }
                let row_off = (py as usize) * w;
                for sx in 0..cached.width {
                    let cov = a4_pixel(&cached.data, cached.width, sx, sy);
                    if cov == 0 {
                        continue;
                    }
                    let px = x0.saturating_add(i32::from(sx));
                    if px >= 0 && (px as usize) < w {
                        set_mask_nibble_max(&mut next_mask, row_off + px as usize, cov);
                    }
                }
            }
        } else {
            raster_glyph(
                &fonts[f],
                g.id,
                style.px,
                (gx_base, gy_base),
                65536,
                |px, py, a| {
                    if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                        set_mask_nibble_max(&mut next_mask, py as usize * w + px as usize, a);
                    }
                },
            )
            .map_err(FieldError::Glyph)?;
        }
    }
    if let Some(s) = next_shaped {
        *shaped_cache = Some(s);
    }
    *mask = next_mask;
    Ok((caret, scroll))
}
