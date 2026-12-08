use liuli_core::{capacity::FONT_SLOTS, view::FontId};

// Unbound roles use the primary face. Binding a role outside the product's
// declared range is a configuration error, including in const initializers.
const fn slot_index(id: FontId) -> usize {
    if (id.0 as usize) < FONT_SLOTS {
        id.0 as usize
    } else {
        0
    }
}

use crate::cache::FontCacheStats;
use crate::coverage::validate_rle_range;

pub const LF4_MAGIC: &[u8; 4] = b"LLF4";
pub const LF4_VERSION: u16 = 1;
pub const LF4_VERSION_V2: u16 = 2;
pub const LF4_HEADER_SIZE: usize = 24;
pub const LF4_V2_HEADER_SIZE: usize = 32;
pub const LF4_ENTRY_SIZE: usize = 20;
pub const LF4_COMPACT_ENTRY_SIZE: usize = 12;
pub const LF4_KERN_ENTRY_SIZE: usize = 12;

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum GlyphFormat {
    A1 = 1,
    A2 = 2,
    #[default]
    A4 = 4,
    A8 = 8,
    LcdRgb = 12,
}

impl GlyphFormat {
    #[inline]
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::A1),
            2 => Some(Self::A2),
            4 => Some(Self::A4),
            8 => Some(Self::A8),
            12 => Some(Self::LcdRgb),
            _ => None,
        }
    }

    #[inline]
    pub const fn row_bytes(self, width: u16) -> usize {
        let w = width as usize;
        match self {
            Self::A1 => w.div_ceil(8),
            Self::A2 => w.div_ceil(4),
            Self::A4 => w.div_ceil(2),
            Self::A8 => w,
            Self::LcdRgb => (w * 3).div_ceil(2),
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum GlyphEncoding {
    #[default]
    Raw = 0,
    Rle = 1,
}

impl GlyphEncoding {
    #[inline]
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Raw),
            1 => Some(Self::Rle),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum FontError {
    TooShort,
    InvalidMagic,
    UnsupportedVersion,
    EmptyTable,
    InvalidOffsets,
    InvalidFallbackIndex,
    InvalidScalar,
    UnsortedIndex,
    TruncatedBitmap,
    UnsupportedFormat,
    InvalidKerningTable,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GlyphMetrics {
    pub unicode: u32,
    pub advance: u16,
    pub bearing_x: i16,
    pub bearing_y: i16,
    pub width: u16,
    pub height: u16,
    pub data_offset: u32,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct GlyphBitmap<'a> {
    pub metrics: GlyphMetrics,
    pub data: &'a [u8],
}

const FN_V2: u8 = 1 << 0;
const FN_COMPACT: u8 = 1 << 1;
const FN_Q2: u8 = 1 << 2;
const FN_ASCII_DENSE: u8 = 1 << 3;
const FN_RLE: u8 = 1 << 4;
const FN_HAS_KERN: u8 = 1 << 7;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Lf4Font<'a> {
    bytes: &'a [u8],
    table_offset: u32,
    bitmap_offset: u32,
    max_unicode: u32,
    kern_min_left: u32,
    kern_max_left: u32,
    count: u16,
    ascii_lo: u16,
    ascii_hi: u16,
    overhang_px: u32,
    ascii_first: u8,
    flags: u8,
}

impl<'a> Lf4Font<'a> {
    pub const fn from_bytes(bytes: &'a [u8]) -> Result<Self, FontError> {
        if bytes.len() < LF4_HEADER_SIZE {
            return Err(FontError::TooShort);
        }
        if bytes[0] != LF4_MAGIC[0]
            || bytes[1] != LF4_MAGIC[1]
            || bytes[2] != LF4_MAGIC[2]
            || bytes[3] != LF4_MAGIC[3]
        {
            return Err(FontError::InvalidMagic);
        }
        let version = read_u16(bytes, 4);
        if version != LF4_VERSION && version != LF4_VERSION_V2 {
            return Err(FontError::UnsupportedVersion);
        }
        if version == LF4_VERSION_V2 && bytes.len() < LF4_V2_HEADER_SIZE {
            return Err(FontError::TooShort);
        }
        let count = read_u16(bytes, 6);
        if count == 0 {
            return Err(FontError::EmptyTable);
        }
        let ascent = read_i16(bytes, 8);
        let descent = read_u16(bytes, 10);
        let line_gap = read_u16(bytes, 12);
        let fallback_index = read_u16(bytes, 14);
        if fallback_index >= count {
            return Err(FontError::InvalidFallbackIndex);
        }
        let table_offset = read_u32(bytes, 16) as usize;
        let bitmap_offset = read_u32(bytes, 20) as usize;

        let min_header = if version == LF4_VERSION_V2 {
            LF4_V2_HEADER_SIZE
        } else {
            LF4_HEADER_SIZE
        };
        let (format, encoding, compact_index, subpixel_phases, advance_q2, kern_offset) =
            if version == LF4_VERSION_V2 {
                let Some(format) = GlyphFormat::from_raw(bytes[24]) else {
                    return Err(FontError::UnsupportedFormat);
                };
                let Some(encoding) = GlyphEncoding::from_raw(bytes[25]) else {
                    return Err(FontError::UnsupportedFormat);
                };
                let flags = bytes[26];
                let compact_index = (flags & 0x01) != 0;
                let phases: u8 = match (flags >> 1) & 0x03 {
                    0 => 1,
                    1 => 2,
                    2 => 4,
                    _ => return Err(FontError::UnsupportedFormat),
                };
                let advance_q2 = (flags & 0x08) != 0;
                let kern_offset = read_u32(bytes, 28) as usize;
                (
                    format,
                    encoding,
                    compact_index,
                    phases,
                    advance_q2,
                    kern_offset,
                )
            } else {
                (GlyphFormat::A4, GlyphEncoding::Raw, false, 1, false, 0)
            };

        let entry_size = if compact_index {
            LF4_COMPACT_ENTRY_SIZE
        } else {
            LF4_ENTRY_SIZE
        };

        if table_offset < min_header || bitmap_offset > bytes.len() {
            return Err(FontError::InvalidOffsets);
        }
        let Some(table_len) = (count as usize).checked_mul(entry_size) else {
            return Err(FontError::InvalidOffsets);
        };
        let Some(table_end) = table_offset.checked_add(table_len) else {
            return Err(FontError::InvalidOffsets);
        };
        if table_end > bitmap_offset {
            return Err(FontError::InvalidOffsets);
        }

        let mut kern_min_left = u32::MAX;
        let mut kern_max_left = 0u32;
        let kern_count = if kern_offset != 0 {
            if kern_offset < min_header || kern_offset.saturating_add(4) > table_offset {
                return Err(FontError::InvalidKerningTable);
            }
            let kc = read_u32(bytes, kern_offset) as usize;
            let Some(kbytes) = kc.checked_mul(LF4_KERN_ENTRY_SIZE) else {
                return Err(FontError::InvalidKerningTable);
            };
            let Some(koff4) = kern_offset.checked_add(4) else {
                return Err(FontError::InvalidKerningTable);
            };
            let Some(kend) = koff4.checked_add(kbytes) else {
                return Err(FontError::InvalidKerningTable);
            };
            if kend > table_offset {
                return Err(FontError::InvalidKerningTable);
            }
            let mut prev_l = 0u32;
            let mut prev_r = 0u32;
            let mut has_prev = false;
            let mut i = 0usize;
            while i < kc {
                let off = kern_offset + 4 + i * LF4_KERN_ENTRY_SIZE;
                let l = read_u32(bytes, off);
                let r = read_u32(bytes, off + 4);
                if matches!(char::from_u32(l), None) || matches!(char::from_u32(r), None) {
                    return Err(FontError::InvalidKerningTable);
                }
                if has_prev && (l < prev_l || (l == prev_l && r <= prev_r)) {
                    return Err(FontError::InvalidKerningTable);
                }
                if i == 0 {
                    kern_min_left = l;
                }
                kern_max_left = l;
                prev_l = l;
                prev_r = r;
                has_prev = true;
                i += 1;
            }
            kc
        } else {
            0
        };

        let bitmap_len = bytes.len() - bitmap_offset;
        let mut prev_unicode = 0u32;
        let mut has_prev_unicode = false;
        let mut ascii_lo = count;
        let mut ascii_hi = 0u16;
        let mut ascii_first = 0u32;
        let mut ascii_last = 0u32;

        let ascent_pos = if ascent > 0 { ascent as i32 } else { 0 };
        let lh_sum = ascent_pos + (descent as i32) + (line_gap as i32);
        let lh = if lh_sum > 1 { lh_sum } else { 1 };
        let mut overhang_px = 0u32;

        let mut i = 0usize;
        while i < count as usize {
            let entry = read_entry_mode(bytes, table_offset + i * entry_size, compact_index);
            let ov = glyph_overhang_px(&entry, ascent_pos, lh);
            if ov > overhang_px {
                overhang_px = ov;
            }
            if matches!(char::from_u32(entry.unicode), None) {
                return Err(FontError::InvalidScalar);
            }
            if has_prev_unicode && entry.unicode <= prev_unicode {
                return Err(FontError::UnsortedIndex);
            }
            prev_unicode = entry.unicode;
            has_prev_unicode = true;

            if entry.unicode >= 0x20 && entry.unicode <= 0x7E {
                let idx = i as u16;
                if ascii_lo == count {
                    ascii_lo = idx;
                    ascii_first = entry.unicode;
                }
                ascii_hi = idx + 1;
                ascii_last = entry.unicode;
            }

            let row_bytes = format.row_bytes(entry.width);
            let Some(wh) = row_bytes.checked_mul(entry.height as usize) else {
                return Err(FontError::TruncatedBitmap);
            };
            let Some(raw_size) = wh.checked_mul(subpixel_phases as usize) else {
                return Err(FontError::TruncatedBitmap);
            };
            if matches!(encoding, GlyphEncoding::Raw) {
                let Some(bmp_end) = (entry.data_offset as usize).checked_add(raw_size) else {
                    return Err(FontError::TruncatedBitmap);
                };
                if bmp_end > bitmap_len {
                    return Err(FontError::TruncatedBitmap);
                }
            } else if raw_size > 0 {
                let off = entry.data_offset as usize;
                let Some(hdr_end) = off.checked_add(2) else {
                    return Err(FontError::TruncatedBitmap);
                };
                if hdr_end > bitmap_len {
                    return Err(FontError::TruncatedBitmap);
                }
                let rle_len = read_u16(bytes, bitmap_offset + off) as usize;
                let Some(bmp_end) = hdr_end.checked_add(rle_len) else {
                    return Err(FontError::TruncatedBitmap);
                };
                if bmp_end > bitmap_len {
                    return Err(FontError::TruncatedBitmap);
                }
                if !validate_rle_range(
                    bytes,
                    bitmap_offset + hdr_end,
                    bitmap_offset + bmp_end,
                    raw_size,
                ) {
                    return Err(FontError::TruncatedBitmap);
                }
            }
            i += 1;
        }

        let ascii_dense =
            ascii_hi > ascii_lo && (ascii_last - ascii_first + 1) == ((ascii_hi - ascii_lo) as u32);
        let _ = (ascent, descent, line_gap);
        let phase_code = match subpixel_phases {
            2 => 1u8 << 5,
            4 => 2u8 << 5,
            _ => 0,
        };
        let fn_flags = (if version == LF4_VERSION_V2 { FN_V2 } else { 0 })
            | (if compact_index { FN_COMPACT } else { 0 })
            | (if advance_q2 { FN_Q2 } else { 0 })
            | (if ascii_dense { FN_ASCII_DENSE } else { 0 })
            | (if matches!(encoding, GlyphEncoding::Rle) {
                FN_RLE
            } else {
                0
            })
            | phase_code
            | (if kern_count > 0 { FN_HAS_KERN } else { 0 });

        Ok(Self {
            bytes,
            table_offset: table_offset as u32,
            bitmap_offset: bitmap_offset as u32,
            max_unicode: if has_prev_unicode { prev_unicode } else { 0 },
            kern_min_left,
            kern_max_left,
            count,
            ascii_lo,
            ascii_hi,
            overhang_px,
            ascii_first: ascii_first as u8,
            flags: fn_flags,
        })
    }

    /// Remove the redundant index of a validated, dense built-in A1 strike at
    /// compile time. LF4 files read from storage keep their original format.
    #[cfg(feature = "misc-fixed")]
    pub(crate) const fn pack_cells<const B: usize>(&self) -> [u8; B] {
        let head = LF4_V2_HEADER_SIZE + LF4_COMPACT_ENTRY_SIZE;
        assert!(self.table_offset as usize == LF4_V2_HEADER_SIZE && self.compact_index());
        assert!(matches!(self.format(), GlyphFormat::A1) && matches!(self.encoding(), GlyphEncoding::Raw));
        assert!(self.subpixel_phases() == 1 && !self.has_kerning());
        assert!(self.ascii_lo == 0 && self.ascii_hi + 1 == self.count && self.flags & FN_ASCII_DENSE != 0);
        assert!(read_u16(self.bytes, 14) == self.ascii_hi);
        let cell = self.entry_at(0);
        let stride = (cell.width as u32).div_ceil(8) * cell.height as u32;
        let mut i = 0;
        while i < self.count as usize {
            let g = self.entry_at(i);
            assert!(g.advance == cell.advance && g.bearing_x == cell.bearing_x && g.bearing_y == cell.bearing_y);
            assert!(g.width == cell.width && g.height == cell.height && g.data_offset == i as u32 * stride);
            i += 1;
        }
        let mut packed = [0; B];
        let (header, pixels) = packed.split_at_mut(head);
        header.copy_from_slice(self.bytes.split_at(head).0);
        pixels.copy_from_slice(self.bytes.split_at(self.bitmap_offset as usize).1);
        packed
    }

    #[cfg(feature = "misc-fixed")]
    pub(crate) const fn with_cell_index(self, packed: &'a [u8]) -> Self {
        Self { bytes: packed, table_offset: 0,
            bitmap_offset: (LF4_V2_HEADER_SIZE + LF4_COMPACT_ENTRY_SIZE) as u32, ..self }
    }

    #[inline]
    pub const fn version(&self) -> u16 {
        if (self.flags & FN_V2) != 0 {
            LF4_VERSION_V2
        } else {
            LF4_VERSION
        }
    }

    #[inline]
    pub const fn format(&self) -> GlyphFormat {
        if (self.flags & FN_V2) != 0 {
            match self.bytes[24] {
                1 => GlyphFormat::A1,
                2 => GlyphFormat::A2,
                8 => GlyphFormat::A8,
                12 => GlyphFormat::LcdRgb,
                _ => GlyphFormat::A4,
            }
        } else {
            GlyphFormat::A4
        }
    }

    #[inline]
    pub const fn encoding(&self) -> GlyphEncoding {
        if (self.flags & FN_RLE) != 0 {
            GlyphEncoding::Rle
        } else {
            GlyphEncoding::Raw
        }
    }

    #[inline]
    pub const fn subpixel_phases(&self) -> u8 {
        match (self.flags >> 5) & 0x03 {
            1 => 2,
            2 => 4,
            _ => 1,
        }
    }

    #[inline]
    pub const fn advance_is_q2(&self) -> bool {
        (self.flags & FN_Q2) != 0
    }

    #[inline]
    pub const fn compact_index(&self) -> bool {
        (self.flags & FN_COMPACT) != 0
    }

    #[inline]
    pub const fn has_kerning(&self) -> bool {
        (self.flags & FN_HAS_KERN) != 0
    }

    #[inline]
    pub const fn ascent(&self) -> i16 {
        read_i16(self.bytes, 8)
    }

    #[inline]
    pub const fn descent(&self) -> u16 {
        read_u16(self.bytes, 10)
    }

    #[inline]
    pub const fn line_gap(&self) -> u16 {
        read_u16(self.bytes, 12)
    }

    #[inline]
    pub const fn line_height(&self) -> u32 {
        let ascent = self.ascent();
        let asc = if ascent > 0 { ascent as u32 } else { 0 };
        asc + (self.descent() as u32) + (self.line_gap() as u32)
    }

    #[inline]
    pub const fn glyph_count(&self) -> u16 {
        self.count
    }

    /// Common advance of all glyphs, including the fallback. A bitmap display
    /// can determine this once while its face is being constructed in flash.
    pub const fn uniform_advance(&self) -> Option<u16> {
        let advance = self.entry_at(0).advance;
        if self.table_offset == 0 { return Some(advance); }
        let mut i = 1;
        while i < self.count as usize {
            if self.entry_at(i).advance != advance {
                return None;
            }
            i += 1;
        }
        Some(advance)
    }

    #[inline]
    pub const fn overhang_px(&self) -> u32 {
        self.overhang_px
    }

    #[inline]
    pub fn kerning(&self, left: char, right: char) -> i16 {
        let l = left as u32;
        if !self.has_kerning() || l < self.kern_min_left || l > self.kern_max_left {
            return 0;
        }
        let kern_offset = read_u32(self.bytes, 28) as usize;
        let kern_count = read_u32(self.bytes, kern_offset) as usize;
        let target = (l, right as u32);
        let mut lo = 0usize;
        let mut hi = kern_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let off = kern_offset + 4 + mid * LF4_KERN_ENTRY_SIZE;
            let k = (read_u32(self.bytes, off), read_u32(self.bytes, off + 4));
            if k < target {
                lo = mid + 1;
            } else if k > target {
                hi = mid;
            } else {
                return read_i16(self.bytes, off + 8);
            }
        }
        0
    }

    const fn index_stride(&self) -> usize {
        if self.compact_index() { LF4_COMPACT_ENTRY_SIZE } else { LF4_ENTRY_SIZE }
    }

    const fn entry_at(&self, i: usize) -> GlyphMetrics {
        if self.table_offset == 0 { self.cell_at(i) } else {
            read_entry_mode(self.bytes, self.table_offset as usize + i * self.index_stride(), self.compact_index())
        }
    }

    const fn cell_at(&self, i: usize) -> GlyphMetrics {
        let mut entry = read_compact_entry(self.bytes, LF4_V2_HEADER_SIZE);
        entry.unicode = if i == self.ascii_hi as usize { self.max_unicode } else {
            self.ascii_first as u32 + i as u32
        };
        entry.data_offset = i as u32 * entry.height as u32 * (entry.width as u32).div_ceil(8);
        entry
    }

    /// A packed strike contains consecutive ASCII cells and one fallback cell.
    pub const fn packed_cells(&self) -> Option<FixedCells<'a>> {
        if self.table_offset != 0 || self.advance_is_q2() { return None; }
        let cell = self.cell_at(0);
        Some(FixedCells {
            pixels: self.bytes.split_at(self.bitmap_offset as usize).1,
            first: self.ascii_first, count: self.ascii_hi, cell,
            fallback: self.max_unicode,
        })
    }

    pub fn lookup_exact_entry(&self, ch: char) -> Option<GlyphMetrics> {
        let target = ch as u32;
        if target > self.max_unicode { return None; }
        if (0x20..=0x7e).contains(&target) && self.flags & FN_ASCII_DENSE != 0 {
            let i = target.checked_sub(u32::from(self.ascii_first))?;
            return (i < u32::from(self.ascii_hi - self.ascii_lo))
                .then(|| self.entry_at(self.ascii_lo as usize + i as usize));
        }
        if self.table_offset == 0 {
            return (target == self.max_unicode).then(|| self.cell_at(self.ascii_hi as usize));
        }
        let (mut lo, mut hi) = if target > 0x7e && self.ascii_hi > self.ascii_lo {
            (self.ascii_hi as usize, self.count as usize)
        } else if target < 0x20 {
            (0, self.ascii_lo as usize)
        } else if self.ascii_hi > self.ascii_lo {
            (self.ascii_lo as usize, self.ascii_hi as usize)
        } else {
            (0, self.count as usize)
        };
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let off = self.table_offset as usize + mid * self.index_stride();
            match peek_unicode(self.bytes, off).cmp(&target) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return Some(self.entry_at(mid)),
            }
        }
        None
    }

    #[inline]
    pub fn lookup_exact(&self, ch: char) -> Option<GlyphBitmap<'a>> {
        self.lookup_exact_entry(ch).map(|e| self.glyph_at(e))
    }

    pub(crate) fn fallback_glyph(&self) -> GlyphBitmap<'a> {
        self.glyph_at(self.entry_at(read_u16(self.bytes, 14) as usize))
    }

    pub fn lookup_or_fallback(&self, ch: char) -> (GlyphBitmap<'a>, bool) {
        if let Some(g) = self.lookup_exact(ch) {
            return (g, false);
        }
        (self.fallback_glyph(), true)
    }

    pub fn glyph_at(&self, metrics: GlyphMetrics) -> GlyphBitmap<'a> {
        let row_bytes = self.format().row_bytes(metrics.width);
        let raw_len = row_bytes * (metrics.height as usize) * usize::from(self.subpixel_phases());
        if raw_len == 0 {
            return GlyphBitmap { metrics, data: &[] };
        }
        let start = (self.bitmap_offset as usize) + (metrics.data_offset as usize);
        match self.encoding() {
            GlyphEncoding::Raw => GlyphBitmap {
                metrics,
                data: &self.bytes[start..start + raw_len],
            },
            GlyphEncoding::Rle => {
                let rle_len = usize::from(read_u16(self.bytes, start));
                GlyphBitmap {
                    metrics,
                    data: &self.bytes[start + 2..start + 2 + rle_len],
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct FixedCells<'a> {
    pixels: &'a [u8],
    first: u8,
    count: u16,
    cell: GlyphMetrics,
    fallback: u32,
}

impl<'a> FixedCells<'a> {
    pub fn advance(&self) -> u16 { self.cell.advance }
    pub fn contains(&self, ch: char) -> bool {
        (ch as u32).wrapping_sub(u32::from(self.first)) < u32::from(self.count)
            || ch as u32 == self.fallback
    }

    pub fn glyph(&self, ch: char) -> GlyphBitmap<'a> {
        let index = (ch as u32).wrapping_sub(u32::from(self.first)).min(u32::from(self.count));
        let stride = usize::from(self.cell.width).div_ceil(8) * usize::from(self.cell.height);
        let start = index as usize * stride;
        let metrics = GlyphMetrics {
            unicode: if index == u32::from(self.count) { self.fallback } else { ch as u32 },
            data_offset: start as u32, ..self.cell
        };
        GlyphBitmap { metrics, data: &self.pixels[start..start + stride] }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct FontSet<'a> {
    slots: [Lf4Font<'a>; FONT_SLOTS],
    fallback: Option<Lf4Font<'a>>,
}

impl<'a> FontSet<'a> {
    #[inline]
    pub const fn new(body16: Lf4Font<'a>, small12: Lf4Font<'a>) -> Self {
        let mut result = Self::single(body16);
        if FONT_SLOTS > 1 {
            result.slots[slot_index(FontId::Small12)] = small12;
        }
        result
    }

    #[inline]
    pub const fn single(font: Lf4Font<'a>) -> Self {
        Self {
            slots: [font; FONT_SLOTS],
            fallback: None,
        }
    }

    #[inline]
    pub const fn with_slot(mut self, id: FontId, font: Lf4Font<'a>) -> Self {
        if (id.0 as usize) < FONT_SLOTS {
            self.slots[id.0 as usize] = font;
        }
        self
    }

    #[inline]
    pub const fn with_title(self, font: Lf4Font<'a>) -> Self {
        self.with_slot(FontId::Title20, font)
    }

    #[inline]
    pub const fn with_display(self, font: Lf4Font<'a>) -> Self {
        self.with_slot(FontId::Display28, font)
    }

    #[inline]
    pub const fn with_fallback(mut self, font: Lf4Font<'a>) -> Self {
        self.fallback = Some(font);
        self
    }

    #[inline]
    pub const fn fallback(&self) -> Option<&Lf4Font<'a>> {
        self.fallback.as_ref()
    }

    #[inline]
    pub const fn get(&self, id: FontId) -> &Lf4Font<'a> {
        &self.slots[slot_index(id)]
    }

    #[inline]
    pub const fn body16(&self) -> &Lf4Font<'a> {
        &self.slots[0]
    }

    #[inline]
    pub const fn small12(&self) -> &Lf4Font<'a> {
        &self.slots[slot_index(FontId::Small12)]
    }
}

