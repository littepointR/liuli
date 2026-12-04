use crate::geometry::{Point, Size};
use crate::time::{InstantMs, NextWakeup};
use crate::view::Key;

/// Phase of a continuous single-pointer gesture routed to an interactive widget.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum PointerPhase {
    Down = 0,
    Move = 1,
    Up = 2,
    Cancel = 3,
}

/// Widget-local pointer interaction event delivered to `App::on_pointer`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    /// Effective resolved `LayoutDir::Rtl` for the target node (`false` in LTR).
    pub rtl: bool,
    pub local: Point,
    pub delta: Point,
    pub size: Size,
    /// Active drag threshold in pixels from [`InputProfile::drag_threshold_px`].
    pub drag_threshold_px: u16,
}

impl PointerEvent {
    #[inline]
    pub const fn new(phase: PointerPhase, local: Point, delta: Point, size: Size) -> Self {
        Self {
            phase,
            rtl: false,
            local,
            delta,
            size,
            drag_threshold_px: crate::capacity::DRAG_THRESHOLD_PX as u16,
        }
    }

    #[inline]
    pub const fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    #[inline]
    pub const fn with_drag_threshold(mut self, drag_threshold_px: u16) -> Self {
        self.drag_threshold_px = if drag_threshold_px < 1 {
            1
        } else {
            drag_threshold_px
        };
        self
    }

    #[inline]
    pub const fn drag_exceeded_x(&self) -> bool {
        let t = if self.drag_threshold_px < 1 {
            1
        } else {
            self.drag_threshold_px as i32
        };
        self.delta.x.saturating_abs() >= t
    }

    #[inline]
    pub const fn drag_exceeded_y(&self) -> bool {
        let t = if self.drag_threshold_px < 1 {
            1
        } else {
            self.drag_threshold_px as i32
        };
        self.delta.y.saturating_abs() >= t
    }

    #[inline]
    pub const fn drag_exceeded(&self) -> bool {
        self.drag_exceeded_x() || self.drag_exceeded_y()
    }
}

/// How single-pointer drags are arbitrated inside scroll containers.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum PointerCaptureMode {
    #[default]
    None = 0,
    Free = 1,
    LockX = 2,
    LockY = 3,
    /// Observe a tap from contact down until release or drag arbitration.
    Tap = 4,
    /// Preview a press while its horizontal drag competes with surrounding scroll views.
    TapLockX = 5,
    /// Horizontal continuous or stepped linear-value capture mapping local X to `[min, max]`.
    LinearX = 6,
}

impl PointerCaptureMode {
    pub(crate) const fn observes_tap(self) -> bool {
        matches!(self, Self::Tap | Self::TapLockX)
    }

    pub(crate) const fn drag_mode(self) -> Self {
        match self {
            Self::TapLockX => Self::LockX,
            other => other,
        }
    }

    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            6 => Self::LinearX,
            5 => Self::TapLockX,
            4 => Self::Tap,
            1 => Self::Free,
            2 => Self::LockX,
            3 => Self::LockY,
            _ => Self::None,
        }
    }
}

/// Open per-control interaction role specification compiled directly into `NodeProps` bitfields (`0` extra bytes in `StoredProps`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct InputSpec {
    pub focusable: bool,
    pub clickable: bool,
    pub editable: bool,
    pub repeatable: bool,
    pub long_press: bool,
    pub swipeable: bool,
    /// Emit `ActionKind::Toggle` instead of `ActionKind::Activate` when `pointer_capture == PointerCaptureMode::None`.
    pub toggle: bool,
    pub pointer_capture: PointerCaptureMode,
    /// Number of internal editable segments (`1` = scalar value; `2..=16` = multi-segment control).
    pub segments: u8,
    /// Route directional `Nav(Up/Down/Left/Right)` into `UiAction` as `ActionKind::Nav` while editing.
    pub nav_2d: bool,
}

impl Default for InputSpec {
    fn default() -> Self {
        Self::READ_ONLY
    }
}

impl InputSpec {
    /// Passive display node: non-focusable, non-clickable, transparent to ancestor scroll/pan containers.
    pub const READ_ONLY: Self = Self {
        focusable: false,
        clickable: false,
        editable: false,
        repeatable: false,
        long_press: false,
        swipeable: false,
        toggle: false,
        pointer_capture: PointerCaptureMode::None,
        segments: 1,
        nav_2d: false,
    };

    /// Standard trigger control (`Button`, `Tab`, action row).
    pub const TRIGGER: Self = Self {
        focusable: true,
        clickable: true,
        ..Self::READ_ONLY
    };

    /// Standard boolean toggle control emitting `ActionKind::Toggle` on activation.
    pub const TOGGLE: Self = Self {
        toggle: true,
        ..Self::TRIGGER
    };

    /// Horizontal continuous or stepped linear-value adjuster (`Slider`, custom range sliders).
    pub const LINEAR_X: Self = Self {
        focusable: true,
        editable: true,
        pointer_capture: PointerCaptureMode::LinearX,
        ..Self::READ_ONLY
    };

    /// Auto-repeating step trigger (`+/-` button, pager button) firing periodic `Activate` while held.
    pub const STEPPER: Self = Self {
        repeatable: true,
        ..Self::TRIGGER
    };

    /// Hold-to-confirm trigger emitting `ActionKind::LongPress` after hold delay.
    pub const HOLD_CONFIRM: Self = Self {
        long_press: true,
        ..Self::TRIGGER
    };

    /// Tappable item that also emits `SwipeLeft` / `SwipeRight` on horizontal flicks.
    pub const SWIPE_ITEM: Self = Self {
        swipeable: true,
        ..Self::TRIGGER
    };

