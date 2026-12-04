#![no_std]
use core::panic::PanicInfo;
use liuli::prelude::*;
#[cfg(any(
    not(any(feature = "widget-demo", feature = "lvgl-widgets")),
    feature = "benchmark"
))]
mod application;
#[cfg(native_widgets)]
mod application {
    pub use liuli_lvgl_widgets::WidgetsApp as BoardApp;
    pub fn model(height: u16) -> liuli_lvgl_widgets::Model {
        liuli_lvgl_widgets::Model::new(liuli::prelude::Size::new(super::WIDTH, height.into()))
    }
}
#[cfg(all(feature = "effects-benchmark", not(feature = "benchmark")))]
mod application {
    pub use liuli_widget_demo::Catalog as BoardApp;
    pub fn model(height: u16) -> liuli_widget_demo::Model {
        liuli_widget_demo::Model::new(liuli::prelude::Size::new(super::WIDTH, height.into()))
    }
}
#[cfg(all(
    feature = "widget-demo",
    not(any(feature = "effects-benchmark", feature = "benchmark"))
))]
mod application {
    pub use liuli_widget_demo::showcase::ShowcaseApp as BoardApp;
    pub fn model(height: u16) -> liuli_widget_demo::showcase::ShowcaseModel {
        liuli_widget_demo::showcase::ShowcaseModel::for_size(liuli::prelude::Size::new(
            super::WIDTH,
            height.into(),
        ))
    }
}
use application::BoardApp;
#[cfg(all(
    feature = "frame-replay",
    not(any(feature = "benchmark", feature = "effects-benchmark"))
))]
mod menu_replay;

#[cfg(feature = "benchmark")]
mod benchmark;
#[cfg(all(feature = "effects-benchmark", not(feature = "benchmark")))]
mod effects_benchmark;
#[cfg(all(feature = "enhanced", not(native_widgets)))]
mod enhanced;
#[cfg(feature = "enhanced")]
mod heap;
#[cfg(feature = "input-trace")]
mod input_trace;

const WIDTH: u32 = 240;
const HEIGHT: u32 = 536;
const BAND_HEIGHT: u32 = include!(concat!(env!("OUT_DIR"), "/band_height.rs"));
const WORDS: usize = WIDTH as usize * BAND_HEIGHT as usize;
static mut STORAGE: Storage = Storage::ZERO;
static mut SCRATCH: [u16; WORDS] = [0; WORDS];
static mut WIRE: [[u16; WORDS]; 2] = [[0; WORDS]; 2];

unsafe extern "C" {
    #[cfg(feature = "sleep-benchmark")]
    fn board_take_wake_report() -> i32;
    fn board_pixels(x: i32, y: i32, w: u32, h: u32, bytes: *const u16) -> i32;
    fn board_flush() -> i32;
    fn board_now_us() -> i64;
    fn board_touch_raw(out: *mut u8) -> i32;
    #[cfg(any(feature = "benchmark", feature = "effects-benchmark"))]
    fn board_wait();
    fn board_wait_input(deadline_ms: u32, since_read_ms: u32, active: i32) -> i32;
    #[cfg(feature = "diagnostics")]
    fn board_frame(pixels: u32, elapsed_us: i64);
    #[cfg(feature = "required-accel")]
    fn board_verify_blend() -> bool;
    #[cfg(all(feature = "enhanced", feature = "simd-blend"))]
    fn board_blend(p: *mut u16, len: usize, fg: u16, a: u32);
    fn abort() -> !;
}
#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    unsafe { abort() }
}
struct Display<'a> {
    wire: [&'a mut [u16]; 2],
    slot: usize,
}
impl DisplaySink for Display<'_> {
    type Error = ();

    fn present_cost(&self) -> PresentCost {
        // 2 address commands with 4 parameter bytes each, then the RAM write command.
        // Each command has a 1-byte opcode and a 3-byte address: at least 20 wire bytes.
        PresentCost {
            band_overhead_pixels: 10,
            ..Default::default()
        }
    }

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        let count = (rect.w as usize).saturating_mul(rect.h as usize);
        if pixels.len() < count {
            return Err(());
        }
        let dst = self.wire[self.slot].get_mut(..count).ok_or(())?;
        encode_rgb565_words(&pixels[..count], dst, ByteOrder::BigEndian).map_err(|_| ())?;
        // `board_pixels` waits for any previous band DMA before reusing `self.wire[self.slot]`.
        let res = unsafe { board_pixels(rect.x, rect.y, rect.w, rect.h, dst.as_ptr()) };
        self.slot ^= 1;
        if res == 0 { Ok(()) } else { Err(()) }
    }

    fn finish_frame(&mut self) -> Result<(), ()> {
        if unsafe { board_flush() } == 0 {
            Ok(())
        } else {
            Err(())
        }
    }
}

use liuli::render::drivers::Ft3168Decoder;