/// Static format, compression, phase, and advance-precision metadata for a resolved font face.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct FaceInfo {
    pub format: GlyphFormat,
    pub encoding: GlyphEncoding,
    pub phases: u8,
    pub advance_q2: bool,
}

/// Glyph metrics paired with the resolving face's encoding/format descriptor.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ResolvedGlyph {
    pub metrics: GlyphMetrics,
    pub info: FaceInfo,
    pub from_fallback: bool,
}

/// Computes the vertical overhang pixels beyond `[0, lh)` for a glyph entry.
#[inline]
pub(crate) const fn glyph_overhang_px(entry: &GlyphMetrics, ascent_pos: i32, lh: i32) -> u32 {
    let top_over = (entry.bearing_y as i32) - ascent_pos;
    let bot_over = (ascent_pos - (entry.bearing_y as i32) + (entry.height as i32)) - lh;
    let max_over = if top_over > bot_over {
        top_over
    } else {
        bot_over
    };
    if max_over <= 0 { 0 } else { max_over as u32 }
}

/// Unified read/stream font face abstraction spanning XIP slice fonts and non-XIP storage fonts.
pub trait FontFace {
    type Error;

    fn ascent(&self) -> i16;
    fn descent(&self) -> u16;
    fn line_gap(&self) -> u16;
    fn line_height(&self) -> u32;
    /// Upper bound on ink outside the face's own line box, in either vertical direction.
    /// A known bound lets band renderers skip lines without reading glyph metrics.
    fn overhang_px(&self) -> u32 {
        u32::MAX
    }
    fn face_info(&self) -> FaceInfo;
    fn has_kerning(&self) -> bool;
    fn kerning(&self, left: char, right: char) -> Result<i16, Self::Error>;
    fn lookup_exact_metrics(&self, ch: char) -> Result<Option<GlyphMetrics>, Self::Error>;
    fn fallback_metrics(&self) -> Result<GlyphMetrics, Self::Error>;
    fn with_glyph_bytes<R>(
        &self,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error>;

    fn cache_stats(&self) -> FontCacheStats {
        FontCacheStats::default()
    }

    fn clear_caches(&self) {}
}

/// All glyphs are placed on the primary baseline, even when resolved by a fallback face.
pub(crate) fn face_overhang_pad<F: FontFace>(primary: &F, fallback: Option<&F>) -> u32 {
    let line_height = primary.line_height().max(1);
    let pad = (line_height / 2).max(8).max(primary.overhang_px());
    let Some(fallback) = fallback else { return pad };
    let ascent = i64::from(primary.ascent().max(0));
    let fallback_ascent = i64::from(fallback.ascent().max(0));
    let below_baseline = i64::from(line_height) - ascent;
    let fallback_below = i64::from(fallback.line_height().max(1)) - fallback_ascent;
    let extra = (fallback_ascent - ascent)
        .max(fallback_below - below_baseline)
        .max(0);
    pad.max((i64::from(fallback.overhang_px()) + extra).min(i64::from(u32::MAX)) as u32)
}

impl FontFace for Lf4Font<'_> {
    type Error = core::convert::Infallible;