    /// Horizontal continuous or stepped adjuster (`Slider`, `SpinBox`, Kelvin bar, segmented digits).
    pub const SCRUB_X: Self = Self {
        focusable: true,
        editable: true,
        pointer_capture: PointerCaptureMode::LockX,
        ..Self::READ_ONLY
    };

    /// Vertical wheel / roller / multi-line scroller (`Roller`, `DatePicker`, `TimePicker`, `MultiLineEditor`).
    pub const WHEEL_Y: Self = Self {
        focusable: true,
        editable: true,
        pointer_capture: PointerCaptureMode::LockY,
        ..Self::READ_ONLY
    };

    /// Focusable 2D pointer-captured control (`arc_knob`, XY pad, interactive chart).
    pub const CANVAS_2D: Self = Self {
        focusable: true,
        editable: true,
        pointer_capture: PointerCaptureMode::Free,
        ..Self::READ_ONLY
    };

    /// Non-focusable 2D pointer surface (such as an on-screen `soft_keyboard`).
    pub const POINTER_FREE: Self = Self {
        pointer_capture: PointerCaptureMode::Free,
        ..Self::READ_ONLY
    };

    /// Coordinate-sensitive tap target. Drag ownership stays with the surrounding viewport.
    pub const TAP: Self = Self {
        pointer_capture: PointerCaptureMode::Tap,
        ..Self::READ_ONLY
    };

    /// Container horizontal drag lock (`NavigationDrawer` panel, `SwipeDismiss` card).
    pub const PAN_X: Self = Self {
        pointer_capture: PointerCaptureMode::LockX,
        ..Self::READ_ONLY
    };

    /// Container vertical drag lock (`BottomSheet` panel).
    pub const PAN_Y: Self = Self {
        pointer_capture: PointerCaptureMode::LockY,
        ..Self::READ_ONLY
    };

    /// Tappable, rotary-adjustable, and vertically draggable grab handle (`BottomSheet` handle bar).
    pub const HANDLE_Y: Self = Self {
        focusable: true,
        clickable: true,
        editable: true,
        pointer_capture: PointerCaptureMode::LockY,
        ..Self::READ_ONLY
    };

    #[inline]
    pub const fn normalized_segments(&self) -> u8 {
        if self.segments < 1 {
            1
        } else if self.segments > 16 {
            16
        } else {
            self.segments
        }
    }

    #[inline]
    pub const fn with_segments(mut self, segments: u8) -> Self {
        self.segments = if segments < 1 {
            1
        } else if segments > 16 {
            16
        } else {
            segments
        };
        self
    }

    #[inline]
    pub const fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    #[inline]
    pub const fn with_clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    #[inline]
    pub const fn with_editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    #[inline]
    pub const fn with_repeatable(mut self, repeatable: bool) -> Self {
        self.repeatable = repeatable;
        self
    }

    #[inline]
    pub const fn with_long_press(mut self, long_press: bool) -> Self {
        self.long_press = long_press;
        self
    }

    #[inline]
    pub const fn with_swipeable(mut self, swipeable: bool) -> Self {
        self.swipeable = swipeable;
        self
    }

    #[inline]
    pub const fn with_toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        if toggle {
            self.pointer_capture = PointerCaptureMode::None;
        }
        self
    }

    #[inline]
    pub const fn with_pointer_capture(mut self, mode: PointerCaptureMode) -> Self {
        self.pointer_capture = mode;
        self
    }

    #[inline]
    pub const fn with_nav_2d(mut self, enabled: bool) -> Self {
        self.nav_2d = enabled;
        self
    }
}

/// Open board/host hardware interaction profile configured on `Engine` by the BSP or host application.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct InputProfile {
    /// Enable pointer (`PointerDown/Move/Up/Hover/Cancel`) hit-testing and drag arbitration.
    pub pointer: bool,
    /// Enable discrete focus navigation (`Nav`, focused `Activate`/`Adjust`, automatic startup/modal focus).
    /// When `false`, skips automatic focus walks and focus-ring repaints while preserving touch `text_target()` binding and `Back` modal dismissal.
    pub focus_nav: bool,
    /// Show the focus ring immediately on frame 0 before any navigation input arrives.
    pub initial_focus_ring: bool,
    /// Keep the focus ring visible when pointer touches arrive (dual keypad + touch industrial panels).
    pub keep_focus_ring_on_pointer: bool,
    /// Automatically focus and enter `editing = true` when entering a page or modal containing a single enabled editable/slider control.
    pub direct_adjust_single_editable: bool,
    /// Arm periodic repeat when holding `KeyDown(HoldKey::AdjustPrev | AdjustNext)` or directional step keys while editing.
    pub auto_repeat_editable: bool,
    /// Wrap ranged controls from `max -> min` (and `min -> max`) when stepping past bounds (for 1-button cyclic adjustment).
    pub wrap_ranged_at_bounds: bool,
    /// Movement threshold in pixels before a press promotes to scroll, axis-locked drag, or edge-pan.
    pub drag_threshold_px: u16,
    /// Two-contact movement threshold in pixels before a multitouch pinch/transform gesture starts.
    pub pinch_slop_px: u16,
    /// Initial hold delay in milliseconds before repeat or `LongPress` fires.
    pub repeat_delay_ms: u16,
    /// Repeat interval in milliseconds between subsequent repeat ticks while held.
    pub repeat_period_ms: u16,
}

impl Default for InputProfile {
    fn default() -> Self {
        Self::HYBRID
    }
}

