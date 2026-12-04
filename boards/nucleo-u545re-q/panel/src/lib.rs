//! SSD1306 page memory. Each byte is a vertical column of eight pixels, bit 0 at the top.
#![no_std]
#![forbid(unsafe_code)]

use liuli::prelude::*;

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 64;
pub const SCREEN: Rect = Rect::new(0, 0, WIDTH as u32, HEIGHT as u32);

// Brightness threshold for shaded graphics. A1 text uses only black and white.
const WHITE_LEVEL: u8 = 48;

#[repr(C)]
pub struct Pages {
    bytes: [[u8; WIDTH]; HEIGHT / 8],
    synced: u8,
}

impl Pages {
    pub const fn new() -> Self {
        Self {
            bytes: [[0; WIDTH]; HEIGHT / 8],
            synced: 0,
        }
    }
    pub fn invalidate(&mut self) {
        self.synced = 0;
    }
    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_flattened()
    }
}

impl Default for Pages {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Panel<'a, Write> {
    pub pages: &'a mut Pages,
    pub write_page: Write,
}

impl<Write: FnMut(u8, &[u8; WIDTH]) -> Result<(), ()>> DisplaySink for Panel<'_, Write> {
    type Error = ();

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        if rect.is_empty() {
            return Ok(());
        }
        if rect.intersect(SCREEN) != rect || pixels.len() < rect.w as usize * rect.h as usize {
            return Err(());
        }
        for (row, words) in pixels
            .chunks_exact(rect.w as usize)
            .take(rect.h as usize)
            .enumerate()
        {
            let y = rect.y as usize + row;
            let page = y / 8;
            let mask = 1 << (y % 8);
            let mut dirty = false;
            let dst_row =
                &mut self.pages.bytes[page][rect.x as usize..rect.x as usize + words.len()];
            for (byte, &pixel) in dst_row.iter_mut().zip(words.iter()) {
                let on = match pixel {
                    0x0000 => false,
                    0xFFFF => true,
                    other => rgb565_to_gray8(u16_to_rgb565(other)).0 >= WHITE_LEVEL,
                };
                let next = if on { *byte | mask } else { *byte & !mask };
                if *byte != next {
                    *byte = next;
                    dirty = true;
                }
            }
            if dirty {
                self.pages.synced &= !(1 << page);
            }
        }
        Ok(())
    }

    fn finish_frame(&mut self) -> Result<(), ()> {
        for (i, page) in self.pages.bytes.iter().enumerate() {
            if self.pages.synced & (1 << i) == 0 {
                (self.write_page)(i as u8, page)?;
                self.pages.synced |= 1 << i;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    #[test]
    fn unaligned_damage_preserves_neighbours_and_retries_only_unsent_pages() {
        let writes = Cell::new(0u8);
        let fail = Cell::new(false);
        let mut pages = Pages::new();
        let mut panel = Panel {
            pages: &mut pages,
            write_page: |p, _: &[u8; WIDTH]| {
                writes.set(writes.get() | (1u8 << p));
                if fail.get() && p == 1 {
                    Err(())
                } else {
                    Ok(())
                }
            },
        };
        panel.finish_frame().unwrap();
        assert_eq!(writes.replace(0), 0xff);
        panel
            .flush_rect(Rect::new(127, 6, 1, 4), &[0xffff; 4])
            .unwrap();
        panel.flush_rect(Rect::new(127, 7, 1, 1), &[0]).unwrap();
        // A dim antialiased stem is still readable after conversion to one bit.
        let stroke = rgb565_to_u16(gray8_to_rgb565(Gray8(80)));
        panel
            .flush_rect(Rect::new(126, 7, 1, 1), &[stroke])
            .unwrap();
        assert_eq!(panel.pages.bytes[0][126], 0x80);
        assert_eq!(panel.pages.bytes[0][127], 0x40);
        assert_eq!(panel.pages.bytes[1][127], 0x03);
        fail.set(true);
        assert_eq!(panel.finish_frame(), Err(()));
        assert_eq!(writes.replace(0), 0b11);
        fail.set(false);
        panel.finish_frame().unwrap();
        assert_eq!(writes.replace(0), 0b10);
        panel.finish_frame().unwrap();
        assert_eq!(writes.get(), 0);
    }
}