    #[inline(always)]
    fn ascent(&self) -> i16 {
        Lf4Font::ascent(self)
    }

    #[inline(always)]
    fn descent(&self) -> u16 {
        Lf4Font::descent(self)
    }

    #[inline(always)]
    fn line_gap(&self) -> u16 {
        Lf4Font::line_gap(self)
    }

    #[inline(always)]
    fn line_height(&self) -> u32 {
        Lf4Font::line_height(self)
    }

    #[inline(always)]
    fn overhang_px(&self) -> u32 {
        Lf4Font::overhang_px(self)
    }

    #[inline(always)]
    fn face_info(&self) -> FaceInfo {
        FaceInfo {
            format: self.format(),
            encoding: self.encoding(),
            phases: self.subpixel_phases(),
            advance_q2: self.advance_is_q2(),
        }
    }

    #[inline(always)]
    fn has_kerning(&self) -> bool {
        Lf4Font::has_kerning(self)
    }

    #[inline(always)]
    fn kerning(&self, left: char, right: char) -> Result<i16, Self::Error> {
        Ok(Lf4Font::kerning(self, left, right))
    }

    #[inline(always)]
    fn lookup_exact_metrics(&self, ch: char) -> Result<Option<GlyphMetrics>, Self::Error> {
        Ok(self.lookup_exact_entry(ch))
    }