impl InputProfile {
    /// Default mixed touch/mouse + keyboard/encoder profile.
    pub const HYBRID: Self = Self {
        pointer: true,
        focus_nav: true,
        initial_focus_ring: false,
        keep_focus_ring_on_pointer: false,
        direct_adjust_single_editable: false,
        auto_repeat_editable: true,
        wrap_ranged_at_bounds: false,
        drag_threshold_px: crate::capacity::DRAG_THRESHOLD_PX as u16,
        pinch_slop_px: 0,
        repeat_delay_ms: crate::capacity::REPEAT_DELAY_MS as u16,
        repeat_period_ms: crate::capacity::REPEAT_PERIOD_MS as u16,
    };

    /// Pure capacitive touch screen without physical navigation keys or rotary encoder.
    pub const TOUCH_ONLY: Self = Self {
        focus_nav: false,
        drag_threshold_px: 8,
        ..Self::HYBRID
    };

    /// Rotary encoder + confirm/back (or single momentary button) without touch screen.
    pub const ENCODER: Self = Self {
        pointer: false,
        initial_focus_ring: true,
        direct_adjust_single_editable: true,
        ..Self::HYBRID
    };

    /// Single momentary switch with cyclic wrapping on ranged editables.
    pub const SINGLE_BUTTON: Self = Self {
        wrap_ranged_at_bounds: true,
        ..Self::ENCODER
    };

    /// Capacitive touch screen paired with a side rotary crown / encoder.
    pub const TOUCH_ENCODER: Self = Self {
        direct_adjust_single_editable: true,
        drag_threshold_px: 8,
        ..Self::HYBRID
    };

    /// 5-way directional keypad / industrial membrane matrix without touch screen.
    pub const KEYPAD: Self = Self {
        pointer: false,
        initial_focus_ring: true,
        repeat_delay_ms: 320,
        repeat_period_ms: 65,
        ..Self::HYBRID
    };

    /// Precision mouse or resistive stylus paired with keyboard navigation.
    pub const DESKTOP: Self = Self {
        drag_threshold_px: 4,
        ..Self::HYBRID
    };

    #[inline]
    pub const fn with_pointer(mut self, pointer: bool) -> Self {
        self.pointer = pointer;
        self
    }

    #[inline]
    pub const fn with_focus_nav(mut self, focus_nav: bool) -> Self {
        self.focus_nav = focus_nav;
        self
    }

    #[inline]
    pub const fn with_initial_focus_ring(mut self, visible: bool) -> Self {
        self.initial_focus_ring = visible;
        self
    }

    #[inline]
    pub const fn with_keep_focus_ring_on_pointer(mut self, keep: bool) -> Self {
        self.keep_focus_ring_on_pointer = keep;
        self
    }

    #[inline]
    pub const fn with_direct_adjust_single_editable(mut self, enabled: bool) -> Self {
        self.direct_adjust_single_editable = enabled;
        self
    }

    #[inline]
    pub const fn with_auto_repeat_editable(mut self, enabled: bool) -> Self {
        self.auto_repeat_editable = enabled;
        self
    }

    #[inline]
    pub const fn with_wrap_ranged_at_bounds(mut self, enabled: bool) -> Self {
        self.wrap_ranged_at_bounds = enabled;
        self
    }

    #[inline]
    pub const fn with_drag_threshold_px(mut self, px: u16) -> Self {
        self.drag_threshold_px = if px < 1 { 1 } else { px };
        self
    }

    #[inline]
    pub const fn with_pinch_slop_px(mut self, px: u16) -> Self {
        self.pinch_slop_px = px;
        self
    }

    #[inline]
    pub const fn with_repeat_timing(mut self, delay_ms: u16, period_ms: u16) -> Self {
        self.repeat_delay_ms = if delay_ms < 1 { 1 } else { delay_ms };
        self.repeat_period_ms = if period_ms < 1 { 1 } else { period_ms };
        self
    }
}

/// Cardinal edge bitmask for container edge-pan preemption (`LEFT`, `RIGHT`, `TOP`, `BOTTOM`).
#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct EdgeMask(pub u8);

