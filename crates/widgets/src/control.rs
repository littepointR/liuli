//! Zero-vtable (`#![no_std]`, zero `alloc`, zero `dyn`) stateful control binding & dispatch.

use core::borrow::Borrow;

use liuli::prelude::*;

use crate::Theme;
use crate::datetime::{
    CalendarState, DatePickerState, DurationPickerState, TimePickerState, WeekdayRepeatState,
    calendar, date_picker, duration_picker_sized, paint_calendar, paint_date_picker,
    paint_duration_picker, paint_time_picker, paint_weekday_repeat, time_picker, weekday_repeat,
};
use crate::inputs::{
    MultiLineState, RollerState, multi_line_editor, paint_multi_line_editor, paint_roller, roller,
};
use crate::numeric::{
    HexInputState, Ipv4InputState, PinInputState, RangeSliderState, SpinBoxState, hex_input,
    ipv4_input, paint_hex_input, paint_ipv4_input, paint_pin_input, paint_range_slider,
    paint_spin_box, pin_input, range_slider, spin_box,
};

/// Monomorphic contract for stateful widget controllers embedded inside an `App::Model`.
/// Dispatch events to the stored controller in place. Event handlers can update
/// interaction bookkeeping even when no view update is needed.
pub trait WidgetControl {
    /// Monotonic revision passed to `Children::set_custom_rev` so retained painting stays in sync.
    fn revision(&self) -> u32 {
        1
    }

    /// Return `true` when `candidate` belongs to a control mounted with base key `base`.
    fn contains_key(&self, base: Key, candidate: Key) -> bool {
        base == candidate
    }

    /// Declare the control's retained node onto `ui` using `theme`.
    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError>;

    /// Declare the control with an optional explicit container height (`Length::Px` or `None` for automatic height).
    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let _ = height;
        self.view(ui, key, width, theme)
    }

    /// Render the control onto `canvas` inside `App::paint_model`.
    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError>;

    /// Return `true` when this control consumes [`TextInput`] events.
    fn accepts_text(&self) -> bool {
        false
    }

    /// Handle a normalized `UiAction` targeting this control; returns `true` when the view needs an update.
    fn on_action(&mut self, _action: UiAction) -> bool {
        false
    }

    /// Handle a local `PointerEvent` targeting this control; returns `true` when the view needs an update.
    fn on_pointer(&mut self, _event: PointerEvent) -> bool {
        false
    }

    /// Handle a [`TextInput`] event targeting this control; returns `true` when the view needs an update.
    fn on_text(&mut self, _input: TextInput<'_>) -> bool {
        false
    }

    /// Bind any internal [`Animation`] instances owned by this controller for `App::animations`.
    fn bind_animations(&mut self, _base: Key, _bind: &mut dyn FnMut(Key, &mut dyn Animation)) {}
}

/// Pairs a stable [`Key`] with a [`WidgetControl`] state value so callers can mount, paint,
/// and dispatch events without repeating key constants or `set_custom_rev`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Control<S> {
    pub key: Key,
    pub state: S,
}

impl<S> Control<S> {
    #[inline]
    pub const fn new(key: Key, state: S) -> Self {
        Self { key, state }
    }

    #[inline]
    pub const fn key(&self) -> Key {
        self.key
    }
}

impl<S: WidgetControl> Control<S> {
    #[inline]
    pub fn contains_key(&self, candidate: Key) -> bool {
        self.state.contains_key(self.key, candidate)
    }

    #[inline]
    pub fn accepts_text(&self, candidate: Key) -> bool {
        self.contains_key(candidate) && self.state.accepts_text()
    }

    #[inline]
    pub fn on_text(&mut self, candidate: Key, input: TextInput<'_>) -> Option<Change> {
        self.contains_key(candidate).then(|| {
            if self.state.on_text(input) {
                Change::View
            } else {
                Change::Unchanged
            }
        })
    }

    #[inline]
    pub fn bind_animations(&mut self, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        self.state.bind_animations(self.key, bind);
    }

    /// Mount this control into `ui` and synchronize its `set_custom_rev` counter automatically.
    #[track_caller]
    pub fn mount(
        &self,
        ui: &mut Children<'_, '_>,
        width: Length,
        theme: impl Borrow<Theme>,
    ) -> Result<(), BuildError> {
        self.mount_sized(ui, width, None, theme)
    }