    #[inline(always)]
    fn fallback_metrics(&self) -> Result<GlyphMetrics, Self::Error> {
        Ok(self.entry_at(read_u16(self.bytes, 14) as usize))
    }

    #[inline(always)]
    fn with_glyph_bytes<R>(
        &self,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let bmp = self.glyph_at(metrics);
        Ok(f(bmp.data, self.encoding()))
    }
}

/// Unified 4-slot font provider (+ optional fallback face) consumed by layout, rasterizer, and `Engine`.
pub trait FontProvider {
    type Error;

    fn line_height(&self, slot: FontId) -> u32;
    fn ascent(&self, slot: FontId) -> i16;
    fn descent(&self, slot: FontId) -> u16;
    fn line_gap(&self, slot: FontId) -> u16;
    /// Upper bound on ink outside a line, including fallback glyphs on this slot's baseline.
    /// Without a known bound, each band may need to scan every line. Providers backed by
    /// external storage should supply a bound or forward it from the wrapped provider.
    fn overhang_pad(&self, _slot: FontId) -> u32 {
        u32::MAX
    }
    fn has_kerning(&self, slot: FontId) -> bool;
    fn kerning(&self, slot: FontId, left: char, right: char) -> Result<i16, Self::Error>;
    fn has_exact_char(&self, _slot: FontId, _ch: char) -> Result<bool, Self::Error> {
        Ok(true)
    }
    fn resolve_char(&self, slot: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error>;
    fn with_glyph_bytes<R>(
        &self,
        slot: FontId,
        from_fallback: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error>;

    fn begin_frame(&self) {}
    fn begin_band(&self, _band: liuli_core::geometry::Rect) {}
    fn cache_stats(&self) -> FontCacheStats {
        FontCacheStats::default()
    }
    fn clear_caches(&self) {}
    #[inline(always)]
    fn visit_shaped_events(
        &self,
        _slot: FontId,
        _text: &str,
        _opts: crate::layout::TextLayoutOptions,
        _style: crate::layout::ProviderLayoutStyle,
        _on_event: &mut dyn FnMut(crate::layout::ProviderLayoutEvent),
    ) -> Option<Result<liuli_core::layout::TextMeasureOut, Self::Error>> {
        None
    }

    /// A resolved alignment uses physical edges independent of each paragraph's direction.
    fn visit_shaped_events_with_resolved_align(
        &self,
        slot: FontId,
        text: &str,
        opts: crate::layout::TextLayoutOptions,
        style: crate::layout::ProviderLayoutStyle,
        _resolved: bool,
        on_event: &mut dyn FnMut(crate::layout::ProviderLayoutEvent),
    ) -> Option<Result<liuli_core::layout::TextMeasureOut, Self::Error>> {
        self.visit_shaped_events(slot, text, opts, style, on_event)
    }
}

#[inline]
pub(crate) fn resolve_with_faces<Primary: FontFace, Fallback: FontFace<Error = Primary::Error>>(
    primary: &Primary,
    fallback: Option<&Fallback>,
    ch: char,
) -> Result<ResolvedGlyph, Primary::Error> {
    if let Some(metrics) = primary.lookup_exact_metrics(ch)? {
        return Ok(ResolvedGlyph {
            metrics,
            info: primary.face_info(),
            from_fallback: false,
        });
    }
    if let Some(fb) = fallback
        && let Some(metrics) = fb.lookup_exact_metrics(ch)?
    {
        return Ok(ResolvedGlyph {
            metrics,
            info: fb.face_info(),
            from_fallback: true,
        });
    }
    Ok(ResolvedGlyph {
        metrics: primary.fallback_metrics()?,
        info: primary.face_info(),
        from_fallback: false,
    })
}

impl FontProvider for Lf4Font<'_> {
    type Error = core::convert::Infallible;

    #[inline(always)]
    fn line_height(&self, _: FontId) -> u32 {
        Lf4Font::line_height(self)
    }

    #[inline(always)]
    fn ascent(&self, _: FontId) -> i16 {
        Lf4Font::ascent(self)
    }

    #[inline(always)]
    fn descent(&self, _: FontId) -> u16 {
        Lf4Font::descent(self)
    }

    #[inline(always)]
    fn line_gap(&self, _: FontId) -> u16 {
        Lf4Font::line_gap(self)
    }

    #[inline(always)]
    fn overhang_pad(&self, _: FontId) -> u32 {
        face_overhang_pad(self, None)
    }

    #[inline(always)]
    fn has_kerning(&self, _: FontId) -> bool {
        Lf4Font::has_kerning(self)
    }

    #[inline(always)]
    fn kerning(&self, _: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        Ok(Lf4Font::kerning(self, left, right))
    }

    #[inline(always)]
    fn has_exact_char(&self, _: FontId, ch: char) -> Result<bool, Self::Error> {
        Ok(self.lookup_exact_metrics(ch)?.is_some())
    }

    #[inline(always)]
    fn resolve_char(&self, _: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        resolve_with_faces::<Lf4Font<'_>, Lf4Font<'_>>(self, None, ch)
    }

    #[inline(always)]
    fn with_glyph_bytes<R>(
        &self,
        _: FontId,
        _: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        <Self as FontFace>::with_glyph_bytes(self, metrics, f)
    }
}

impl FontProvider for FontSet<'_> {
    type Error = core::convert::Infallible;