impl EdgeMask {
    pub const NONE: Self = Self(0);
    pub const LEFT: Self = Self(1 << 0);
    pub const RIGHT: Self = Self(1 << 1);
    pub const TOP: Self = Self(1 << 2);
    pub const BOTTOM: Self = Self(1 << 3);
    pub const HORIZONTAL: Self = Self(Self::LEFT.0 | Self::RIGHT.0);
    pub const VERTICAL: Self = Self(Self::TOP.0 | Self::BOTTOM.0);
    pub const ALL: Self = Self(Self::HORIZONTAL.0 | Self::VERTICAL.0);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        (self.0 & Self::ALL.0) == 0
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum NavDir {
    Prev,
    Next,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PointerId(pub u8);

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum HoldKey {
    #[default]
    Activate = 0,
    AdjustPrev = 1,
    AdjustNext = 2,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum RawInput {
    Nav(NavDir),
    Activate,
    Adjust(i16),
    Back,
    KeyDown(HoldKey),
    KeyUp(HoldKey),
    /// The host lost this held key. Stop feedback and repeat without a release action.
    KeyCancel(HoldKey),
    /// The host lost focus. Cancel contacts and held keys together before sampling timers.
    CancelAll,
    PointerDown {
        id: PointerId,
        pos: Point,
    },
    PointerMove {
        id: PointerId,
        pos: Point,
    },
    PointerUp {
        id: PointerId,
        pos: Point,
    },
    PointerCancel {
        id: PointerId,
    },
    PointerHover {
        id: PointerId,
        pos: Point,
    },
    PointerWheel {
        pos: Point,
        delta: Point,
    },
}

impl RawInput {
    /// Dispatch cancellations before sampling hold deadlines at the same timestamp.
    pub const fn is_cancel(self) -> bool {
        matches!(
            self,
            Self::CancelAll | Self::KeyCancel(_) | Self::PointerCancel { .. }
        )
    }
}

/// A timestamped contact transition, clock advance, or recovery barrier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TouchSample {
    Input(RawInput),
    Tick,
    CancelContacts,
}

/// Fixed-capacity producer/consumer queue for a wrapping millisecond hardware clock.
/// Synchronization belongs to the platform. Finish each controller snapshot so a
/// full queue can discard the remainder of that gesture until all fingers lift.
pub struct TouchQueue<const N: usize> {
    samples: [Option<(u32, TouchSample)>; N],
    head: usize,
    len: usize,
    suppressed: bool,
}

impl<const N: usize> Default for TouchQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}
impl<const N: usize> TouchQueue<N> {
    pub const fn new() -> Self {
        const {
            assert!(N > 0);
        }
        Self {
            samples: [None; N],
            head: 0,
            len: 0,
            suppressed: false,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn push(&mut self, ms: u32, mut event: TouchSample) {
        if self.suppressed {
            return;
        }
        if self.len == N {
            self.len = 0;
            self.suppressed = true;
            event = TouchSample::CancelContacts;
        }
        self.samples[(self.head + self.len) % N] = Some((ms, event));
        self.len += 1;
    }
    pub fn finish_snapshot(&mut self, all_released: bool) {
        if all_released {
            self.suppressed = false;
        }
    }
    /// Drain only samples captured at or before this render cutoff. Like a
    /// wrapping hardware deadline, both times must be within half a u32 period.
    pub fn pop_due(&mut self, cutoff: u32) -> Option<(u32, TouchSample)> {
        if self.is_empty() {
            return None;
        }
        let (ms, event) = self.samples[self.head]?;
        if (cutoff.wrapping_sub(ms) as i32) < 0 {
            return None;
        }
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some((ms, event))
    }
}

#[cfg(test)]
#[test]
fn touch_queue_wraparound_and_overflow_do_not_release_a_partial_gesture() {
    let mut q = TouchQueue::<2>::new();
    q.push(u32::MAX, TouchSample::Tick);
    q.push(0, TouchSample::Tick);
    assert_eq!(q.pop_due(u32::MAX), Some((u32::MAX, TouchSample::Tick)));
    assert_eq!(q.pop_due(u32::MAX), None);
    q.push(1, TouchSample::Tick);
    q.push(2, TouchSample::Tick);
    q.finish_snapshot(false);
    q.push(3, TouchSample::Tick);
    assert_eq!(q.pop_due(3), Some((2, TouchSample::CancelContacts)));
    assert!(q.is_empty());
    q.finish_snapshot(true);
    q.push(4, TouchSample::Tick);
    assert_eq!(q.pop_due(4), Some((4, TouchSample::Tick)));
}
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ActionKind {
    Activate,
    SetValue(i16),
    Toggle,
    Dismiss,
    SwipeLeft,
    SwipeRight,
    LongPress,
    Adjust(i16),
    Nav(NavDir),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct UiAction {
    pub key: Key,
    pub kind: ActionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Begin,
    Update,
    End,
    Cancel,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformGesture {
    pub phase: GesturePhase,
    pub center: Point,
    /// Translation in display pixels relative to the initial pair.
    pub translation: Point,
    pub scale: f32,
    pub radians: f32,
}

/// Text services deliver borrowed UTF-8; each update replaces the previous preedit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInput<'a> {
    Compose(&'a str),
    Commit(&'a str),
    Cancel,
    Backspace,
    Left,
    Right,
}

/// Active touch contact reported by a board touch controller.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TouchPoint {
    pub id: PointerId,
    pub pos: Point,
}

impl TouchPoint {
    /// Creates a tracked touch contact from a controller-assigned `id` and logical coordinates.
    #[inline]
    pub const fn new(id: u8, pos: Point) -> Self {
        Self {
            id: PointerId(id),
            pos,
        }
    }
}

/// Zero-allocation diff tracker turning raw controller contact snapshots into [`RawInput`] events.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TouchTracker<const MAX_CONTACTS: usize = 5> {
    active: [Option<TouchPoint>; MAX_CONTACTS],
}

impl<const MAX_CONTACTS: usize> TouchTracker<MAX_CONTACTS> {
    /// Creates an empty contact tracker.
    pub const fn new() -> Self {
        Self {
            active: [None; MAX_CONTACTS],
        }
    }

    /// Returns the number of currently active contacts.
    #[inline]
    pub fn active_count(&self) -> usize {
        self.active.iter().filter(|s| s.is_some()).count()
    }

    /// Returns `true` when no contacts are currently pressed.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.active.iter().all(Option::is_none)
    }

    /// Clears tracked state without emitting cancel or release events.
    #[inline]
    pub fn reset(&mut self) {
        self.active = [None; MAX_CONTACTS];
    }

    /// Diffs `contacts` against the previous poll, emitting releases before moves and presses.
    ///
    /// Slot state updates only after `emit` returns `Ok(())`, keeping state consistent if `emit`
    /// aborts early (for example, when DMA locks dispatch).
    pub fn try_update<E>(
        &mut self,
        contacts: &[TouchPoint],
        mut emit: impl FnMut(RawInput) -> Result<(), E>,
    ) -> Result<(), E> {
        for slot in &mut self.active {
            if let Some(old) = *slot
                && !contacts.iter().any(|c| c.id == old.id)
            {
                emit(RawInput::PointerUp {
                    id: old.id,
                    pos: old.pos,
                })?;
                *slot = None;
            }
        }

        for (idx, &pt) in contacts.iter().enumerate() {
            if contacts[..idx].iter().any(|p| p.id == pt.id) {
                continue;
            }
            if let Some(slot) = self
                .active
                .iter_mut()
                .find(|s| s.is_some_and(|cur| cur.id == pt.id))
            {
                if let Some(cur) = *slot
                    && cur.pos != pt.pos
                {
                    emit(RawInput::PointerMove {
                        id: pt.id,
                        pos: pt.pos,
                    })?;
                    *slot = Some(pt);
                }
            } else if let Some(empty) = self.active.iter_mut().find(|s| s.is_none()) {
                emit(RawInput::PointerDown {
                    id: pt.id,
                    pos: pt.pos,
                })?;
                *empty = Some(pt);
            }
        }

        Ok(())
    }

    /// Diffs `contacts` against the previous poll using an infallible callback.
    pub fn update(&mut self, contacts: &[TouchPoint], mut emit: impl FnMut(RawInput)) {
        let _ = self.try_update::<core::convert::Infallible>(contacts, |ev| {
            emit(ev);
            Ok(())
        });
    }

    /// Maps physical `contacts` into logical coordinates for `rotation` and `physical_size` before diffing.
    pub fn try_update_rotated<E>(
        &mut self,
        contacts: &[TouchPoint],
        rotation: crate::geometry::Rotation,
        physical_size: crate::geometry::Size,
        emit: impl FnMut(RawInput) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut mapped = [TouchPoint::new(0, Point::new(0, 0)); MAX_CONTACTS];
        let count = contacts.len().min(MAX_CONTACTS);
        for (dst, &src) in mapped[..count].iter_mut().zip(contacts.iter()) {
            *dst = TouchPoint::new(
                src.id.0,
                rotation.map_point_to_logical(src.pos, physical_size),
            );
        }
        self.try_update(&mapped[..count], emit)
    }

    /// Infallible convenience wrapper around [`Self::try_update_rotated`].
    pub fn update_rotated(
        &mut self,
        contacts: &[TouchPoint],
        rotation: crate::geometry::Rotation,
        physical_size: crate::geometry::Size,
        mut emit: impl FnMut(RawInput),
    ) {
        let _ = self.try_update_rotated::<core::convert::Infallible>(
            contacts,
            rotation,
            physical_size,
            |ev| {
                emit(ev);
                Ok(())
            },
        );
    }

    /// Cancels every currently active contact (for example, on touch bus read failure).
    pub fn try_cancel_all<E>(
        &mut self,
        mut emit: impl FnMut(RawInput) -> Result<(), E>,
    ) -> Result<(), E> {
        for slot in &mut self.active {
            if let Some(old) = *slot {
                emit(RawInput::PointerCancel { id: old.id })?;
                *slot = None;
            }
        }
        Ok(())
    }

    /// Cancels every currently active contact using an infallible callback.
    pub fn cancel_all(&mut self, mut emit: impl FnMut(RawInput)) {
        let _ = self.try_cancel_all::<core::convert::Infallible>(|ev| {
            emit(ev);
            Ok(())
        });
    }
}

impl<const MAX_CONTACTS: usize> Default for TouchTracker<MAX_CONTACTS> {
    fn default() -> Self {
        Self::new()
    }
}

/// Nearest selectable value on a step grid anchored at `min`. Both endpoints are stops.
pub fn snap_stepped_value(min: i16, max: i16, step: i16, value: i16) -> i16 {
    if min >= max {
        return min;
    }
    let step = i32::from(step.max(1));
    let value = i32::from(value.clamp(min, max));
    let min = i32::from(min);
    let lower = min + (value - min) / step * step;
    let upper = (lower + step).min(i32::from(max));
    if value - lower < upper - value {
        lower as i16
    } else {
        upper as i16
    }
}

/// Move by selectable stops on the same grid as [`snap_stepped_value`].
/// Returning from a partial last interval selects the preceding full step.
pub fn advance_stepped_value(min: i16, max: i16, step: i16, value: i16, steps: i32) -> i16 {
    if min >= max {
        return min;
    }
    let value = value.clamp(min, max);
    if steps == 0 {
        return value;
    }
    let step = i32::from(step.max(1));
    let rel = i32::from(value) - i32::from(min);
    let index = if steps > 0 {
        rel / step
    } else {
        (rel + step - 1) / step
    };
    let dest = i64::from(min) + (i64::from(index) + i64::from(steps)) * i64::from(step);
    dest.clamp(i64::from(min), i64::from(max)) as i16
}

#[inline]
pub(crate) fn map_linear_x_value_insets(
    local_x: i32,
    width: u32,
    start_inset: u32,
    total_inset: u32,
    min: i16,
    max: i16,
    step: i16,
    rtl: bool,
) -> i16 {
    if min >= max || step <= 0 {
        return min;
    }
    let usable = i64::from(width) - i64::from(total_inset);
    if usable <= 0 {
        return min;
    }
    let rel_x = if rtl {
        (i64::from(width) - i64::from(local_x) - i64::from(start_inset)).clamp(0, usable)
    } else {
        (i64::from(local_x) - i64::from(start_inset)).clamp(0, usable)
    };
    let min64 = i64::from(min);
    let max64 = i64::from(max);
    let span = (max64 - min64).max(1);
    let raw_val = min64 + (rel_x * span + usable / 2) / usable;
    snap_stepped_value(min, max, step, raw_val as i16)
}

/// Map widget-local `local_x` within `width` (minus `inset_each_side` on both ends) to `[min, max]`,
/// honoring `rtl` mirroring, 64-bit integer rounding, and [`snap_stepped_value`] quantization.
#[inline]
pub fn map_linear_x_value(
    local_x: i32,
    width: u32,
    inset_each_side: u32,
    min: i16,
    max: i16,
    step: i16,
    rtl: bool,
) -> i16 {
    map_linear_x_value_insets(
        local_x,
        width,
        inset_each_side,
        inset_each_side.saturating_mul(2),
        min,
        max,
        step,
        rtl,
    )
}

/// Timing & mapping configuration for [`SingleButton`] momentary-switch normalization.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SingleButtonConfig {
    pub debounce_ms: u16,
    pub short_max_ms: u16,
    pub mid_max_ms: u16,
    pub short_input: RawInput,
    pub mid_input: RawInput,
    pub long_input: RawInput,
}

impl Default for SingleButtonConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl SingleButtonConfig {
    /// Standard 1-button HMI mapping (`< 600ms` -> `Nav(Next)`, `600..2000ms` -> `Activate`, `>= 2000ms` -> `Back`).
    pub const DEFAULT: Self = Self {
        debounce_ms: 30,
        short_max_ms: 600,
        mid_max_ms: 2000,
        short_input: RawInput::Nav(NavDir::Next),
        mid_input: RawInput::Activate,
        long_input: RawInput::Back,
    };

