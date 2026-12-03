//! Replay the gallery's distributed raw-input fixture through the board Engine and LCD sink.
use super::*;
unsafe extern "C" {
    fn board_begin_sample();
    #[cfg(feature = "layer-budget")]
    fn board_layer_sample(ms: u32, payload: u32, occupied: u32, peak: u32, metadata: u32);
    fn board_raster_sample(us: *const u64, visits: *const u64, caches: *const u32);
    fn board_replay_timing(ms: u32, update_us: i64, present_us: i64, sink_us: i64, pixels: u32);
    #[cfg(feature = "widget-demo")]
    fn board_menu_frame(time: u32, depth: u32, value: u32, digest: u32, elapsed: i64);
    #[cfg(all(feature = "lvgl-widgets", not(feature = "widget-demo")))]
    fn board_widgets_frame(time: u32, page: u32, digest: u32, elapsed: i64);
}
const STEPS: &[(u32, Option<RawInput>)] = include!(concat!(env!("OUT_DIR"), "/menu_steps.rs"));
pub(super) fn end_ms() -> i64 {
    i64::from(STEPS.last().unwrap().0)
}

/// Hash exactly the RGB565 words submitted for a complete, ordered scanout.
#[cfg(not(feature = "panel-scanout"))]
struct Scan<'a, 'b> {
    lcd: &'a mut Display<'b>,
    hash: u32,
    rows: u32,
}
#[cfg(not(feature = "panel-scanout"))]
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
struct TimedDisplay<'a, 'b> {
    lcd: &'a mut Display<'b>,
    sink_us: i64,
    #[cfg(feature = "panel-scanout")]
    mirror: &'a mut [u16],
}
impl DisplaySink for TimedDisplay<'_, '_> {
    type Error = ();
    fn present_cost(&self) -> PresentCost {
        self.lcd.present_cost()
    }
    fn flush_rect(&mut self, rect: Rect, words: &[u16]) -> Result<(), ()> {
        let start = unsafe { board_now_us() };
        let result = self.lcd.flush_rect(rect, words);
        #[cfg(feature = "panel-scanout")]
        if result.is_ok() {
            for (dy, row) in words
                .chunks_exact(rect.w as usize)
                .take(rect.h as usize)
                .enumerate()
            {
                let offset = (rect.y as usize + dy) * WIDTH as usize + rect.x as usize;
                self.mirror[offset..offset + row.len()].copy_from_slice(row);
            }
        }
        self.sink_us += unsafe { board_now_us() } - start;
        result
    }
    fn finish_frame(&mut self) -> Result<(), ()> {
        let start = unsafe { board_now_us() };
        let result = self.lcd.finish_frame();
        self.sink_us += unsafe { board_now_us() } - start;
        result
    }
}
pub(super) fn run(
    e: &mut Engine<'_, '_, BoardApp>,
    lcd: &mut Display<'_>,
    scratch: &mut [u16],
    glyphs: &impl FrameGlyphs,
) -> Result<(), ()> {
    #[cfg(feature = "panel-scanout")]
    extern crate alloc;
    #[cfg(feature = "panel-scanout")]
    let mut mirror = alloc::vec![0; (WIDTH*HEIGHT) as usize];
    let mut timed = TimedDisplay {
        lcd,
        sink_us: 0,
        #[cfg(feature = "panel-scanout")]
        mirror: &mut mirror,
    };
    #[cfg(native_widgets)]
    let cold_start = unsafe {
        board_begin_sample();
        board_now_us()
    };
    present(e, &mut timed, scratch, glyphs)?;
    #[cfg(native_widgets)]
    unsafe {
        board_replay_timing(
            0,
            0,
            board_now_us() - cold_start,
            timed.sink_us,
            e.last_metrics().pixels_sent,
        );
    }
    for &(ms, event) in STEPS {
        let t = InstantMs(u64::from(ms));
        let start = unsafe { board_now_us() };
        if let Some(input) = event.filter(|input| input.is_cancel()) {
            e.handle_input(input, t).map_err(|_| ())?;
        }
        e.tick(t).map_err(|_| ())?;
        if let Some(input) = event.filter(|input| !input.is_cancel()) {
            e.handle_input(input, t).map_err(|_| ())?;
        }
        let updated = unsafe { board_now_us() };
        unsafe { board_begin_sample() };
        timed.sink_us = 0;
        e.active_commands()
            .profile
            .begin(|| unsafe { board_now_us() as u64 });
        present(e, &mut timed, scratch, glyphs)?;
        let end = unsafe { board_now_us() };
        let sample = e.active_commands().profile.finish();
        let elapsed = end - start;
        #[cfg(feature = "layer-budget")]
        if let Some(m) = e.active_commands().configured_memory_stats() {
            unsafe {
                board_layer_sample(
                    ms,
                    m.payload_bytes as u32,
                    m.occupied_bytes as u32,
                    m.peak_occupied_bytes as u32,
                    m.pool_metadata_bytes as u32,
                );
            }
        }
        if cfg!(native_widgets) || matches!(event, Some(RawInput::PointerMove { .. })) {
            unsafe {
                board_raster_sample(
                    sample.microseconds.as_ptr(),
                    sample.pixel_visits.as_ptr(),
                    e.active_commands().cache_reuse_counts().as_ptr(),
                );
                board_replay_timing(
                    ms,
                    updated - start,
                    end - updated,
                    timed.sink_us,
                    e.last_metrics().pixels_sent,
                )
            };
        }
        let verify_move =
            cfg!(feature = "panel-scanout") && matches!(event, Some(RawInput::PointerMove { .. }));
        if event.is_none() || verify_move {
            #[cfg(feature = "panel-scanout")]
            let digest = timed
                .mirror
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .fold(2166136261u32, |hash, byte| {
                    (hash ^ u32::from(byte)).wrapping_mul(16777619)
                });
            #[cfg(not(feature = "panel-scanout"))]
            let digest = {
                e.invalidate_screen().map_err(|_| ())?;
                let mut scan = Scan {
                    lcd: timed.lcd,
                    hash: 2166136261,
                    rows: 0,
                };
                present(e, &mut scan, scratch, glyphs)?;
                if scan.rows != HEIGHT {
                    return Err(());
                }
                scan.hash
            };
            let s = e.model();
            unsafe {
                #[cfg(all(feature = "lvgl-widgets", not(feature = "widget-demo")))]
                board_widgets_frame(ms, s.page as u32, digest, elapsed);
                #[cfg(feature = "widget-demo")]
                board_menu_frame(ms, s.menu.depth() as u32, s.level as u32, digest, elapsed);
            }
        }
    }
    Ok(())
}
