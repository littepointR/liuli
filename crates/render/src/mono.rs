//! Page-major one-bit framebuffer. A column byte holds eight vertical pixels, LSB at the top.
use core::ops::Range;
use liuli_core::geometry::Rect;
use liuli_text::{GlyphEncoding, GlyphFormat, Lf4Font};
use liuli_text::layout::{GlyphRun, glyph_origin};
use liuli_core::view::FontId;
use liuli_text::font::GlyphBitmap;

/// A single-phase, uncompressed LF4 bitmap font suitable for direct 1-bit rendering.
#[derive(Clone, Copy)]
pub struct MonoFont<'a> {
    font: Lf4Font<'a>,
    line_height: u16,
    fit: fn(&Lf4Font<'_>, &str, u32) -> (usize, u32),
    spans: fn(&Lf4Font<'a>, [&str; 2], &mut dyn FnMut(i32, i32, GlyphBitmap<'a>)) -> i32,
    has: fn(&Lf4Font<'_>, char) -> bool,
}

impl<'a> MonoFont<'a> {
    pub const fn new(font: Lf4Font<'a>) -> Option<Self> {
        if !matches!((font.format(), font.encoding(), font.subpixel_phases()),
            (GlyphFormat::A1, GlyphEncoding::Raw, 1)) { return None; }
        let line_height = font.line_height() as u16;
        Some(if font.packed_cells().is_some() {
            Self { font, line_height, fit: cell_fit, spans: cell_spans,
                has: |font, ch| font.packed_cells().unwrap().contains(ch) }
        } else {
            Self { font, line_height, fit: glyph_fit, spans: glyph_spans,
                has: |font, ch| font.lookup_exact_entry(ch).is_some() }
        })
    }
    pub fn line_height(&self) -> u16 { self.line_height }
    pub fn width(&self, text: &str) -> u32 { (self.fit)(&self.font, text, u32::MAX).1 }
}

fn cell_fit(font: &Lf4Font<'_>, text: &str, width: u32) -> (usize, u32) {
    let advance = u32::from(font.packed_cells().unwrap().advance());
    let count = text.bytes().filter(|byte| byte & 0xc0 != 0x80).count() as u32;
    let extent = count.saturating_mul(advance);
    if extent <= width { return (text.len(), extent); }
    let n = width / advance;
    let end = text.char_indices().skip(n as usize).find(|(i, ch)| *i == 0 || !liuli_text::layout::is_combining_mark(*ch, i64::from(advance) * 4)).map_or(text.len(), |(i, _)| i);
    (end, n * advance)
}

fn glyph_fit(font: &Lf4Font<'_>, text: &str, width: u32) -> (usize, u32) {
    let Ok((end, advance)) = GlyphRun::fitting_prefix(font, FontId::Body16, text, 0, u64::from(width) * 4);
    (end, advance.div_ceil(4).min(u32::MAX.into()) as u32)
}

fn cell_spans<'a>(font: &Lf4Font<'a>, spans: [&str; 2], draw: &mut dyn FnMut(i32, i32, GlyphBitmap<'a>)) -> i32 {
    let cells = font.packed_cells().unwrap();
    let mut x = 0i32;
    for ch in spans.into_iter().flat_map(str::chars) {
        let glyph = cells.glyph(ch);
        let metrics = glyph.metrics;
        draw(x.saturating_add(metrics.bearing_x.into()), i32::from(font.ascent()) - i32::from(metrics.bearing_y), glyph);
        x = x.saturating_add(i32::from(metrics.advance));
    }
    x
}

fn glyph_spans<'a>(font: &Lf4Font<'a>, spans: [&str; 2], draw: &mut dyn FnMut(i32, i32, GlyphBitmap<'a>)) -> i32 {
    let mut run = GlyphRun::default();
    for text in spans {
        let Ok(()) = run.visit(font, FontId::Body16, text, 0, |pen, glyph| {
            let (x, y, _) = glyph_origin(glyph, pen as i64, font.ascent().into());
            draw(x, y, font.glyph_at(glyph.metrics));
        });
    }
    (run.advance_q2() / 4).min(i32::MAX as u64) as i32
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

/// A page hosted by a packed display. Its input and clock are independent of
/// the transport that presents the committed pixels.
pub trait FramePage<const W: usize, const P: usize>: Sized {
    type Options;
    fn open(options: Self::Options, body: &'static liuli_core::view::PageBody, pixels: &mut MonoFrame<W, P>) -> Self;
    fn needs_frame(&self) -> bool;
    fn input(&mut self, input: liuli_core::input::RawInput, now: liuli_core::time::InstantMs);
    fn pressed(&mut self, pressed: bool, now: liuli_core::time::InstantMs);
    fn frame(&mut self, pixels: &mut MonoFrame<W, P>, now: liuli_core::time::InstantMs) -> bool;
}

/// Return the smallest contiguous dirty span of a hardware page.
pub fn changed_columns<const W: usize>(old: &[u8; W], new: &[u8; W]) -> Option<Range<usize>> {
    let (words, tail) = old.as_chunks::<4>();
    let (other, rest) = new.as_chunks::<4>();
    let differing = |(a, b): (&[u8; 4], &[u8; 4])| u32::from_le_bytes(*a) ^ u32::from_le_bytes(*b);
    let mut chunks = words.iter().zip(other).map(differing).enumerate();
    let tail_at = W - tail.len();
    let tail_end = tail.iter().zip(rest).rposition(|(a, b)| a != b).map(|i| tail_at + i + 1);
    if let Some((i, bits)) = chunks.find(|&(_, bits)| bits != 0) {
        let first = i * 4 + bits.trailing_zeros() as usize / 8;
        let last = tail_end.unwrap_or_else(|| {
            let (i, bits) = chunks.rfind(|&(_, bits)| bits != 0).unwrap_or((i, bits));
            (i + 1) * 4 - bits.leading_zeros() as usize / 8
        });
        Some(first..last)
    } else {
        let end = tail_end?;
        let start = tail.iter().zip(rest).position(|(a, b)| a != b)?;
        Some(tail_at + start..end)
    }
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
        let advance = (face.spans)(&face.font, spans, &mut |dx, dy, glyph| {
            let m = glyph.metrics;
            let rect = Rect::new(x.saturating_add(dx), y.saturating_add(dy), m.width.into(), m.height.into());
            let visible = self.clip.intersect(rect);
            if visible.is_empty() { return; }
            let stride = usize::from(m.width).div_ceil(8);
            let skip = (visible.x - rect.x) as usize;
            let start = (visible.y - rect.y) as usize * stride;
            for (row, bits) in glyph.data[start..].chunks_exact(stride).take(visible.h as usize).enumerate() {
                self.surface.glyph_row(visible.x, visible.y + row as i32, visible.w as usize, bits, skip, ink);
            }
        });
        x.saturating_add(advance)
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
        let ell = if (face.has)(&face.font, '…') && face.width("…") <= max_width {
            "…"
        } else if (face.has)(&face.font, '.') {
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
        let (prefix_end, _) = (face.fit)(&face.font, text, max_width.saturating_sub(ell_w));
        let prefix = text.get(..prefix_end).expect("glyph boundary").trim_end_matches([' ', '\t']);
        let clip_r = Rect::new(x, self.clip.y, max_width, self.clip.h);
        self.clipped(clip_r).text_spans(x, y, [prefix, ell], face, ink)
    }
}
