#![no_std]
#![no_main]

mod display;
#[cfg(feature = "frame-replay")]
mod frame_replay;
mod hardware;
#[cfg(feature = "enhanced")]
mod heap;
mod sampling;
#[cfg(not(feature = "frame-replay"))]
mod touch;
#[cfg(feature = "touch-irq")]
mod touch_irq;
const TOUCH_POLL_MS: u64 = include!(concat!(env!("OUT_DIR"), "/poll.rs"));

use display::{Display, HEIGHT, WIDTH};
use hardware as hw;
use liuli::prelude::*;
#[cfg(all(feature = "showcase", not(feature = "lvgl-widgets")))]
use liuli_widget_demo::showcase::{ShowcaseApp, ShowcaseModel, showcase_fonts};
#[cfg(not(any(feature = "showcase", feature = "lvgl-widgets")))]
use liuli_widget_demo::{Catalog, FONT, Model};

#[cfg(feature = "embassy")]
mod embassy;
#[cfg(feature = "st-hal")]
core::arch::global_asm!(include_str!("boot.s"), diagnostics = const cfg!(feature="diagnostics") as u8, touch_irq = const cfg!(feature="touch-irq") as u8);
static mut STORAGE: Storage = Storage::ZERO;
const BAND_HEIGHT: u32 = include!(concat!(env!("OUT_DIR"), "/band_height.rs"));
const BAND_WORDS: usize = WIDTH as usize * BAND_HEIGHT as usize;
static mut STRIPE: [u16; BAND_WORDS] = [0; BAND_WORDS];
#[cfg(feature = "diagnostics")]
#[used]
#[unsafe(link_section = ".report")]
static mut REPORT: [u32; 16] = [0; 16];

