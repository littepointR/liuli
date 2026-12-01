//! A single-line text field with immutable frame images and a bounded text budget.
use crate::{
    Editor, Glyph, ShapingFont,
    glyphs::{GlyphCache, GlyphError, raster_glyph},
    shape_paragraph,
};
use alloc::{string::String, sync::Arc, vec::Vec};
use liuli_core::{
    bitmap::OwnedBitmap,
    capacity::BuildError,
    geometry::{IntoStorage, Rect, Rgb565},
    input::TextInput,
    paint::WidgetCanvas,
    view::TextGamma,
};
use liuli_text::{a4_pixel, blend_rgb565_a4_u16, gamma_remap_a4};
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy)]
pub struct FieldStyle {
    pub width: u16,
    pub height: u16,
    pub px: u16,
    pub foreground: Rgb565,
    pub background: Rgb565,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    Size,
    TextBudget,
    Glyph(GlyphError),
    NoFonts,
    Multiline,
}
const GLYPH_CACHE_BYTES: usize = 16_384;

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
    scratch: Vec<u16>,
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
        let mut scratch = Vec::new();
        render_into_scratch(
            &editor,
            &fonts,
            style,
            gamma,
            &mut cache,
            &mut shaped,
            &mut scratch,
        )?;
        let image = Arc::new(
            OwnedBitmap::new(
                style.width,
                style.height,
                scratch.clone().into_boxed_slice(),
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
            scratch,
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
        render_into_scratch(
            &self.editor,
            &self.fonts,
            next_style,
            self.gamma,
            &mut self.cache,
            &mut self.shaped,
            &mut self.scratch,
        )?;
        self.commit_scratch(next_style)?;
        self.style = next_style;
        self.revision = self.revision.wrapping_add(1);
        Ok(true)
    }
    fn commit_scratch(&mut self, style: FieldStyle) -> Result<(), FieldError> {
        if let Some(bmp) = Arc::get_mut(&mut self.image)
            && bmp.width() == style.width
            && bmp.height() == style.height
        {
            bmp.pixels_mut().copy_from_slice(&self.scratch);
        } else {
            self.image = Arc::new(
                OwnedBitmap::new(
                    style.width,
                    style.height,
                    self.scratch.clone().into_boxed_slice(),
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
        render_into_scratch(
            &self.editor,
            &self.fonts,
            self.style,
            gamma,
            &mut self.cache,
            &mut self.shaped,
            &mut self.scratch,
        )?;
        self.commit_scratch(self.style)?;
        self.gamma = gamma;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    pub fn set_colors(&mut self, foreground: Rgb565, background: Rgb565) -> Result<(), FieldError> {
        if self.style.foreground == foreground && self.style.background == background {
            return Ok(());
        }
        let next_style = FieldStyle {
            foreground,
            background,
            ..self.style
        };
        render_into_scratch(
            &self.editor,
            &self.fonts,
            next_style,
            self.gamma,
            &mut self.cache,
            &mut self.shaped,
            &mut self.scratch,
        )?;
        self.commit_scratch(next_style)?;
        self.style = next_style;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    pub fn paint(&self, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
        canvas.surface(
            Rect::new(0, 0, self.style.width.into(), self.style.height.into()),
            self.image.clone(),
            0,
            15,
        )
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
        render_into_scratch(
            &next,
            &self.fonts,
            self.style,
            self.gamma,
            &mut self.cache,
            &mut self.shaped,
            &mut self.scratch,
        )?;
        self.commit_scratch(self.style)?;
        self.editor = next;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
}
fn render_into_scratch(
    editor: &Editor,
    fonts: &[ShapingFont<'_>],
    style: FieldStyle,
    gamma: TextGamma,
    cache: &mut GlyphCache,
    shaped_cache: &mut Option<ShapedLine>,
    pixels: &mut Vec<u16>,
) -> Result<(), FieldError> {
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
    if !reuse {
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
        *shaped_cache = Some(ShapedLine {
            text,
            px: style.px,
            glyphs,
            clusters,
            bidi_rtl,
        });
    }
    let shaped = shaped_cache.as_ref().unwrap();
    let text = &shaped.text;
    let glyphs = &shaped.glyphs;
    let clusters = &shaped.clusters;

    let mut caret = 0;
    for span in clusters.windows(2) {
        if cursor < span[0] || cursor > span[1] {
            continue;
        }
        let mut run = glyphs.iter().filter(|(_, g, _)| g.cluster == span[0]);
        let Some((_, first, x)) = run.next() else {
            continue;
        };
        let advance = run.fold(first.advance, |a, (_, g, _)| a.saturating_add(g.advance));
        let count = text[span[0]..span[1]].graphemes(true).count().max(1);
        // A shaper may join multiple graphemes into one cluster.
        let elapsed = text[span[0]..cursor].graphemes(true).count().min(count);
        let n = if shaped.bidi_rtl[span[0]] {
            count - elapsed
        } else {
            elapsed
        };
        caret = x.saturating_add((i64::from(advance) * n as i64 / count as i64) as i32);
        break;
    }
    let scroll = (caret - (w as i32 - 2)).max(0);
    let bg = style.background.into_storage();
    let fg = style.foreground.into_storage();
    let perceptual = gamma == TextGamma::Perceptual;
    pixels.clear();
    pixels.resize(w * h, bg);
    let baseline = (i32::from(style.height) + i32::from(style.px)) / 2 - 2;
    let mut pre_x0 = i32::MAX;
    let mut pre_x1 = i32::MIN;

    for &(f, ref g, x) in glyphs {
        if !composition.is_empty() && g.cluster >= pre_start && g.cluster < pre_end {
            pre_x0 = pre_x0.min(x);
            pre_x1 = pre_x1.max(x.saturating_add(g.advance));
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
                        let dst = &mut pixels[row_off + px as usize];
                        let a = if perceptual {
                            gamma_remap_a4(cov, fg, *dst)
                        } else {
                            cov
                        };
                        if a != 0 {
                            *dst = blend_rgb565_a4_u16(fg, *dst, a);
                        }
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
                        let dst = &mut pixels[py as usize * w + px as usize];
                        let eff = if perceptual {
                            gamma_remap_a4(a, fg, *dst)
                        } else {
                            a
                        };
                        if eff != 0 {
                            *dst = blend_rgb565_a4_u16(fg, *dst, eff);
                        }
                    }
                },
            )
            .map_err(FieldError::Glyph)?;
        }
    }
    if pre_x0 < pre_x1 {
        let uy = (baseline + 2).clamp(0, h as i32 - 1) as usize;
        let sx0 = (pre_x0 - scroll).clamp(0, w as i32) as usize;
        let sx1 = (pre_x1 - scroll).clamp(0, w as i32) as usize;
        if sx0 < sx1 {
            pixels[uy * w + sx0..uy * w + sx1].fill(fg);
        }
    }
    let col = (caret - scroll).clamp(0, w as i32 - 1) as usize;
    for row in pixels.chunks_exact_mut(w) {
        row[col] = fg;
    }
    Ok(())
}