    #[inline(always)]
    fn line_height(&self, slot: FontId) -> u32 {
        self.get(slot).line_height()
    }

    #[inline(always)]
    fn ascent(&self, slot: FontId) -> i16 {
        self.get(slot).ascent()
    }

    #[inline(always)]
    fn descent(&self, slot: FontId) -> u16 {
        self.get(slot).descent()
    }

    #[inline(always)]
    fn line_gap(&self, slot: FontId) -> u16 {
        self.get(slot).line_gap()
    }

    #[inline(always)]
    fn overhang_pad(&self, slot: FontId) -> u32 {
        face_overhang_pad(self.get(slot), self.fallback())
    }

    #[inline(always)]
    fn has_kerning(&self, slot: FontId) -> bool {
        self.get(slot).has_kerning()
    }

    #[inline(always)]
    fn kerning(&self, slot: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        Ok(self.get(slot).kerning(left, right))
    }

    #[inline(always)]
    fn has_exact_char(&self, slot: FontId, ch: char) -> Result<bool, Self::Error> {
        if self.get(slot).lookup_exact(ch).is_some() {
            return Ok(true);
        }
        Ok(self
            .fallback()
            .is_some_and(|fb| fb.lookup_exact(ch).is_some()))
    }

    #[inline(always)]
    fn resolve_char(&self, slot: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        resolve_with_faces(self.get(slot), self.fallback(), ch)
    }