    /// Mount this control with an optional explicit container height and synchronize `set_custom_rev`.
    #[track_caller]
    pub fn mount_sized(
        &self,
        ui: &mut Children<'_, '_>,
        width: Length,
        height: Option<Length>,
        theme: impl Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let rev = self.state.revision().max(1);
        self.state
            .view_sized(ui, self.key, width, height, theme.borrow())?;
        ui.set_custom_rev(self.key, rev)
    }
}

/// Monomorphic chain dispatcher for `App::paint_model` with zero indirect vtable calls.
pub struct PaintDispatch<'a, 'c> {
    key: Key,
    props: &'a StoredProps,
    canvas: &'a mut WidgetCanvas<'c>,
    handled: bool,
}

impl<'a, 'c> PaintDispatch<'a, 'c> {
    #[inline]
    pub fn new(key: Key, props: &'a StoredProps, canvas: &'a mut WidgetCanvas<'c>) -> Self {
        Self {
            key,
            props,
            canvas,
            handled: false,
        }
    }

    /// Paint `ctrl` if `ctrl.contains_key(key)` and mark the dispatch as handled.
    #[inline]
    pub fn control<S: WidgetControl>(mut self, ctrl: &Control<S>) -> Result<Self, BuildError> {
        if !self.handled && ctrl.contains_key(self.key) {
            let st = self.canvas.state;
            ctrl.state.paint(self.props, st, self.canvas)?;
            self.handled = true;
        }
        Ok(self)
    }

    /// Dispatch a closure for a custom leaf key whose state is managed directly by the caller.
    #[inline]
    pub fn custom(
        mut self,
        target: Key,
        f: impl FnOnce(&StoredProps, PaintState, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    ) -> Result<Self, BuildError> {
        if !self.handled && self.key == target {
            let st = self.canvas.state;
            f(self.props, st, self.canvas)?;
            self.handled = true;
        }
        Ok(self)
    }

    #[inline]
    pub const fn is_handled(&self) -> bool {
        self.handled
    }

    #[inline]
    pub fn canvas(&mut self) -> &mut WidgetCanvas<'c> {
        self.canvas
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum InputEvent<'a> {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    Text(Key, TextInput<'a>),
}

/// Monomorphic chain dispatcher for routing `UiAction`, `PointerEvent`, and `TextInput` into [`Control<S>`].
#[derive(Copy, Clone, Debug)]
pub struct InputDispatch<'a> {
    event: InputEvent<'a>,
    handled: bool,
    changed: bool,
}

impl<'a> InputDispatch<'a> {
    #[inline]
    pub const fn action(action: UiAction) -> Self {
        Self {
            event: InputEvent::Action(action),
            handled: false,
            changed: false,
        }
    }

    #[inline]
    pub const fn pointer(key: Key, event: PointerEvent) -> Self {
        Self {
            event: InputEvent::Pointer(key, event),
            handled: false,
            changed: false,
        }
    }

    #[inline]
    pub const fn text(key: Key, input: TextInput<'a>) -> Self {
        Self {
            event: InputEvent::Text(key, input),
            handled: false,
            changed: false,
        }
    }

    #[inline]
    pub fn control<S: WidgetControl>(mut self, ctrl: &mut Control<S>) -> Self {
        if !self.handled {
            match self.event {
                InputEvent::Action(act) if ctrl.contains_key(act.key) => {
                    self.handled = true;
                    self.changed |= ctrl.state.on_action(act);
                }
                InputEvent::Pointer(key, ev) if ctrl.contains_key(key) => {
                    self.handled = true;
                    self.changed |= ctrl.state.on_pointer(ev);
                }
                InputEvent::Text(key, input) if ctrl.accepts_text(key) => {
                    self.handled = true;
                    self.changed |= ctrl.state.on_text(input);
                }
                _ => {}
            }
        }
        self
    }

    #[inline]
    pub const fn is_handled(&self) -> bool {
        self.handled
    }

    #[inline]
    pub const fn changed(&self) -> bool {
        self.changed
    }

