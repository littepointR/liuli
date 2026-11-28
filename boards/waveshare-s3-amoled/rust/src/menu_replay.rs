//! Replay the gallery's distributed raw-input fixture through the board Engine and LCD sink.
use super::*;
unsafe extern "C" {
    fn board_menu_frame(time: u32, depth: u32, value: u32, digest: u32, elapsed: i64);
}
const STEPS: &[(u32, Option<RawInput>)] = include!(concat!(env!("OUT_DIR"), "/menu_steps.rs"));
pub(super) fn end_ms() -> i64 {
    i64::from(STEPS.last().unwrap().0)
}

/// Hash exactly the RGB565 words submitted for a complete, ordered scanout.
struct Scan<'a, 'b> {
    lcd: &'a mut Display<'b>,
    hash: u32,
    rows: u32,
}
impl DisplaySink for Scan<'_, '_> {
    type Error = ();
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        if rect.x != 0 || rect.y != self.rows as i32 || rect.w != WIDTH {
            return Err(());
        }
        self.lcd.flush_rect(rect, pixels)?;
        for &word in &pixels[..(rect.w * rect.h) as usize] {
            for byte in word.to_le_bytes() {
                self.hash = (self.hash ^ u32::from(byte)).wrapping_mul(16777619);
            }
        }
        self.rows += rect.h;
        Ok(())
    }
    fn finish_frame(&mut self) -> Result<(), ()> {
        self.lcd.finish_frame()
    }
}
pub(super) fn run(
    e: &mut Engine<'_, '_, BoardApp>,
    lcd: &mut Display<'_>,
    scratch: &mut [u16],
    glyphs: &mut impl FrameGlyphs,
) -> Result<(), ()> {
    present(e, lcd, scratch, glyphs)?;
    for &(ms, event) in STEPS {
        let t = InstantMs(u64::from(ms));
        let start = unsafe { board_now_us() };
        e.tick(t).map_err(|_| ())?;
        if let Some(input) = event {
            e.handle_input(input, t).map_err(|_| ())?;
        }
        present(e, lcd, scratch, glyphs)?;
        let elapsed = unsafe { board_now_us() } - start;
        if event.is_none() {
            e.invalidate_screen().map_err(|_| ())?;
            let mut scan = Scan {
                lcd,
                hash: 2166136261,
                rows: 0,
            };
            present(e, &mut scan, scratch, glyphs)?;
            if scan.rows != HEIGHT {
                return Err(());
            }
            let s = &e.model().samples;
            unsafe {
                board_menu_frame(
                    ms,
                    s.menu.depth() as u32,
                    s.value as u32,
                    scan.hash,
                    elapsed,
                );
            }
        }
    }
    Ok(())
}