#[cfg(feature = "diagnostics")]
fn report(i: usize, v: u32) {
    assert!(i < 16);
    unsafe {
        (&raw mut REPORT).cast::<u32>().add(i).write_volatile(v);
    }
}
#[cfg(feature = "diagnostics")]
fn read_report(i: usize) -> u32 {
    assert!(i < 16);
    unsafe { (&raw const REPORT).cast::<u32>().add(i).read_volatile() }
}
macro_rules! record {
    ($i:expr, $value:expr) => {
        #[cfg(feature = "diagnostics")]
        {
            report($i, $value);
        }
    };
}
fn fail(_code: u32) -> ! {
    record!(1, 0xbad00000 | _code);
    loop {
        core::hint::spin_loop();
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail(0xff)
}
#[cfg(not(any(feature = "showcase", feature = "lvgl-widgets")))]
type Ui<'s> = Engine<'s, 'static, Catalog>;
#[cfg(all(feature = "showcase", not(feature = "lvgl-widgets")))]
type Ui<'s> = Engine<'s, 'static, ShowcaseApp>;
#[cfg(feature = "lvgl-widgets")]
type Ui<'s> = Engine<'s, 'static, liuli_lvgl_widgets::WidgetsApp>;

fn present(
    ui: &mut Ui<'_>,
    screen: &mut Display,
    band: &mut [u16],
    _frames: &mut u32,
) -> Result<(), u32> {
    #[cfg(feature = "diagnostics")]
    let start = hw::cycles();
    let _status = match ui.present(screen, band) {
        Ok(status) => status,
        // The presenter invalidates the pending buffer on a failed copy/transfer.
        Err(FrameError::Display(PresentError::Target(10))) => {
            ui.present(screen, band).map_err(|_| 20u32)?
        }
        Err(_) => return Err(20),
    };
    #[cfg(feature = "diagnostics")]
    if _status == PresentStatus::Presented {
        *_frames = _frames.wrapping_add(1);
        record!(2, *_frames);
        record!(3, screen.front() as u32);
        record!(4, ui.last_metrics().pixels_sent);
        record!(5, hw::cycles().wrapping_sub(start) / hw::CPU_MHZ);
        record!(9, hw::status());
    }
    Ok(())
}

async fn run() -> Result<(), u32> {
    record!(0, 0x4c554c49);
    record!(1, 1);
    hw::clocks()?;
    record!(1, 2);
    hw::sdram()?;
    record!(1, 3);
    #[cfg(feature = "enhanced")]
    unsafe {
        heap::init();
    }
    let mut screen = Display::new()?;
    #[cfg(not(feature = "frame-replay"))]
    let touch = {
        let device = touch::Touch::detect().ok();
        record!(6, device.as_ref().map_or(0, |t| t.product));
        device
    };
    // Reset is the only caller; interrupts never access UI state.
    let storage_ptr = &raw mut STORAGE;
    let band_ptr = &raw mut STRIPE;
    let storage = unsafe { &mut *storage_ptr };
    #[cfg(feature = "layer-budget")]
    {
        let plan = liuli::storage::MemoryPlan {
            total_bytes: 5 * 1024 * 1024,
            display_bytes: 2 * 800 * 480 * 2,
            scratch_bytes: BAND_WORDS * 2
                + if cfg!(feature = "diagnostics") {
                    512 * 1024
                } else {
                    0
                },
            cache_bytes: 0,
        };
        #[cfg(feature = "layer-blocks")]
        let result = {
            let bytes = option_env!("LIULI_LAYER_BLOCK_BYTES")
                .unwrap_or("16384")
                .parse::<usize>()
                .unwrap_or(0);
            liuli::core::layer_memory::BlockLayout::from_byte_budgets(
                bytes,
                1536 * 1024,
                512 * 1024,
            )
            .and_then(|layout| storage.configure_blocks(plan, layout))
        };
        #[cfg(not(feature = "layer-blocks"))]
        let result = storage.configure_memory(
            plan,
            liuli::core::layer_memory::LayerMemory::contiguous(2 * 1024 * 1024),
        );
        result.map_err(|_| 16u32)?;
    }
    let band = unsafe { &mut *band_ptr };
    #[cfg(feature = "frame-replay")]
    let board_profile = InputProfile::HYBRID;
    #[cfg(not(feature = "frame-replay"))]
    let board_profile = InputProfile::TOUCH_ONLY;
    #[cfg(not(any(feature = "showcase", feature = "lvgl-widgets")))]
    let mut ui = {
        let font = Lf4Font::from_bytes(FONT).map_err(|_| 14u32)?;
        Engine::<Catalog>::new_in_place_with_profile(
            storage,
            Model::for_size(Size::new(WIDTH, HEIGHT)),
            liuli_widget_demo::studio_fonts(font).map_err(|_| 14u32)?,
            Rect::new(0, 0, WIDTH, HEIGHT),
            InstantMs(0),
            board_profile,
        )
        .map_err(|_| 15u32)?
    };
    #[cfg(all(feature = "showcase", not(feature = "lvgl-widgets")))]
    let mut ui = Engine::<ShowcaseApp>::new_in_place_with_profile(
        storage,
        ShowcaseModel::new(),
        showcase_fonts().map_err(|_| 14u32)?,
        Rect::new(0, 0, WIDTH, HEIGHT),
        InstantMs(0),
        board_profile,
    )
    .map_err(|_| 15u32)?;
    #[cfg(feature = "lvgl-widgets")]
    let mut ui = Ui::new_in_place_with_profile(
        storage,
        liuli_lvgl_widgets::Model::new(Size::new(WIDTH, HEIGHT)),
        liuli_lvgl_widgets::fonts(),
        Rect::new(0, 0, WIDTH, HEIGHT),
        InstantMs(0),
        board_profile,
    )
    .map_err(|_| 15u32)?;
    #[cfg(feature = "enhanced")]
    ui.set_layer_budget(1024 * 1024).map_err(|_| 16u32)?;
    ui.set_band_height(BAND_HEIGHT);
    let mut frames = 0;
    present(&mut ui, &mut screen, band, &mut frames)?;
    record!(1, 4);
    sampling::init();
    #[cfg(feature = "frame-replay")]
    {
        frame_replay::run(&mut ui, &mut screen, band, &mut frames)
    }
    #[cfg(not(feature = "frame-replay"))]
    {
        event_loop(ui, screen, band, frames, touch).await
    }
}

#[cfg(not(feature = "frame-replay"))]
async fn event_loop(
    mut ui: Ui<'_>,
    mut screen: Display,
    band: &mut [u16],
    mut frames: u32,
    touch: Option<touch::Touch>,
) -> Result<(), u32> {
    let mut clock = MonotonicClock32::new(1);
    clock.sample(sampling::millis());
    sampling::install(touch);
    let mut contacts = sampling::Contacts::default();
    let mut retry_at = 1000;
    let mut min_now = InstantMs(0);
    loop {
        let cutoff = sampling::millis();
        let now = InstantMs(clock.sample(cutoff).0.max(min_now.0));
        min_now = now;
        contacts.drain(&mut ui, cutoff, now)?;
        if ui.wakeup(now) == NextWakeup::Now {
            contacts.sync_floor(now);
            ui.tick(now).map_err(|_| 18u32)?;
        }
        if !sampling::online() && now.0 >= retry_at {
            let device = touch::Touch::detect().ok();
            record!(6, device.as_ref().map_or(0, |t| t.product));
            sampling::install(device);
            retry_at = now.0 + 2000;
        }
        record!(7, sampling::errors());
        #[cfg(feature = "diagnostics")]
        let (seq, ack) = {
            // Optional SWD test input: the host publishes coordinates before the sequence.
            // ACK follows successful presentation. No interrupts or test firmware are required.
            let seq = read_report(10);
            let ack = read_report(13);
            if seq != ack && read_report(11) == 6 {
                record!(14, screen.snapshot());
            } else if seq != ack {
                let packed = read_report(12);
                let point = Point::new(
                    (packed as u16 as i16) as i32,
                    ((packed >> 16) as u16 as i16) as i32,
                );
                let id = PointerId(15);
                let mut event_time = now;
                let ev = match read_report(11) {
                    // A complete short tap is timed on the board. USB round trips must
                    // never turn a regression tap into a long press.
                    5 => {
                        contacts.sync_floor(now);
                        ui.handle_input(RawInput::PointerDown { id, pos: point }, now)
                            .map_err(|_| 19u32)?;
                        present(&mut ui, &mut screen, band, &mut frames)?;
                        hw::delay(16_000);
                        let sampled = clock.sample(sampling::millis());
                        event_time = InstantMs(sampled.0.max(now.0.saturating_add(16)));
                        min_now = event_time;
                        contacts.drain(&mut ui, sampling::millis(), event_time)?;
                        contacts.sync_floor(event_time);
                        ui.tick(event_time).map_err(|_| 18u32)?;
                        RawInput::PointerUp { id, pos: point }
                    }
                    1 => RawInput::PointerDown { id, pos: point },
                    2 => RawInput::PointerUp { id, pos: point },
                    3 => RawInput::PointerMove { id, pos: point },
                    4 => RawInput::PointerCancel { id },
                    7 => RawInput::Nav(NavDir::Next),
                    8 => RawInput::Nav(NavDir::Prev),
                    9 => RawInput::Back,
                    _ => return Err(21),
                };
                contacts.sync_floor(event_time);
                ui.handle_input(ev, event_time).map_err(|_| 19u32)?;
            }
            (seq, ack)
        };
        present(&mut ui, &mut screen, band, &mut frames)?;
        #[cfg(any(not(feature = "showcase"), feature = "lvgl-widgets"))]
        record!(8, ui.model().page as u32);
        #[cfg(all(feature = "showcase", not(feature = "lvgl-widgets")))]
        record!(8, u32::from(ui.model().page_index()));
        #[cfg(feature = "diagnostics")]
        if seq != ack {
            record!(13, seq);
        }
        let after = clock.sample(sampling::millis());
        // Bound sleep across the u32 clock wrap and retry a missing controller.
        let mut wait_ms = if sampling::online() {
            1000
        } else {
            retry_at.saturating_sub(after.0)
        };
        if cfg!(feature = "diagnostics") {
            wait_ms = wait_ms.min(4);
        }
        match ui.wakeup(after) {
            NextWakeup::Now => wait_ms = 0,
            NextWakeup::At(t) => wait_ms = wait_ms.min(t.0.saturating_sub(after.0)),
            NextWakeup::OnEvent => {}
        }
        if !contacts.active() && wait_ms > 2 {
            let start = sampling::millis();
            screen.repair_idle(|| {
                !sampling::pending()
                    && u64::from(sampling::millis().wrapping_sub(start)) + 1 < wait_ms
            });
            wait_ms = wait_ms.saturating_sub(u64::from(sampling::millis().wrapping_sub(start)));
        }
        #[cfg(feature = "st-hal")]
        {
            let start = sampling::millis();
            while sampling::millis().wrapping_sub(start) < wait_ms as u32 && !sampling::pending() {
                cortex_m::asm::wfi();
            }
        }
        #[cfg(feature = "embassy")]
        if wait_ms != 0 {
            let _ = embassy_time::with_timeout(
                embassy_time::Duration::from_millis(wait_ms),
                sampling::wait(),
            )
            .await;
        }
    }
}
#[cfg(feature = "st-hal")]
#[unsafe(no_mangle)]
extern "C" fn firmware_main() -> ! {
    #[cfg(feature = "diagnostics")]
    for i in 0..16 {
        record!(i, 0);
    }
    // In the polling backend the loop never suspends.
    let mut future = core::pin::pin!(run());
    let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
    let core::task::Poll::Ready(result) = core::future::Future::poll(future.as_mut(), &mut cx)
    else {
        fail(0xfd)
    };
    match result {
        Err(code) => fail(code),
        Ok(()) => fail(0xfe),
    }
}
