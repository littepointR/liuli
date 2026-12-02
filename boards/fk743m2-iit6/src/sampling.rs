//! TIM7 schedules GT911 polling; thread mode owns I2C reads and UI dispatch.
#[cfg(not(feature = "frame-replay"))]
use crate::touch::Touch;
use core::cell::RefCell;
#[cfg(all(feature = "diagnostics", not(feature = "frame-replay")))]
use core::sync::atomic::AtomicU32;
#[cfg(not(feature = "frame-replay"))]
use core::sync::atomic::{AtomicBool, Ordering};
use cortex_m::interrupt::{self, Mutex};
use liuli::core::input::TouchQueue;
pub use liuli::core::input::TouchSample as Event;
use liuli::prelude::*;

unsafe extern "C" {
    fn HAL_GetTick() -> u32;
    fn fk_sample_timer_init(period_ms: u32);
    fn fk_sample_timer_enable(run: i32);
    fn fk_sample_timer_ack();
}
pub fn millis() -> u32 {
    unsafe { HAL_GetTick() }
}

static QUEUE: Mutex<RefCell<TouchQueue<64>>> = Mutex::new(RefCell::new(TouchQueue::new()));
#[cfg(not(feature = "frame-replay"))]
static DEVICE: Mutex<RefCell<Option<Touch>>> = Mutex::new(RefCell::new(None));
#[cfg(not(feature = "frame-replay"))]
static ONLINE: AtomicBool = AtomicBool::new(false);
#[cfg(not(feature = "frame-replay"))]
static POLL_DUE: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "diagnostics")]
#[cfg(not(feature = "frame-replay"))]
static ERRORS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "touch-irq")]
#[cfg(not(feature = "frame-replay"))]
static EDGE: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "embassy")]
static WAITER: Mutex<RefCell<Option<core::task::Waker>>> = Mutex::new(RefCell::new(None));

pub fn init() {
    unsafe { fk_sample_timer_init(crate::TOUCH_POLL_MS as u32) };
}
#[cfg(not(feature = "frame-replay"))]
pub fn install(touch: Option<Touch>) {
    interrupt::free(|cs| {
        let present = touch.is_some();
        DEVICE.borrow(cs).replace(touch);
        ONLINE.store(present, Ordering::Release);
        unsafe { fk_sample_timer_enable(i32::from(present)) };
    });
}
#[cfg(not(feature = "frame-replay"))]
pub fn online() -> bool {
    ONLINE.load(Ordering::Acquire)
}
#[cfg(feature = "diagnostics")]
#[cfg(not(feature = "frame-replay"))]
pub fn errors() -> u32 {
    ERRORS.load(Ordering::Relaxed)
}

