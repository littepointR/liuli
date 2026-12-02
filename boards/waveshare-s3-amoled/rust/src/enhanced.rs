use core::alloc::{GlobalAlloc, Layout};
use core::cell::RefCell;
use liuli::prelude::*;
use liuli::text::{FontProvider, GlyphEncoding, GlyphMetrics, ResolvedGlyph};
extern crate alloc;
unsafe extern "C" {
    fn board_alloc(size: usize, alignment: usize) -> *mut u8;
    fn board_free(ptr: *mut u8);
    fn board_read_font(offset: usize, data: *mut u8, len: usize) -> i32;
    #[cfg(feature = "diagnostics")]
    fn board_font_metrics(reads: u64, bytes: u64, hits: u64, cache_size: usize);
}
struct Psram;
// ESP-IDF heap_caps_aligned_alloc honors the supplied alignment and supports
// concurrent callers. All live allocations belong to this allocator.
unsafe impl GlobalAlloc for Psram {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { board_alloc(layout.size().max(1), layout.align().max(4)) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        unsafe { board_free(ptr) }
    }
}
#[global_allocator]
static ALLOCATOR: Psram = Psram;
struct Partition(usize);
impl ReadAt for Partition {
    type Error = i32;
    fn byte_len(&self) -> usize {
        self.0
    }
    fn read_at(&mut self, offset: usize, out: &mut [u8]) -> Result<usize, i32> {
        let n = out.len().min(self.0.saturating_sub(offset));
        let result = unsafe { board_read_font(offset, out.as_mut_ptr(), n) };
        if result == 0 { Ok(n) } else { Err(result) }
    }
}
struct ReaderState<'a> {
    font: StoredFont<BlockCache<'a, Partition, 8>>,
    scratch: [u8; 512],
    #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
    band: u32,
    #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
    seen: alloc::vec::Vec<(u32, u32)>,
    #[cfg(feature = "diagnostics")]
    cross_band: u32,
    #[cfg(feature = "diagnostics")]
    requests: u32,
    #[cfg(feature = "diagnostics")]
    baseline: IoMetrics,
}

pub struct Reader<'a, 'f> {
    mapped: core::ops::Range<usize>,
    fonts: FontSet<'f>,
    state: RefCell<ReaderState<'a>>,
}
impl<'a, 'f> Reader<'a, 'f> {
    pub fn new(
        mapped: &[u8],
        cache: &'a mut [u8],
        fonts: FontSet<'f>,
    ) -> Result<Self, ReadError<i32>> {
        #[cfg(feature = "diagnostics")]
        let cache_size = cache.len();
        let font = StoredFont::open(BlockCache::new(Partition(mapped.len()), cache))?;
        #[cfg(feature = "diagnostics")]
        let m = font.source().metrics();
        #[cfg(feature = "diagnostics")]
        unsafe {
            board_font_metrics(m.reads, m.bytes, m.cache_hits, cache_size);
        }
        #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
        let seen = alloc::vec::Vec::with_capacity(font.glyph_count().into());
        let address = mapped.as_ptr() as usize;
        Ok(Self {
            mapped: address..address.saturating_add(mapped.len()),
            fonts,
            state: RefCell::new(ReaderState {
                font,
                scratch: [0; 512],
                #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
                band: 0,
                #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
                seen,
                #[cfg(feature = "diagnostics")]
                cross_band: 0,
                #[cfg(feature = "diagnostics")]
                requests: 0,
                #[cfg(feature = "diagnostics")]
                baseline: m,
            }),
        })
    }
}
impl super::FrameGlyphs for Reader<'_, '_> {
    #[cfg(feature = "diagnostics")]
    fn start(&self) {
        let mut st = self.state.borrow_mut();
        st.baseline = st.font.source().metrics();
        st.cross_band = 0;
        st.requests = 0;
        #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
        {
            st.seen.clear();
            st.band = 0;
        }
    }
    #[cfg(feature = "diagnostics")]
    fn finish(&self) {
        let st = self.state.borrow();
        let m = st.font.source().metrics();
        unsafe {
            board_font_frame(
                st.requests,
                st.cross_band,
                (m.reads - st.baseline.reads) as u32,
                (m.bytes - st.baseline.bytes) as u32,
            );
        }
    }
}
unsafe extern "C" {
    #[cfg(feature = "diagnostics")]
    fn board_font_frame(requests: u32, repeated: u32, reads: u32, bytes: u32);
}
impl FontProvider for Reader<'_, '_> {
    type Error = ReadError<i32>;

    fn line_height(&self, slot: FontId) -> u32 {
        self.fonts.line_height(slot)
    }
    fn ascent(&self, slot: FontId) -> i16 {
        self.fonts.ascent(slot)
    }
    fn descent(&self, slot: FontId) -> u16 {
        self.fonts.descent(slot)
    }
    fn line_gap(&self, slot: FontId) -> u16 {
        self.fonts.line_gap(slot)
    }

    fn overhang_pad(&self, slot: FontId) -> u32 {
        self.fonts.overhang_pad(slot)
    }
    fn has_kerning(&self, slot: FontId) -> bool {
        self.fonts.has_kerning(slot)
    }
    fn kerning(&self, slot: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        Ok(self.fonts.get(slot).kerning(left, right))
    }
    fn has_exact_char(&self, slot: FontId, ch: char) -> Result<bool, Self::Error> {
        Ok(match self.fonts.has_exact_char(slot, ch) {
            Ok(v) => v,
            Err(never) => match never {},
        })
    }
    fn resolve_char(&self, slot: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        Ok(match self.fonts.resolve_char(slot, ch) {
            Ok(v) => v,
            Err(never) => match never {},
        })
    }
    fn begin_band(&self, _: Rect) {
        #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
        {
            self.state.borrow_mut().band += 1;
        }
    }
    fn with_glyph_bytes<R>(
        &self,
        slot: FontId,
        from_fallback: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let Ok(result) =
            self.fonts
                .with_glyph_bytes(slot, from_fallback, metrics, |bytes, encoding| {
                    // Linked and partition-backed fonts can share a slot through fallback.
                    // Only offsets belonging to the mapped partition are valid for this reader.
                    if !self.mapped.contains(&(bytes.as_ptr() as usize)) {
                        return Ok(f(bytes, encoding));
                    }
                    let mut st = self.state.borrow_mut();
                    #[cfg(feature = "diagnostics")]
                    {
                        st.requests += 1;
                    }
                    #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
                    {
                        let key = metrics.unicode;
                        let band = st.band;
                        if let Some((_, last)) = st.seen.iter_mut().find(|(ch, _)| *ch == key) {
                            if *last != band {
                                *last = band;
                                st.cross_band += 1;
                            }
                        } else {
                            st.seen.push((key, band));
                        }
                    }
                    let ReaderState { font, scratch, .. } = &mut *st;
                    let data = font.read_bitmap(metrics, scratch)?.data;
                    Ok(f(data, encoding))
                });
        result
    }
}
pub fn cache() -> alloc::vec::Vec<u8> {
    alloc::vec![0;4096]
}
