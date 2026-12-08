use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;
use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::fmt::Debug;
use std::ptr::NonNull;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "liuli_web")]
unsafe extern "C" {
    fn band(x: i32, y: i32, w: u32, h: u32, pixels: *const u16);
    fn report(message: *const u8, len: usize);
    fn copy_text(out: *mut u8, len: usize);
}

#[cfg(not(target_arch = "wasm32"))]
mod host_stub {
    use std::cell::RefCell;

    thread_local! {
        pub(super) static LAST_BAND: RefCell<Option<(i32, i32, u32, u32, Vec<u16>)>> = const { RefCell::new(None) };
        pub(super) static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
        pub(super) static NEXT_TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) unsafe fn band(x: i32, y: i32, w: u32, h: u32, pixels: *const u16) {
        let len = (w as usize).saturating_mul(h as usize);
        let slice = unsafe { core::slice::from_raw_parts(pixels, len) };
        LAST_BAND.with(|cell| *cell.borrow_mut() = Some((x, y, w, h, slice.to_vec())));
    }

    pub(super) unsafe fn report(message: *const u8, len: usize) {
        let slice = unsafe { core::slice::from_raw_parts(message, len) };
        let msg = String::from_utf8_lossy(slice).into_owned();
        LAST_ERROR.with(|cell| *cell.borrow_mut() = Some(msg));
    }