    #[inline]
    pub const fn with_debounce_ms(mut self, debounce_ms: u16) -> Self {
        self.debounce_ms = debounce_ms;
        self
    }

    #[inline]
    pub const fn with_short_max_ms(mut self, short_max_ms: u16) -> Self {
        self.short_max_ms = short_max_ms;
        self
    }

    #[inline]
    pub const fn with_mid_max_ms(mut self, mid_max_ms: u16) -> Self {
        self.mid_max_ms = mid_max_ms;
        self
    }

    #[inline]
    pub const fn with_short_input(mut self, input: RawInput) -> Self {
        self.short_input = input;
        self
    }

    #[inline]
    pub const fn with_mid_input(mut self, input: RawInput) -> Self {
        self.mid_input = input;
        self
    }

    #[inline]
    pub const fn with_long_input(mut self, input: RawInput) -> Self {
        self.long_input = input;
        self
    }
}

/// Zero-heap debounced momentary single-button state machine classifying release duration into `RawInput`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SingleButton {
    pub config: SingleButtonConfig,
    raw_down: bool,
    pressed_debounced: bool,
    edge_at: Option<InstantMs>,
    press_edge_at: InstantMs,
    down_at: Option<InstantMs>,
}

impl Default for SingleButton {
    fn default() -> Self {
        Self::new()
    }
}

impl SingleButton {
    #[inline]
    pub const fn new() -> Self {
        Self::with_config(SingleButtonConfig::DEFAULT)
    }

