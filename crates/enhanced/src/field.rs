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
    geometry::{Rect, Rgb565},
    input::TextInput,
    paint::WidgetCanvas,
    time::{InstantMs, NextWakeup},
    view::TextGamma,
};
use liuli_text::a4_pixel;
use unicode_bidi::BidiInfo;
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
    bidi_rtl: Vec<bool>,
}

pub struct TextField<'a> {
    fonts: Vec<ShapingFont<'a>>,
    editor: Editor,
    style: FieldStyle,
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
        self.cursor_visible = !self.cursor_visible;
        let elapsed = now.0.saturating_sub(next.0);
        let steps = elapsed / BLINK_PERIOD_MS + 1;
        self.next_blink_ms = Some(InstantMs(
            next.0.saturating_add(steps.saturating_mul(BLINK_PERIOD_MS)),
        ));
        true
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

    pub fn set_size(&mut self, width: u16, height: u16) -> Result<bool, FieldError> {
        let w = width.max(1);
        let h = height.max(1);
        if self.style.width == w && self.style.height == h {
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
            &mut self.cache,
            &mut self.shaped,
            &mut self.mask_scratch,
        )?;
        self.commit_scratch(next_style, self.gamma)?;
        self.style = next_style;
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

    /// Places the caret at the shaped cluster edge closest to field-local coordinate `local_x`.
    pub fn place_caret_at_x(&mut self, local_x: i32) -> bool {
        let Some(shaped) = &self.shaped else {
            return false;
        };
        let cancelled_preedit =
            self.editor.preedit().is_some() || self.editor.text() != shaped.text;
        let old_cursor = self.editor.cursor();
        let old_caret_x = self.caret_x;
        let old_scroll = self.scroll;
        let saved_editor = self.editor.clone();
        if cancelled_preedit {
            self.editor.cancel();
            if render_mask_scratch(
                &self.editor,
                &self.fonts,
                self.style,
                &mut self.cache,
                &mut self.shaped,
                &mut self.mask_scratch,
            )
            .is_err()
            {
                self.editor = saved_editor;
                return false;
            }
        }
        let Some(shaped) = &self.shaped else {
            return false;
        };
        let target_x = local_x.saturating_add(self.scroll);
        let mut best_stop = (0, false);
        let mut best_dist = i64::MAX;

        let mut try_stop = |pos: usize, rtl: bool, stop_x: i32| {
            let dist = (i64::from(stop_x) - i64::from(target_x)).abs();
            if dist < best_dist {
                best_dist = dist;
                best_stop = (pos, rtl);
            }
        };

        for span in shaped.clusters.windows(2) {
            let mut run = shaped
                .glyphs
                .iter()
                .filter(|(_, g, _)| g.cluster == span[0]);
            let Some((_, first, x)) = run.next() else {
                continue;
            };
            let advance = run.fold(first.advance, |a, (_, g, _)| a.saturating_add(g.advance));
            let slice = &shaped.text[span[0]..span[1]];
            let rtl = shaped.bidi_rtl.get(span[0]).copied().unwrap_or(false);
            let stops: Vec<usize> = slice
                .grapheme_indices(true)
                .map(|(off, _)| span[0] + off)
                .chain(core::iter::once(span[1]))
                .collect();
            let count = stops.len().saturating_sub(1).max(1);
            for (idx, &pos) in stops.iter().enumerate() {
                let n = if rtl { count - idx } else { idx };
                let sx = x.saturating_add((i64::from(advance) * n as i64 / count as i64) as i32);
                try_stop(pos, rtl, sx);
            }
        }
        let (best_pos, rtl) = best_stop;
        if !self.editor.set_visual_cursor(best_pos, rtl) {
            if cancelled_preedit {
                self.editor = saved_editor;
                let _ = render_mask_scratch(
                    &self.editor,
                    &self.fonts,
                    self.style,
                    &mut self.cache,
                    &mut self.shaped,
                    &mut self.mask_scratch,
                );
            }
            return false;
        }
        let new_caret_x = compute_caret_x(shaped, best_pos, self.editor.visual_stop());
        let new_scroll = (new_caret_x - (i32::from(self.style.width) - 2)).max(0);
        let cursor_changed = self.editor.cursor() != old_cursor;
        let caret_changed = new_caret_x != old_caret_x;
        let scroll_changed = new_scroll != old_scroll;
        if cursor_changed || scroll_changed || caret_changed {
            match render_mask_scratch(
                &self.editor,
                &self.fonts,
                self.style,
                &mut self.cache,
                &mut self.shaped,
                &mut self.mask_scratch,
            ) {
                Ok((cx, sc)) => {
                    self.caret_x = cx;
                    self.scroll = sc;
                }
                Err(_) => {
                    self.editor = saved_editor;
                    return false;
                }
            }
        } else {
            self.caret_x = new_caret_x;
            self.scroll = new_scroll;
        }
        if cursor_changed || scroll_changed || caret_changed || cancelled_preedit {
            if self.commit_scratch(self.style, self.gamma).is_err() {
                self.editor = saved_editor;
                return false;
            }
            self.revision = self.revision.wrapping_add(1);
            return true;
        }
        false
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
        canvas.surface(
            Rect::new(0, 0, self.style.width.into(), self.style.height.into()),
            self.image.clone(),
            0,
            15,
        )?;
        if show_caret {
            let max_x = i32::from(self.style.width).saturating_sub(1).max(0);
            let col = (self.caret_x - self.scroll).clamp(0, max_x);
            let ch = u32::from(self.style.height);
            canvas.fill(Rect::new(col, 0, 1, ch), foreground)?;
        }
        Ok(())
    }

    pub fn apply(&mut self, input: TextInput<'_>) -> Result<(), FieldError> {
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

fn compute_caret_x(shaped: &ShapedLine, cursor: usize, visual_stop: Option<usize>) -> i32 {
    let prefer_rtl = visual_stop.and_then(|vs| {
        let stops = crate::text::visual_carets_with_dir(&shaped.text);
        stops
            .get(vs)
            .filter(|&&(pos, _)| pos == cursor)
            .map(|&(_, rtl)| rtl)
    });
    let mut fallback = None;
    for span in shaped.clusters.windows(2) {
        if cursor < span[0] || cursor > span[1] {
            continue;
        }
        let mut run = shaped
            .glyphs
            .iter()
            .filter(|(_, g, _)| g.cluster == span[0]);
        let Some((_, first, x)) = run.next() else {
            continue;
        };
        let advance = run.fold(first.advance, |a, (_, g, _)| a.saturating_add(g.advance));
        let count = shaped.text[span[0]..span[1]].graphemes(true).count().max(1);
        let elapsed = shaped.text[span[0]..cursor]
            .graphemes(true)
            .count()
            .min(count);
        let span_rtl = shaped.bidi_rtl[span[0]];
        let n = if span_rtl { count - elapsed } else { elapsed };
        let val = x.saturating_add((i64::from(advance) * n as i64 / count as i64) as i32);
        if prefer_rtl.is_none_or(|r| r == span_rtl) {
            return val;
        }
        if fallback.is_none() {
            fallback = Some(val);
        }
    }
    fallback.unwrap_or(0)
}

fn render_mask_scratch(
    editor: &Editor,
    fonts: &[ShapingFont<'_>],
    style: FieldStyle,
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
        let bidi = BidiInfo::new(&text, None);
        let bidi_rtl: Vec<bool> = bidi.levels.iter().map(|l| l.is_rtl()).collect();
        let mut clusters: Vec<_> = glyphs.iter().map(|(_, g, _)| g.cluster).collect();
        clusters.push(text.len());
        clusters.sort_unstable();
        clusters.dedup();
        Some(ShapedLine {
            text,
            px: style.px,
            glyphs,
            clusters,
            bidi_rtl,
        })
    };
    let shaped = next_shaped
        .as_ref()
        .or(shaped_cache.as_ref())
        .expect("shaped cache initialized");
    let caret = compute_caret_x(shaped, cursor, editor.visual_stop());
    let scroll = (caret - (w as i32 - 2)).max(0);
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
