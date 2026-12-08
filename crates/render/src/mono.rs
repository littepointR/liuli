//! Page-major one-bit framebuffer. A column byte holds eight vertical pixels, LSB at the top.
use core::ops::Range;
use liuli_core::geometry::Rect;
use liuli_text::{FontFace, GlyphEncoding, GlyphFormat, Lf4Font};
use liuli_text::layout::{GlyphRun, glyph_origin};
use liuli_core::view::FontId;

/// A single-phase, uncompressed LF4 bitmap font suitable for direct 1-bit rendering.
#[derive(Clone, Copy)]
pub struct MonoFont<'a>(Lf4Font<'a>, Option<core::num::NonZeroU16>);
impl<'a> MonoFont<'a> {
    pub const fn new(font: Lf4Font<'a>) -> Option<Self> {
        match (font.format(), font.encoding(), font.subpixel_phases()) {
            (GlyphFormat::A1, GlyphEncoding::Raw, 1) => {
                let advance = match if font.has_kerning() { None } else { font.uniform_advance() } {
                    Some(width) => core::num::NonZeroU16::new(width),
                    None => None,
                };
                Some(Self(font, advance))
            }
            _ => None,
        }
    }
    pub fn line_height(self) -> u16 {
        self.0.line_height() as u16
    }
    pub fn width(self, text: &str) -> u32 {
        let total = if let Some(advance) = self.1 {
            // Every UTF-8 scalar starts with exactly one non-continuation byte.
            let count = text.bytes().filter(|byte| byte & 0xc0 != 0x80).count();
            u32::try_from(count).unwrap_or(u32::MAX).saturating_mul(u32::from(advance.get()))
        } else {
            let mut run = GlyphRun::default();
            let Ok(()) = run.visit(&self.0, FontId::Body16, text, 0, |_, _| {});
            return run.advance_q2().div_ceil(4).min(u64::from(u32::MAX)) as u32;
        };
        if self.0.advance_is_q2() {
            total.div_ceil(4)
        } else {
            total
        }
    }
}

#[repr(transparent)]
pub struct MonoFrame<const WIDTH: usize, const PAGES: usize>(pub [[u8; WIDTH]; PAGES]);
impl<const W: usize, const P: usize> MonoFrame<W, P> {
    pub const fn new() -> Self {
        Self([[0; W]; P])
    }
    #[inline]
    pub const fn width(&self) -> usize {
        W
    }
    #[inline]
    pub const fn height(&self) -> usize {
        P * 8
    }
    #[inline]
    pub const fn pages(&self) -> usize {
        P
    }
    #[inline]
    pub fn pixel(&self, x: usize, y: usize) -> bool {
        if x >= W || y >= P * 8 {
            return false;
        }
        (self.0[y / 8][x] & (1 << (y % 8))) != 0
    }
    #[inline]
    pub fn page(&self, page: usize) -> Option<&[u8; W]> {
        self.0.get(page)
    }
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, W as u32, (P * 8) as u32)
    }
    pub fn canvas(&mut self, clip: Rect) -> MonoCanvas<'_, W, P> {
        let clip = self.bounds().intersect(clip);
        DirectCanvas { surface: self, clip }
    }
}
impl<const W: usize, const P: usize> Default for MonoFrame<W, P> {
    fn default() -> Self {
        Self::new()
    }
}

/// Return the smallest contiguous dirty span of a hardware page.
pub fn changed_columns<const W: usize>(old: &[u8; W], new: &[u8; W]) -> Option<Range<usize>> {
    let first = (0..W).find(|&i| old[i] != new[i])?;
    let last = (first + 1..W).rfind(|&i| old[i] != new[i]).unwrap_or(first);
    Some(first..last + 1)
}

/// Surface operations used by the two-ink theme. Coordinates passed to the
/// implementation have already been clipped to the target's logical bounds.
pub trait InkSurface {
    fn bounds(&self) -> Rect;
    fn fill(&mut self, rect: Rect, ink: MonoInk);
    fn glyph_row(&mut self, x: i32, y: i32, width: usize, bits: &[u8], skip: usize, ink: MonoInk);
}