    #[inline]
    pub const fn with_config(config: SingleButtonConfig) -> Self {
        Self {
            config,
            raw_down: false,
            pressed_debounced: false,
            edge_at: None,
            press_edge_at: InstantMs(0),
            down_at: None,
        }
    }

    #[inline]
    pub const fn is_pressed(&self) -> bool {
        self.pressed_debounced
    }

    #[inline]
    pub const fn is_debouncing(&self) -> bool {
        self.edge_at.is_some()
    }

    /// Sample raw active-high level at `now`, returning `(debounced_press_edge, classified_release_input)`.
    pub fn sample_transition(
        &mut self,
        raw_pressed: bool,
        now: InstantMs,
    ) -> (Option<bool>, Option<RawInput>) {
        if raw_pressed != self.raw_down {
            self.raw_down = raw_pressed;
            self.edge_at = Some(now);
        }
        let mut press_changed = None;
        let mut action = None;
        let debounce = u64::from(self.config.debounce_ms);
        if let Some(edge) = self.edge_at
            && now.0.saturating_sub(edge.0) >= debounce
        {
            self.edge_at = None;
            if self.raw_down && !self.pressed_debounced {
                self.pressed_debounced = true;
                self.press_edge_at = edge;
                self.down_at = Some(now);
                press_changed = Some(true);
            } else if !self.raw_down && self.pressed_debounced {
                self.pressed_debounced = false;
                self.down_at = None;
                press_changed = Some(false);
                let held = edge.0.saturating_sub(self.press_edge_at.0);
                action = Some(if held < u64::from(self.config.short_max_ms) {
                    self.config.short_input
                } else if held < u64::from(self.config.mid_max_ms) {
                    self.config.mid_input
                } else {
                    self.config.long_input
                });
            }
        }
        (press_changed, action)
    }

    /// Convenience wrapper returning only the classified `RawInput` on debounced release.
    #[inline]
    pub fn sample(&mut self, raw_pressed: bool, now: InstantMs) -> Option<RawInput> {
        self.sample_transition(raw_pressed, now).1
    }

    #[inline]
    pub fn next_deadline(&self) -> NextWakeup {
        match self.edge_at {
            Some(edge) => NextWakeup::At(edge.saturating_add(u64::from(self.config.debounce_ms))),
            None => NextWakeup::OnEvent,
        }
    }

