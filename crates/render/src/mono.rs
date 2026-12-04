//! Page-major one-bit framebuffer. A column byte holds eight vertical pixels, LSB at the top.
use core::ops::Range;
use liuli_core::geometry::Rect;
use liuli_text::{GlyphEncoding, GlyphFormat, Lf4Font};

/// A single-phase, uncompressed LF4 bitmap font suitable for direct 1-bit rendering.
#[derive(Clone, Copy)]
pub struct MonoFont<'a>(Lf4Font<'a>);
impl<'a> MonoFont<'a> {
    pub const fn new(font: Lf4Font<'a>) -> Option<Self> {
        match (font.format(), font.encoding(), font.subpixel_phases()) {
            (GlyphFormat::A1, GlyphEncoding::Raw, 1) => Some(Self(font)),
            _ => None,
        }
    }
    pub fn line_height(self) -> u16 {
        self.0.line_height() as u16
    }
    pub fn width(self, text: &str) -> u32 {
        let total = text.chars().fold(0u32, |sum, ch| {
            sum.saturating_add(u32::from(self.0.lookup_or_fallback(ch).0.metrics.advance))
        });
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
        MonoCanvas { frame: self, clip }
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

pub struct MonoCanvas<'a, const W: usize, const P: usize> {
    frame: &'a mut MonoFrame<W, P>,
    clip: Rect,
}
#[derive(Clone, Copy)]
pub enum MonoInk {
    Clear,
    Set,
    Invert,
}
impl<const W: usize, const P: usize> MonoCanvas<'_, W, P> {
    pub fn clipped(&mut self, clip: Rect) -> MonoCanvas<'_, W, P> {
        MonoCanvas {
            clip: self.clip.intersect(clip),
            frame: self.frame,
        }
    }
    pub fn fill(&mut self, rect: Rect, ink: MonoInk) {
        let r = self.clip.intersect(rect);
        if r.is_empty() {
            return;
        }
        let end = r.bottom64() as usize;
        for page in r.y as usize / 8..end.div_ceil(8) {
            let lo = (r.y as usize).saturating_sub(page * 8);
            let hi = (end - page * 8).min(8);
            let mask = ((0xffu16 << lo) & ((1u16 << hi) - 1)) as u8;
            for byte in &mut self.frame.0[page][r.x as usize..r.right64() as usize] {
                match ink {
                    MonoInk::Clear => *byte &= !mask,
                    MonoInk::Set => *byte |= mask,
                    MonoInk::Invert => *byte ^= mask,
                }
            }
        }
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
        let font = face.0;
        let mut pen = i64::from(x) * 4;
        for ch in text.chars() {
            let (glyph, _) = font.lookup_or_fallback(ch);
            let m = glyph.metrics;
            let gx = pen.div_euclid(4) + i64::from(m.bearing_x);
            let gy = i64::from(y) + i64::from(font.ascent()) - i64::from(m.bearing_y);
            let stride = usize::from(m.width).div_ceil(8);
            let left = gx.max(self.clip.left64());
            let right = (gx + i64::from(m.width)).min(self.clip.right64());
            let top = gy.max(self.clip.top64());
            let bottom = (gy + i64::from(m.height)).min(self.clip.bottom64());
            if left < right && top < bottom {
                let skip = (left - gx) as usize;
                let mut row = (top - gy) as usize * stride;
                for yy in top as usize..bottom as usize {
                    let mask = 1 << (yy % 8);
                    let dst = &mut self.frame.0[yy / 8][left as usize..right as usize];
                    for (bit, column) in (skip..).zip(dst) {
                        if glyph.data[row + bit / 8] & (0x80 >> (bit % 8)) != 0 {
                            match ink {
                                MonoInk::Clear => *column &= !mask,
                                MonoInk::Set => *column |= mask,
                                MonoInk::Invert => *column ^= mask,
                            }
                        }
                    }
                    row += stride;
                }
            }
            pen += i64::from(m.advance) * if font.advance_is_q2() { 1 } else { 4 };
        }
        (pen / 4).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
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
        let q2_scale = if face.0.advance_is_q2() { 1u64 } else { 4u64 };
        let mut acc_q2 = 0u64;
        let mut prefix_end = 0usize;
        for (idx, ch) in text.char_indices() {
            let adv = u64::from(face.0.lookup_or_fallback(ch).0.metrics.advance) * q2_scale;
            if acc_q2.saturating_add(adv) > budget_q2 {
                break;
            }
            acc_q2 += adv;
            prefix_end = idx + ch.len_utf8();
        }
        let prefix = text[..prefix_end].trim_end_matches([' ', '\t']);
        let clip_r = Rect::new(x, self.clip.y, max_width, self.clip.h);
        let mut sub = self.clipped(clip_r);
        let pen = sub.text_ink(x, y, prefix, face, ink);
        if ell.is_empty() {
            pen
        } else {
            sub.text_ink(pen, y, ell, face, ink)
        }
    }
}