trait FrameGlyphs: liuli::text::FontProvider {
    fn start(&self) {}
    fn finish(&self) {}
}
impl FrameGlyphs for FontSet<'_> {}
fn present(
    e: &mut Engine<'_, '_, BoardApp>,
    target: &mut impl DisplaySink<Error = ()>,
    scratch: &mut [u16],
    glyphs: &impl FrameGlyphs,
) -> Result<PresentStatus, ()> {
    let step = core::num::NonZeroU16::new(2).unwrap();
    e.align_damage(step, step).map_err(|_| ())?;
    glyphs.start();
    let result = e.present_with_font(target, scratch, glyphs).map_err(|_| ());
    glyphs.finish();
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_static_bytes() -> u32 {
    (size_of::<Storage>() + size_of::<[u16; WORDS]>() + size_of::<[[u16; WORDS]; 2]>()) as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn liuli_benchmark() -> i32 {
    cfg!(feature = "benchmark") as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn liuli_task_stack() -> u32 {
    if cfg!(feature = "enhanced") {
        48 * 1024
    } else {
        16 * 1024
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_needs_font_partition() -> i32 {
    i32::from(!cfg!(native_widgets))
}

/// Called once by the ESP-IDF UI task. The mapped font remains valid for the loop.
/// # Safety
/// The caller must provide exclusive use of the UI statics and readable font memory when liuli_needs_font_partition() is true.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn liuli_run(ptr: *const u8, len: usize) -> i32 {
    #[cfg(not(native_widgets))]
    let mapped = unsafe { core::slice::from_raw_parts(ptr, len) };
    #[cfg(native_widgets)]
    let _ = (ptr, len);
    #[cfg(any(
        not(any(feature = "widget-demo", feature = "lvgl-widgets")),
        feature = "benchmark",
        feature = "effects-benchmark"
    ))]
    let Ok(font) = Lf4Font::from_bytes(mapped) else {
        return -1;
    };
    #[cfg(all(
        feature = "widget-demo",
        not(any(feature = "effects-benchmark", feature = "benchmark"))
    ))]
    let Ok(fonts) = liuli_widget_demo::showcase::showcase_fonts() else {
        return -1;
    };
    #[cfg(all(feature = "effects-benchmark", not(feature = "benchmark")))]
    let Ok(fonts) = liuli_widget_demo::studio_fonts(font) else {
        return -1;
    };
    #[cfg(native_widgets)]
    let fonts = liuli_lvgl_widgets::fonts();
    #[cfg(any(
        not(any(feature = "widget-demo", feature = "lvgl-widgets")),
        feature = "benchmark"
    ))]
    let fonts = FontSet::single(font);
    #[cfg(all(feature = "enhanced", not(native_widgets)))]
    let mut cache = enhanced::cache();
    #[cfg(all(feature = "layer-budget", not(native_widgets)))]
    let cache_bytes = cache.len();
    #[cfg(all(feature = "layer-budget", native_widgets))]
    let cache_bytes = 0;
    #[cfg(all(feature = "enhanced", not(native_widgets)))]
    let Ok(glyphs) = enhanced::Reader::new(mapped, &mut cache, fonts) else {
        return -6;
    };
    #[cfg(any(not(feature = "enhanced"), native_widgets))]
    let glyphs = fonts;
    let initial = unsafe { board_now_us() };
    let now = if cfg!(all(
        feature = "frame-replay",
        not(any(feature = "benchmark", feature = "effects-benchmark"))
    )) {
        InstantMs(0)
    } else {
        InstantMs(initial as u64 / 1000)
    };
    let storage_ptr = &raw mut STORAGE;
    let scratch_ptr = &raw mut SCRATCH;
    let wire_ptr = &raw mut WIRE;
    let storage = unsafe { &mut *storage_ptr };
    #[cfg(feature = "layer-budget")]
    {
        let plan = liuli::storage::MemoryPlan {
            total_bytes: 2 * 1024 * 1024,
            display_bytes: 4 * WORDS,
            scratch_bytes: 2 * WORDS
                + 512
                + if cfg!(feature = "panel-scanout") {
                    2 * WIDTH as usize * HEIGHT as usize
                } else {
                    0
                },
            cache_bytes,
        };
        #[cfg(feature = "layer-blocks")]
        let result = {
            let bytes = option_env!("LIULI_LAYER_BLOCK_BYTES")
                .unwrap_or("16384")
                .parse::<usize>()
                .unwrap_or(0);
            liuli::core::layer_memory::BlockLayout::from_byte_budgets(bytes, 768 * 1024, 256 * 1024)
                .and_then(|layout| storage.configure_blocks(plan, layout))
        };
        #[cfg(not(feature = "layer-blocks"))]
        let result = storage.configure_memory(
            plan,
            liuli::core::layer_memory::LayerMemory::contiguous(1024 * 1024),
        );
        if result.is_err() {
            return -10;
        }
    }
    let scratch = unsafe { &mut *scratch_ptr };
    let [w0, w1] = unsafe { &mut *wire_ptr };
    let mut display = Display {
        wire: [w0, w1],
        slot: 0,
    };
    let board_profile = if cfg!(all(
        feature = "frame-replay",
        not(any(feature = "benchmark", feature = "effects-benchmark"))
    )) {
        InputProfile::HYBRID
    } else {
        InputProfile::TOUCH_ONLY
    };
    let Ok(mut engine) = Engine::<BoardApp>::new_in_place_with_profile(
        storage,
        application::model(HEIGHT as u16),
        fonts,
        Rect::new(0, 0, WIDTH, HEIGHT),
        now,
        board_profile,
    ) else {
        return -2;
    };
    engine.set_band_height(BAND_HEIGHT);
    #[cfg(feature = "required-accel")]
    if !unsafe { board_verify_blend() } {
        return -11;
    }
    #[cfg(all(
        feature = "enhanced",
        feature = "simd-blend",
        not(feature = "software-accel")
    ))]
    engine.set_sync_blend(|row, fg, a| unsafe {
        board_blend(row.as_mut_ptr(), row.len(), rgb565_to_u16(fg), u32::from(a))
    });
    #[cfg(feature = "sleep-benchmark")]
    let run_benchmark = unsafe { board_take_wake_report() } == 0;
    #[cfg(all(feature = "benchmark", not(feature = "sleep-benchmark")))]
    let run_benchmark = true;
    #[cfg(feature = "benchmark")]
    if run_benchmark && benchmark::run(&mut engine, &mut display, scratch, &glyphs).is_err() {
        return -7;
    }
    #[cfg(all(feature = "effects-benchmark", not(feature = "benchmark")))]
    if effects_benchmark::run(&mut engine, &mut display, scratch, &glyphs, now).is_err() {
        return -8;
    }
    #[cfg(all(
        feature = "frame-replay",
        not(any(feature = "benchmark", feature = "effects-benchmark"))
    ))]
    if menu_replay::run(&mut engine, &mut display, scratch, &glyphs).is_err() {
        return -9;
    }
    #[cfg(all(
        feature = "frame-replay",
        not(any(feature = "benchmark", feature = "effects-benchmark"))
    ))]
    let clock_offset = menu_replay::end_ms() - unsafe { board_now_us() } / 1000;
    #[cfg(not(all(
        feature = "frame-replay",
        not(any(feature = "benchmark", feature = "effects-benchmark"))
    )))]
    let clock_offset = 0;
    let mut tracker = TouchTracker::<2>::new();
    let mut read_touch = true;
    let mut last_read = now;
    let mut retry_touch = false;
    #[cfg(feature = "input-trace")]
    let mut trace = input_trace::Recorder::start(now);
    loop {
        let start = unsafe { board_now_us() };
        let now = InstantMs((start / 1000 + clock_offset) as u64);
        let mut raw = [0u8; 13];
        let status = if read_touch {
            last_read = now;
            unsafe { board_touch_raw(raw.as_mut_ptr()) }
        } else {
            0
        };
        if (cfg!(feature = "input-trace") || engine.wakeup(now) == NextWakeup::Now)
            && engine.tick(now).is_err()
        {
            return -3;
        }
        #[cfg(feature = "input-trace")]
        trace.tick(now);
        let mut contacts = [TouchPoint::new(0, Point::zero()); 2];
        let count = if read_touch && status == 0 {
            Ft3168Decoder::decode_clamped(&raw, WIDTH, HEIGHT, &mut contacts)
        } else {
            0
        };
        let mut dispatch = |input| {
            let result = engine.handle_input(input, now);
            #[cfg(feature = "input-trace")]
            if result.is_ok() {
                trace.input(now, input);
            }
            result.map(|_| ()).map_err(|_| ())
        };
        if read_touch {
            retry_touch = status < 0;
        }
        let diff_res = if !read_touch {
            Ok(())
        } else if status < 0 {
            tracker.try_cancel_all(&mut dispatch)
        } else {
            tracker.try_update(&contacts[..count], &mut dispatch)
        };
        if diff_res.is_err() {
            return -4;
        }
        match present(&mut engine, &mut display, scratch, &glyphs) {
            #[cfg(feature = "diagnostics")]
            Ok(PresentStatus::Presented) => unsafe {
                board_frame(engine.last_metrics().pixels_sent, board_now_us() - start)
            },
            Ok(_) => {}
            Err(_) => return -5,
        }
        let after = InstantMs((unsafe { board_now_us() } / 1000 + clock_offset) as u64);
        let deadline_ms = match engine.wakeup(after) {
            NextWakeup::Now => 0,
            NextWakeup::At(t) => t.0.saturating_sub(after.0).min(u64::from(u32::MAX - 1)) as u32,
            NextWakeup::OnEvent => u32::MAX,
        };
        let active = tracker.active_count() != 0 || retry_touch || cfg!(feature = "input-trace");
        let since_read = after.0.saturating_sub(last_read.0).min(u64::from(u32::MAX)) as u32;
        read_touch = unsafe { board_wait_input(deadline_ms, since_read, i32::from(active)) } != 0;
    }
}