    #[inline]
    pub fn hold_duration_ms(&self, now: InstantMs) -> Option<u64> {
        if self.pressed_debounced {
            self.down_at.map(|d| now.0.saturating_sub(d.0))
        } else {
            None
        }
    }
}

/// Zero-heap quadrature / high-PPR rotary encoder pulse divider emitting detented `RawInput::Adjust(steps)`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct RotaryDetent {
    pub pulses_per_detent: u8,
    pub invert: bool,
    accum: i16,
}

impl Default for RotaryDetent {
    fn default() -> Self {
        Self::new(4)
    }
}

impl RotaryDetent {
    #[inline]
    pub const fn new(pulses_per_detent: u8) -> Self {
        Self {
            pulses_per_detent: if pulses_per_detent < 1 {
                1
            } else {
                pulses_per_detent
            },
            invert: false,
            accum: 0,
        }
    }

    #[inline]
    pub const fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    #[inline]
    pub fn reset(&mut self) {
        self.accum = 0;
    }

    /// Accumulate raw encoder pulse delta and emit `RawInput::Adjust(steps)` once full detents are crossed.
    pub fn feed(&mut self, raw_pulses: i16) -> Option<RawInput> {
        if raw_pulses == 0 {
            return None;
        }
        let signed = if self.invert {
            raw_pulses.saturating_neg()
        } else {
            raw_pulses
        };
        // Reversing direction clears partial sub-detent backlash immediately.
        if (self.accum > 0 && signed < 0) || (self.accum < 0 && signed > 0) {
            self.accum = 0;
        }
        self.accum = self.accum.saturating_add(signed);
        let div = i16::from(self.pulses_per_detent.max(1));
        let steps = self.accum / div;
        if steps != 0 {
            self.accum %= div;
            Some(RawInput::Adjust(steps))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use alloc::vec;
    use alloc::vec::Vec;

    use super::*;

    #[test]
    fn tracker_emits_up_before_down_moves_dedups_and_cancels() {
        let mut tracker = TouchTracker::<2>::new();
        assert!(tracker.is_empty());

        let mut events = Vec::new();
        tracker.update(
            &[
                TouchPoint::new(0, Point::new(10, 20)),
                TouchPoint::new(0, Point::new(99, 99)), // duplicate ID ignored
                TouchPoint::new(1, Point::new(30, 40)),
                TouchPoint::new(2, Point::new(50, 60)), // exceeds MAX_CONTACTS = 2
            ],
            |ev| events.push(ev),
        );
        assert_eq!(tracker.active_count(), 2);
        assert_eq!(
            events,
            vec![
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos: Point::new(10, 20),
                },
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(30, 40),
                },
            ]
        );

        // Stationary poll emits nothing.
        events.clear();
        tracker.update(
            &[
                TouchPoint::new(1, Point::new(30, 40)),
                TouchPoint::new(0, Point::new(10, 20)),
            ],
            |ev| events.push(ev),
        );
        assert!(events.is_empty());

        // Swap contact 1 out for contact 2 and move contact 0 -> Up comes before Move/Down.
        tracker.update(
            &[
                TouchPoint::new(0, Point::new(15, 25)),
                TouchPoint::new(2, Point::new(70, 80)),
            ],
            |ev| events.push(ev),
        );
        assert_eq!(
            events,
            vec![
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: Point::new(30, 40),
                },
                RawInput::PointerMove {
                    id: PointerId(0),
                    pos: Point::new(15, 25),
                },
                RawInput::PointerDown {
                    id: PointerId(2),
                    pos: Point::new(70, 80),
                },
            ]
        );