    #[inline(always)]
    fn with_glyph_bytes<R>(
        &self,
        slot: FontId,
        from_fallback: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let face = if from_fallback {
            self.fallback().unwrap_or_else(|| self.get(slot))
        } else {
            self.get(slot)
        };
        FontFace::with_glyph_bytes(face, metrics, f)
    }
}

impl<
    R: crate::storage::ReadAt,
    const ANCHORS: usize,
    const METRICS: usize,
    const GLYPHS: usize,
    const PAGES: usize,
> FontProvider for crate::cache::StreamingFont<'_, R, ANCHORS, METRICS, GLYPHS, PAGES>
{
    type Error = crate::storage::ReadError<R::Error>;

    fn line_height(&self, _: FontId) -> u32 {
        FontFace::line_height(self)
    }

    fn ascent(&self, _: FontId) -> i16 {
        FontFace::ascent(self)
    }

    fn descent(&self, _: FontId) -> u16 {
        FontFace::descent(self)
    }

    fn line_gap(&self, _: FontId) -> u16 {
        FontFace::line_gap(self)
    }

    fn overhang_pad(&self, _: FontId) -> u32 {
        face_overhang_pad(self, None)
    }

    fn has_kerning(&self, _: FontId) -> bool {
        FontFace::has_kerning(self)
    }

    fn kerning(&self, _: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        FontFace::kerning(self, left, right)
    }

    fn has_exact_char(&self, _: FontId, ch: char) -> Result<bool, Self::Error> {
        Ok(self.lookup_exact_metrics(ch)?.is_some())
    }

    fn resolve_char(&self, _: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        resolve_with_faces::<Self, Self>(self, None, ch)
    }

    fn with_glyph_bytes<Res>(
        &self,
        _: FontId,
        _: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> Res,
    ) -> Result<Res, Self::Error> {
        FontFace::with_glyph_bytes(self, metrics, f)
    }

    fn cache_stats(&self) -> FontCacheStats {
        self.stats()
    }

    fn clear_caches(&self) {
        FontFace::clear_caches(self);
    }
}

