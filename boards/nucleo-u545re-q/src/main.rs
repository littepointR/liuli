#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::{entry, exception};
use liuli::prelude::*;
use liuli_nucleo_u545::{
    Button, OledDemo, SCREEN, WIDTH, fonts,
    panel::{Pages, Panel},
};

unsafe extern "C" {
    fn board_init();
    fn board_wait();
    fn board_button() -> u32;
    fn oled_connect() -> u8;
    fn oled_page(address: u8, page: u8, bytes: *const u8) -> i32;
}

static TICKS: AtomicU32 = AtomicU32::new(0);
static mut STORAGE: Storage = Storage::new();
#[cfg_attr(feature = "diagnostics", unsafe(no_mangle))]
static mut OLED_PAGES: Pages = Pages::new();
// Diagnostics can hold the B1 input high for a specified number of milliseconds.
#[cfg(feature = "diagnostics")]
#[unsafe(no_mangle)]
static OLED_PULSE_MS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "diagnostics")]
#[unsafe(no_mangle)]
static OLED_STATUS: AtomicU32 = AtomicU32::new(0);

#[exception]
fn SysTick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

#[entry]
fn main() -> ! {
    unsafe { board_init() };
    // Only the entry function accesses these stores; the interrupt only updates TICKS.
    let storage = unsafe { &mut *(&raw mut STORAGE) };
    let pages = unsafe { &mut *(&raw mut OLED_PAGES) };
    let mut band = [0u16; WIDTH * 8];
    let mut engine = Engine::<OledDemo>::new_in_place_with_focus(
        storage,
        Default::default(),
        fonts(),
        SCREEN,
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .unwrap();
    engine.set_band_height(8);
    let mut address = 0;
    let mut retry = InstantMs(0);
    let mut now = InstantMs(0);
    let mut last_tick = TICKS.load(Ordering::Relaxed);
    let mut button = Button::default();
    #[cfg(feature = "diagnostics")]
    let mut pulse_until = now;
    #[cfg(feature = "diagnostics")]
    let mut frame_seq = 0u8;
    loop {
        let ticks = TICKS.load(Ordering::Relaxed);
        now = now.saturating_add(10 * u64::from(ticks.wrapping_sub(last_tick)));
        last_tick = ticks;
        let pressed = unsafe { board_button() } != 0;
        #[cfg(feature = "diagnostics")]
        let pressed = {
            let ms = OLED_PULSE_MS.swap(0, Ordering::Relaxed);
            if ms != 0 {
                pulse_until = now.saturating_add(u64::from(ms));
            }
            pressed || now < pulse_until
        };
        if let Some(input) = button.sample(pressed, now) {
            engine.handle_input(input, now).unwrap();
        }
        if engine.wakeup(now) == NextWakeup::Now {
            engine.tick(now).unwrap();
        }
        if address == 0 && now >= retry {
            address = unsafe { oled_connect() };
            retry = now.saturating_add(500);
            if address != 0 {
                pages.invalidate();
                engine.invalidate_screen().unwrap();
            }
        }
        if address != 0 && !engine.damage().is_empty() {
            let mut panel = Panel {
                pages,
                write_page: |p, row: &[u8; WIDTH]| {
                    if unsafe { oled_page(address, p, row.as_ptr()) } != 0 {
                        Ok(())
                    } else {
                        Err(())
                    }
                },
            };
            match engine.present(&mut panel, &mut band) {
                Ok(PresentStatus::Presented) => {
                    #[cfg(feature = "diagnostics")]
                    {
                        frame_seq = frame_seq.wrapping_add(1);
                        OLED_STATUS.store(
                            0x55450000 | (u32::from(address) << 8) | u32::from(frame_seq),
                            Ordering::Release,
                        );
                    }
                }
                Ok(_) => (),
                Err(_) => {
                    address = 0;
                    retry = now.saturating_add(500);
                    #[cfg(feature = "diagnostics")]
                    OLED_STATUS.store(0, Ordering::Release);
                }
            }
        }
        unsafe { board_wait() };
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        unsafe { board_wait() };
    }
}
