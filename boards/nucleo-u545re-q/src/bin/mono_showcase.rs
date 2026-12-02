#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::{entry, exception};
use liuli::{Engine, Storage, prelude::*, render::mono::changed_columns};
use liuli_mono_demo::{MONO_FONTS, MonoDemoApp, MonoDemoModel};
use liuli_nucleo_u545::{
    Button, HEIGHT, SCREEN, WIDTH,
    panel::{Pages, Panel},
};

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
static mut STORAGE: Storage = Storage::ZERO;
static mut ENGINE: MaybeUninit<
    Engine<'static, 'static, MonoDemoApp, liuli::text::FontSet<'static>>,
> = MaybeUninit::uninit();
static mut SCRATCH: [u16; WIDTH * 8] = [0; WIDTH * 8];
static mut NEXT: Pages = Pages::new();
#[cfg_attr(feature = "diagnostics", unsafe(no_mangle))]
static mut OLED_PAGES: [[u8; WIDTH]; HEIGHT / 8] = [[0; WIDTH]; HEIGHT / 8];

fn noop_page(_: u8, _: &[u8; WIDTH]) -> Result<(), ()> {
    Ok(())
}

#[cfg(feature = "diagnostics")]
mod diagnostics {
    use super::*;
    macro_rules! mailbox {
        ($($name:ident),*) => {
            $(#[unsafe(no_mangle)] pub static $name: AtomicU32 = AtomicU32::new(0);)*
        };
    }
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
    pub static OLED_PRESS_MS: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
}
#[cfg(feature = "diagnostics")]
use diagnostics::*;

#[exception]
fn SysTick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

#[inline(never)]
fn init_engine(
    slot: &'static mut MaybeUninit<
        Engine<'static, 'static, MonoDemoApp, liuli::text::FontSet<'static>>,
    >,
    storage: &'static mut Storage,
) -> &'static mut Engine<'static, 'static, MonoDemoApp, liuli::text::FontSet<'static>> {
    match Engine::<MonoDemoApp, _>::new_in_place_with_profile(
        storage,
        MonoDemoModel::for_size(Size::new(WIDTH as u32, HEIGHT as u32)),
        MONO_FONTS,
        SCREEN,
        InstantMs(0),
        InputProfile::ENCODER,
    ) {
        Ok(e) => {
            let engine = slot.write(e);
            engine.set_band_height(8);
            engine
        }
        Err(_) => loop {
            unsafe { board_wait() };
        },
    }
}

#[entry]
fn main() -> ! {
    unsafe { board_init() };

    let storage = unsafe { &mut *(&raw mut STORAGE) };
    let engine_slot = unsafe { &mut *(&raw mut ENGINE) };
    let scratch = unsafe { &mut *(&raw mut SCRATCH) };
    let front: &mut [[u8; WIDTH]; HEIGHT / 8] = unsafe { &mut *(&raw mut OLED_PAGES) };
    let next = unsafe { &mut *(&raw mut NEXT) };

    let engine = init_engine(engine_slot, storage);

    let mut button = Button::default();
    let mut address = 0u8;
    let mut force = true;
    let mut pending = false;
    let mut in_flight = false;
    let mut page = 0usize;
    let mut wall = InstantMs(0);
    let mut last_ticks = 0u32;
    let mut next_frame = InstantMs(0);
    let mut retry = InstantMs(0);
    let mut timeout = InstantMs(0);
    let mut bus_probed = false;

    #[cfg(feature = "diagnostics")]
    let (
        mut pulse_until,
        mut virtual_step,
        mut step_due,
        mut seq,
        mut started_at,
        mut bytes,
        mut last_start,
    ) = (
        InstantMs(0),
        0u32,
        false,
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
                    step_due = true;
                    next_frame = wall;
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

        #[cfg(feature = "diagnostics")]
        if pressed != raw_down {
            raw_down = pressed;
            press_edge = pressed.then_some(wall);
        }

        #[cfg(feature = "diagnostics")]
        let can_probe = virtual_step == 0;
        #[cfg(not(feature = "diagnostics"))]
        let can_probe = true;
        if can_probe && address == 0 && wall >= retry {
            address = unsafe { oled_connect() };
            if address != 0 {
                bus_probed = true;
                force = true;
            } else if wall.0 >= 400 {
                bus_probed = true;
            }
            retry = wall.saturating_add(if wall.0 < 400 { 50 } else { 500 });
        }
        #[cfg(feature = "diagnostics")]
        if virtual_step != 0 && !bus_probed {
            bus_probed = true;
        }

        #[cfg(feature = "diagnostics")]
        let step_trigger = virtual_step != 0 && step_due;
        #[cfg(not(feature = "diagnostics"))]
        let step_trigger = false;

        let prev_held = button.pressed();
        let ev = button.sample(pressed, now);
        let now_held = button.pressed();
        let input_changed = prev_held != now_held || ev.is_some();

        let wake = engine.wakeup(now);
        let wake_due = match wake {
            NextWakeup::Now => wall >= next_frame,
            NextWakeup::At(target) => now >= target && wall >= next_frame,
            NextWakeup::OnEvent => false,
        };
        let due = if cfg!(feature = "diagnostics") && step_trigger {
            true
        } else {
            force || input_changed || wake_due
        };

        if bus_probed && !pending && due {
            #[cfg(feature = "diagnostics")]
            {
                step_due = false;
            }
            next_frame = wall.saturating_add(16);
            let _ = engine.try_advance(now, false);
            if now_held != prev_held {
                engine.set_focused_pressed(now_held, now);
            }
            if let Some(raw) = ev {
                let _ = engine.try_dispatch(raw, now, false);
            }
            let status = {
                let mut panel = Panel {
                    pages: next,
                    write_page: noop_page,
                };
                engine.present(&mut panel, scratch).ok()
            };
            if status == Some(PresentStatus::Presented) || force {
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
        } else {
            if input_changed {
                let _ = engine.try_advance(now, false);
                if now_held != prev_held {
                    engine.set_focused_pressed(now_held, now);
                }
                if let Some(raw) = ev {
                    let _ = engine.try_dispatch(raw, now, false);
                }
            }
            #[cfg(feature = "diagnostics")]
            if !pending && !due && matches!(wake, NextWakeup::OnEvent) {
                last_start = None;
            }
        }

        if in_flight {
            let st = unsafe { oled_poll() };
            if st < 0 || (st == 0 && wall >= timeout) {
                unsafe { oled_abort() };
                address = 0;
                pending = false;
                in_flight = false;
                retry = wall.saturating_add(500);
                #[cfg(feature = "diagnostics")]
                OLED_STATUS.store(0, Ordering::Release);
            } else if st > 0 {
                in_flight = false;
                page += 1;
            }
        }

        if pending && !in_flight {
            let next_bytes = next.bytes();
            while page < HEIGHT / 8 {
                let page_slice = &next_bytes[page * WIDTH..(page + 1) * WIDTH];
                let page_arr: &[u8; WIDTH] = page_slice.try_into().unwrap();
                let span = if force && address != 0 {
                    Some(0..WIDTH)
                } else {
                    changed_columns(&front[page], page_arr)
                };
                if let Some(span) = span {
                    #[cfg(feature = "diagnostics")]
                    {
                        bytes += span.len() as u32;
                    }
                    if address != 0 {
                        let data = &page_arr[span.clone()];
                        unsafe {
                            oled_submit(
                                address,
                                page as u8,
                                span.start as u8,
                                data.as_ptr(),
                                data.len() as u32,
                            );
                        }
                        in_flight = true;
                        timeout = wall.saturating_add(35);
                        break;
                    }
                }
                page += 1;
            }
            if page == HEIGHT / 8 {
                let next_bytes = next.bytes();
                for (p_idx, dst) in front.iter_mut().enumerate() {
                    dst.copy_from_slice(&next_bytes[p_idx * WIDTH..(p_idx + 1) * WIDTH]);
                }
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
        if virtual_step != 0 && !pending && !step_due && bus_probed {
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