/// Per-slot backing source in [`HybridFontSet`]: either zero-copy internal XIP or external streaming storage.
pub enum FontSlot<'a, S> {
    Xip(Lf4Font<'a>),
    Stream(&'a S),
}

impl<'a, S> Copy for FontSlot<'a, S> {}
impl<'a, S> Clone for FontSlot<'a, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, S: FontFace> FontFace for FontSlot<'a, S> {
    type Error = S::Error;

    fn ascent(&self) -> i16 {
        match self {
            Self::Xip(f) => f.ascent(),
            Self::Stream(s) => s.ascent(),
        }
    }

    fn descent(&self) -> u16 {
        match self {
            Self::Xip(f) => f.descent(),
            Self::Stream(s) => s.descent(),
        }
    }

    fn line_gap(&self) -> u16 {
        match self {
            Self::Xip(f) => f.line_gap(),
            Self::Stream(s) => s.line_gap(),
        }
    }

    fn line_height(&self) -> u32 {
        match self {
            Self::Xip(f) => f.line_height(),
            Self::Stream(s) => s.line_height(),
        }
    }

    fn overhang_px(&self) -> u32 {
        match self {
            Self::Xip(f) => f.overhang_px(),
            Self::Stream(s) => s.overhang_px(),
        }
    }

    fn face_info(&self) -> FaceInfo {
        match self {
            Self::Xip(f) => f.face_info(),
            Self::Stream(s) => s.face_info(),
        }
    }

    fn has_kerning(&self) -> bool {
        match self {
            Self::Xip(f) => f.has_kerning(),
            Self::Stream(s) => s.has_kerning(),
        }
    }

    fn kerning(&self, left: char, right: char) -> Result<i16, Self::Error> {
        match self {
            Self::Xip(f) => Ok(f.kerning(left, right)),
            Self::Stream(s) => s.kerning(left, right),
        }
    }

    fn lookup_exact_metrics(&self, ch: char) -> Result<Option<GlyphMetrics>, Self::Error> {
        match self {
            Self::Xip(f) => Ok(f.lookup_exact(ch).map(|g| g.metrics)),
            Self::Stream(s) => s.lookup_exact_metrics(ch),
        }
    }

    fn fallback_metrics(&self) -> Result<GlyphMetrics, Self::Error> {
        match self {
            Self::Xip(f) => {
                let Ok(m) = <Lf4Font<'_> as FontFace>::fallback_metrics(f);
                Ok(m)
            }
            Self::Stream(s) => s.fallback_metrics(),
        }
    }

    fn with_glyph_bytes<R>(
        &self,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        match self {
            Self::Xip(lf4) => {
                let bmp = lf4.glyph_at(metrics);
                Ok(f(bmp.data, lf4.encoding()))
            }
            Self::Stream(s) => s.with_glyph_bytes(metrics, f),
        }
    }

    fn cache_stats(&self) -> FontCacheStats {
        match self {
            Self::Xip(_) => FontCacheStats::default(),
            Self::Stream(s) => s.cache_stats(),
        }
    }

    fn clear_caches(&self) {
        if let Self::Stream(s) = self {
            s.clear_caches();
        }
    }
}

/// Hot/cold 4-slot font provider mixing fast XIP slice fonts with streaming non-XIP faces.
pub struct HybridFontSet<'a, S> {
    slots: [FontSlot<'a, S>; FONT_SLOTS],
    fallback: Option<FontSlot<'a, S>>,
}

impl<'a, S> Copy for HybridFontSet<'a, S> {}
impl<'a, S> Clone for HybridFontSet<'a, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, S> HybridFontSet<'a, S> {
    pub const fn from_xip(set: FontSet<'a>) -> Self {
        let mut slots = [FontSlot::Xip(set.slots[0]); FONT_SLOTS];
        let mut i = 1;
        while i < FONT_SLOTS {
            slots[i] = FontSlot::Xip(set.slots[i]);
            i += 1;
        }
        Self {
            slots,
            fallback: match set.fallback {
                Some(f) => Some(FontSlot::Xip(f)),
                None => None,
            },
        }
    }

    pub const fn streaming(stream: &'a S) -> Self {
        Self {
            slots: [FontSlot::Stream(stream); FONT_SLOTS],
            fallback: None,
        }
    }

    pub const fn with_slot(mut self, id: FontId, slot: FontSlot<'a, S>) -> Self {
        if (id.0 as usize) < FONT_SLOTS {
            self.slots[id.0 as usize] = slot;
        }
        self
    }

    pub const fn with_xip_slot(self, id: FontId, font: Lf4Font<'a>) -> Self {
        self.with_slot(id, FontSlot::Xip(font))
    }

    pub const fn with_stream_slot(self, id: FontId, stream: &'a S) -> Self {
        self.with_slot(id, FontSlot::Stream(stream))
    }

    pub const fn with_stream_fallback(mut self, stream: &'a S) -> Self {
        self.fallback = Some(FontSlot::Stream(stream));
        self
    }

    pub const fn with_xip_fallback(mut self, font: Lf4Font<'a>) -> Self {
        self.fallback = Some(FontSlot::Xip(font));
        self
    }

    pub const fn get(&self, id: FontId) -> FontSlot<'a, S> {
        self.slots[slot_index(id)]
    }
}

