//! Cortex-M55 Helium opaque RGB565 fill through the renderer's public hook.
use liuli::core::geometry::{Rect, Rgb565, rgb565_to_u16};
use liuli::render::{BandTarget, DrawAccel, SoftAccel};

unsafe extern "C" {
    fn helium_fill_blocks(dst: *mut u16, color: u32, blocks: usize);
}

pub fn enable() {
    unsafe {
        let cpacr = 0xe000_ed88 as *mut u32;
        cpacr.write_volatile(cpacr.read_volatile() | (0xf << 20));
        core::arch::asm!("dsb sy", "isb sy", options(nostack));
    }
}

#[derive(Default)]
pub struct Helium {
    pub blocks: u32,
}

impl DrawAccel for Helium {
    fn fill_rect(&mut self, target: &mut BandTarget<'_>, rect: Rect, color: Rgb565) {
        let band = target.band_rect();
        let clip = rect.intersect(band);
        // The software implementation also maintains the A4 plane.
        if target.has_alpha() || clip.w < 8 {
            return SoftAccel.fill_rect(target, rect, color);
        }
        let x = (clip.x - band.x) as usize;
        let y = (clip.y - band.y) as usize;
        let stride = target.width() as usize;
        let width = clip.w as usize;
        let blocks = width / 8;
        let raw = rgb565_to_u16(color);
        let buffer = target.words_mut();
        for row in y..y + clip.h as usize {
            let offset = row * stride + x;
            let span = &mut buffer[offset..offset + width];
            unsafe { helium_fill_blocks(span.as_mut_ptr(), u32::from(raw), blocks) }
            span[blocks * 8..].fill(raw);
        }
        self.blocks += blocks as u32 * clip.h;
    }
}
