use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;
use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::fmt::Debug;
use std::ptr::NonNull;

#[link(wasm_import_module = "liuli_web")]
unsafe extern "C" {
    fn band(x: i32, y: i32, w: u32, h: u32, pixels: *const u16);
    fn report(message: *const u8, len: usize);
    fn copy_text(out: *mut u8, len: usize);
}

struct Canvas;
impl DisplaySink for Canvas {
    type Error = Infallible;
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Infallible> {
        // The host consumes the borrowed RGB565 stripe synchronously.
        unsafe { band(rect.x, rect.y, rect.w, rect.h, pixels.as_ptr()) };
        Ok(())
    }
}

enum Event<'a> {
    FirstFrame,
    Tick,
    Input(RawInput),
    Text(TextInput<'a>),
}
type Step = Box<dyn FnMut(Event<'_>, InstantMs) -> Result<NextWakeup, String>>;

// The engine borrows its pinned allocation across browser callbacks. There is
// exactly one owner. Rust drops fields in declaration order, so the closure
// (and its engine) is destroyed before Storage and its retained layers.
struct Session {
    step: Step,
    _storage: StorageOwner,
}
struct StorageOwner(NonNull<Storage>);
impl Drop for StorageOwner {
    fn drop(&mut self) {
        // Created by Box::into_raw in mount and never otherwise reclaimed.
        unsafe { drop(Box::from_raw(self.0.as_ptr())) }
    }
}

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn error(message: &str) {
    // The JS import decodes the message before this borrow expires.
    unsafe { report(message.as_ptr(), message.len()) };
}

pub fn mount<A, F, E>(
    width: u32,
    height: u32,
    factory: impl for<'s> FnOnce(&'s mut Storage, Rect) -> Result<Engine<'s, 'static, A, F>, E>,
) -> i32
where
    A: App + 'static,
    F: FontProvider + TextMeasurer + 'static,
    F::Error: Debug,
    E: Debug,
{
    let init = || -> Result<(), String> {
        if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
            return Err("invalid logical viewport".into());
        }
        if STARTED.replace(true) {
            return Err("WebAssembly instance already mounted".into());
        }
        let owner = StorageOwner(NonNull::new(Box::into_raw(Box::new(Storage::new()))).unwrap());
        // The higher-ranked factory cannot retain this borrow outside the
        // returned engine. Session owns both and never exposes either.
        let storage = unsafe { &mut *owner.0.as_ptr() };
        let mut engine = factory(storage, Rect::new(0, 0, width, height))
            .map_err(|e| format!("create engine: {e:?}"))?;
        let words = (width as usize)
            .checked_mul(engine.band_height().min(height) as usize)
            .ok_or("stripe size overflow")?;
        let mut scratch = Vec::new();
        scratch
            .try_reserve_exact(words)
            .map_err(|e| e.to_string())?;
        scratch.resize(words, 0);
        let step: Step = Box::new(move |event, now| {
            if !matches!(event, Event::FirstFrame) {
                engine
                    .tick(now)
                    .map_err(|e| format!("advance: {e:?}, {:?}", engine.build_failure()))?;
            }
            match event {
                Event::FirstFrame | Event::Tick => {}
                Event::Input(input) => {
                    engine
                        .handle_input(input, now)
                        .map_err(|e| format!("input: {e:?}, {:?}", engine.build_failure()))?;
                }
                Event::Text(text) => {
                    engine
                        .try_text(text, now)
                        .map_err(|e| format!("text: {e:?}, {:?}", engine.build_failure()))?;
                }
            }
            engine
                .present(&mut Canvas, &mut scratch)
                .map_err(|e| format!("present: {e:?}"))?;
            Ok(engine.wakeup(now))
        });
        SESSION.set(Some(Session {
            step,
            _storage: owner,
        }));
        Ok(())
    };
    match init() {
        Ok(()) => 1,
        Err(e) => {
            error(&e);
            0
        }
    }
}

fn run(event: Event<'_>, ms: f64) -> Result<f64, String> {
    if !ms.is_finite() || !(0.0..=9_007_199_254_740_991.0).contains(&ms) {
        return Err("invalid monotonic timestamp".into());
    }
    SESSION.with_borrow_mut(|slot| {
        let session = slot.as_mut().ok_or("application is not mounted")?;
        Ok(match (session.step)(event, InstantMs(ms as u64))? {
            NextWakeup::OnEvent => -1.0,
            NextWakeup::Now => 0.0,
            NextWakeup::At(at) => at.0 as f64,
        })
    })
}

fn event(kind: u32, value: i32, x: i32, y: i32, ms: f64) -> Result<f64, String> {
    let input = match kind {
        0 => return run(Event::Tick, ms),
        21 => return run(Event::FirstFrame, ms),
        1..=5 => {
            let id = PointerId(u8::try_from(value).map_err(|_| "invalid pointer id")?);
            let pos = Point::new(x, y);
            match kind {
                1 => RawInput::PointerDown { id, pos },
                2 => RawInput::PointerMove { id, pos },
                3 => RawInput::PointerUp { id, pos },
                4 => RawInput::PointerCancel { id },
                _ => RawInput::PointerHover { id, pos },
            }
        }
        6 => RawInput::Nav(NavDir::Prev),
        7 => RawInput::Nav(NavDir::Next),
        8 => RawInput::Nav(NavDir::Left),
        9 => RawInput::Nav(NavDir::Right),
        10 => RawInput::Nav(NavDir::Up),
        11 => RawInput::Nav(NavDir::Down),
        12 => RawInput::Activate,
        13 => RawInput::Back,
        14 => RawInput::Adjust(i16::try_from(value).map_err(|_| "invalid adjustment")?),
        15..=20 => {
            let mut bytes = Vec::new();
            if kind == 15 || kind == 16 {
                let len = usize::try_from(value).map_err(|_| "invalid text length")?;
                bytes.try_reserve_exact(len).map_err(|e| e.to_string())?;
                bytes.resize(len, 0);
                // The JS side copies exactly this many bytes from its pending UTF-8 input.
                unsafe { copy_text(bytes.as_mut_ptr(), len) };
            }
            let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            let input = match kind {
                15 => TextInput::Compose(text),
                16 => TextInput::Commit(text),
                17 => TextInput::Cancel,
                18 => TextInput::Backspace,
                19 => TextInput::Left,
                _ => TextInput::Right,
            };
            return run(Event::Text(input), ms);
        }
        _ => return Err("unknown browser input".into()),
    };
    run(Event::Input(input), ms)
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_web_event(kind: u32, value: i32, x: i32, y: i32, ms: f64) -> f64 {
    event(kind, value, x, y, ms).unwrap_or_else(|e| {
        error(&e);
        -2.0
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_web_drop() {
    SESSION.set(None);
}