    pub(super) unsafe fn copy_text(out: *mut u8, len: usize) {
        NEXT_TEXT.with(|cell| {
            let data = cell.borrow();
            let count = len.min(data.len());
            unsafe { core::ptr::copy_nonoverlapping(data.as_ptr(), out, count) };
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
use host_stub::{band, copy_text, report};

struct Canvas;
impl DisplaySink for Canvas {
    type Error = Infallible;
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Infallible> {
        // The host consumes the borrowed RGB565 stripe synchronously.
        unsafe { band(rect.x, rect.y, rect.w, rect.h, pixels.as_ptr()) };
        Ok(())
    }
}

#[derive(Copy, Clone, Default, Eq, PartialEq, Debug)]
struct ImeSnapshot {
    owner: Option<TextOwner>,
    generation: u32,
    needs_hold: bool,
    multiline_edit: bool,
    rect: Rect,
}

#[derive(Copy, Clone, Default, Eq, PartialEq, Debug)]
struct ButtonSnapshot {
    pressed_changed: bool,
    pressed: bool,
    action: Option<u32>,
}

enum Event<'a> {
    FirstFrame,
    Tick,
    Input(RawInput),
    RawButtonEdge(bool),
    RawButtonCancel,
    ConfigureButton {
        config: SingleButtonConfig,
        route_to_engine: bool,
    },
    CompositionPress(PointerId, Point),
    Text(TextInput<'a>),
    Resize(Size),
}
type Step = Box<
    dyn FnMut(Event<'_>, InstantMs) -> Result<(NextWakeup, ImeSnapshot, ButtonSnapshot), String>,
>;

// The engine borrows its pinned allocation across browser callbacks. There is
// exactly one owner. Rust drops fields in declaration order, so the closure
// (and its engine) is destroyed before Storage and its retained layers.
struct Session {
    step: Step,
    ime: Cell<ImeSnapshot>,
    button: Cell<ButtonSnapshot>,
    _storage: Option<StorageOwner>,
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

struct ButtonDriver {
    button: SingleButton,
    down: bool,
    route: bool,
}

impl Default for ButtonDriver {
    fn default() -> Self { Self { button: SingleButton::new(), down: false, route: true } }
}

impl ButtonDriver {
    fn sample(&mut self, event: &Event<'_>, now: InstantMs) -> (Option<bool>, Option<RawInput>, ButtonSnapshot) {
        let (edge, input) = match *event {
            Event::RawButtonEdge(down) => {
                self.down = down;
                self.button.sample_transition(down, now)
            }
            Event::Tick if self.button.is_debouncing() => self.button.sample_transition(self.down, now),
            Event::RawButtonCancel | Event::Input(RawInput::CancelAll) => {
                let pressed = self.button.is_pressed();
                self.down = false;
                self.button = SingleButton::with_config(self.button.config);
                (pressed.then_some(false), None)
            }
            Event::ConfigureButton { config, route_to_engine } => {
                self.down = false;
                self.route = route_to_engine;
                self.button = SingleButton::with_config(config);
                (None, None)
            }
            _ => (None, None),
        };
        let snapshot = ButtonSnapshot { pressed_changed: edge.is_some(), pressed: self.button.is_pressed(),
            action: input.map(encode_button_action) };
        if self.route { (edge, input, snapshot) } else { (None, None, snapshot) }
    }
}

fn decode_button_action(code: u32) -> Result<RawInput, &'static str> {
    match code {
        0 => Ok(RawInput::Nav(NavDir::Next)),
        1 => Ok(RawInput::Nav(NavDir::Prev)),
        2 => Ok(RawInput::Activate),
        3 => Ok(RawInput::Back),
        _ => Err("unknown button action"),
    }
}

fn encode_button_action(input: RawInput) -> u32 {
    match input {
        RawInput::Nav(NavDir::Next) => 0,
        RawInput::Nav(NavDir::Prev) => 1,
        RawInput::Activate => 2,
        RawInput::Back => 3,
        _ => 0,
    }
}

fn earlier_wakeup(a: NextWakeup, b: NextWakeup) -> NextWakeup {
    match (a, b) {
        (NextWakeup::Now, _) | (_, NextWakeup::Now) => NextWakeup::Now,
        (NextWakeup::At(t1), NextWakeup::At(t2)) => NextWakeup::At(t1.min(t2)),
        (NextWakeup::At(t), NextWakeup::OnEvent) | (NextWakeup::OnEvent, NextWakeup::At(t)) => {
            NextWakeup::At(t)
        }
        (NextWakeup::OnEvent, NextWakeup::OnEvent) => NextWakeup::OnEvent,
    }
}
fn error(message: &str) {
    // The JS import decodes the message before this borrow expires.
    unsafe { report(message.as_ptr(), message.len()) };
}

/// A browser can host the same packed firmware page or a themed engine. The
/// selected factory runs before any engine storage or framebuffer is allocated.
#[cfg(feature = "mono")]
pub struct CanvasTarget<I: liuli::render::mono::FramePage<W, P>, C, R, const W: usize, const P: usize> {
    pub panel: Option<super::Panel>,
    pub screen: Size,
    pub page: I::Options,
    pub update: C,
    pub application: R,
}

#[cfg(feature = "mono")]
impl<I, C, R, D: 'static, const W: usize, const P: usize>
    liuli::core::view::fixed_page::PageTarget<D> for CanvasTarget<I, C, R, W, P>
where
    I: liuli::render::mono::FramePage<W, P> + 'static,
    C: FnMut(&mut I, &mut liuli::render::mono::MonoFrame<W, P>, InstantMs) + 'static,
    R: FnOnce() -> i32,
{
    type Mounted = i32;
    const INK_BYTES: usize = std::mem::size_of::<I>() + W * P;
    fn ink_budget(&self) -> Option<usize> {
        let panel = self.panel.as_ref()?;
        (panel.size == Size::new(W as u32, P as u32 * 8) && self.screen == panel.size).then_some(panel.page_ram)
    }
    fn mount_retained(self, _: &'static D) -> i32 { (self.application)() }
    fn mount_ink(self, body: &'static liuli::core::view::PageBody) -> i32 {
        use liuli::render::mono::MonoFrame;
        if STARTED.replace(true) { error("WebAssembly instance already mounted"); return 0; }
        let panel = self.panel.unwrap();
        let mut pixels = MonoFrame::<W, P>::new();
        let mut page = I::open(self.page, body, &mut pixels);
        let mut pointer = None;
        let mut key_down = false;
        let mut update = self.update;
        let mut button = ButtonDriver::default();
        let mut viewport = self.screen;
        let mut clock = InstantMs(0);
        let step: Step = Box::new(move |event, now| {
            if now < clock { return Err("clock went backwards".into()); }
            clock = now;
            let force = matches!(event, Event::FirstFrame | Event::Resize(_));
            let before = pixels.0;
            if !matches!(event, Event::FirstFrame | Event::ConfigureButton { .. }) {
                update(&mut page, &mut pixels, now);
                page.frame(&mut pixels, now);
            }
            let (edge, raw, snapshot) = button.sample(&event, now);
            if let Some(down) = edge { page.pressed(down, now); }
            if let Some(input) = raw { page.input(input, now); }
            match event {
                // The hardware preview exposes one clickable panel; its B1 input
                // reaches the page separately through the button driver.
                Event::Input(RawInput::PointerDown { id, pos }) | Event::CompositionPress(id, pos)
                    if pointer.is_none() && pixels.bounds().contains_point(pos) => pointer = Some(id),
                Event::Input(RawInput::PointerUp { id, pos }) if pointer == Some(id) => {
                    pointer = None;
                    if pixels.bounds().contains_point(pos) { page.input(RawInput::Activate, now); }
                }
                Event::Input(RawInput::PointerCancel { id }) if pointer == Some(id) => pointer = None,
                Event::Input(RawInput::CancelAll) => { pointer = None; key_down = false; }
                Event::Input(RawInput::KeyDown(HoldKey::Activate)) => key_down = true,
                Event::Input(RawInput::KeyUp(HoldKey::Activate)) if std::mem::take(&mut key_down) =>
                    page.input(RawInput::Activate, now),
                Event::Input(input @ (RawInput::Activate | RawInput::Back)) => page.input(input, now),
                Event::Resize(size) => {
                    if size.width == 0 || size.height == 0 || size.width > i32::MAX as u32 || size.height > i32::MAX as u32 {
                        return Err("invalid logical viewport".into());
                    }
                    viewport = size;
                }
                _ => {}
            }
            page.frame(&mut pixels, now);
            let width = W.min(viewport.width as usize);
            let mut row = [0u16; W];
            for (p, bytes) in pixels.0.iter().enumerate() {
                if !force && *bytes == before[p] { continue; }
                for y in p*8..((p+1)*8).min(viewport.height as usize) {
                    for (dst, byte) in row[..width].iter_mut().zip(bytes) {
                        *dst = if byte & (1 << (y % 8)) == 0 { panel.background } else { panel.foreground };
                    }
                    Canvas.flush_rect(Rect::new(0, y as i32, width as u32, 1), &row[..width]).unwrap();
                }
            }
            let wake = if page.needs_frame() { NextWakeup::At(now.saturating_add(16)) } else { NextWakeup::OnEvent };
            Ok((earlier_wakeup(wake, button.button.next_deadline()), ImeSnapshot::default(), snapshot))
        });
        SESSION.set(Some(Session { step, ime: Cell::default(), button: Cell::default(), _storage: None }));
        1
    }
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
        let mut button = ButtonDriver::default();
        let step: Step = Box::new(move |event, now| {
            // A timer can replace the editor during this same browser event.
            let owner = match event {
                Event::Text(_) | Event::CompositionPress(..) => engine.text_owner(),
                _ => None,
            };
            let cancel_first = matches!(event, Event::Input(input) if input.is_cancel());
            if !matches!(event, Event::FirstFrame | Event::ConfigureButton { .. }) && !cancel_first
            {
                engine
                    .tick(now)
                    .map_err(|e| format!("advance: {e:?}, {:?}", engine.build_failure()))?;
            }
            let (pressed, raw, snapshot) = button.sample(&event, now);
            match event {
                Event::FirstFrame | Event::Tick | Event::RawButtonEdge(_) | Event::RawButtonCancel
                    | Event::ConfigureButton { .. } => {}
                Event::Input(input) => {
                    engine
                        .handle_input(input, now)
                        .map_err(|e| format!("input: {e:?}, {:?}", engine.build_failure()))?;
                    if cancel_first {
                        engine.tick(now).map_err(|e| format!("advance: {e:?}"))?;
                    }
                }
                Event::CompositionPress(id, pos) => {
                    let owner = owner.filter(|_| owner == engine.text_owner());
                    let tree = engine.active_tree();
                    let hit = liuli::core::focus::hit_test_interactive(tree, pos)
                        .map(|slot| tree.nodes[usize::from(slot)].key);
                    // The current editor needs its displayed preedit to interpret the press.
                    // When leaving, close the old editor's composition while it still owns text.
                    let same_editor = owner.is_some_and(|editor| Some(editor.key) == hit);
                    if owner.is_some() && !same_editor {
                        engine
                            .try_text(TextInput::Cancel, now)
                            .map_err(|e| format!("text: {e:?}"))?;
                    }
                    engine
                        .handle_input(RawInput::PointerDown { id, pos }, now)
                        .map_err(|e| format!("input: {e:?}, {:?}", engine.build_failure()))?;
                    if same_editor && engine.text_owner() == owner {
                        engine
                            .try_text(TextInput::Cancel, now)
                            .map_err(|e| format!("text: {e:?}"))?;
                    }
                }
                Event::Text(_) if owner.is_none() || owner != engine.text_owner() => {}
                Event::Text(text) => {
                    engine
                        .try_text(text, now)
                        .map_err(|e| format!("text: {e:?}, {:?}", engine.build_failure()))?;
                }
                Event::Resize(size) => {
                    if size.width == 0
                        || size.height == 0
                        || size.width > i32::MAX as u32
                        || size.height > i32::MAX as u32
                    {
                        return Err("invalid logical viewport".into());
                    }
                    let needed = (size.width as usize)
                        .checked_mul(engine.band_height().min(size.height) as usize)
                        .ok_or("stripe size overflow")?;
                    if needed > scratch.len() {
                        scratch
                            .try_reserve_exact(needed - scratch.len())
                            .map_err(|e| e.to_string())?;
                        scratch.resize(needed, 0);
                    }
                    engine
                        .resize(size, now)
                        .map_err(|e| format!("resize: {e:?}, {:?}", engine.build_failure()))?;
                }
            }
                if let Some(pressed) = pressed {
                    let _ = engine.try_set_focused_pressed(pressed, now);
                }
                if let Some(raw) = raw {
                    engine
                        .handle_input(raw, now)
                        .map_err(|e| format!("input: {e:?}, {:?}", engine.build_failure()))?;
                    if raw.is_cancel() {
                        engine.tick(now).map_err(|e| format!("advance: {e:?}"))?;
                    }
                }
            engine
                .present(&mut Canvas, &mut scratch)
                .map_err(|e| format!("present: {e:?}"))?;
            let tree = engine.active_tree();
            let focused_slot = engine.focus().focused_slot(tree);
            let current_owner = engine.text_owner();
            let accepts_text = current_owner.is_some();
            let needs_hold = focused_slot.is_some_and(|s| {
                let spec = tree.nodes[s as usize].props.input_spec();
                spec.long_press || spec.repeatable
            });
            let multiline_edit = accepts_text
                && engine.focus().editing
                && focused_slot.is_some_and(|s| tree.nodes[s as usize].props.nav_2d());
            let rect = if accepts_text {
                focused_slot.map_or(Rect::ZERO, |s| tree.projected_screen_rect(s))
            } else {
                Rect::ZERO
            };
            Ok((
                earlier_wakeup(engine.wakeup(now), button.button.next_deadline()),
                ImeSnapshot {
                    owner: current_owner,
                    generation: 0,
                    needs_hold,
                    multiline_edit,
                    rect,
                },
                snapshot,
            ))
        });
        SESSION.set(Some(Session {
            step,
            ime: Cell::new(ImeSnapshot::default()),
            button: Cell::new(ButtonSnapshot::default()),
            _storage: Some(owner),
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
        let (wakeup, mut ime, button_snap) = (session.step)(event, InstantMs(ms as u64))?;
        let previous = session.ime.get();
        ime.generation = previous
            .generation
            .wrapping_add(u32::from(previous.owner != ime.owner));
        session.ime.set(ime);
        session.button.set(button_snap);
        Ok(match wakeup {
            NextWakeup::OnEvent => -1.0,
            NextWakeup::Now => 0.0,
            NextWakeup::At(at) => at.0 as f64,
        })
    })
}

fn decode_hold_key(value: i32) -> Result<HoldKey, &'static str> {
    match value {
        0 => Ok(HoldKey::Activate),
        1 => Ok(HoldKey::AdjustPrev),
        2 => Ok(HoldKey::AdjustNext),
        _ => Err("unknown hold key"),
    }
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
        22 => RawInput::KeyDown(decode_hold_key(value)?),
        23 => RawInput::KeyUp(decode_hold_key(value)?),
        26 => RawInput::KeyCancel(decode_hold_key(value)?),
        27 => RawInput::CancelAll,
        28 => {
            let id = PointerId(u8::try_from(value).map_err(|_| "invalid pointer id")?);
            return run(Event::CompositionPress(id, Point::new(x, y)), ms);
        }
        29 => return run(Event::RawButtonEdge(value != 0), ms),
        30 => return run(Event::RawButtonCancel, ms),
        31 => {
            let raw_val = value as u32;
            let debounce_ms = (raw_val & 0xffff) as u16;
            let short_max_ms = ((raw_val >> 16) & 0xffff) as u16;
            let mid_max_ms = u16::try_from(x).map_err(|_| "invalid mid_max_ms")?;
            let flags = y as u32;
            let config = SingleButtonConfig {
                debounce_ms,
                short_max_ms,
                mid_max_ms,
                short_input: decode_button_action(flags & 0xf)?,
                mid_input: decode_button_action((flags >> 4) & 0xf)?,
                long_input: decode_button_action((flags >> 8) & 0xf)?,
            };
            let route_to_engine = ((flags >> 12) & 1) != 0;
            return run(
                Event::ConfigureButton {
                    config,
                    route_to_engine,
                },
                ms,
            );
        }
        24 => RawInput::PointerWheel {
            pos: Point::new(x, y),
            delta: Point::new(value >> 16, i32::from(value as i16)),
        },
        25 => {
            let w = u32::try_from(x).map_err(|_| "invalid resize width")?;
            let h = u32::try_from(y).map_err(|_| "invalid resize height")?;
            return run(Event::Resize(Size::new(w, h)), ms);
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
pub extern "C" fn liuli_web_ime_state(field: u32) -> i32 {
    let snap = SESSION.with_borrow(|slot| slot.as_ref().map(|s| s.ime.get()).unwrap_or_default());
    match field {
        0 => {
            i32::from(snap.owner.is_some())
                | (i32::from(snap.needs_hold) << 1)
                | (i32::from(snap.multiline_edit) << 2)
        }
        1 => snap.rect.x,
        2 => snap.rect.y,
        3 => snap.rect.w as i32,
        4 => snap.rect.h as i32,
        5 => 1,                      // Ordered composition and pointer press (event 28).
        6 => snap.generation as i32, // Changes when the page, scope or editor changes.
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_web_button_state() -> i32 {
    let snap =
        SESSION.with_borrow(|slot| slot.as_ref().map(|s| s.button.get()).unwrap_or_default());
    i32::from(snap.pressed_changed)
        | (i32::from(snap.pressed) << 1)
        | (i32::from(snap.action.is_some()) << 2)
        | ((snap.action.unwrap_or(0) as i32) << 4)
}

#[unsafe(no_mangle)]
pub extern "C" fn liuli_web_drop() {
    SESSION.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    struct DummyFont;
    impl liuli::core::layout::TextMeasurer for DummyFont {
        fn line_height(&self, _: FontId) -> u32 {
            10
        }
        fn measure(
            &self,
            text: &str,
            _: liuli::core::layout::TextMeasureSpec,
        ) -> liuli::core::layout::TextMeasureOut {
            let w = (text.chars().count() as u32).saturating_mul(6);
            liuli::core::layout::TextMeasureOut {
                size: Size::new(w, 10),
                ink: Rect::new(0, 0, w, 10),
                lines: 1,
                cacheable: true,
            }
        }
    }
    impl FontProvider for DummyFont {
        type Error = Infallible;
        fn line_height(&self, _: FontId) -> u32 {
            10
        }
        fn ascent(&self, _: FontId) -> i16 {
            8
        }
        fn descent(&self, _: FontId) -> u16 {
            2
        }
        fn line_gap(&self, _: FontId) -> u16 {
            0
        }
        fn has_kerning(&self, _: FontId) -> bool {
            false
        }
        fn kerning(&self, _: FontId, _: char, _: char) -> Result<i16, Infallible> {
            Ok(0)
        }
        fn resolve_char(
            &self,
            _: FontId,
            ch: char,
        ) -> Result<liuli::text::ResolvedGlyph, Infallible> {
            Ok(liuli::text::ResolvedGlyph {
                metrics: liuli::text::GlyphMetrics {
                    unicode: ch as u32,
                    advance: 6,
                    bearing_x: 0,
                    bearing_y: 8,
                    width: 4,
                    height: 6,
                    data_offset: 0,
                },
                info: liuli::text::FaceInfo {
                    format: liuli::text::GlyphFormat::A1,
                    encoding: liuli::text::GlyphEncoding::Raw,
                    phases: 1,
                    advance_q2: false,
                },
                from_fallback: false,
            })
        }
        fn with_glyph_bytes<R>(
            &self,
            _: FontId,
            _: bool,
            _: liuli::text::GlyphMetrics,
            f: impl FnOnce(&[u8], liuli::text::GlyphEncoding) -> R,
        ) -> Result<R, Infallible> {
            Ok(f(&[0u8; 6], liuli::text::GlyphEncoding::Raw))
        }
    }

    struct WebTestModel {
        actions: Rc<RefCell<Vec<ActionKind>>>,
        text: Rc<RefCell<String>>,
    }

    struct WebTestApp;
    impl App for WebTestApp {
        type Model = WebTestModel;
        type ViewState = ();
        type Msg = ActionKind;
        fn update(m: &mut WebTestModel, action: ActionKind, _: InstantMs) -> Change {
            m.actions.borrow_mut().push(action);
            Change::View
        }
        fn view(_: &WebTestModel) -> impl liuli::scene::Scene {
            liuli::scene::scene(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                (
                    liuli::component::leaf(Key(2), NodeKind::Button, || {
                        NodeProps::new()
                            .size(Length::Px(40), Length::Px(12))
                            .input(liuli::core::input::InputSpec::HOLD_CONFIRM)
                    }),
                    liuli::component::leaf(Key(3), NodeKind::Button, || {
                        NodeProps::new()
                            .size(Length::Px(40), Length::Px(12))
                            .focusable(true)
                    }),
                ),
            )
        }
        fn on_action(_: &WebTestModel, ev: UiAction) -> Option<ActionKind> {
            (ev.key == Key(2)).then_some(ev.kind)
        }
        fn accepts_text(_: &WebTestModel, key: Key) -> bool {
            key == Key(3)
        }
        fn update_text(
            m: &mut WebTestModel,
            _: Key,
            input: TextInput<'_>,
            _: InstantMs,
        ) -> Option<Change> {
            if let TextInput::Commit(text) = input {
                m.text.borrow_mut().push_str(text);
                Some(Change::View)
            } else {
                None
            }
        }
    }

    #[test]
    fn runtime_handles_hold_wheel_resize_and_ime_state() {
        STARTED.set(false);
        SESSION.set(None);

        let actions = Rc::new(RefCell::new(Vec::new()));
        let text = Rc::new(RefCell::new(String::new()));
        let model = WebTestModel {
            actions: Rc::clone(&actions),
            text: Rc::clone(&text),
        };

        let ok = mount(64, 32, move |storage, bounds| {
            let engine = Engine::<WebTestApp, DummyFont>::new_in_place_with_profile(
                storage,
                model,
                DummyFont,
                bounds,
                InstantMs(0),
                InputProfile::KEYPAD,
            )?;
            Ok::<_, BuildError>(engine)
        });
        assert_eq!(ok, 1);

        // FirstFrame -> focus lands on Key(2) (HOLD_CONFIRM): accepts_text=false, needs_hold=true.
        assert!(liuli_web_event(21, 0, 0, 0, 0.0) != -2.0);
        assert_eq!(liuli_web_ime_state(0), 0b10);

        // Opcode 22 KeyDown(Activate) & 23 KeyUp(Activate).
        assert!(liuli_web_event(22, 0, 0, 0, 10.0) != -2.0);
        assert!(liuli_web_event(23, 0, 0, 0, 20.0) != -2.0);
        assert_eq!(*actions.borrow(), [ActionKind::Activate]);

        // Nav Next moves focus to Key(3) (accepts_text=true, needs_hold=false) with valid rect.
        assert!(liuli_web_event(7, 0, 0, 0, 30.0) != -2.0);
        assert_eq!(liuli_web_ime_state(0), 0b01);
        let rect = [
            liuli_web_ime_state(1),
            liuli_web_ime_state(2),
            liuli_web_ime_state(3),
            liuli_web_ime_state(4),
        ];
        assert!(
            rect[2] > 0 && rect[3] > 0,
            "expected IME rect, got {rect:?}"
        );

        // Opcode 16 Commit text pulls from host_stub::NEXT_TEXT cleanly.
        host_stub::NEXT_TEXT.with(|c| *c.borrow_mut() = b"ok".to_vec());
        assert!(liuli_web_event(16, 2, 0, 0, 40.0) != -2.0);
        assert_eq!(text.borrow().as_str(), "ok");

        // Opcode 24 PointerWheel with signed negative dx=-2, dy=-3 must succeed.
        let packed = ((-2i32) << 16) | (((-3i16) as u16) as i32);
        assert!(liuli_web_event(24, packed, 10, 10, 50.0) != -2.0);

        // Opcode 25 Resize grows scratch and presents full 128x64 viewport.
        assert!(liuli_web_event(25, 0, 128, 64, 60.0) != -2.0);
        let band_info = host_stub::LAST_BAND.with(|c| c.borrow().clone()).unwrap();
        assert_eq!(band_info.2, 128);
        assert_eq!(liuli_web_ime_state(0), 0b01);

        assert!(liuli_web_event(6, 0, 0, 0, 70.0) != -2.0);
        assert_eq!(liuli_web_ime_state(0), 0b10);
        assert!(liuli_web_event(22, 0, 0, 0, 80.0) != -2.0);
        assert!(liuli_web_event(26, 0, 0, 0, 1000.0) != -2.0);
        assert!(liuli_web_event(23, 0, 0, 0, 1010.0) != -2.0);
        assert_eq!(*actions.borrow(), [ActionKind::Activate]);
        liuli_web_drop();
        assert_eq!(liuli_web_ime_state(0), 0);
        STARTED.set(false);
    }

    #[test]
    fn runtime_handles_raw_button_edges_debounce_and_cancel() {
        STARTED.set(false);
        SESSION.set(None);

        let actions = Rc::new(RefCell::new(Vec::new()));
        let text = Rc::new(RefCell::new(String::new()));
        let model = WebTestModel {
            actions: Rc::clone(&actions),
            text,
        };
        let ok = mount(64, 32, move |storage, bounds| {
            Engine::<WebTestApp, DummyFont>::new_in_place_with_profile(
                storage,
                model,
                DummyFont,
                bounds,
                InstantMs(0),
                InputProfile::KEYPAD,
            )
        });
        assert_eq!(ok, 1);
        assert!(liuli_web_event(21, 0, 0, 0, 0.0) != -2.0);

        // Configure U545 B1 timings, routing directly to the engine on Key(2).
        let packed_timing = (600i32 << 16) | 30;
        let flags = 0 | (2 << 4) | (3 << 8) | (1 << 12);
        assert!(liuli_web_event(31, packed_timing, 2000, flags, 0.0) != -2.0);

        // 5ms bounce on press -> wake schedules at t=35; settles to pressed at t=35.
        for t in 1..=5 {
            assert_eq!(
                liuli_web_event(29, i32::from(t % 2 == 1), 0, 0, t as f64),
                (t + 30) as f64
            );
        }
        assert_eq!(liuli_web_event(0, 0, 0, 0, 34.0), 35.0);
        assert_eq!(liuli_web_button_state(), 0);
        assert_eq!(liuli_web_event(0, 0, 0, 0, 35.0), -1.0);
        assert_eq!(liuli_web_button_state(), 0b11); // pressed_changed | pressed

        // 600ms hold + 5ms bounce on release -> settles at 635ms with Activate (code 2).
        for t in 1..=5 {
            assert_eq!(
                liuli_web_event(29, i32::from(t % 2 == 0), 0, 0, (600 + t) as f64),
                (630 + t) as f64
            );
        }
        assert_eq!(liuli_web_event(0, 0, 0, 0, 634.0), 635.0);
        assert_eq!(liuli_web_button_state() & 0b101, 0);
        assert_eq!(liuli_web_event(0, 0, 0, 0, 635.0), -1.0);
        assert_eq!(liuli_web_button_state(), 0b101 | (2 << 4));
        assert_eq!(*actions.borrow(), [ActionKind::Activate]);

        // Test route_to_engine = false and RawButtonCancel (opcode 30).
        let flags_unrouted = 0 | (2 << 4) | (3 << 8);
        assert!(liuli_web_event(31, packed_timing, 2000, flags_unrouted, 700.0) != -2.0);
        assert_eq!(liuli_web_event(29, 1, 0, 0, 700.0), 730.0);
        assert_eq!(liuli_web_event(0, 0, 0, 0, 730.0), -1.0);
        assert_eq!(liuli_web_button_state(), 0b11);
        assert_eq!(liuli_web_event(30, 0, 0, 0, 740.0), -1.0);
        assert_eq!(liuli_web_button_state(), 0b01); // pressed_changed=1, pressed=0, action=None
        assert_eq!(*actions.borrow(), [ActionKind::Activate]);

        liuli_web_drop();
        STARTED.set(false);
    }

    #[test]
    fn published_classic_script_matches_canvas_module() {
        let esm = include_str!("../canvas.mjs");
        let iife = include_str!("../liuli-web.js");
        let expected_body = esm.replace("export async function mount(", "async function mount(");
        let expected = format!(
            "// Classic-script IIFE bundle published alongside host/web/canvas.mjs for file:// and <script> pages.\n(function (global) {{\n\"use strict\";\n{}\nglobal.LiuliWeb = {{ mount: mount }};\n}})(typeof globalThis !== \"undefined\" ? globalThis : window);\n",
            expected_body.trim_end()
        );
        assert_eq!(
            iife, expected,
            "host/web/liuli-web.js is out of sync with canvas.mjs"
        );
    }
}