#[cfg(feature = "touch-irq")]
#[cfg(not(feature = "frame-replay"))]
pub fn kick() {
    EDGE.store(true, Ordering::Release);
    if online() {
        POLL_DUE.store(true, Ordering::Release);
        unsafe { fk_sample_timer_enable(1) };
        #[cfg(feature = "embassy")]
        interrupt::free(|cs| {
            if let Some(w) = WAITER.borrow(cs).take() {
                w.wake();
            }
        });
    }
}
pub(super) fn push(ms: u32, event: Event) {
    interrupt::free(|cs| {
        QUEUE.borrow(cs).borrow_mut().push(ms, event);
        #[cfg(feature = "embassy")]
        if let Some(w) = WAITER.borrow(cs).take() {
            w.wake();
        }
    });
}
pub fn pop_due(cutoff: u32) -> Option<(u32, Event)> {
    interrupt::free(|cs| QUEUE.borrow(cs).borrow_mut().pop_due(cutoff))
}
pub fn pending() -> bool {
    #[cfg(not(feature = "frame-replay"))]
    poll_if_due();
    interrupt::free(|cs| !QUEUE.borrow(cs).borrow().is_empty())
}
#[cfg(feature = "embassy")]
pub async fn wait() {
    core::future::poll_fn(|cx| {
        #[cfg(not(feature = "frame-replay"))]
        poll_if_due();
        interrupt::free(|cs| {
            if !QUEUE.borrow(cs).borrow().is_empty() {
                core::task::Poll::Ready(())
            } else {
                WAITER.borrow(cs).replace(Some(cx.waker().clone()));
                core::task::Poll::Pending
            }
        })
    })
    .await;
}
#[unsafe(no_mangle)]
extern "C" fn TIM7() {
    unsafe { fk_sample_timer_ack() };
    #[cfg(feature = "frame-replay")]
    {
        crate::frame_replay::sample_due(millis());
    }
    #[cfg(not(feature = "frame-replay"))]
    {
        POLL_DUE.store(true, Ordering::Release);
        #[cfg(feature = "embassy")]
        interrupt::free(|cs| {
            if let Some(w) = WAITER.borrow(cs).take() {
                w.wake();
            }
        });
    }
}
#[cfg(not(feature = "frame-replay"))]
fn poll_if_due() {
    if POLL_DUE.swap(false, Ordering::AcqRel) {
        poll_device();
    }
}
#[cfg(not(feature = "frame-replay"))]
fn poll_device() {
    let Some(mut device) = interrupt::free(|cs| DEVICE.borrow(cs).take()) else {
        return;
    };
    #[cfg(feature = "touch-irq")]
    EDGE.store(false, Ordering::Release);
    let ms = millis();
    let ok = device.poll(|event| push(ms, Event::Input(event)));
    interrupt::free(|cs| {
        QUEUE
            .borrow(cs)
            .borrow_mut()
            .finish_snapshot(!device.active());
        if !ok {
            ONLINE.store(false, Ordering::Release);
            unsafe { fk_sample_timer_enable(0) };
            #[cfg(feature = "diagnostics")]
            ERRORS.fetch_add(1, Ordering::Relaxed);
        } else {
            #[cfg(feature = "touch-irq")]
            if !device.active() && !EDGE.load(Ordering::Acquire) {
                unsafe { fk_sample_timer_enable(0) };
            }
            DEVICE.borrow(cs).replace(Some(device));
        }
    });
}

#[cfg(feature = "frame-replay")]
pub fn replay_timer(run: bool) {
    unsafe { fk_sample_timer_enable(i32::from(run)) };
}

/// Cancel only contacts whose down was actually delivered to this engine.
#[derive(Default)]
pub struct Contacts {
    active: u16,
    last_time: InstantMs,
}
impl Contacts {
    pub fn active(&self) -> bool {
        self.active != 0
    }
    pub fn sync_floor(&mut self, floor: InstantMs) {
        if floor.0 > self.last_time.0 {
            self.last_time = floor;
        }
    }
    #[cfg(not(feature = "frame-replay"))]
    pub fn drain(
        &mut self,
        ui: &mut crate::Ui<'_>,
        cutoff: u32,
        now: InstantMs,
    ) -> Result<(), u32> {
        poll_if_due();
        self.sync_floor(now);
        while let Some((ms, event)) = pop_due(cutoff) {
            let raw_time = now.0.saturating_sub(u64::from(cutoff.wrapping_sub(ms)));
            let time = InstantMs(raw_time.max(self.last_time.0));
            self.dispatch(ui, event, time)?;
        }
        Ok(())
    }

    pub fn dispatch(
        &mut self,
        ui: &mut crate::Ui<'_>,
        event: Event,
        now: InstantMs,
    ) -> Result<(), u32> {
        let now = InstantMs(now.0.max(self.last_time.0));
        self.last_time = now;
        let cancel_first = matches!(event, Event::Input(input) if input.is_cancel());
        if !matches!(event, Event::CancelContacts) && !cancel_first {
            ui.tick(now).map_err(|_| 18u32)?;
        }
        match event {
            Event::Input(input) => {
                match input {
                    RawInput::CancelAll => self.active = 0,
                    RawInput::PointerDown { id, .. } => self.active |= 1 << id.0,
                    RawInput::PointerUp { id, .. } | RawInput::PointerCancel { id } => {
                        self.active &= !(1 << id.0)
                    }
                    _ => {}
                }
                ui.handle_input(input, now).map_err(|_| 19u32)?;
                if cancel_first {
                    ui.tick(now).map_err(|_| 18u32)?;
                }
            }
            Event::CancelContacts => {
                for id in 0..16 {
                    if self.active & (1 << id) != 0 {
                        ui.handle_input(RawInput::PointerCancel { id: PointerId(id) }, now)
                            .map_err(|_| 19u32)?;
                    }
                }
                self.active = 0;
            }
            Event::Tick => {}
        }
        Ok(())
    }
}
