#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::{entry, exception};
use liuli::{prelude::InstantMs, render::mono::changed_columns};
use liuli_nucleo_u545::animated::{AnimatedDemo, Frame};

unsafe extern "C" {
    fn board_init();
    fn board_wait();
    fn board_button() -> u32;
    fn oled_connect() -> u8;
    fn oled_submit(address: u8, page: u8, column: u8, data: *const u8, len: u32);
    fn oled_poll() -> i32;
    fn oled_abort();
}
static TICKS: AtomicU32 = AtomicU32::new(0);
#[cfg_attr(feature = "diagnostics", unsafe(no_mangle))]
static mut OLED_PAGES: Frame = Frame::new();
static mut NEXT: Frame = Frame::new();

#[cfg(feature = "diagnostics")]
mod diagnostics {
    use super::*;
    macro_rules! mailbox { ($($name:ident),*) => { $(#[unsafe(no_mangle)] pub static $name:AtomicU32=AtomicU32::new(0);)* }; }
    mailbox!(
        OLED_PULSE_MS,
        OLED_STATUS,
        OLED_STEP,
        OLED_STEP_ACK,
        OLED_BYTES
    );
    #[unsafe(no_mangle)]
    pub static OLED_TRANSFER_MS: [AtomicU32; 65] = [const { AtomicU32::new(0) }; 65];
    #[unsafe(no_mangle)]
    pub static OLED_INTERVAL_MS: [AtomicU32; 65] = [const { AtomicU32::new(0) }; 65];
    #[unsafe(no_mangle)]
    pub static OLED_PRESS_MS: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3]; // count, sum, max
}
#[cfg(feature = "diagnostics")]
use diagnostics::*;
#[exception]
fn SysTick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

#[entry]
fn main() -> ! {
    unsafe { board_init() };
    // SAFETY: `oled_submit` reads `NEXT` zero-copy from `I2C1` ISR; foreground code calls `oled_wait()` before mutating `NEXT` again.
    let front = unsafe { &mut *(&raw mut OLED_PAGES) };
    let next = unsafe { &mut *(&raw mut NEXT) };
    let mut app = AnimatedDemo::default();
    let mut address = 0;
    let mut force = true;
    let mut pending = false;
    let mut in_flight = false;
    let mut page = 0usize;
    let mut wall = InstantMs(0);
    let mut last_ticks = 0;
    #[cfg(feature = "motion")]
    let mut next_frame = InstantMs(0);
    let mut retry = InstantMs(0);
    let mut timeout = InstantMs(0);
    #[cfg(feature = "diagnostics")]
    let (mut pulse_until, mut virtual_step, mut seq, mut started_at, mut bytes, mut last_start) = (
        InstantMs(0),
        0u32,
        0u8,
        InstantMs(0),
        0u32,
        None::<InstantMs>,
    );
    #[cfg(feature = "diagnostics")]
    let (mut raw_down, mut press_edge) = (false, None::<InstantMs>);
    loop {
        let ticks = TICKS.load(Ordering::Relaxed);
        wall = wall.saturating_add(u64::from(ticks.wrapping_sub(last_ticks)));
        last_ticks = ticks;
        let physical = unsafe { board_button() } != 0;
        #[cfg(not(feature = "diagnostics"))]
        let (now, pressed) = (wall, physical);
        #[cfg(feature = "diagnostics")]
        let (now, pressed) = {
            let duration = OLED_PULSE_MS.swap(0, Ordering::Relaxed);
            if duration != 0 {
                pulse_until = wall.saturating_add(u64::from(duration));
            }
            if !pending {
                let step = OLED_STEP.swap(0, Ordering::Relaxed);
                if step != 0 {
                    virtual_step = step;
                    #[cfg(feature = "motion")]
                    {
                        next_frame = wall;
                    }
                }
            }
            if virtual_step != 0 {
                (
                    InstantMs(u64::from(virtual_step & 0x3fff_ffff)),
                    virtual_step & 0x8000_0000 != 0,
                )
            } else {
                (wall, physical || wall < pulse_until)
            }
        };
        app.sample(pressed, now);
        #[cfg(feature = "diagnostics")]
        if pressed != raw_down {
            raw_down = pressed;
            press_edge = pressed.then_some(wall);
        }
        if address == 0 && wall >= retry {
            address = unsafe { oled_connect() };
            retry = wall.saturating_add(500);
            force = true;
        }
        #[cfg(feature = "motion")]
        let due = wall >= next_frame;
        #[cfg(not(feature = "motion"))]
        let due = force || app.needs_frame();
        if address != 0 && !pending && due {
            #[cfg(feature = "motion")]
            {
                next_frame = wall.saturating_add(16);
            }
            if app.frame(next, now) || force {
                page = 0;
                pending = true;
                #[cfg(feature = "diagnostics")]
                {
                    started_at = wall;
                    bytes = 0;
                }
            } else {
                #[cfg(feature = "diagnostics")]
                {
                    last_start = None;
                }
            }
        }
        if in_flight {
            let status = unsafe { oled_poll() };
            if status < 0 || (status == 0 && wall >= timeout) {
                unsafe { oled_abort() };
                address = 0;
                pending = false;
                in_flight = false;
                retry = wall.saturating_add(500);
                #[cfg(feature = "diagnostics")]
                OLED_STATUS.store(0, Ordering::Release);
            } else if status > 0 {
                in_flight = false;
                page += 1;
            }
        }
        if pending && !in_flight {
            while page < next.0.len() {
                let span = if force {
                    Some(0..next.0[page].len())
                } else {
                    changed_columns(&front.0[page], &next.0[page])
                };
                if let Some(span) = span {
                    let data = &next.0[page][span.clone()];
                    unsafe {
                        oled_submit(
                            address,
                            page as u8,
                            span.start as u8,
                            data.as_ptr(),
                            data.len() as u32,
                        )
                    };
                    in_flight = true;
                    timeout = wall.saturating_add(35);
                    #[cfg(feature = "diagnostics")]
                    {
                        bytes += data.len() as u32;
                    }
                    break;
                }
                page += 1;
            }
            if page == next.0.len() {
                front.0.copy_from_slice(&next.0);
                pending = false;
                force = false;
                #[cfg(feature = "diagnostics")]
                {
                    if bytes != 0 {
                        if let Some(edge) = press_edge
                            && started_at >= edge.saturating_add(30)
                        {
                            let ms = wall.saturating_sub(edge) as u32;
                            OLED_PRESS_MS[0].fetch_add(1, Ordering::Relaxed);
                            OLED_PRESS_MS[1].fetch_add(ms, Ordering::Relaxed);
                            OLED_PRESS_MS[2].fetch_max(ms, Ordering::Relaxed);
                            press_edge = None;
                        }
                        seq = seq.wrapping_add(1);
                        OLED_STATUS.store(
                            0x5545_0000 | (u32::from(address) << 8) | u32::from(seq),
                            Ordering::Release,
                        );
                        OLED_BYTES.fetch_add(bytes, Ordering::Relaxed);
                        OLED_TRANSFER_MS[wall.saturating_sub(started_at).min(64) as usize]
                            .fetch_add(1, Ordering::Relaxed);
                        if let Some(t) = last_start {
                            OLED_INTERVAL_MS[started_at.saturating_sub(t).min(64) as usize]
                                .fetch_add(1, Ordering::Relaxed);
                        }
                        last_start = Some(started_at);
                    } else {
                        last_start = None;
                    }
                }
            }
        }
        #[cfg(feature = "diagnostics")]
        if virtual_step != 0 && !pending && address != 0 {
            OLED_STEP_ACK.store(virtual_step, Ordering::Release);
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
