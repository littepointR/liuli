use crate::hardware as hw;
use liuli::core::damage::{PendingRepair, RepairWindows};
use liuli::prelude::*;

// DMA launch plus cache barriers, expressed in equivalent RGB565 pixels.
const REPAIR_SETUP_PIXELS: u32 = 256;

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 480;
use liuli::render::accel::AccelerationPolicy;
const UPLOAD: AccelerationPolicy = if cfg!(feature = "software-accel") {
    AccelerationPolicy::Software
} else if cfg!(feature = "required-accel") {
    AccelerationPolicy::Required
} else {
    AccelerationPolicy::Auto
};
const WORDS: usize = (WIDTH * HEIGHT) as usize;
// Relative nanosecond estimates from same-board redraw/copy comparisons.
// PresentCost prices the destination's potential spare-buffer repair separately.
#[cfg(feature = "enhanced")]
const SCROLL_COST: ScrollCopyCost = ScrollCopyCost {
    redraw_pixel: 60,
    blend_pixel: 10,
    copy_pixel: 65,
    copy_row: 5 * WIDTH,
    copy_setup: 0,
};
pub const FIRST: usize = 0xc000_0000;
pub const SECOND: usize = 0xc00c_0000;
// Exclusive elapsed cycles for operations in the display backend.
#[cfg(feature = "frame-profile")]
#[derive(Default)]
pub struct DisplaySample {
    pub wait: u32,
    pub cache: u32,
    pub write: u32,
    pub swap: u32,
    pub repair_pixels: u32,
    pub cpu_uploads: u32,
    pub dma_uploads: u32,
}
macro_rules! measured {
    ($this:expr, $stage:ident, $op:expr) => {{
        #[cfg(feature = "frame-profile")]
        let start = hw::cycles();
        let value = $op;
        #[cfg(feature = "frame-profile")]
        {
            $this.sample.$stage += hw::cycles().wrapping_sub(start);
        }
        value
    }};
}
fn pixel_offset(rect: Rect) -> usize {
    (rect.y as usize * WIDTH as usize + rect.x as usize) * 2
}

// The BSP rounds both ends to cache lines. For almost-full rows a single
// contiguous range is cheaper than issuing two barriers per row.
fn cache_window(base: usize, rect: Rect, maintain: fn(usize, usize)) {
    let first = base + pixel_offset(rect);
    let stride = WIDTH as usize * 2;
    let len = rect.w as usize * 2;
    if rect.w + 32 >= WIDTH {
        maintain(first, (rect.h as usize - 1) * stride + len);
    } else {
        for y in 0..rect.h as usize {
            maintain(first + y * stride, len);
        }
    }
}
pub struct Display {
    #[cfg(feature = "frame-profile")]
    pub sample: DisplaySample,
    #[cfg(feature = "enhanced")]
    scroll_history: ScrollHistory,
    front: usize,
    back: usize,
    dirty: RepairWindows,
    stale: PendingRepair,
    dma_available: bool,
    lit: bool,
}
impl Display {
    pub fn new() -> Result<Self, u32> {
        // Both disjoint buffers have the same contents before the first incremental frame.
        for base in [FIRST, SECOND] {
            hw::clean_invalidate_cache(base, WORDS * 2);
            hw::dma2d_fill(base, WIDTH, HEIGHT, 0, 0)?;
            hw::clean_invalidate_cache(base, WORDS * 2);
        }
        hw::panel(FIRST)?;
        Ok(Self {
            #[cfg(feature = "frame-profile")]
            sample: DisplaySample::default(),
            #[cfg(feature = "enhanced")]
            scroll_history: ScrollHistory::new(SCROLL_COST),
            front: FIRST,
            back: SECOND,
            dirty: RepairWindows::default(),
            stale: PendingRepair::default(),
            dma_available: true,
            lit: false,
        })
    }
    fn next_stale(&mut self, write: Rect) -> PendingRepair {
        if let Some(rest) = self.stale.excluding(write) {
            return rest;
        }
        self.repair_spare();
        PendingRepair::default()
    }

    // Both operations use the same coherent DMA protocol. Source data in the
    // committed SDRAM buffer is already clean; callers clean CPU-produced bands.
    fn dma_to_back(&mut self, src: usize, src_off: u32, to: Rect) -> Result<(), u32> {
        measured!(
            self,
            cache,
            cache_window(self.back, to, hw::clean_invalidate_cache)
        );
        hw::dma2d_copy_async(
            src,
            self.back + pixel_offset(to),
            to.w,
            to.h,
            src_off,
            WIDTH - to.w,
        );
        let result = measured!(self, wait, hw::dma2d_wait());
        measured!(
            self,
            cache,
            cache_window(self.back, to, hw::clean_invalidate_cache)
        );
        if result.is_err() {
            self.dma_available = false;
        }
        result
    }