impl<S: FontFace> FontProvider for HybridFontSet<'_, S> {
    type Error = S::Error;

    fn line_height(&self, slot: FontId) -> u32 {
        self.slots[slot_index(slot)].line_height()
    }

    fn ascent(&self, slot: FontId) -> i16 {
        self.slots[slot_index(slot)].ascent()
    }

    fn descent(&self, slot: FontId) -> u16 {
        self.slots[slot_index(slot)].descent()
    }

    fn line_gap(&self, slot: FontId) -> u16 {
        self.slots[slot_index(slot)].line_gap()
    }

    fn overhang_pad(&self, slot: FontId) -> u32 {
        face_overhang_pad(&self.slots[slot_index(slot)], self.fallback.as_ref())
    }

    fn has_kerning(&self, slot: FontId) -> bool {
        self.slots[slot_index(slot)].has_kerning()
    }

    fn kerning(&self, slot: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        self.slots[slot_index(slot)].kerning(left, right)
    }

    fn has_exact_char(&self, slot: FontId, ch: char) -> Result<bool, Self::Error> {
        if self.slots[slot_index(slot)]
            .lookup_exact_metrics(ch)?
            .is_some()
        {
            return Ok(true);
        }
        if let Some(fb) = &self.fallback {
            return Ok(fb.lookup_exact_metrics(ch)?.is_some());
        }
        Ok(false)
    }

    fn resolve_char(&self, slot: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        resolve_with_faces(&self.slots[slot_index(slot)], self.fallback.as_ref(), ch)
    }

    fn with_glyph_bytes<R>(
        &self,
        slot: FontId,
        from_fallback: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let face = if from_fallback {
            self.fallback
                .as_ref()
                .unwrap_or(&self.slots[slot_index(slot)])
        } else {
            &self.slots[slot_index(slot)]
        };
        FontFace::with_glyph_bytes(face, metrics, f)
    }

    fn cache_stats(&self) -> FontCacheStats {
        let mut seen: [*const S; liuli_core::capacity::FONT_SLOTS + 1] =
            [core::ptr::null(); liuli_core::capacity::FONT_SLOTS + 1];
        let mut count = 0usize;
        let mut total = FontCacheStats::default();
        for slot in self.slots.iter().chain(self.fallback.iter()) {
            if let FontSlot::Stream(s) = *slot {
                let ptr = core::ptr::from_ref(s);
                if !seen[..count].contains(&ptr) && count < seen.len() {
                    seen[count] = ptr;
                    count += 1;
                    total = total.saturating_add(s.cache_stats());
                }
            }
        }
        total
    }

    fn clear_caches(&self) {
        for slot in &self.slots {
            slot.clear_caches();
        }
        if let Some(fb) = &self.fallback {
            fb.clear_caches();
        }
    }
}

impl<S: FontFace> liuli_core::layout::TextMeasurer for HybridFontSet<'_, S> {
    fn line_height(&self, font: FontId) -> u32 {
        FontProvider::line_height(self, font)
    }

    fn ascent(&self, font: FontId) -> u16 {
        FontProvider::ascent(self, font).max(0) as u16
    }

    fn measure(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> liuli_core::layout::TextMeasureOut {
        match crate::layout::measure_text_provider(
            self,
            spec.font,
            text,
            crate::layout::TextLayoutOptions {
                max_width: spec.max_width,
                max_lines: spec.max_lines,
                ellipsis: spec.ellipsis.is_enabled(),
                align: spec.align,
            },
            crate::layout::ProviderLayoutStyle {
                wrap: spec.wrap,
                letter_spacing: spec.letter_spacing,
                line_spacing: spec.line_spacing,
                vis_y: None,
                ellipsis_mode: Some(spec.ellipsis),
            },
        ) {
            Ok(out) => out,
            Err(_) => liuli_core::layout::TextMeasureOut {
                size: liuli_core::geometry::Size::new(
                    0,
                    FontProvider::line_height(self, spec.font),
                ),
                ink: liuli_core::geometry::Rect::ZERO,
                lines: 1,
                cacheable: false,
            },
        }
    }
}

const ZERO_METRICS: GlyphMetrics = GlyphMetrics {
    unicode: 0,
    advance: 0,
    bearing_x: 0,
    bearing_y: 0,
    width: 0,
    height: 0,
    data_offset: 0,
};

#[inline]
const fn peek_unicode(bytes: &[u8], off: usize) -> u32 {
    if off + 4 > bytes.len() {
        return 0;
    }
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

#[inline]
pub(crate) const fn read_entry(bytes: &[u8], off: usize) -> GlyphMetrics {
    let Some((_, tail)) = bytes.split_at_checked(off) else { return ZERO_METRICS; };
    let Some(bytes) = tail.first_chunk::<LF4_ENTRY_SIZE>() else { return ZERO_METRICS; };
    GlyphMetrics {
        unicode: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        advance: u16::from_le_bytes([bytes[4], bytes[5]]),
        bearing_x: i16::from_le_bytes([bytes[6], bytes[7]]),
        bearing_y: i16::from_le_bytes([bytes[8], bytes[9]]),
        width: u16::from_le_bytes([bytes[10], bytes[11]]),
        height: u16::from_le_bytes([bytes[12], bytes[13]]),
        data_offset: u32::from_le_bytes([
            bytes[16],
            bytes[17],
            bytes[18],
            bytes[19],
        ]),
    }
}

#[inline]
pub(crate) const fn read_compact_entry(bytes: &[u8], off: usize) -> GlyphMetrics {
    let Some((_, tail)) = bytes.split_at_checked(off) else { return ZERO_METRICS; };
    let Some(bytes) = tail.first_chunk::<LF4_COMPACT_ENTRY_SIZE>() else { return ZERO_METRICS; };
    let data_offset = (bytes[9] as u32)
        | ((bytes[10] as u32) << 8)
        | ((bytes[11] as u32) << 16);
    GlyphMetrics {
        unicode: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        advance: bytes[4] as u16,
        bearing_x: (bytes[5] as i8) as i16,
        bearing_y: (bytes[6] as i8) as i16,
        width: bytes[7] as u16,
        height: bytes[8] as u16,
        data_offset,
    }
}

#[inline]
pub(crate) const fn read_entry_mode(bytes: &[u8], off: usize, compact: bool) -> GlyphMetrics {
    if compact {
        read_compact_entry(bytes, off)
    } else {
        read_entry(bytes, off)
    }
}

#[inline]
const fn read_u16(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

#[inline]
const fn read_i16(bytes: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([bytes[off], bytes[off + 1]])
}

#[inline]
const fn read_u32(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}
