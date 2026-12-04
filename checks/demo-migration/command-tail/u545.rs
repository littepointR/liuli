//! Diagnostic entry point for the isolated U545 Mono A/B replay.
#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::entry;
use liuli::prelude::*;
use liuli_mono_demo::{MONO_FONTS, MonoDemoApp, MonoDemoModel, MonoPage};

unsafe extern "C" {
    fn board_init();
    fn board_wait();
}
const FRAMES: usize = 16;
const RUNS: usize = 31;
const SIZE: Size = Size::new(320, 480);
const SCREEN: Rect = Rect::new(0, 0, SIZE.width, SIZE.height);
const INPUT: [(u8, i32, i32); 7] = [
    (1, 96, 66),
    (2, 150, 66),
    (2, 178, 66),
    (2, 259, 66),
    (3, 259, 66),
    (1, 158, 130),
    (3, 158, 130),
];
const TIMES: [u64; FRAMES] = [
    16, 32, 48, 64, 80, 96, 112, 144, 176, 208, 240, 272, 304, 336, 368, 868,
];
#[unsafe(no_mangle)]
static DONE: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static mut RECORDS: [[[u32; 4]; FRAMES]; RUNS] = [[[0; 4]; FRAMES]; RUNS];
static mut STORAGE: Storage = Storage::ZERO;
static mut SCRATCH: [u16; 320 * 8] = [0; 320 * 8];
struct Sink {
    hash: u64,
    pixels: usize,
    verify: bool,
}
impl DisplaySink for Sink {
    type Error = ();
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        if self.verify {
            assert_eq!(rect.x, 0);
            assert_eq!(rect.w, 320);
            assert_eq!(rect.y as usize * 320, self.pixels);
            for word in &pixels[..rect.w as usize * rect.h as usize] {
                for byte in word.to_le_bytes() {
                    self.hash = (self.hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
                }
            }
            self.pixels += rect.w as usize * rect.h as usize;
        }
        Ok(())
    }
}
#[inline(always)]
fn cycles() -> u32 {
    unsafe { core::ptr::read_volatile(0xe0001004 as *const u32) }
}
// Isolate the memmove part of a one-slot insertion on the actual architecture.
#[unsafe(no_mangle)]
static mut MOVE_CYCLES: [[u32; 2]; RUNS] = [[0; 2]; RUNS];
#[inline(never)]
fn move_suffix(list: &mut liuli::core::paint::CommandList, n: usize) {
    list.cmds.copy_within(0..n, 1);
    list.cmd_y_mask.copy_within(0..n, 1);
    core::hint::black_box(list);
}
fn measure_move() {
    static mut EXISTING: liuli::core::paint::CommandList = liuli::core::paint::CommandList::ZERO;
    let list = unsafe { &mut *(&raw mut EXISTING) };
    for run in 0..RUNS {
        for (i, n) in [23, list.cmds.len() - 1].into_iter().enumerate() {
            let start = cycles();
            move_suffix(list, core::hint::black_box(n));
            unsafe {
                MOVE_CYCLES[run][i] = cycles().wrapping_sub(start);
            }
        }
    }
}
#[entry]
fn main() -> ! {
    unsafe {
        board_init();
        (0xe000_e010 as *mut u32).write_volatile(0);
        let demcr = 0xe000edfc as *mut u32;
        demcr.write_volatile(demcr.read_volatile() | 1 << 24);
        let ctrl = 0xe0001000 as *mut u32;
        ctrl.write_volatile(ctrl.read_volatile() | 1);
    }
    let mut sink = Sink {
        hash: 0,
        pixels: 0,
        verify: false,
    };
    let scratch = unsafe { &mut *(&raw mut SCRATCH) };
    for run in 0..RUNS {
        let storage = unsafe { &mut *(&raw mut STORAGE) };
        let mut model = MonoDemoModel::for_size(SIZE);
        model.page = MonoPage::Ctl;
        let mut e = Engine::<MonoDemoApp, _>::new_in_place_with_profile(
            storage,
            model,
            MONO_FONTS,
            SCREEN,
            InstantMs(0),
            InputProfile::HYBRID.with_initial_focus_ring(false),
        )
        .unwrap();
        e.set_band_height(8);
        sink.verify = false;
        e.present(&mut sink, scratch).unwrap();
        for (i, &ms) in TIMES.iter().enumerate() {
            let now = InstantMs(ms);
            let t = cycles();
            e.try_advance(now, false).unwrap();
            if let Some(&(op, x, y)) = INPUT.get(i) {
                let pos = Point::new(x, y);
                let id = PointerId(1);
                let event = match op {
                    1 => RawInput::PointerDown { id, pos },
                    2 => RawInput::PointerMove { id, pos },
                    _ => RawInput::PointerUp { id, pos },
                };
                e.try_dispatch(event, now, false).unwrap();
            }
            let duration = cycles().wrapping_sub(t);
            let count = e.active_commands().count as u32;
            sink.verify = run == 0;
            sink.pixels = 0;
            sink.hash = 0xcbf29ce484222325;
            if sink.verify {
                e.invalidate_screen().unwrap();
            }
            e.present(&mut sink, scratch).unwrap();
            assert!(!sink.verify || sink.pixels == 320 * 480);
            unsafe {
                RECORDS[run][i] = [duration, count, sink.hash as u32, (sink.hash >> 32) as u32];
            }
        }
    }
    measure_move();
    DONE.store(1, Ordering::Release);
    loop {
        unsafe { board_wait() }
    }
}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    DONE.store(0xdead0000 | info.location().map_or(0, |at| at.line()), Ordering::Release);
    loop {
        unsafe { board_wait() }
    }
}