pub struct DirectCanvas<'a, S> {
    surface: &'a mut S,
    clip: Rect,
}
pub type MonoCanvas<'a, const W: usize, const P: usize> = DirectCanvas<'a, MonoFrame<W, P>>;

#[derive(Clone, Copy)]
pub enum MonoInk {
    Clear,
    Set,
    Invert,
}

impl<const W: usize, const P: usize> InkSurface for MonoFrame<W, P> {
    fn bounds(&self) -> Rect { self.bounds() }

    fn fill(&mut self, r: Rect, ink: MonoInk) {
        let end = r.bottom64() as usize;
        for page in r.y as usize / 8..end.div_ceil(8) {
            let lo = (r.y as usize).saturating_sub(page * 8);
            let hi = (end - page * 8).min(8);
            let mask = ((0xffu16 << lo) & ((1u16 << hi) - 1)) as u8;
            for byte in &mut self.0[page][r.x as usize..r.right64() as usize] {
                match ink {
                    MonoInk::Clear => *byte &= !mask,
                    MonoInk::Set => *byte |= mask,
                    MonoInk::Invert => *byte ^= mask,
                }
            }
        }
    }

    fn glyph_row(&mut self, x: i32, y: i32, width: usize, bits: &[u8], skip: usize, ink: MonoInk) {
        let mask = 1 << (y as usize % 8);
        let dst = &mut self.0[y as usize / 8][x as usize..x as usize + width];
        liuli_text::coverage::a1_spans(bits, skip, width, |i, n| {
            for column in &mut dst[i..i+n] {
                match ink {
                    MonoInk::Clear => *column &= !mask,
                    MonoInk::Set => *column |= mask,
                    MonoInk::Invert => *column ^= mask,
                }
            }
        });
    }
}

/// RGB565 strip with the background and foreground colors of a two-ink theme.
pub struct InkBand<'a, 'b> {
    band: &'a mut crate::band::BandTarget<'b>,
    background: u16,
    foreground: u16,
}
impl<'a, 'b> InkBand<'a, 'b> {
    pub fn new(band: &'a mut crate::band::BandTarget<'b>, background: u16, foreground: u16) -> Self {
        Self { band, background, foreground }
    }
    fn offset(&self, x: i32, y: i32) -> usize {
        let rect = self.band.band_rect();
        ((i64::from(y) - i64::from(rect.y)) as usize) * rect.w as usize
            + (i64::from(x) - i64::from(rect.x)) as usize
    }

}
impl InkSurface for InkBand<'_, '_> {
    fn bounds(&self) -> Rect { self.band.band_rect() }

    fn fill(&mut self, rect: Rect, ink: MonoInk) {
        let mut start = self.offset(rect.x, rect.y);
        for _ in 0..rect.h {
            let words = &mut self.band.words_mut()[start..start + rect.w as usize];
            match ink {
                MonoInk::Clear => words.fill(self.background),
                MonoInk::Set => words.fill(self.foreground),
                MonoInk::Invert => words.iter_mut().for_each(|pixel| *pixel ^= self.foreground ^ self.background),
            }
            self.band.set_opaque_span(start, rect.w as usize);
            start += self.band.width() as usize;
        }
    }

    fn glyph_row(&mut self, x: i32, y: i32, width: usize, bits: &[u8], skip: usize, ink: MonoInk) {
        liuli_text::coverage::a1_spans(bits, skip, width, |i, n| {
            self.fill(Rect::new(x + i as i32, y, n as u32, 1), ink);
        });
    }
}

impl<'a, S: InkSurface> DirectCanvas<'a, S> {
    pub fn new(surface: &'a mut S, clip: Rect) -> Self {
        let clip = surface.bounds().intersect(clip);
        Self { surface, clip }
    }
    pub fn bounds(&self) -> Rect { self.clip }