    fn repair_spare(&mut self) {
        self.repair_while(core::num::NonZeroU32::MAX, || true)
    }
    pub fn repair_idle(&mut self, idle: impl FnMut() -> bool) {
        self.repair_while(core::num::NonZeroU32::new(8).unwrap(), idle)
    }
    fn repair_while(&mut self, rows: core::num::NonZeroU32, mut allowed: impl FnMut() -> bool) {
        while !self.stale.as_slice().is_empty() && allowed() {
            let mut rest = self.stale;
            let rect = rest.take_band(rows).unwrap();
            let off = pixel_offset(rect);
            // On a failed transfer the destination may contain a partial copy.
            // Restore the entire inherited band before retiring its pending region.
            if !self.dma_available
                || self
                    .dma_to_back(self.front + off, WIDTH - rect.w, rect)
                    .is_err()
            {
                measured!(self, write, {
                    for row in 0..rect.h as usize {
                        let offset = off + row * WIDTH as usize * 2;
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                (self.front + offset) as *const u16,
                                (self.back + offset) as *mut u16,
                                rect.w as usize,
                            );
                        }
                    }
                });
                measured!(self, cache, cache_window(self.back, rect, hw::clean_cache));
            }
            #[cfg(feature = "frame-profile")]
            {
                self.sample.repair_pixels += rect.w * rect.h;
            }
            self.stale = rest;
        }
    }
    #[cfg(feature = "diagnostics")]
    pub fn front(&self) -> usize {
        self.front
    }
    /// Lossless SWD snapshot in the unused SDRAM gap before the UI heap.
    /// Each word holds a run length in its upper half and an RGB565 pixel below.
    #[cfg(feature = "diagnostics")]
    pub fn snapshot(&self) -> u32 {
        // LTDC reads the committed front.
        const CAPTURE: usize = 0xc018_0000;
        const LIMIT: usize = (0xc020_0000 - CAPTURE) / 4;
        let pixels = unsafe { core::slice::from_raw_parts(self.front as *const u16, WORDS) };
        let mut start = 0;
        let mut count = 0;
        while start < pixels.len() {
            let color = pixels[start];
            let mut end = start + 1;
            while end < pixels.len() && end - start < u16::MAX as usize && pixels[end] == color {
                end += 1;
            }
            if count == LIMIT {
                return u32::MAX;
            }
            let run = ((end - start) as u32) << 16 | u32::from(color);
            unsafe { (CAPTURE as *mut u32).add(count).write(run) };
            count += 1;
            start = end;
        }
        hw::clean_cache(CAPTURE, 4 * count);
        (4 * count) as u32
    }
    pub fn submit(&mut self) -> Result<(), u32> {
        let windows = self.dirty;
        let rects = windows.as_slice();
        if rects.is_empty() {
            return Ok(());
        }
        self.repair_spare();
        for &rect in rects {
            measured!(self, cache, cache_window(self.back, rect, hw::clean_cache));
        }
        measured!(self, swap, hw::swap(self.back))?;
        core::mem::swap(&mut self.front, &mut self.back);
        self.stale = PendingRepair::from_writes(&windows);
        self.dirty = RepairWindows::default();
        if !self.lit {
            hw::backlight();
            self.lit = true;
        }
        Ok(())
    }
}
impl DisplaySink for Display {
    type Error = u32;
    fn present_cost(&self) -> PresentCost {
        PresentCost {
            repair: RepairCost::Windows {
                setup_pixels: REPAIR_SETUP_PIXELS,
            },
            ..Default::default()
        }
    }

    #[cfg(feature = "enhanced")]
    fn scroll_history(&mut self) -> Option<&mut ScrollHistory> {
        self.dma_available.then_some(&mut self.scroll_history)
    }

    #[cfg(feature = "enhanced")]
    fn copy_from_committed(&mut self, from: Rect, to: Rect) -> Result<bool, u32> {
        let screen = Rect::new(0, 0, WIDTH, HEIGHT);
        if from.is_empty()
            || from.size() != to.size()
            || from.intersect(screen) != from
            || to.intersect(screen) != to
        {
            return Ok(false);
        }
        let rest = self.next_stale(to);
        if !self.dma_available {
            return Ok(false);
        }
        self.dma_to_back(self.front + pixel_offset(from), WIDTH - from.w, to)?;
        self.stale = rest;
        self.dirty.add(to, REPAIR_SETUP_PIXELS);
        Ok(true)
    }

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        if rect.is_empty() {
            return Ok(());
        }
        if rect.intersect(Rect::new(0, 0, WIDTH, HEIGHT)) != rect {
            return Err(9);
        }
        let stride = rect.w as usize;
        let needed = stride.saturating_mul(rect.h as usize);
        if pixels.len() < needed {
            return Err(9);
        }
        // This policy applies to bulk uploads; smaller CPU writes keep the existing fast path.
        let src = pixels.as_ptr() as usize;
        let visible = src >= 0x2400_0000 && src.saturating_add(needed * 2) <= 0x2408_0000;
        let bulk = needed >= 1024;
        if bulk {
            UPLOAD
                .select(self.dma_available && visible, true)
                .map_err(|_| 29u32)?;
        }
        let rest = self.next_stale(rect);
        if bulk
            && UPLOAD
                .select(self.dma_available && visible, true)
                .map_err(|_| 29u32)?
        {
            measured!(self, cache, hw::clean_cache(src, needed * 2));
            match self.dma_to_back(src, 0, rect) {
                Ok(()) => {
                    #[cfg(feature = "frame-profile")]
                    {
                        self.sample.dma_uploads += 1;
                    }
                    self.stale = rest;
                    self.dirty.add(rect, REPAIR_SETUP_PIXELS);
                    return Ok(());
                }
                Err(error) if UPLOAD == AccelerationPolicy::Required => return Err(error),
                Err(_) => {} // The entire possibly partial destination is rewritten below.
            }
        }
        #[cfg(feature = "frame-profile")]
        {
            self.sample.cpu_uploads += 1;
        }
        measured!(self, write, {
            for ry in 0..rect.h as usize {
                let y = rect.y as usize + ry;
                let start = (y * WIDTH as usize + rect.x as usize) * 2 + self.back;
                let row = unsafe { core::slice::from_raw_parts_mut(start as *mut u16, stride) };
                row.copy_from_slice(&pixels[ry * stride..(ry + 1) * stride]);
            }
        });
        self.stale = rest;
        self.dirty.add(rect, REPAIR_SETUP_PIXELS);
        Ok(())
    }

    fn finish_frame(&mut self) -> Result<(), Self::Error> {
        self.submit()
    }
}