        events.clear();
        tracker.cancel_all(|ev| events.push(ev));
        assert!(tracker.is_empty());
        assert_eq!(
            events,
            vec![
                RawInput::PointerCancel { id: PointerId(0) },
                RawInput::PointerCancel { id: PointerId(2) },
            ]
        );
    }

    #[test]
    fn tracker_preserves_remaining_state_on_mid_poll_error() {
        let mut tracker = TouchTracker::<2>::new();
        tracker.update(
            &[
                TouchPoint::new(0, Point::new(1, 2)),
                TouchPoint::new(1, Point::new(3, 4)),
            ],
            |_| {},
        );

        let mut count = 0usize;
        let err = tracker
            .try_cancel_all(|ev| {
                count += 1;
                if count == 2 {
                    return Err("busy");
                }
                assert_eq!(ev, RawInput::PointerCancel { id: PointerId(0) });
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err, "busy");
        assert_eq!(tracker.active_count(), 1);

        let mut remaining = Vec::new();
        tracker.cancel_all(|ev| remaining.push(ev));
        assert!(tracker.is_empty());
        assert_eq!(
            remaining,
            vec![RawInput::PointerCancel { id: PointerId(1) }]
        );
    }

    #[test]
    fn tracker_maps_rotated_touch_coordinates() {
        let mut tracker = TouchTracker::<2>::new();
        let mut events = Vec::new();
        let phys = crate::geometry::Size::new(240, 320);
        // Physical (219, 10) at Deg90 => logical (10, 20)
        tracker.update_rotated(
            &[TouchPoint::new(0, Point::new(219, 10))],
            crate::geometry::Rotation::Deg90,
            phys,
            |ev| events.push(ev),
        );
        assert_eq!(
            events,
            vec![RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(10, 20),
            }]
        );
    }

    #[test]
    fn input_spec_packs_into_stored_props_with_zero_size_bloat() {
        use crate::view::{Align, Justify, NodeProps, StackAlign, StoredProps};

        let presets = [
            InputSpec::READ_ONLY,
            InputSpec::TRIGGER,
            InputSpec::TOGGLE,
            InputSpec::STEPPER,
            InputSpec::HOLD_CONFIRM,
            InputSpec::SWIPE_ITEM,
            InputSpec::SCRUB_X,
            InputSpec::LINEAR_X,
            InputSpec::WHEEL_Y,
            InputSpec::CANVAS_2D,
            InputSpec::POINTER_FREE,
            InputSpec::TAP,
            InputSpec::PAN_X,
            InputSpec::PAN_Y,
            InputSpec::HANDLE_Y,
        ];
        let has_mode = cfg!(any(
            feature = "overlays",
            feature = "surfaces",
            feature = "interactions"
        ));
        let has_ext_font = crate::capacity::FONT_SLOTS > 4;
        let max_size = if has_mode || has_ext_font { 88 } else { 80 };
        let base_size = core::mem::size_of::<StoredProps>();
        assert!(
            base_size <= max_size,
            "StoredProps size {base_size} exceeds {max_size}"
        );

        for stack in 0..=StackAlign::BottomEnd as u8 {
            for justify in 0..=Justify::SpaceEvenly as u8 {
                let p = NodeProps::new()
                    .stack_align(StackAlign::from_raw(stack))
                    .justify(Justify::from_raw(justify));
                for role in presets {
                    let stored = StoredProps::from_props(p.input(role));
                    assert_eq!(stored.stack_align(), p.stack_align);
                    assert_eq!(stored.justify(), p.justify);
                    assert_eq!(stored.input_spec(), role);
                }
            }
        }

        for spec in presets {
            for seg in [1u8, 2, 3, 4, 7, 8, 16] {
                let expected = spec.with_segments(seg);
                for align in [Align::Start, Align::Center, Align::End, Align::Stretch] {
                    for mono in [false, true] {
                        let mut p = NodeProps::new().align_cross(align).input(expected);
                        p.monochrome = Some(mono);
                        let stored = StoredProps::from_props(p);
                        assert_eq!(stored.input_spec(), expected);
                        assert_eq!(stored.segments(), seg);
                        assert_eq!(stored.align_cross(), align);
                        assert_eq!(stored.monochrome(), mono);
                    }
                }
            }
        }

        // Out-of-range segment counts clamp cleanly to 1..=16.
        assert_eq!(
            StoredProps::from_props(NodeProps::new().segments(0)).segments(),
            1
        );
        assert_eq!(
            StoredProps::from_props(NodeProps::new().segments(99)).segments(),
            16
        );
    }

    #[test]
    fn single_button_debounces_edges_classifies_thresholds_and_supports_custom_config() {
        for (duration, expected) in [
            (20u64, None),
            (599, Some(RawInput::Nav(NavDir::Next))),
            (600, Some(RawInput::Activate)),
            (1999, Some(RawInput::Activate)),
            (2000, Some(RawInput::Back)),
        ] {
            let mut btn = SingleButton::new();
            for t in 0..duration + 80 {
                let bouncing =
                    matches!(t, 0 | 2 | 4) || (t >= duration && matches!(t - duration, 0 | 2 | 4));
                let raw = (t < duration) ^ bouncing;
                let (edge, ev) = btn.sample_transition(raw, InstantMs(t));
                if duration >= 30 && t == 35 {
                    assert_eq!(edge, Some(true));
                    assert!(btn.is_pressed());
                    assert_eq!(btn.hold_duration_ms(InstantMs(50)), Some(15));
                }
                if t == duration + 35 {
                    assert_eq!(ev, expected, "duration={duration}");
                    if duration >= 30 {
                        assert_eq!(edge, Some(false));
                    }
                } else {
                    assert_eq!(ev, None, "duration={duration}, t={t}");
                }
            }
            assert_eq!(btn.next_deadline(), NextWakeup::OnEvent);
        }

        let custom = SingleButtonConfig::DEFAULT
            .with_debounce_ms(10)
            .with_short_max_ms(250)
            .with_mid_max_ms(800)
            .with_short_input(RawInput::Activate)
            .with_mid_input(RawInput::Nav(NavDir::Prev));
        let mut btn = SingleButton::with_config(custom);
        assert_eq!(btn.sample(true, InstantMs(0)), None);
        assert_eq!(btn.next_deadline(), NextWakeup::At(InstantMs(10)));
        assert_eq!(btn.sample(true, InstantMs(10)), None);
        assert_eq!(btn.sample(false, InstantMs(120)), None);
        assert_eq!(btn.sample(false, InstantMs(130)), Some(RawInput::Activate));
    }

    #[test]
    fn rotary_detent_accumulates_pulses_clears_backlash_and_inverts_direction() {
        let mut qdec = RotaryDetent::new(4);
        assert_eq!(qdec.feed(1), None);
        assert_eq!(qdec.feed(1), None);
        assert_eq!(qdec.feed(1), None);
        assert_eq!(qdec.feed(1), Some(RawInput::Adjust(1)));

        // Halfway CW (+2), then immediate CCW reversal (-1..-4) must not require 6 pulses.
        assert_eq!(qdec.feed(2), None);
        assert_eq!(qdec.feed(-1), None);
        assert_eq!(qdec.feed(-3), Some(RawInput::Adjust(-1)));

        // Multi-detent burst preserves remainder.
        assert_eq!(qdec.feed(9), Some(RawInput::Adjust(2)));
        assert_eq!(qdec.feed(3), Some(RawInput::Adjust(1)));

        let mut inv = RotaryDetent::new(2).with_invert(true);
        assert_eq!(inv.feed(2), Some(RawInput::Adjust(-1)));
    }
}