    pub fn clipped(&mut self, clip: Rect) -> DirectCanvas<'_, S> {
        DirectCanvas { clip: self.clip.intersect(clip), surface: self.surface }
    }
    pub fn fill(&mut self, rect: Rect, ink: MonoInk) {
        let rect = self.clip.intersect(rect);
        if !rect.is_empty() { self.surface.fill(rect, ink); }
    }
    /// Draw ink bits using the LF4 ascent, glyph bearings and advances. Returns the pen x.
    pub fn text(&mut self, x: i32, y: i32, text: &str, face: MonoFont<'_>) -> i32 {
        self.text_ink(x, y, text, face, MonoInk::Set)
    }

    /// Draw text with an explicit [`MonoInk`] operation (`Set`, `Clear`, or `Invert`).
    pub fn text_ink(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        face: MonoFont<'_>,
        ink: MonoInk,
    ) -> i32 {
        self.text_spans(x, y, [text, ""], face, ink)
    }

    fn text_spans(&mut self, x: i32, y: i32, spans: [&str; 2], face: MonoFont<'_>, ink: MonoInk) -> i32 {
        let font = face.0;
        let mut run = GlyphRun::default();
        let baseline = i64::from(y) + i64::from(font.ascent());
        let mut draw = |pen: u64, glyph: &liuli_text::font::ResolvedGlyph| {
            let (gx, gy, _) = glyph_origin(glyph, i64::from(x) * 4 + pen as i64, baseline);
            let m = glyph.metrics;
            let rect = Rect::new(gx, gy, m.width.into(), m.height.into());
            let visible = self.clip.intersect(rect);
            if visible.is_empty() { return; }
            let stride = usize::from(m.width).div_ceil(8);
            let skip = (visible.left64() - rect.left64()) as usize;
            let start = (visible.top64() - rect.top64()) as usize * stride;
            let Ok(()) = font.with_glyph_bytes(m, |bits, _| {
                let mut rows = bits[start..].chunks_exact(stride);
                for yy in visible.top64()..visible.bottom64() {
                    let row = rows.next().unwrap();
                    self.surface.glyph_row(visible.x, yy as i32, visible.w as usize, row, skip, ink);
                }
            });
        };
        for text in spans {
            let Ok(()) = run.visit(&font, FontId::Body16, text, 0, &mut draw);
        }
        (i64::from(x) + (run.advance_q2() / 4) as i64).clamp(i32::MIN.into(), i32::MAX.into()) as i32
    }

    /// Draw single-line text within `max_width`, appending `…` or `..` if truncated.
    pub fn text_truncated(
        &mut self,
        x: i32,
        y: i32,
        max_width: u32,
        text: &str,
        face: MonoFont<'_>,
    ) -> i32 {
        self.text_truncated_ink(x, y, max_width, text, face, MonoInk::Set)
    }

    /// Draw single-line text within `max_width` with an explicit [`MonoInk`] operation.
    pub fn text_truncated_ink(
        &mut self,
        x: i32,
        y: i32,
        max_width: u32,
        text: &str,
        face: MonoFont<'_>,
        ink: MonoInk,
    ) -> i32 {
        if max_width == 0 || text.is_empty() {
            return x;
        }
        if face.width(text) <= max_width {
            return self.text_ink(x, y, text, face, ink);
        }
        let ell = if face.0.lookup_exact('…').is_some() && face.width("…") <= max_width {
            "…"
        } else if face.0.lookup_exact('.').is_some() {
            if face.width("..") <= max_width {
                ".."
            } else if face.width(".") <= max_width {
                "."
            } else {
                ""
            }
        } else {
            ""
        };
        let ell_w = face.width(ell);
        let budget_q2 = u64::from(max_width.saturating_sub(ell_w)) * 4;
        let Ok((prefix_end, _)) = GlyphRun::fitting_prefix(
            &face.0, FontId::Body16, text, 0, budget_q2,
        );
        let prefix = text.get(..prefix_end).expect("glyph boundary").trim_end_matches([' ', '\t']);
        let clip_r = Rect::new(x, self.clip.y, max_width, self.clip.h);
        self.clipped(clip_r).text_spans(x, y, [prefix, ell], face, ink)
    }
}