    #[inline]
    pub const fn finish(self) -> Change {
        if self.changed {
            Change::View
        } else {
            Change::Unchanged
        }
    }
}

fn resolve_height_px(height: Option<Length>, fallback: u16) -> u16 {
    match height {
        Some(Length::Px(h)) => h.clamp(1, u32::from(u16::MAX)) as u16,
        _ => fallback,
    }
}

impl WidgetControl for RollerState<'_> {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let fallback = theme.density.control_height.saturating_mul(3).max(36);
        let h = resolve_height_px(height, fallback);
        roller(ui, key, width, h, *self, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_roller(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.handle_action(action.kind)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for SpinBoxState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        spin_box(ui, key, *self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_spin_box(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl<const N: usize> WidgetControl for PinInputState<N> {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        pin_input(ui, key, self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_pin_input(self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for Ipv4InputState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        ipv4_input(ui, key, *self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_ipv4_input(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for HexInputState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        hex_input(ui, key, *self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_hex_input(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for RangeSliderState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        range_slider(ui, key, *self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_range_slider(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for DatePickerState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let vh = ui.viewport_size().height.min(u32::from(u16::MAX)) as u16;
        let fallback = if vh > 0 && vh <= 96 {
            theme.density.control_height.max(18)
        } else {
            (theme.density.control_height.saturating_mul(5) / 2).clamp(56, 96)
        };
        date_picker(
            ui,
            key,
            *self,
            width,
            resolve_height_px(height, fallback),
            theme,
        )
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_date_picker(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for CalendarState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let vh = ui.viewport_size().height.min(u32::from(u16::MAX)) as u16;
        let fallback = if vh > 0 && vh <= 96 {
            vh.saturating_sub(12).max(52)
        } else {
            (vh * 2 / 5).clamp(112, 168)
        };
        calendar(
            ui,
            key,
            *self,
            width,
            resolve_height_px(height, fallback),
            theme,
        )
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_calendar(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for TimePickerState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let vh = ui.viewport_size().height.min(u32::from(u16::MAX)) as u16;
        let fallback = if vh > 0 && vh <= 96 {
            theme.density.control_height.max(18)
        } else {
            (theme.density.control_height.saturating_mul(5) / 2).clamp(56, 96)
        };
        time_picker(
            ui,
            key,
            *self,
            width,
            resolve_height_px(height, fallback),
            theme,
        )
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_time_picker(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for DurationPickerState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let vh = ui.viewport_size().height.min(u32::from(u16::MAX)) as u16;
        let fallback = if vh > 0 && vh <= 96 {
            theme.density.control_height.max(18)
        } else {
            (theme.density.control_height.saturating_mul(5) / 2).clamp(56, 96)
        };
        duration_picker_sized(
            ui,
            key,
            *self,
            width,
            resolve_height_px(height, fallback),
            theme,
        )
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_duration_picker(*self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl WidgetControl for WeekdayRepeatState {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        weekday_repeat(ui, key, *self, width, theme)
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_weekday_repeat(*self, None, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }
}

impl<const CAP: usize> WidgetControl for MultiLineState<CAP> {
    fn revision(&self) -> u32 {
        self.revision()
    }

    fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        self.view_sized(ui, key, width, None, theme)
    }

    fn view_sized(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Option<Length>,
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let vh = ui.viewport_size().height.min(u32::from(u16::MAX)) as u16;
        let fallback = if vh > 0 && vh <= 96 {
            (vh * 3 / 5).clamp(28, 44)
        } else {
            (theme.density.control_height.saturating_mul(2)).clamp(52, 88)
        };
        multi_line_editor(
            ui,
            key,
            width,
            resolve_height_px(height, fallback),
            self,
            theme,
        )
    }

    fn accepts_text(&self) -> bool {
        true
    }

    fn paint(
        &self,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_multi_line_editor(self, props, state, canvas)
    }

    fn on_action(&mut self, action: UiAction) -> bool {
        self.on_action(action)
    }

    fn on_pointer(&mut self, event: PointerEvent) -> bool {
        self.on_pointer(event.size, event)
    }

    fn on_text(&mut self, input: TextInput<'_>) -> bool {
        self.apply_text(input)
    }
}
