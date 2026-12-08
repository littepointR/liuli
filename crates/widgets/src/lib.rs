#![no_std]
#![forbid(unsafe_code)]

// Host-only measurements. Disabled builds neither evaluate the arguments nor
// link any formatting into the firmware.
#[cfg(all(feature = "menu", feature = "routing-trace", not(target_os = "none")))]
macro_rules! page_trace {
    ($($arg:tt)*) => {{
        extern crate std;
        std::eprintln!($($arg)*);
    }};
}
#[cfg(all(feature = "menu", not(all(feature = "routing-trace", not(target_os = "none")))))]
macro_rules! page_trace {
    ($($arg:tt)*) => {};
}

pub mod canvas_ext;
pub mod charts;
pub mod components;
pub mod control;
pub mod controls;
pub mod data;
pub mod date_field;
pub mod datetime;
#[cfg(feature = "output-routing")]
pub mod dsl;
#[cfg(feature = "menu")]
pub mod page;
pub mod hmi;
pub mod ime;
pub mod inputs;
#[cfg(feature = "menu")]
pub mod menu;
pub mod value;
#[cfg(feature = "menu")]
pub use menu::{Menu, MenuController, MenuItem, MenuOutcome, MenuPresentation, MenuState};
#[cfg(feature = "interactive-overlays")]
pub mod ink;
pub mod marquee;
pub mod numeric;
#[cfg(feature = "interactive-overlays")]
pub mod overlays;
#[cfg(feature = "interactive-overlays")]
pub mod physics;
mod pinyin_dict;
pub mod qrcode;
pub mod radial;
#[cfg(feature = "widget-behaviors")]
pub mod slider;
#[cfg(feature = "widget-behaviors")]
pub use slider::slider_readout;
pub mod rich_text;
#[cfg(feature = "interactive-overlays")]
pub mod scroll_ext;
pub mod style;
pub mod tabs;
pub use tabs::{FocusScope, TabActivation, TabController, TabLayout, TabPage, Tabs, TabsPolicy};
pub mod theme;
pub mod tokens;
pub mod transition;
pub mod ui;
mod wheel;

use liuli::prelude::*;

pub use canvas_ext::{
    FillPattern, SeriesMarker, StrokeDash, contrast_text_on, draw_dashed_line, draw_series_marker,
    fill_pattern_rect, is_high_contrast_mono,
};
pub use charts::{
    CartesianChart, ChartAxisSpec, ChartCursor, ChartGeometry, ChartKind, ChartNavigation,
    ChartReading, DonutSlice, HBarItem, TelemetryInteraction, ThresholdBand, WaveformBuffer,
    chart_index_from_x, paint_area_chart, paint_donut_chart, paint_donut_chart_with_font,
    paint_horizontal_bar_chart, paint_horizontal_bar_chart_with_font, paint_segmented_arc_gauge,
    paint_stacked_bar_chart, paint_status_grid, paint_telemetry_chart, paint_vu_meter,
    paint_waveform, telemetry_plot_rect, telemetry_plot_rect_with_line_height,
};
pub use control::{Control, InputDispatch, PaintDispatch, WidgetControl};
pub use controls::{
    SliderTrack, arc_slider_action, badge_button, paint_arc_slider, paint_ticked_slider,
    ticked_slider,
};
#[cfg(feature = "output-routing")]
pub use data::SelectableTable;
pub use data::{
    AnimatedSeries, ChartSeries, Gauge, GaugeDial, RichText, RichTextInteraction,
    RichTextLinkPress, RichTextOptions, TableColumn, TextSpan, data_table, data_table_row_action,
    hit_test_rich_text, measure_rich_text, paint_bar_chart, paint_gauge, paint_multi_line_chart,
    paint_rich_text, paint_rich_text_with, paint_spinner, spinner,
};
pub use datetime::{
    CalendarDate, CalendarLabels, CalendarParts, CalendarState, CalendarTitleOrder, DateOrder,
    DatePickerState, DurationPicker, DurationPickerState, TimeOfDay, TimePickerState,
    WeekdayRepeat, WeekdayRepeatState, calendar, date_picker, paint_calendar, paint_date_picker,
    paint_duration_picker, paint_time_picker, paint_weekday_repeat, time_picker, weekday_repeat,
};
pub use hmi::{
    BannerKind, FormRow, TreeRow, WizardStepParts, accordion_header, banner,
    banner_action_triggered, empty_state, empty_state_action_triggered, paint_banner_accent_stripe,
    paint_tree_row, paint_wizard_steps, softkey_bar, softkey_bar_action, wizard_steps,
    wizard_steps_on_action, wizard_steps_row, wizard_steps_row_action,
};
pub use ime::{
    AsciiImeDict, DEFAULT_PINYIN_DICT, FixedTextEditor, ImeController, ImeDict, ImeEvent, ImeState,
    InputMode, PasswordPreedit, SoftKeyLabels, SoftKeyboard, SoftKeyboardParts, StaticPinyinDict,
    TextBox, paint_soft_keyboard, paint_text_box, soft_keyboard_min_height, soft_keyboard_nodes,
    soft_keyboard_nodes_on_action, soft_keyboard_on_action, soft_keyboard_on_nav,
    soft_keyboard_on_pointer, text_box_on_pointer, text_box_on_pointer_measured,
};
#[cfg(feature = "interactive-overlays")]
pub use ink::{RIPPLE_PAINTER, ink_part_style, with_ink_ripple};
pub use inputs::{
    Checkbox, Dropdown, DropdownState, MultiLineState, RollerState, multi_line_editor,
    paint_checkbox, paint_multi_line_editor, paint_radio, paint_roller, radio, roller,
};
pub use liuli::core::composition::DialAngles;
pub use marquee::{Marquee, MarqueeMode, marquee_label, paint_marquee_label};
pub use numeric::{
    HexInputState, Ipv4InputState, PinInput, PinInputState, RangeSliderState, SpinBoxState,
    color_temp_slider, format_fixed_decimal, hex_input, ipv4_input, paint_color_temp_slider,
    paint_color_temp_slider_with_caption, paint_hex_input, paint_ipv4_input, paint_pin_input,
    paint_pin_input_with_caption, paint_range_slider, paint_spin_box, range_slider, spin_box,
};
#[cfg(all(feature = "interactive-overlays", feature = "surfaces"))]
pub use overlays::apply_modal_backdrop_scale;
#[cfg(feature = "interactive-overlays")]
pub use overlays::{AnchoredPopover, BottomSheet, DrawerSide, NavigationDrawer};
#[cfg(feature = "interactive-overlays")]
pub use physics::{SpringCursor, SwipeBack, SwipeDirection, SwipeDismiss, SwipeMode};
pub use qrcode::{QrCode, QrEcc, paint_qr_code, qr_code};
#[cfg(feature = "interactive-overlays")]
pub use scroll_ext::{
    CollapsingHeader, HeightCache, OverscrollGlow, PullToRefresh, paint_overscroll_glow,
    variable_virtual_list, variable_virtual_list_fill,
};
pub use style::{ButtonVariant, Compositor, Elevation, Material, ResolvedSurface, SurfaceSpec};
pub use theme::{Style, Theme, ThemePreset, font_min_line_height};
pub use tokens::{
    ColorMode, ColorScheme, ComponentParts, Density, EffectTier, EffectsConfig, ElevationLevel,
    ElevationScale, GlassStyle, InteractionStyle, MONO_BOUNCY_CURVE, MONO_BOUNCY_POINTS,
    MONO_DEFAULT_CURVE, MONO_DEFAULT_POINTS, MONO_SPRING_CURVE, Motion, PartRule, Shape,
    Typography, ViewportClass, WidgetClass, contrast_ratio_x10, rgb8,
};
#[cfg(feature = "page-transitions")]
pub use transition::{NavigationTransition, PageStage, TabTransition};
pub use transition::{
    OverlayPresence, OverlaySlot, PageTransition, ToastController, TransitionFrame, TransitionKind,
    TransitionRole, TransitionStyle,
};
pub use ui::{Card, SurfaceColumn, ThemedUi};

/// Typed route stack. Route variants carry parameters and per-page state.
/// The root always remains present; a failed push gives ownership back.
pub struct Navigator<R: Copy, const N: usize> {
    root: R,
    pages: [Option<R>; N],
    len: usize,
}
impl<R: Copy, const N: usize> Navigator<R, N> {
    pub const fn new(root: R) -> Self {
        Self {
            root,
            pages: [None; N],
            len: 0,
        }
    }
    pub fn current(&self) -> R {
        self.len
            .checked_sub(1)
            .and_then(|i| self.pages[i])
            .unwrap_or(self.root)
    }
    /// Number of pushed pages above the root (`0` when on root).
    #[inline]
    pub const fn depth(&self) -> usize {
        self.len
    }
    /// Returns `true` when at least one page can be popped.
    #[inline]
    pub const fn can_pop(&self) -> bool {
        self.len > 0
    }
    /// Returns the route immediately beneath [`Self::current`], or `None` when on root.
    #[inline]
    pub fn previous(&self) -> Option<R> {
        let prev_idx = self.len.checked_sub(1)?;
        if prev_idx == 0 {
            Some(self.root)
        } else {
            self.pages[prev_idx - 1]
        }
    }
    pub fn push(&mut self, page: R) -> Result<(), R> {
        let Some(slot) = self.pages.get_mut(self.len) else {
            return Err(page);
        };
        *slot = Some(page);
        self.len += 1;
        Ok(())
    }
    pub fn pop(&mut self) -> Option<R> {
        self.len = self.len.checked_sub(1)?;
        self.pages[self.len].take()
    }
}

/// A typed result delivered to the page revealed by a successful pop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteReturn<R, T> {
    pub from: R,
    pub to: R,
    pub value: T,
}
impl<R: Copy, const N: usize> Navigator<R, N> {
    pub fn pop_with<T>(&mut self, value: T) -> Result<RouteReturn<R, T>, T> {
        let Some(from) = self.pop() else {
            return Err(value);
        };
        Ok(RouteReturn {
            from,
            to: self.current(),
            value,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateCapacity {
    pub page: u8,
    pub key: Key,
}
/// Bounded component-local state kept in the application model across rebuilds.
pub struct KeyedState<T, const N: usize> {
    entries: [Option<(u8, Key, T)>; N],
}
impl<T, const N: usize> KeyedState<T, N> {
    pub const fn new() -> Self {
        Self {
            entries: [const { None }; N],
        }
    }
    pub fn get_or_insert(
        &mut self,
        page: u8,
        key: Key,
        new: impl FnOnce() -> T,
    ) -> Result<&mut T, StateCapacity> {
        let index = self
            .entries
            .iter()
            .position(|e| e.as_ref().is_some_and(|(p, k, _)| *p == page && *k == key))
            .or_else(|| self.entries.iter().position(Option::is_none))
            .ok_or(StateCapacity { page, key })?;
        Ok(&mut self.entries[index]
            .get_or_insert_with(|| (page, key, new()))
            .2)
    }
    pub fn retain(&mut self, mut keep: impl FnMut(u8, Key) -> bool) {
        for e in &mut self.entries {
            if e.as_ref().is_some_and(|(page, key, _)| !keep(*page, *key)) {
                *e = None;
            }
        }
    }
}
impl<T, const N: usize> Default for KeyedState<T, N> {
    fn default() -> Self {
        Self::new()
    }
}
/// A fixed-height virtualized list that reserves the offscreen extent with two spacers.
/// Item keys must be stable and distinct from the three container keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualList {
    pub count: u32,
    pub row_height: core::num::NonZeroU16,
    pub offset: i32,
    pub viewport: u16,
    pub policy: ScrollPolicy,
}

impl VirtualList {
    #[inline]
    pub const fn new(
        count: u32,
        row_height: core::num::NonZeroU16,
        offset: i32,
        viewport: u16,
    ) -> Self {
        Self {
            count,
            row_height,
            offset,
            viewport,
            policy: ScrollPolicy::FREE,
        }
    }

    #[inline]
    pub const fn policy(mut self, policy: ScrollPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 3],
        row: impl FnMut(&mut Children<'_, '_>, u32) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        virtual_window(
            ui,
            keys,
            self.count,
            self.row_height,
            self.offset,
            self.viewport,
            self.policy,
            NodeProps::initial_scroll_offset,
            row,
        )
    }
}

/// A layout-driven fixed-height virtualized list that fills its parent (`Length::Fill(1)`)
/// and sizes its materialized row window from `state.viewport_height` (populated via
/// [`VirtualListState::sync_layout`] in `App::resolve_layout`).
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn virtual_list_fill(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    row_height: core::num::NonZeroU16,
    state: &VirtualListState,
    policy: ScrollPolicy,
    mut row: impl FnMut(&mut Children<'_, '_>, u32) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let h = u32::from(row_height.get());
    let fallback_vp = h.saturating_mul(4).min(u32::from(u16::MAX));
    let current_vp = if state.viewport_height == 0 {
        fallback_vp
    } else {
        u32::from(state.viewport_height)
    };
    let viewport = ui.for_capacity(current_vp, current_vp.max(h.saturating_mul(8)));
    let offset = ui.for_capacity(state.offset, (2 * h - 1) as i32);
    let range = compute_virtual_range(count, h, offset, viewport, 1)?;
    virtual_window_with_range(
        ui,
        keys,
        Length::Fill(1),
        range,
        policy,
        NodeProps::initial_scroll_offset,
        |list, mut indices| indices.try_for_each(|i| row(list, i)),
    )
}

#[allow(clippy::too_many_arguments)]
fn virtual_window(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    row_height: core::num::NonZeroU16,
    offset: i32,
    viewport: u16,
    policy: ScrollPolicy,
    position: impl FnOnce(NodeProps, i32) -> NodeProps,
    mut row: impl FnMut(&mut Children<'_, '_>, u32) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let h = u32::from(row_height.get());
    let offset = ui.for_capacity(offset, (2 * h - 1) as i32);
    let range = compute_virtual_range(count, h, offset, u32::from(viewport), 1)?;
    virtual_window_with_range(
        ui,
        keys,
        Length::Px(viewport.into()),
        range,
        policy,
        position,
        |list, mut indices| indices.try_for_each(|i| row(list, i)),
    )
}

#[allow(clippy::too_many_arguments)]
fn virtual_window_with_range(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    height: Length,
    range: VirtualRange,
    policy: ScrollPolicy,
    position: impl FnOnce(NodeProps, i32) -> NodeProps,
    rows: impl FnOnce(&mut Children<'_, '_>, core::ops::Range<u32>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut props = NodeProps {
        scroll: Some(policy),
        width: Length::Fill(1),
        height,
        align_cross: Align::Stretch,
        ..NodeProps::new()
    };
    props = position(props, range.clamped_offset);
    if props.focus_scope == FocusScope::None {
        props = props.focus_scope(FocusScope::ScopeRemember);
    }
    ui.scroll_y(keys[0], props, |list| {
        let spacer = |height| NodeProps {
            height: Length::Px(height),
            width: Length::Px(1),
            ..NodeProps::new()
        };
        list.leaf(keys[1], NodeKind::Label, spacer(range.before_px))?;
        rows(list, range.first..range.end)?;
        list.leaf(keys[2], NodeKind::Label, spacer(range.after_px))
    })
}

/// Controller state for virtualized lists synced with engine scroll/focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualListState {
    pub offset: i32,
    pub focused_index: Option<u32>,
    pub viewport_height: u16,
}

impl VirtualListState {
    #[inline]
    pub const fn new() -> Self {
        Self {
            offset: 0,
            focused_index: None,
            viewport_height: 0,
        }
    }

    /// Last layout-allocated viewport height observed by [`Self::sync_layout`].
    #[inline]
    pub const fn viewport_height(&self) -> u16 {
        self.viewport_height
    }

    /// Observe the layout height allocated to `list_key` via `App::resolve_layout`.
    /// Returns `true` when `viewport_height` changed so the engine triggers an immediate rebuild.
    pub fn sync_layout(&mut self, layout: &LayoutContext<'_>, list_key: Key) -> bool {
        let Some(rect) = layout.current_rect(list_key) else {
            return false;
        };
        let height = rect.h.min(u32::from(u16::MAX)) as u16;
        if self.viewport_height != height {
            self.viewport_height = height;
            true
        } else {
            false
        }
    }

    /// Apply a scroll offset change reported by `App::on_scroll`.
    pub fn on_scroll(&mut self, offset: i32) -> bool {
        if self.offset != offset {
            self.offset = offset;
            true
        } else {
            false
        }
    }

    /// Scroll to the start of the list.
    pub fn scroll_to_home(&mut self) -> bool {
        if self.offset != 0 {
            self.offset = 0;
            true
        } else {
            false
        }
    }

    /// Scroll to the end of the list.
    pub fn scroll_to_end(&mut self, count: u32, row_height: u16, viewport: u16) -> bool {
        let max_offset = count
            .saturating_mul(u32::from(row_height))
            .saturating_sub(u32::from(viewport))
            .min(i32::MAX as u32) as i32;
        if self.offset != max_offset {
            self.offset = max_offset;
            true
        } else {
            false
        }
    }

    /// Ensure row `index` is visible inside `[offset, offset + viewport)`.
    pub fn scroll_to_index(
        &mut self,
        index: u32,
        count: u32,
        row_height: u16,
        viewport: u16,
    ) -> bool {
        if count == 0 || row_height == 0 {
            return self.scroll_to_home();
        }
        let idx = index.min(count - 1);
        let h = i32::from(row_height);
        let vp = i32::from(viewport);
        let max_offset = (i64::from(count) * i64::from(h) - i64::from(vp))
            .max(0)
            .min(i64::from(i32::MAX)) as i32;
        let top = (i64::from(idx) * i64::from(h)).min(i64::from(i32::MAX)) as i32;
        let bottom = top.saturating_add(h);
        let cur = self.offset.clamp(0, max_offset);
        let next = if top < cur {
            top
        } else if bottom > cur.saturating_add(vp) {
            bottom.saturating_sub(vp)
        } else {
            cur
        }
        .clamp(0, max_offset);
        if next != self.offset {
            self.offset = next;
            true
        } else {
            false
        }
    }

    /// Update the focused item index and keep it scrolled into view.
    pub fn sync_focus(
        &mut self,
        index: Option<u32>,
        count: u32,
        row_height: u16,
        viewport: u16,
    ) -> bool {
        let focus_changed = self.focused_index != index;
        self.focused_index = index;
        let scroll_changed = if let Some(idx) = index {
            self.scroll_to_index(idx, count, row_height, viewport)
        } else {
            false
        };
        focus_changed || scroll_changed
    }
}

/// A viewport-bounded list. The row factory describes both its shape and its rendering.
/// `HEIGHT` is the fixed row height. `VIEWPORT` is the largest supported viewport height.
pub struct VirtualRows<const RECORDS: u32, const HEIGHT: u16, const VIEWPORT: u16>;
struct VirtualComponent<const RECORDS: u32, const HEIGHT: u16, const VIEWPORT: u16, F> {
    keys: [Key; 3],
    count: u32,
    offset: i32,
    viewport: u16,
    policy: ScrollPolicy,
    row: F,
}
impl<const RECORDS: u32, const HEIGHT: u16, const VIEWPORT: u16, F>
    VirtualComponent<RECORDS, HEIGHT, VIEWPORT, F>
{
    const ROWS: usize = {
        assert!(HEIGHT > 0);
        let visible = (VIEWPORT as usize + HEIGHT as usize - 1).div_ceil(HEIGHT as usize) + 2;
        if visible < RECORDS as usize {
            visible
        } else {
            RECORDS as usize
        }
    };
}
impl<const RECORDS: u32, const HEIGHT: u16, const VIEWPORT: u16>
    VirtualRows<RECORDS, HEIGHT, VIEWPORT>
{
    pub fn rows<C: liuli::component::Component>(
        keys: [Key; 3],
        count: u32,
        offset: i32,
        viewport: u16,
        policy: ScrollPolicy,
        row: impl FnMut(u32) -> C,
    ) -> impl liuli::component::Component {
        VirtualComponent::<RECORDS, HEIGHT, VIEWPORT, _> {
            keys,
            count,
            offset,
            viewport,
            policy,
            row,
        }
    }
}
impl<const RECORDS: u32, const HEIGHT: u16, const VIEWPORT: u16, F, C> liuli::component::Component
    for VirtualComponent<RECORDS, HEIGHT, VIEWPORT, F>
where
    F: FnMut(u32) -> C,
    C: liuli::component::Component,
{
    const DEMAND: liuli::component::Demand = liuli::component::Demand::LEAF
        .repeated(2)
        .siblings(C::DEMAND.repeated(Self::ROWS))
        .enclosed();
    const AUX_DEMAND: liuli::component::AuxDemand = C::AUX_DEMAND.repeated(Self::ROWS);
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> liuli::component::FullDemand {
        let mut full = C::demand_for_viewport(viewport).repeated(Self::ROWS);
        full.tree = liuli::component::Demand::LEAF
            .repeated(2)
            .siblings(full.tree)
            .enclosed();
        full
    }
    fn render(mut self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if self.count > RECORDS || self.viewport > VIEWPORT {
            return Err(ui.business_limit(self.keys[0]));
        }
        let height = core::num::NonZeroU16::new(HEIGHT).ok_or(BuildError::InvalidRange)?;
        VirtualList::new(self.count, height, self.offset, self.viewport)
            .policy(self.policy)
            .show(ui, self.keys, |ui, index| {
                ui.render_component((self.row)(index))
            })
    }
}

#[cfg(feature = "widget-behaviors")]
fn paint_meter_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_meter(props, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static METER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_meter_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static METER_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&METER_BEHAVIOR);

/// Declare a self-contained threshold meter (`NodeKind::Custom`) without `App::paint_model`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn meter(
    ui: &mut Children<'_, '_>,
    key: Key,
    range: core::ops::RangeInclusive<i16>,
    value: i16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let (min, max) = range.into_inner();
    if min > max {
        return Err(BuildError::InvalidRange);
    }
    let props = NodeProps::new()
        .width(Length::Fill(1))
        .height(Length::Px(u32::from(theme.density.progress_height.max(6))))
        .bg(theme.surface_alt)
        .accent(theme.accent)
        .radius(theme.shape.radius_sm)
        .monochrome(theme.is_monochrome())
        .range(min, max, 1)
        .value(value.clamp(min, max));
    #[cfg(feature = "widget-behaviors")]
    let props = props.geometry(&METER_GEOMETRY);
    ui.custom(key, props)
}

/// Declarative [`liuli::component::Component`] counterpart of [`meter`].
#[track_caller]
pub fn meter_component(
    key: Key,
    range: core::ops::RangeInclusive<i16>,
    value: i16,
    theme: &Theme,
) -> impl liuli::component::Component {
    let theme = *theme;
    liuli::component::text_leaf(key, NodeKind::Custom, move |_| {
        let (min, max) = range.into_inner();
        if min > max {
            return Err(BuildError::InvalidRange);
        }
        let props = NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(u32::from(theme.density.progress_height.max(6))))
            .bg(theme.surface_alt)
            .accent(theme.accent)
            .radius(theme.shape.radius_sm)
            .monochrome(theme.is_monochrome())
            .range(min, max, 1)
            .value(value.clamp(min, max));
        #[cfg(feature = "widget-behaviors")]
        let props = props.geometry(&METER_GEOMETRY);
        Ok(props)
    })
}

/// A threshold meter rendered entirely through the public custom-widget API.
pub fn paint_meter(props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let sil = canvas.body_silhouette();
    if sil.bounds.is_empty() {
        return Ok(());
    }
    let track = canvas
        .parts()
        .track_color()
        .or(canvas.background())
        .unwrap_or(props.bg_raw);
    canvas.body_surface(Some(track), props.border_color(), props.border_width)?;
    let range = i32::from(props.max) - i32::from(props.min);
    if range > 0 {
        let filled = (u64::from(sil.bounds.w)
            * (i32::from(props.value) - i32::from(props.min)).clamp(0, range) as u64
            / range as u64) as u32;
        if filled > 0 {
            let color = canvas.parts().indicator_color().unwrap_or(props.accent);
            let r = (sil.radius.min(255) as u8).min((filled.min(sil.bounds.h) / 2) as u8);
            let x = if props.is_rtl() {
                (sil.bounds.right64() - i64::from(filled)) as i32
            } else {
                sil.bounds.x
            };
            canvas.rounded_rect(
                Rect::new(x, sil.bounds.y, filled, sil.bounds.h),
                color,
                r,
                None,
                0,
            )?;
        }
    }
    Ok(())
}

/// Numeric editing via touch drag or rotary steps. Actions carry the clamped value.
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn number_editor(
    ui: &mut Children<'_, '_>,
    key: Key,
    range: core::ops::RangeInclusive<i16>,
    value: impl value::WidgetValue<i16>,
    step: i16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    value.mount(ui, key, numeric_props(range, step, theme.borrow())?)
}
pub fn numeric_control(
    key: Key,
    range: core::ops::RangeInclusive<i16>,
    value: i16,
    step: i16,
    theme: &Theme,
) -> impl liuli::component::Component {
    liuli::component::text_leaf(key, NodeKind::Slider, move |_| {
        let mut props = numeric_props(range, step, theme)?;
        props.value = value.clamp(props.min, props.max);
        Ok(props)
    })
}

fn numeric_props(
    range: core::ops::RangeInclusive<i16>,
    step: i16,
    theme: &Theme,
) -> Result<NodeProps, BuildError> {
    let (min, max) = range.into_inner();
    if min > max || step <= 0 {
        return Err(BuildError::InvalidRange);
    }
    Ok(NodeProps {
        min,
        max,
        step,
        ..theme.slider(min)
    })
}

/// A mutually exclusive set of buttons. Each action uses the caller's stable key.
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn selector(
    ui: &mut Children<'_, '_>,
    key: Key,
    items: &[(Key, TextRef)],
    selected: Key,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    ui.column(
        key,
        Props::new().width(Length::Fill(1)).gap(theme.spacing()),
        |choices| choice_buttons(choices, items, selected, theme),
    )
}
fn choice_buttons(
    ui: &mut Children<'_, '_>,
    items: &[(Key, TextRef)],
    selected: Key,
    theme: &Theme,
) -> Result<(), BuildError> {
    for &(key, text) in items {
        let chosen = key == selected;
        let base = if chosen {
            NodeProps::from(theme.primary_button())
        } else {
            theme.control()
        };
        ui.leaf(
            key,
            NodeKind::Button,
            NodeProps {
                text,
                checked: chosen,
                ..base
            },
        )?;
    }
    Ok(())
}
/// Result of a user decision inside [`Dialog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogOutcome {
    Confirm,
    Cancel,
}

/// Stable keys for a unified modal dialog (`overlay/modal`, `panel`, `title`, `body`, `confirm`, `cancel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogKeys {
    pub modal: Key,
    pub panel: Key,
    pub title: Key,
    pub body: Key,
    pub actions_row: Option<Key>,
    pub confirm: Key,
    pub cancel: Key,
}

impl DialogKeys {
    /// Construct dialog keys from `[modal, panel, confirm, cancel]`.
    #[inline]
    pub const fn new(keys: [Key; 4]) -> Self {
        Self {
            modal: keys[0],
            panel: keys[1],
            title: Key(keys[1].0 ^ 0xD1A1_0001),
            body: Key(keys[1].0 ^ 0xD1A1_0002),
            actions_row: None,
            confirm: keys[2],
            cancel: keys[3],
        }
    }

    /// Derive all 6 non-overlapping keys from a base key (`base..=base+5`).
    #[inline]
    pub const fn from_base(base: Key) -> Self {
        Self {
            modal: base,
            panel: base.sub(1),
            confirm: base.sub(2),
            cancel: base.sub(3),
            title: base.sub(4),
            body: base.sub(5),
            actions_row: None,
        }
    }

    /// Override the optional title and body text keys.
    #[inline]
    pub const fn with_text_keys(mut self, title: Key, body: Key) -> Self {
        self.title = title;
        self.body = body;
        self
    }

    /// Arrange `confirm` and `cancel` side-by-side inside a dedicated [`NodeKind::Row`] key.
    #[inline]
    pub const fn with_actions_row(mut self, row: Key) -> Self {
        self.actions_row = Some(row);
        self
    }

    /// Resolve a framework [`UiAction`] into a typed [`DialogOutcome`].
    #[inline]
    pub fn resolve(&self, action: UiAction) -> Option<DialogOutcome> {
        match (action.key, action.kind) {
            (k, ActionKind::Activate) if k == self.confirm => Some(DialogOutcome::Confirm),
            (k, ActionKind::Activate) if k == self.cancel => Some(DialogOutcome::Cancel),
            (k, ActionKind::Dismiss)
                if k == self.modal || k == self.panel || k == self.confirm || k == self.cancel =>
            {
                Some(DialogOutcome::Cancel)
            }
            _ => None,
        }
    }
}

/// Centered modal dialog (alert or confirmation) with viewport clamping, semantic confirm
/// variant, and optional [`OverlayPresence`] enter/exit transitions.
#[derive(Clone, Copy, Debug)]
pub struct Dialog<'a> {
    pub title: Option<TextRef>,
    pub body: Option<TextRef>,
    pub confirm: TextRef,
    pub cancel: Option<TextRef>,
    pub destructive: bool,
    pub cancel_first: bool,
    pub presence: Option<&'a OverlayPresence>,
}

impl<'a> Dialog<'a> {
    /// Standard two-action confirmation dialog.
    #[inline]
    pub fn confirm(confirm: impl Into<TextRef>, cancel: impl Into<TextRef>) -> Self {
        Self {
            title: None,
            body: None,
            confirm: confirm.into(),
            cancel: Some(cancel.into()),
            destructive: false,
            cancel_first: false,
            presence: None,
        }
    }

    /// Single-action acknowledgement dialog.
    #[inline]
    pub fn alert(confirm: impl Into<TextRef>) -> Self {
        Self {
            title: None,
            body: None,
            confirm: confirm.into(),
            cancel: None,
            destructive: false,
            cancel_first: false,
            presence: None,
        }
    }

    /// Attach a dialog heading rendered above the body/actions.
    #[inline]
    pub fn title(mut self, title: impl Into<TextRef>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Attach wrapped body copy rendered above the action buttons.
    #[inline]
    pub fn body(mut self, body: impl Into<TextRef>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Attach or replace the secondary cancel button label.
    #[inline]
    pub fn cancel(mut self, cancel: impl Into<TextRef>) -> Self {
        self.cancel = Some(cancel.into());
        self
    }

    /// Mark the confirm button as destructive (`ButtonVariant::Danger`) and focus `cancel` first.
    #[inline]
    pub const fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self.cancel_first = destructive;
        self
    }

    /// Control whether `cancel` appears and focuses before `confirm`.
    #[inline]
    pub const fn cancel_first(mut self, cancel_first: bool) -> Self {
        self.cancel_first = cancel_first;
        self
    }

    /// Drive smooth enter/exit transitions and background unblocking while closing.
    #[inline]
    pub const fn presence(mut self, presence: &'a OverlayPresence) -> Self {
        self.presence = Some(presence);
        self
    }

    /// Mount this centered modal dialog into `ui`.
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        keys: DialogKeys,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let policy = self
            .presence
            .map_or(OverlayPolicy::Modal, |p| p.policy(OverlayPolicy::Modal));
        let enabled = self.presence.is_none_or(OverlayPresence::is_open);
        let overlay_alpha = self
            .presence
            .map_or(theme.interaction.modal_scrim_alpha, |p| {
                p.scrim_alpha(theme.interaction.modal_scrim_alpha)
            });
        ui.overlay(
            keys.modal,
            policy,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                enabled,
                overlay_color: theme.overlay,
                overlay_alpha,
                ..NodeProps::new()
            },
            |modal| {
                emit_dialog_panel_content(modal, keys, &self, theme)?;
                if let Some(p) = self.presence {
                    p.apply_dialog(modal, keys.panel)?;
                }
                Ok(())
            },
        )
    }

    /// Declarative [`liuli::component::Component`] form of this dialog for capacity-planned trees.
    pub fn component(
        self,
        keys: DialogKeys,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> impl liuli::component::Component + 'a {
        let theme = *theme.borrow();
        let policy = self
            .presence
            .map_or(OverlayPolicy::Modal, |p| p.policy(OverlayPolicy::Modal));
        let enabled = self.presence.is_none_or(OverlayPresence::is_open);
        let overlay_alpha = self
            .presence
            .map_or(theme.interaction.modal_scrim_alpha, |p| {
                p.scrim_alpha(theme.interaction.modal_scrim_alpha)
            });
        liuli::component::overlay(
            keys.modal,
            policy,
            move || NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                enabled,
                overlay_color: theme.overlay,
                overlay_alpha,
                ..NodeProps::new()
            },
            DialogPanelBody {
                keys,
                dialog: self,
                theme,
            },
        )
    }
}

fn dialog_panel_layout(ui_vw: u16, theme: &Theme) -> (bool, u32, u16) {
    let micro = theme.density.control_height <= 18 || (ui_vw > 0 && ui_vw <= 156);
    let large_font = font_min_line_height(theme.typography.body) >= 22
        || theme.typography.title == FontId::Display28;
    let margin = if micro { 12 } else { 24 };
    let cap = if micro {
        if ui_vw > 0 {
            ui_vw.saturating_sub(margin).min((ui_vw * 7 / 8).max(56))
        } else {
            u16::from(theme.density.control_height)
                .saturating_mul(6)
                .clamp(84, 112)
        }
    } else if large_font && ui_vw >= 260 {
        320u16
    } else if ui_vw > 0 {
        (ui_vw * 2 / 5).clamp(204, 320)
    } else {
        u16::from(font_min_line_height(theme.typography.body))
            .saturating_mul(12)
            .clamp(180, 296)
    };
    let max_dialog_w = if ui_vw > 0 {
        ui_vw.saturating_sub(margin).max(56.min(ui_vw))
    } else {
        cap
    };
    let dialog_w = u32::from(cap.min(max_dialog_w));
    let pad = if micro {
        4
    } else {
        theme.density.card_pad.saturating_add(2)
    };
    (micro, dialog_w, pad)
}

#[inline(never)]
fn emit_dialog_button(
    container: &mut Children<'_, '_>,
    key: Key,
    text: TextRef,
    variant: ButtonVariant,
    fill_row: bool,
    theme: &Theme,
) -> Result<(), BuildError> {
    let mut props = theme.button(variant);
    if fill_row {
        props = props.width(Length::Fill(1));
    }
    container.button(key, props.text(text))
}

#[inline(never)]
fn emit_dialog_buttons(
    container: &mut Children<'_, '_>,
    keys: DialogKeys,
    spec: &Dialog<'_>,
    fill_row: bool,
    theme: &Theme,
) -> Result<(), BuildError> {
    let confirm_variant = if spec.destructive {
        ButtonVariant::Danger
    } else {
        ButtonVariant::Primary
    };
    if let Some(cancel) = spec.cancel {
        if spec.cancel_first {
            emit_dialog_button(
                container,
                keys.cancel,
                cancel,
                ButtonVariant::Secondary,
                fill_row,
                theme,
            )?;
            emit_dialog_button(
                container,
                keys.confirm,
                spec.confirm,
                confirm_variant,
                fill_row,
                theme,
            )
        } else {
            emit_dialog_button(
                container,
                keys.confirm,
                spec.confirm,
                confirm_variant,
                fill_row,
                theme,
            )?;
            emit_dialog_button(
                container,
                keys.cancel,
                cancel,
                ButtonVariant::Secondary,
                fill_row,
                theme,
            )
        }
    } else {
        emit_dialog_button(
            container,
            keys.confirm,
            spec.confirm,
            confirm_variant,
            fill_row,
            theme,
        )
    }
}

#[inline(never)]
fn emit_dialog_panel_content(
    modal: &mut Children<'_, '_>,
    keys: DialogKeys,
    spec: &Dialog<'_>,
    theme: &Theme,
) -> Result<(), BuildError> {
    let vw = modal.viewport_size().width.min(u32::from(u16::MAX)) as u16;
    let (_, dialog_w, pad) = dialog_panel_layout(vw, theme);
    let panel = theme.resolve_surface(
        SurfaceSpec::FLOATING.with_radius(theme.shape.radius_lg),
        NodeProps {
            width: Length::Px(dialog_w),
            height: Length::Content,
            padding: EdgeInsets::all(pad),
            gap: theme.spacing(),
            align_cross: Align::Stretch,
            ..NodeProps::new()
        },
    );
    let panel_effect = panel.effect;
    modal.container(keys.panel, NodeKind::Column, panel.props, |actions| {
        if let Some(title) = spec.title {
            actions.leaf(
                keys.title,
                NodeKind::Label,
                NodeProps {
                    text: title,
                    width: Length::Fill(1),
                    text_align: TextAlign::Center,
                    ..theme.title()
                },
            )?;
        }
        if let Some(body) = spec.body {
            actions.leaf(
                keys.body,
                NodeKind::Label,
                NodeProps {
                    text: body,
                    width: Length::Fill(1),
                    wrap: WrapMode::Word,
                    text_align: TextAlign::Center,
                    ..theme.paragraph()
                },
            )?;
        }
        if let Some(row_key) = keys.actions_row {
            actions.row(
                row_key,
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(theme.spacing())
                    .align_cross(Align::Stretch),
                |row| emit_dialog_buttons(row, keys, spec, true, theme),
            )?;
        } else {
            emit_dialog_buttons(actions, keys, spec, false, theme)?;
        }
        Ok(())
    })?;
    if panel_effect.shadow.is_some() || panel_effect.layer().is_some() {
        modal.decorate(keys.panel, panel_effect)?;
    }
    Ok(())
}

struct DialogPanelBody<'a> {
    keys: DialogKeys,
    dialog: Dialog<'a>,
    theme: Theme,
}

impl liuli::component::Component for DialogPanelBody<'_> {
    const DEMAND: liuli::component::Demand = liuli::component::Demand::LEAF
        .siblings(liuli::component::Demand::LEAF)
        .siblings(liuli::component::Demand::LEAF.repeated(2).enclosed())
        .enclosed();
    const AUX_DEMAND: liuli::component::AuxDemand = liuli::component::AuxDemand::EMPTY
        .with_effects(1)
        .with_part_styles(2);
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        emit_dialog_panel_content(ui, self.keys, &self.dialog, &self.theme)?;
        if let Some(p) = self.dialog.presence {
            p.apply_dialog(ui, self.keys.panel)?;
        }
        Ok(())
    }
}
/// Insert last in an overlay stack. The application owns the dismissal deadline.
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn toast(
    ui: &mut Children<'_, '_>,
    key: Key,
    text: TextRef,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    ui.leaf(
        key,
        NodeKind::Label,
        NodeProps {
            text,
            width: Length::Fill(1),
            height: Length::Content,
            padding: EdgeInsets::symmetric(
                theme.density.pad_x.saturating_add(2),
                theme.density.pad_y.max(4),
            ),
            bg: Some(theme.surface_alt),
            border_color: Some(theme.accent),
            border_width: theme.shape.border_width,
            radius: theme.radius(),
            fg: theme.text,
            font: theme.font(),
            max_lines: 2,
            ellipsis: EllipsisMode::End,
            align_cross: Align::Center,
            text_align: TextAlign::Center,
            ..NodeProps::new()
        },
    )?;
    ui.set_layout_constraints(key, None, None, Some(theme.control_height()), None)
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicI16, Ordering};

    use liuli_sim::screen::MemoryScreen;

    use super::*;

    const TEST_LF4: &[u8] = include_bytes!("../tests/assets/settings.lf4");
    const TEST_SMALL12_LF4: &[u8] = include_bytes!("../tests/assets/small12.lf4");

    #[test]
    fn component_parts_propagate_via_themed_ui_without_wasting_default_slots() {
        let mut draft = liuli::core::view::DraftTree::new();
        let mut pools = liuli::core::node::ScenePools::new();
        let mut vb = ViewBuilder::new(&mut draft, &mut pools);
        vb.root(Key(1), Props::new(), |root| {
            let mut ui = ThemedUi::new(root, Theme::DARK);
            ui.slider(Key(2), 40)?;
            let custom_parts = ComponentParts::DEFAULT
                .merge(
                    Slider::parts()
                        .track(PartStyle::new().solid(rgb8(30, 40, 50)))
                        .knob(PartStyle::new().radius(7)),
                )
                .merge(Button::parts().background(PartStyle::new().on(
                    VisualState::PRESSED,
                    PartStyle::new().solid(rgb8(200, 20, 20)),
                )));
            ui.with_theme(
                Theme {
                    parts: custom_parts,
                    ..ui.theme()
                },
                |scoped| {
                    scoped.slider(Key(3), 75)?;
                    scoped.button(Key(4), "Apply", IconKind::Check, ButtonVariant::Primary)
                },
            )
        })
        .unwrap();
        vb.finish().unwrap();

        assert!(draft.part_style(&pools, Key(2)).is_empty());
        assert_eq!(draft.part_style(&pools, Key(3)).knob_radius(), Some(7));
        assert_eq!(
            draft.part_style(&pools, Key(3)).track_color(),
            Some(rgb8(30, 40, 50))
        );
        assert_eq!(
            draft.part_style(&pools, Key(4)).pressed_bg(),
            Some(rgb8(200, 20, 20))
        );
    }

    #[test]
    fn text_box_taps_follow_scrolled_preedit_and_password_glyphs() {
        for password in [false, true] {
            let mut editor = FixedTextEditor::<32>::from_text("a界bc").with_password(password);
            for _ in 0..3 {
                editor.apply(TextInput::Left);
            }
            editor.apply(TextInput::Compose("1234"));
            // With 24 px of inner width, the caret after a1234 is scrolled left by 19 px.
            // Tap the middle of the visible composition, then immediately after the first suffix glyph.
            let down = |x| {
                PointerEvent::new(
                    PointerPhase::Down,
                    Point::new(x, 14),
                    Point::zero(),
                    Size::new(40, 28),
                )
            };
            assert!(text_box_on_pointer(&mut editor, down(15), None));
            assert_eq!(editor.cursor(), 1);
            assert_eq!(editor.preedit(), "");
            editor.apply(TextInput::Compose("1234"));
            // Wide viewport exposes the trailing text without scrolling.
            let after = 8 + 40 + if password { 8 } else { 16 };
            let event = PointerEvent {
                size: Size::new(100, 28),
                ..down(after)
            };
            assert!(text_box_on_pointer(&mut editor, event, None));
            assert_eq!(editor.cursor(), "a界".len());
        }
    }

    #[test]
    fn arc_slider_maps_angles_deadzone_and_steps() {
        let value = |dx, dy, min, max, step| {
            let props = StoredProps::from_props(
                SliderTrack::ARC.apply(Theme::DARK.slider(min).range(min, max, step)),
            );
            let event = PointerEvent::new(
                PointerPhase::Down,
                Point::new(50 + dx, 50 + dy),
                Point::zero(),
                Size::new(100, 100),
            );
            let Some(ActionKind::SetValue(value)) = arc_slider_action(&props, event) else {
                panic!("expected a value")
            };
            value
        };
        assert_eq!(value(-35, 35, 0, 100, 1), 0);
        assert_eq!(value(0, -40, 0, 100, 1), 50);
        assert_eq!(value(35, 35, 0, 100, 1), 100);
        assert_eq!(value(35, 35, -5, 8, 4), 8);
        assert_eq!(value(-5, 45, 0, 100, 1), 0);
        assert_eq!(value(5, 45, 0, 100, 1), 100);
        assert_eq!(value(40, 0, 0, 100, 25), 75);
        let props = StoredProps::from_props(SliderTrack::ARC.apply(Theme::DARK.slider(100)));
        for phase in [PointerPhase::Move, PointerPhase::Up] {
            let event = PointerEvent::new(
                phase,
                Point::new(45, 95),
                Point::zero(),
                Size::new(100, 100),
            );
            assert_eq!(
                arc_slider_action(&props, event),
                Some(ActionKind::SetValue(100))
            );
        }
    }

    #[derive(Clone, Copy)]
    struct ControlsDemoModel {
        knob: i16,
        slider: i16,
        clicks: u16,
    }

    #[derive(Clone, Copy)]
    enum ControlsDemoMsg {
        SetKnob(i16),
        SetSlider(i16),
        ClickBadge,
    }

    static LAST_BADGE_HITS: AtomicI16 = AtomicI16::new(0);

    struct ControlsDemoApp;

    impl App for ControlsDemoApp {
        type Model = ControlsDemoModel;
        type ViewState = ();
        type Msg = ControlsDemoMsg;

        fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
            match msg {
                ControlsDemoMsg::SetKnob(v) => model.knob = v.clamp(0, 100),
                ControlsDemoMsg::SetSlider(v) => model.slider = v.clamp(0, 100),
                ControlsDemoMsg::ClickBadge => {
                    model.clicks += 1;
                    LAST_BADGE_HITS.store(model.clicks as i16, Ordering::Relaxed);
                }
            }
            Change::View
        }

        fn view(model: &Self::Model) -> impl Scene {
            let theme = Theme::DARK;
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(theme.background)
                    .padding(EdgeInsets::all(8)),
                move |ui| {
                    ui.column(
                        Key(2),
                        Props::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(8),
                        |col| {
                            col.leaf(
                                Key(10),
                                NodeKind::Slider,
                                SliderTrack::ARC.apply(
                                    theme
                                        .slider(model.knob)
                                        .range(0, 100, 5)
                                        .size(Length::Px(64), Length::Px(64))
                                        .text(TextRef::Static("Vol")),
                                ),
                            )?;
                            ticked_slider(col, Key(11), 0..=100, model.slider, 5, 5, theme)?;
                            badge_button(
                                col,
                                [Key(12), Key(13), Key(14)],
                                TextRef::Static("Alerts"),
                                TextRef::Static("3"),
                                theme.danger,
                                theme,
                            )
                        },
                    )
                },
            )
        }

        fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
            match (event.key, event.kind) {
                (Key(10), ActionKind::SetValue(v)) => Some(ControlsDemoMsg::SetKnob(v)),
                (Key(11), ActionKind::SetValue(v)) => Some(ControlsDemoMsg::SetSlider(v)),
                (Key(13), ActionKind::Activate) => Some(ControlsDemoMsg::ClickBadge),
                _ => None,
            }
        }
    }

    #[test]
    fn arc_slider_ticked_slider_and_badge_button_render_and_interact() {
        LAST_BADGE_HITS.store(0, Ordering::Relaxed);
        let font = Lf4Font::from_bytes(TEST_LF4).unwrap();
        let screen_rect = Rect::new(0, 0, 240, 200);
        let mut storage = Storage::new();
        let mut engine = Engine::<ControlsDemoApp>::new_in_place(
            &mut storage,
            ControlsDemoModel {
                knob: 25,
                slider: 50,
                clicks: 0,
            },
            font,
            screen_rect,
            InstantMs(0),
        )
        .unwrap();

        let mut mem = MemoryScreen::new(240, 200);
        let mut scratch = [0u16; 240 * 8];
        engine.present_sync(&mut mem, &mut scratch).unwrap();

        let knob_rect = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .layout_rect;
        let badge_btn_rect = engine
            .active_tree()
            .node_by_key(Key(13))
            .unwrap()
            .layout_rect;
        let badge_lbl_rect = engine
            .active_tree()
            .node_by_key(Key(14))
            .unwrap()
            .layout_rect;

        assert!(badge_lbl_rect.y < badge_btn_rect.y);
        assert!(badge_lbl_rect.x > badge_btn_rect.x);

        let top_x = knob_rect.x + (knob_rect.w as i32 / 2);
        let top_y = knob_rect.y + 4;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(top_x, top_y),
                },
                InstantMs(10),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: Point::new(top_x, top_y),
                },
                InstantMs(20),
                false,
            )
            .unwrap();
        #[cfg(feature = "widget-behaviors")]
        assert_eq!(engine.model().knob, 50);

        let bx = badge_btn_rect.x + 20;
        let by = badge_btn_rect.y + (badge_btn_rect.h as i32 / 2);
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(2),
                    pos: Point::new(bx, by),
                },
                InstantMs(30),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(2),
                    pos: Point::new(bx, by),
                },
                InstantMs(40),
                false,
            )
            .unwrap();
        assert_eq!(LAST_BADGE_HITS.load(Ordering::Relaxed), 1);

        engine.present_sync(&mut mem, &mut scratch).unwrap();
        #[cfg(feature = "widget-behaviors")]
        {
            let non_bg = (knob_rect.y..knob_rect.y + knob_rect.h as i32)
                .flat_map(|y| {
                    (knob_rect.x..knob_rect.x + knob_rect.w as i32)
                        .map(move |x| (x as u32, y as u32))
                })
                .filter(|&(x, y)| {
                    mem.pixel(x, y) != liuli::core::geometry::rgb565_to_u16(Theme::DARK.background)
                })
                .count();
            assert!(non_bg > 50);
        }
    }

    #[test]
    fn ime_fixed_editor_pinyin_t9_and_soft_keyboard_e2e() {
        // 1. UTF-8 CJK cursor, preedit, password masking, and backspace.
        let mut ed: FixedTextEditor<64> = FixedTextEditor::new();
        assert!(ed.apply(TextInput::Compose("she")));
        assert_eq!(ed.preedit(), "she");
        assert!(ed.apply(TextInput::Commit("设备")));
        assert_eq!(ed.text(), "设备");
        assert_eq!(ed.preedit(), "");
        assert!(ed.apply(TextInput::Commit("25")));
        assert!(ed.apply(TextInput::Left));
        assert!(ed.apply(TextInput::Backspace));
        assert_eq!(ed.text(), "设备5");

        let masked: FixedTextEditor<16> = FixedTextEditor::from_text("abc").with_password(true);
        let mut buf = [0u8; 32];
        let (disp, _, _, caret) = masked.format_display(&mut buf);
        assert_eq!(disp, "***");
        assert_eq!(caret, 3);

        // 2. Pluggable StaticPinyinDict (QWERTY & T9 exact + prefix + paging).
        let mut out = [""; 4];
        let (n, more) = DEFAULT_PINYIN_DICT.query("she", false, 0, &mut out);
        assert_eq!(n, 4);
        assert!(more);
        assert_eq!(out[0], "设");
        assert_eq!(out[1], "设备");
        let (n2, _) = DEFAULT_PINYIN_DICT.query("she", false, 4, &mut out);
        assert!(n2 >= 1);

        let (t9n, _) = DEFAULT_PINYIN_DICT.query("936", true, 0, &mut out);
        assert!(t9n >= 2);
        assert_eq!(out[0], "温");
        assert!(out[..t9n].contains(&"温度"));

        // 3. SoftKeyboard touch flow inside Engine: Pin("she")->"设备", T9("936")->"温度", 123->"25", En->"C".
        struct ImeTestModel {
            editor: FixedTextEditor<128>,
            ime: ImeState,
            font: Lf4Font<'static>,
            done: u16,
        }
        #[derive(Clone, Copy)]
        enum ImeTestMsg {
            Text(InputOwned),
            Kb(PointerEvent),
            Box(PointerEvent),
        }
        #[derive(Clone, Copy)]
        enum InputOwned {
            Compose(&'static str),
            Commit(&'static str),
            Cancel,
            Backspace,
            Left,
            Right,
        }
        struct ImeTestApp;
        impl App for ImeTestApp {
            type Model = ImeTestModel;
            type ViewState = ();
            type Msg = ImeTestMsg;

            fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
                match msg {
                    ImeTestMsg::Text(i) => {
                        let ti = match i {
                            InputOwned::Compose(s) => TextInput::Compose(s),
                            InputOwned::Commit(s) => TextInput::Commit(s),
                            InputOwned::Cancel => TextInput::Cancel,
                            InputOwned::Backspace => TextInput::Backspace,
                            InputOwned::Left => TextInput::Left,
                            InputOwned::Right => TextInput::Right,
                        };
                        if model.editor.apply(ti) {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                    ImeTestMsg::Kb(ev) => {
                        let r0 = model.ime.revision();
                        let e0 = model.editor.revision();
                        let ime_ev =
                            soft_keyboard_on_pointer(&mut model.ime, &DEFAULT_PINYIN_DICT, ev);
                        let done = matches!(ime_ev, ImeEvent::Done);
                        model.editor.apply_ime(ime_ev);
                        if done {
                            model.done += 1;
                        }
                        if model.ime.revision() != r0 || model.editor.revision() != e0 {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                    ImeTestMsg::Box(ev) => {
                        if text_box_on_pointer(&mut model.editor, ev, Some(&model.font)) {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                }
            }

            fn view(model: &Self::Model) -> impl Scene {
                let theme = Theme::DARK;
                layout(
                    Key(1),
                    Props::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .bg(theme.background)
                        .padding(EdgeInsets::all(6)),
                    move |ui| {
                        ui.column(
                            Key(2),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Fill(1))
                                .gap(6),
                            |col| {
                                TextBox::new(&model.editor, "Input...").show(
                                    col,
                                    Key(10),
                                    theme,
                                )?;
                                SoftKeyboard::new(&model.ime, 136).show(col, Key(20), theme)
                            },
                        )
                    },
                )
            }

            fn accepts_text(_model: &Self::Model, key: Key) -> bool {
                key == Key(10)
            }

            fn on_text(_model: &Self::Model, _: Key, input: TextInput<'_>) -> Option<Self::Msg> {
                Some(ImeTestMsg::Text(match input {
                    TextInput::Compose(_) => InputOwned::Compose(""),
                    TextInput::Commit(_) => InputOwned::Commit(""),
                    TextInput::Cancel => InputOwned::Cancel,
                    TextInput::Backspace => InputOwned::Backspace,
                    TextInput::Left => InputOwned::Left,
                    TextInput::Right => InputOwned::Right,
                }))
            }

            fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
                match key.0 {
                    10 => Some(ImeTestMsg::Box(ev)),
                    20 => Some(ImeTestMsg::Kb(ev)),
                    _ => None,
                }
            }

            fn paint_model(
                model: &Self::Model,
                key: Key,
                props: &StoredProps,
                canvas: &mut WidgetCanvas<'_>,
            ) -> Result<(), BuildError> {
                match key.0 {
                    10 => paint_text_box(&model.editor, props, canvas.state, canvas),
                    20 => paint_soft_keyboard(&model.ime, &DEFAULT_PINYIN_DICT, props, canvas),
                    _ => Ok(()),
                }
            }

            fn on_action(_model: &Self::Model, _event: UiAction) -> Option<Self::Msg> {
                None
            }
        }

        let font = Lf4Font::from_bytes(TEST_LF4).unwrap();
        let small = Lf4Font::from_bytes(TEST_SMALL12_LF4).unwrap();
        let screen_rect = Rect::new(0, 0, 320, 240);
        let mut storage = Storage::new();
        let mut engine = Engine::<ImeTestApp>::new_in_place_with_fonts(
            &mut storage,
            ImeTestModel {
                editor: FixedTextEditor::new(),
                ime: ImeState::new(InputMode::ZhPinyin),
                font,
                done: 0,
            },
            FontSet::new(font, small),
            screen_rect,
            InstantMs(0),
        )
        .unwrap();

        let mut mem = MemoryScreen::new(320, 240);
        let mut scratch = [0u16; 320 * 8];
        engine.present_sync(&mut mem, &mut scratch).unwrap();

        let mut ts = 10u64;
        let mut tap_lbl = |eng: &mut Engine<'_, '_, ImeTestApp>, lbl: &str| {
            let kb = eng.active_tree().node_by_key(Key(20)).unwrap().layout_rect;
            let kr = eng
                .model()
                .ime
                .key_rect(&DEFAULT_PINYIN_DICT, kb.size(), lbl)
                .unwrap_or_else(|| {
                    panic!("missing key '{lbl}' in mode {:?}", eng.model().ime.mode())
                });
            let pt = Point::new(kb.x + kr.x + kr.w as i32 / 2, kb.y + kr.y + kr.h as i32 / 2);
            eng.dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: pt,
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
            ts += 10;
            eng.dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: pt,
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
            ts += 10;
        };

        tap_lbl(&mut engine, "s");
        tap_lbl(&mut engine, "h");
        tap_lbl(&mut engine, "e");
        assert_eq!(engine.model().editor.preedit(), "she");
        tap_lbl(&mut engine, "设备");
        assert_eq!(engine.model().editor.text(), "设备");

        tap_lbl(&mut engine, "T9");
        tap_lbl(&mut engine, "9 WXYZ");
        tap_lbl(&mut engine, "3 DEF");
        tap_lbl(&mut engine, "6 MNO");
        tap_lbl(&mut engine, "温度");
        assert_eq!(engine.model().editor.text(), "设备温度");

        tap_lbl(&mut engine, "123");
        tap_lbl(&mut engine, "2");
        tap_lbl(&mut engine, "5");
        assert_eq!(engine.model().editor.text(), "设备温度25");

        tap_lbl(&mut engine, "Pin");
        tap_lbl(&mut engine, "En");
        tap_lbl(&mut engine, "Cap");
        tap_lbl(&mut engine, "C");
        tap_lbl(&mut engine, "OK");
        assert_eq!(engine.model().editor.text(), "设备温度25C");
        assert_eq!(engine.model().done, 1);

        engine.present_sync(&mut mem, &mut scratch).unwrap();
    }

    #[test]
    fn ime_dict_covers_all_mandarin_syllables_two_letter_prefixes_and_continuous_input() {
        extern crate alloc;
        use crate::pinyin_dict::{DEFAULT_PHRASES, DEFAULT_SYLLABLES};
        use alloc::collections::BTreeSet;
        use alloc::vec::Vec;

        assert!(DEFAULT_SYLLABLES.len() >= 409);

        // Every syllable must yield >= 1 exact match.
        let mut syl_chars = BTreeSet::new();
        for entry in DEFAULT_SYLLABLES {
            let (syl, chars) = entry.pair();
            let mut out = [""; 4];
            let (n, _, consumed) = DEFAULT_PINYIN_DICT.query_with_prefix(syl, false, 0, &mut out);
            assert!(n >= 1, "syllable '{syl}' returned 0 candidates");
            assert_eq!(consumed, syl.len());
            for ch in chars.chars() {
                syl_chars.insert(ch);
            }

            // Every 2-letter prefix of every syllable must yield >= 1 candidate.
            if syl.len() >= 2 {
                let p2 = &syl[..2];
                let (pn, _) = DEFAULT_PINYIN_DICT.query(p2, false, 0, &mut out);
                assert!(
                    pn >= 1,
                    "2-letter prefix '{p2}' (from '{syl}') returned 0 candidates"
                );
            }
        }

        // Verify common 2-letter queries explicitly.
        for q in [
            "ni", "wo", "ha", "de", "bu", "ma", "ce", "be", "ge", "ke", "he", "le", "fa", "ba",
            "bi", "pi", "po", "zi", "si", "zh", "ch", "sh", "lv", "nv",
        ] {
            let mut out = [""; 4];
            let (n, _) = DEFAULT_PINYIN_DICT.query(q, false, 0, &mut out);
            assert!(n >= 1, "query '{q}' returned 0 candidates");
        }

        let mut out = [""; 4];
        let (n, _) = DEFAULT_PINYIN_DICT.query("ni", false, 0, &mut out);
        assert!(out[..n].contains(&"你"));
        assert!(out[..n].contains(&"你好"));

        let (n, _) = DEFAULT_PINYIN_DICT.query("she", false, 0, &mut out);
        assert!(out[..n].contains(&"设"));
        assert!(out[..n].contains(&"设备"));

        // Every phrase char must exist in DEFAULT_SYLLABLES and fit within InlineText (<= 12 bytes).
        for entry in DEFAULT_PHRASES {
            let (py, phrase) = entry.pair();
            assert!(
                phrase.len() <= 12,
                "phrase '{phrase}' ({py}) exceeds 12 UTF-8 bytes"
            );
            for ch in phrase.chars() {
                assert!(
                    syl_chars.contains(&ch),
                    "phrase '{phrase}' ({py}) char '{ch}' missing from DEFAULT_SYLLABLES"
                );
            }
        }

        // Phrase initials (简拼).
        for (q, expected) in [
            ("nh", "你好"),
            ("sb", "设备"),
            ("zg", "中国"),
            ("wd", "温度"),
        ] {
            let mut out = [""; 4];
            let (n, _) = DEFAULT_PINYIN_DICT.query(q, false, 0, &mut out);
            assert!(
                out[..n].contains(&expected),
                "initials query '{q}' did not contain '{expected}', got {:?}",
                &out[..n]
            );
        }

        // Continuous multi-syllable splitting ("nishi" -> "你" + "shi" -> "你是").
        let (cn, _, consumed) = DEFAULT_PINYIN_DICT.query_with_prefix("nishi", false, 0, &mut out);
        assert_eq!(consumed, 2);
        assert!(cn >= 1);
        assert_eq!(out[0], "你");

        let mut ime = ImeState::new(InputMode::ZhPinyin);
        let mut editor = FixedTextEditor::<64>::new();
        for letter in ["n", "i", "s", "h", "i"] {
            let ev = ime.press_char(letter);
            editor.apply_ime(ev);
        }
        assert_eq!(editor.preedit(), "nishi");
        let ev1 = ime.select_candidate(0, &DEFAULT_PINYIN_DICT);
        assert_eq!(
            ev1,
            ImeEvent::CommitCompose {
                commit: "你",
                compose: "shi",
            }
        );
        editor.apply_ime(ev1);
        assert_eq!(editor.text(), "你");
        assert_eq!(editor.preedit(), "shi");

        let ev2 = ime.select_candidate(0, &DEFAULT_PINYIN_DICT);
        assert_eq!(ev2, ImeEvent::Text(TextInput::Commit("是")));
        editor.apply_ime(ev2);
        assert_eq!(editor.text(), "你是");
        assert_eq!(editor.preedit(), "");

        // Pagination past 16 candidates must produce zero duplicates.
        for q in ["s", "y", "shi"] {
            let mut seen = BTreeSet::new();
            let mut all = Vec::new();
            let mut offset = 0usize;
            loop {
                let mut page = [""; 4];
                let (n, more) = DEFAULT_PINYIN_DICT.query(q, false, offset, &mut page);
                for &cand in &page[..n] {
                    assert!(
                        seen.insert(cand),
                        "duplicate candidate '{cand}' in pagination for query '{q}' at offset {offset}"
                    );
                    all.push(cand);
                }
                if !more {
                    break;
                }
                offset += 4;
            }
            assert!(
                all.len() > 16 || q == "shi",
                "expected deep pagination for '{q}'"
            );
        }
    }

    #[test]
    fn ascii_ime_dict_skips_cjk_tabs_and_types_ascii() {
        assert!(!AsciiImeDict::SUPPORTS_CJK);
        let kb_size = Size::new(220, 120);
        let mut ime = ImeState::new(InputMode::ZhPinyin);
        let mut editor = FixedTextEditor::<16>::new();

        assert!(ime.key_rect(&AsciiImeDict, kb_size, "Pin").is_none());
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "T9").is_none());
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "En").is_some());
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "123").is_some());
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "Sym").is_some());

        let tap = |ime: &mut ImeState, editor: &mut FixedTextEditor<16>, lbl: &str| {
            let kr = ime
                .key_rect(&AsciiImeDict, kb_size, lbl)
                .unwrap_or_else(|| panic!("missing key '{lbl}' in mode {:?}", ime.mode()));
            let pt = Point::new(kr.x + kr.w as i32 / 2, kr.y + kr.h as i32 / 2);
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                let evt = soft_keyboard_on_pointer(
                    ime,
                    &AsciiImeDict,
                    PointerEvent::new(phase, pt, Point::new(0, 0), kb_size),
                );
                editor.apply_ime(evt);
            }
        };

        tap(&mut ime, &mut editor, "a");
        tap(&mut ime, &mut editor, "ABC");
        assert_eq!(ime.mode(), InputMode::EnUpper);
        tap(&mut ime, &mut editor, "Q");
        assert_eq!(ime.mode(), InputMode::EnLower);
        tap(&mut ime, &mut editor, "123");
        assert_eq!(ime.mode(), InputMode::Numeric);
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "Pin").is_none());
        tap(&mut ime, &mut editor, "7");
        tap(&mut ime, &mut editor, "Sym");
        assert_eq!(ime.mode(), InputMode::Symbols);
        assert!(ime.key_rect(&AsciiImeDict, kb_size, "Pin").is_none());
        tap(&mut ime, &mut editor, "!");
        assert_eq!(editor.text(), "aQ7!");
    }

    #[test]
    fn all_preset_color_schemes_meet_readability_contrast() {
        for preset in ThemePreset::ALL {
            for dark in [false, true] {
                let t = Theme::preset(preset, dark);
                let c = t.colors;
                let text_on_bg = contrast_ratio_x10(c.text, c.background);
                let text_on_surf = contrast_ratio_x10(c.text, c.surface);
                let text_on_alt = contrast_ratio_x10(c.text, c.surface_alt);
                let muted_on_bg = contrast_ratio_x10(c.text_muted, c.background);
                let muted_on_surf = contrast_ratio_x10(c.text_muted, c.surface);
                let on_accent = contrast_ratio_x10(c.on_accent, c.accent);
                let on_danger = contrast_ratio_x10(c.on_danger, c.danger);
                assert!(
                    text_on_bg >= 45 && text_on_surf >= 45 && text_on_alt >= 45,
                    "{preset:?} dark={dark} primary text contrast too low: {text_on_bg}/{text_on_surf}/{text_on_alt}"
                );
                assert!(
                    muted_on_bg >= 30 && muted_on_surf >= 30,
                    "{preset:?} dark={dark} muted contrast too low: {muted_on_bg}/{muted_on_surf}"
                );
                assert!(
                    on_accent >= 30 && on_danger >= 30,
                    "{preset:?} dark={dark} button ink contrast too low: {on_accent}/{on_danger}"
                );
            }
        }
    }

    #[test]
    fn granular_effects_capabilities_toggle_and_clamp_independently() {
        let flat = Theme::DARK.with_effect_tier(EffectTier::Flat);
        assert_eq!(flat.elevation(Elevation::Floating), SurfaceStyle::FLAT);

        // Disable only shadows while keeping press depth & glass tint.
        let no_shadow = Theme::DARK
            .with_shadows(false)
            .with_glass_blur(false)
            .with_glass_tint(None, 8);
        assert_eq!(no_shadow.elevation(Elevation::Raised).shadow, None);

        // Cap shadow blur and scale shadow opacity independently.
        let capped = Theme::DARK.with_effects(
            EffectsConfig::GLASS
                .with_max_shadow_blur(3)
                .with_shadow_opacity_scale(8),
        );
        let sh = capped.elevation(Elevation::Floating).shadow.unwrap();
        assert_eq!(sh.blur, 3);
        assert!(
            sh.opacity
                < Theme::DARK
                    .elevation(Elevation::Floating)
                    .shadow
                    .unwrap()
                    .opacity
        );

        // Glass blur vs glass tint fallback resolution works independently of Cargo features.
        let tint_only = Theme::DARK.with_glass_blur(false).with_glass_tint(None, 9);
        let res = tint_only.resolve_surface(SurfaceSpec::GLASS, tint_only.card());
        assert_eq!(
            res.effect.press_depth.duration_ms(),
            tint_only.motion.press_depth_ms
        );

        let no_press = Theme::DARK.with_press_depth(false);
        assert!(
            !no_press
                .elevation(Elevation::Raised)
                .press_depth
                .is_enabled()
        );
    }

    #[test]
    fn legacy_theme_with_and_field_defaults_remain_compatible() {
        assert_eq!(Theme::DARK.control_height(), 32);
        assert_eq!(Theme::DARK.spacing(), 6);
        assert_eq!(Theme::DARK.radius(), 8);
        assert_eq!(Theme::LIGHT.control_height(), 32);

        let custom = Theme::DARK.with(Style {
            control_height: Some(38),
            spacing: Some(10),
            radius: Some(4),
            accent: Some(rgb8(255, 0, 128)),
            ..Style::default()
        });
        assert_eq!(custom.control_height(), 38);
        assert_eq!(custom.density.control_height, 38);
        assert_eq!(custom.spacing(), 10);
        assert_eq!(custom.density.spacing, 10);
        assert_eq!(custom.radius(), 4);
        assert_eq!(custom.shape.radius_md, 4);
        assert_eq!(custom.accent, rgb8(255, 0, 128));
        assert_eq!(custom.colors.accent, rgb8(255, 0, 128));
    }

    #[test]
    fn compositor_and_variant_buttons_honor_individual_gates() {
        let mut draft = liuli::core::view::DraftTree::new();
        let mut pools = liuli::core::node::ScenePools::new();
        let no_3d_no_opacity = Theme::DARK.with_effects(
            EffectsConfig::GLASS
                .with_projection_3d(false)
                .with_group_opacity(false)
                .with_glass_blur(false)
                .with_glass_tint(false),
        );
        let resolved = no_3d_no_opacity.resolve_surface(
            SurfaceSpec::GLASS.with_compositor(Compositor::isolated(6, Projection(32))),
            no_3d_no_opacity.card(),
        );
        // Glass degraded cleanly to elevated solid card and blocked 3D/opacity when gated off.
        assert!(resolved.props.bg.is_some());
        if let Some(layer) = resolved.effect.layer() {
            assert_eq!(layer.opacity, 15);
            assert_eq!(layer.projection, Projection(0));
            assert_eq!(layer.backdrop_radius, 0);
            assert_eq!(layer.tint_alpha, 0);
        }

        let theme = Theme::DARK
            .with_rounded_focus(true)
            .with_motion(Motion::SNAPPY);
        let mut vb = ViewBuilder::new(&mut draft, &mut pools);
        vb.root(Key(1), Props::new(), |root| {
            let mut ui = ThemedUi::new(root, theme);
            ui.card(Key(2), SurfaceSpec::RAISED, |card| {
                card.button(Key(3), "Save", IconKind::Check, ButtonVariant::Primary)?;
                card.button(Key(4), "Delete", IconKind::Warning, ButtonVariant::Danger)?;
                card.button(Key(5), "Info", IconKind::Sliders, ButtonVariant::Outline)
            })
        })
        .unwrap();
        vb.finish().unwrap();
        assert!(draft.nodes[2].props.focus_ring().rounded);
        assert_eq!(draft.nodes[4].props.bg(), None);
        assert_eq!(draft.nodes[4].props.fg, theme.accent);
    }

    #[test]
    fn mature_widgets_builders_states_and_canvas_render_into_band() {
        let props = NodeProps::new()
            .width(Length::Px(120))
            .height(Length::Px(40))
            .fg(Theme::DARK.text)
            .accent(Theme::DARK.accent)
            .checked(true)
            .focusable(true)
            .clickable(true);
        assert_eq!(props.width, Length::Px(120));
        assert!(props.checked && props.focusable && props.clickable);

        let mut dd = DropdownState::new(0);
        let (ch, picked) = dd.on_action(
            UiAction {
                key: Key(10),
                kind: ActionKind::Activate,
            },
            Key(10),
            Key(11),
            100,
            3,
        );
        assert_eq!(ch, Change::View);
        assert_eq!(picked, None);
        assert!(dd.open);
        let (ch, picked) = dd.on_action(
            UiAction {
                key: Key(102),
                kind: ActionKind::Activate,
            },
            Key(10),
            Key(11),
            100,
            3,
        );
        assert_eq!(ch, Change::View);
        assert_eq!(picked, Some(2));
        assert!(!dd.open && dd.selected == 2);

        let mut roller = RollerState::new(&["A", "B", "C", "D"], 0, true);
        assert!(roller.handle_action(ActionKind::Adjust(-1)));
        assert_eq!(roller.selected, 3);

        let mut ml = MultiLineState::<64>::from_text("abc\ndefg");
        assert_eq!(ml.line_count(), 2);
        assert_eq!(ml.cursor_line_col(), (1, 4));
        assert!(ml.apply_nav(NavDir::Up));
        assert_eq!(ml.cursor_line_col(), (0, 3));
        assert!(ml.apply_text(TextInput::Commit("!")));
        assert_eq!(ml.text(), "abc!\ndefg");

        let mut trans = PageTransition::new();
        trans.start(TransitionKind::SlideLeft, InstantMs(100), 200);
        assert!(trans.is_active(InstantMs(150)));
        assert!(trans.offset_for(Size::new(320, 240), InstantMs(150)).0 > 0);
        assert_eq!(
            trans.offset_for(Size::new(320, 240), InstantMs(300)),
            (0, 0)
        );

        // Build full widget tree using ThemedUi wrappers + custom paint and rasterize a band!
        let mut draft = liuli::core::view::DraftTree::new();
        let mut tree = liuli::core::node::RetainedTree::new();
        let mut vb = ViewBuilder::new(&mut draft, &mut tree.pools);
        vb.root(Key(1), Props::new().bg(Theme::DARK.background), |root| {
            let mut ui = ThemedUi::new(root, Theme::DARK);
            ui.checkbox(Key(2), Checkbox::new("Enable", true))?;
            ui.radio(Key(3), TextRef::Static("Mode A"), true)?;
            ui.roller(
                Key(4),
                Length::Px(120),
                60,
                RollerState::new(&["One", "Two", "Three"], roller.selected, roller.wrap),
            )?;
            ui.gauge(Key(5), Gauge::new(65).ticks(5).diameter(72).label("65%"))?;
            ui.spinner(Key(6), 32, InstantMs(250))?;
            ui.rich_text(Key(7), RichText::new(Length::Px(120)).height(32))?;
            ui.multi_line_editor(Key(8), Length::Px(140), 48, &ml)?;
            ui.data_table(
                200,
                &[
                    TableColumn::new("Col A", Length::Px(60), TextAlign::Start),
                    TableColumn::new("Col B", Length::Px(60), TextAlign::End),
                ],
                &[&["10", "20"], &["30", "40"]],
                Some(1),
                24,
            )?;
            ui.dropdown(
                [Key(500), Key(501), Key(502)],
                510,
                Dropdown::new(
                    &["Alpha", "Beta"],
                    DropdownState {
                        open: true,
                        selected: 1,
                    },
                ),
            )?;
            ui.custom(
                Key(400),
                NodeProps::new()
                    .size(Length::Px(120), Length::Px(60))
                    .bg(Theme::DARK.surface),
            )?;
            ui.custom(
                Key(401),
                NodeProps::new()
                    .size(Length::Px(120), Length::Px(60))
                    .bg(Theme::DARK.surface),
            )
        })
        .unwrap();
        vb.finish().unwrap();

        let prev = liuli::core::node::RetainedTree::new();
        let mut anims = liuli::core::time::AnimPool::new();
        let mut dmg = DamageSet::new();
        let screen = Rect::new(0, 0, 320, 480);
        let lf4 = TEST_LF4;
        let fonts = liuli::text::FontSet::single(liuli::text::Lf4Font::from_bytes(lf4).unwrap());
        liuli::core::reconcile::reconcile_into(
            &draft,
            &prev,
            &mut tree,
            screen,
            &fonts,
            &mut anims,
            None,
            None,
            InstantMs(250),
            &mut dmg,
        )
        .unwrap();

        let mut cmds = liuli::core::paint::CommandList::new();
        let series = [
            ChartSeries {
                name: "S1",
                color: Theme::DARK.accent,
                values: &[10, 40, 25, 60],
            },
            ChartSeries {
                name: "S2",
                color: Theme::DARK.focus,
                values: &[20, 30, 50, 40],
            },
        ];
        let spans = [
            TextSpan::new("Hello "),
            TextSpan::new("World")
                .with_color(Theme::DARK.accent)
                .with_underline(true),
        ];
        liuli::core::paint::emit_commands_with(
            &tree,
            &anims,
            liuli::core::paint::PaintFocusInfo {
                focused_slot: None,
                ring_visible: false,
                editing: false,
                ..Default::default()
            },
            screen,
            &mut cmds,
            |key, stored, canvas| {
                let ps = PaintState {
                    checked: stored.checked(),
                    focused: key == Key(8),
                    enabled: true,
                    anim_progress: canvas.state.anim_progress,
                    ..PaintState::default()
                };
                match key.0 {
                    2 => paint_checkbox(stored, ps, canvas),
                    3 => paint_radio(stored, ps, canvas),
                    4 => paint_roller(
                        RollerState::new(&["One", "Two", "Three"], roller.selected, roller.wrap),
                        stored,
                        ps,
                        canvas,
                    ),
                    5 => paint_gauge(
                        Gauge::new(65).ticks(5).diameter(72).label("65%"),
                        stored,
                        canvas,
                    ),
                    6 => paint_spinner(InstantMs(250), stored, canvas),
                    7 => paint_rich_text(&spans, stored, canvas),
                    8 => paint_multi_line_editor(&ml, stored, ps, canvas),
                    400 => paint_bar_chart(&series, 0, 80, stored, canvas),
                    401 => paint_multi_line_chart(&series, 0, 80, stored, canvas),
                    _ => Ok(()),
                }
            },
        )
        .unwrap();

        let mut band = [0u16; 320 * 120];
        let mut target =
            liuli::render::BandTarget::new::<()>(&mut band, Rect::new(0, 0, 320, 120)).unwrap();
        let replayed =
            liuli::render::render_band(&mut target, &cmds, &SliceSceneResources::EMPTY, &fonts);
        assert!(replayed > 0);
        let bg_raw = rgb565_to_u16(Theme::DARK.background);
        assert!(band.iter().any(|&px| px != bg_raw));
    }

    #[test]
    fn spinner_sweep_is_continuous_and_fade_alpha_never_blanks() {
        let mut prev = data::spinner_sweep_deg(InstantMs(0));
        assert!((60..=240).contains(&prev));
        for ms in (16..=4000u64).step_by(16) {
            let cur = data::spinner_sweep_deg(InstantMs(ms));
            assert!((60..=240).contains(&cur), "out of range at {ms}ms: {cur}");
            assert!(
                (cur - prev).abs() <= 4,
                "discontinuous jump at {ms}ms: {prev} -> {cur}"
            );
            prev = cur;
        }

        let mut trans = PageTransition::new();
        trans.start(TransitionKind::Fade, InstantMs(100), 260);
        assert_eq!(trans.kind(), TransitionKind::Fade);
        let a0 = trans.alpha_for(InstantMs(100));
        assert!(a0 >= 3, "fade should stay visible on frame 0, got {a0}");
        let mut last_a = a0;
        for ms in (116..=360u64).step_by(16) {
            let a = trans.alpha_for(InstantMs(ms));
            assert!(a >= last_a, "alpha regressed at {ms}ms: {last_a} -> {a}");
            last_a = a;
        }
        assert_eq!(trans.alpha_for(InstantMs(360)), 15);
        assert_eq!(trans.alpha_for(InstantMs(500)), 15);

        let mut ml = MultiLineState::<64>::from_text("abc\ndefg");
        let r0 = ml.revision();
        assert!(ml.move_horizontal(false));
        let r1 = ml.revision();
        assert_ne!(r1, r0);
        assert!(ml.move_vertical(false));
        let r2 = ml.revision();
        assert_ne!(r2, r1);
    }

    #[test]
    fn animated_series_and_value_widgets_interpolate_smoothly() {
        let curve = Curve::Builtin(Easing::Linear);
        let mut s = AnimatedSeries::new([0, 100, 50]);
        assert_eq!(s.values(), &[0, 100, 50]);
        let r0 = s.revision();
        s.push_sample(80, 200, curve, InstantMs(0));
        assert!(s.advance(InstantMs(100)));
        assert_eq!(s.values(), &[50, 75, 65]);
        assert!(s.revision() > r0);

        // Mid-flight retarget starts from current interpolated values.
        s.set_last(0, 100, curve, InstantMs(100));
        assert!(s.advance(InstantMs(150)));
        assert_eq!(s.values()[2], 33);
        assert!(s.advance(InstantMs(200)));
        assert_eq!(s.values(), &[100, 50, 0]);
        assert_eq!(s.next_wakeup(InstantMs(200)), NextWakeup::OnEvent);

        // Zero duration snaps immediately.
        s.set_last(90, 0, curve, InstantMs(210));
        assert_eq!(s.values()[2], 90);
        assert_eq!(s.next_wakeup(InstantMs(210)), NextWakeup::OnEvent);

        // Gauge, arc Slider, TickedSlider, and Roller attach MotionState::Value and animate smoothly via Engine.
        #[derive(Clone, Copy)]
        struct ValueAnimModel {
            val: i16,
            sel: usize,
        }
        struct ValueAnimApp;
        impl App for ValueAnimApp {
            type Model = ValueAnimModel;
            type ViewState = ();
            type Msg = ();
            fn on_action(_: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
                (ev.key == Key(9) && ev.kind == ActionKind::Activate).then_some(())
            }
            fn update(m: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
                m.val = 90;
                m.sel = 3;
                Change::View
            }
            fn view(m: &Self::Model) -> impl Scene {
                let v = m.val;
                let sel = m.sel;
                layout(
                    Key(1),
                    Props::new()
                        .bg(Theme::DARK.background)
                        .size(Length::Fill(1), Length::Fill(1)),
                    move |root| {
                        root.column(
                            Key(10),
                            Props::new().size(Length::Fill(1), Length::Fill(1)),
                            |col| {
                                col.button(
                                    Key(9),
                                    Theme::DARK.primary_button().text(TextRef::Static("Go")),
                                )?;
                                Gauge::new(v).ticks(5).diameter(60).label("L").show(
                                    col,
                                    Key(2),
                                    Theme::DARK,
                                )?;
                                col.leaf(
                                    Key(3),
                                    NodeKind::Slider,
                                    SliderTrack::ARC.apply(
                                        Theme::DARK
                                            .slider(v)
                                            .range(0, 100, 5)
                                            .size(Length::Px(60), Length::Px(60))
                                            .text(TextRef::Static("K")),
                                    ),
                                )?;
                                col.leaf(
                                    Key(4),
                                    NodeKind::Slider,
                                    NodeProps {
                                        paint_mode: PaintMode::Override,
                                        ..Theme::DARK.slider(v)
                                    },
                                )?;
                                roller(
                                    col,
                                    Key(5),
                                    Length::Px(100),
                                    90,
                                    RollerState::new(&["A", "B", "C", "D"], sel, true),
                                    Theme::DARK,
                                )
                            },
                        )
                    },
                )
            }
            fn paint_model(
                m: &Self::Model,
                key: Key,
                props: &StoredProps,
                canvas: &mut WidgetCanvas<'_>,
            ) -> Result<(), BuildError> {
                match key.0 {
                    2 => paint_gauge(
                        Gauge::new(m.val).ticks(5).diameter(60).label("L"),
                        props,
                        canvas,
                    ),
                    5 => paint_roller(
                        RollerState::new(&["A", "B", "C", "D"], m.sel, true),
                        props,
                        canvas.state,
                        canvas,
                    ),
                    _ => Ok(()),
                }
            }
            fn paint_override(
                _: &Self::Model,
                key: Key,
                _: NodeKind,
                props: &StoredProps,
                state: PaintState,
                canvas: &mut WidgetCanvas<'_>,
            ) -> Result<PaintOverride, BuildError> {
                if key == Key(3) {
                    paint_arc_slider(props, state, canvas)?;
                    return Ok(PaintOverride::Handled);
                }
                if key == Key(4) {
                    return paint_ticked_slider(props, state, 5, canvas);
                }
                Ok(PaintOverride::Default)
            }
        }

        let font = Lf4Font::from_bytes(TEST_LF4).unwrap();
        let screen_rect = Rect::new(0, 0, 140, 320);
        let mut storage = Storage::new();
        let mut engine = Engine::<ValueAnimApp>::new_in_place(
            &mut storage,
            ValueAnimModel { val: 10, sel: 0 },
            font,
            screen_rect,
            InstantMs(0),
        )
        .unwrap();
        for key in [Key(2), Key(3), Key(4), Key(5)] {
            assert!(
                engine
                    .active_tree()
                    .node_by_key(key)
                    .unwrap()
                    .props
                    .has_state_motion()
            );
        }
        let mut mem0 = MemoryScreen::new(140, 320);
        let mut mem_mid = MemoryScreen::new(140, 320);
        let mut mem_end = MemoryScreen::new(140, 320);
        let mut scratch = [0u16; 140 * 8];
        engine.present_sync(&mut mem0, &mut scratch).unwrap();
        let btn = engine
            .active_tree()
            .node_by_key(Key(9))
            .unwrap()
            .layout_rect;
        let click = Point::new(btn.x + 10, btn.y + 10);
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: click,
                },
                InstantMs(16),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: click,
                },
                InstantMs(32),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().val, 90);
        engine.tick(InstantMs(96)).unwrap();
        engine.present_sync(&mut mem_mid, &mut scratch).unwrap();
        engine.tick(InstantMs(260)).unwrap();
        engine.present_sync(&mut mem_end, &mut scratch).unwrap();
        assert_ne!(mem0.words(), mem_mid.words());
        assert_ne!(mem_mid.words(), mem_end.words());
    }

    #[test]
    fn confirm_dialog_with_presence_animates_exit_and_unblocks_background_while_closing() {
        struct ConfirmPresenceModel {
            bg_hits: u32,
            confirmed: u32,
            presence: OverlayPresence,
        }
        enum Msg {
            Open,
            BgClick,
            Confirm,
            Cancel,
        }
        struct ConfirmPresenceApp;
        impl App for ConfirmPresenceApp {
            type Model = ConfirmPresenceModel;
            type ViewState = ();
            type Msg = Msg;

            fn on_action(_: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
                match (ev.key.0, ev.kind) {
                    (2, ActionKind::Activate) => Some(Msg::Open),
                    (3, ActionKind::Activate) => Some(Msg::BgClick),
                    (12, ActionKind::Activate) => Some(Msg::Confirm),
                    (13, ActionKind::Activate) | (_, ActionKind::Dismiss) => Some(Msg::Cancel),
                    _ => None,
                }
            }

            fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
                match msg {
                    Msg::Open => {
                        m.presence.set_open(true, now);
                        Change::View
                    }
                    Msg::BgClick => {
                        m.bg_hits += 1;
                        Change::View
                    }
                    Msg::Confirm => {
                        m.confirmed += 1;
                        m.presence.set_open(false, now);
                        Change::View
                    }
                    Msg::Cancel => {
                        m.presence.set_open(false, now);
                        Change::View
                    }
                }
            }

            fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
                bind(Key(11), &mut m.presence);
            }

            fn view(m: &Self::Model) -> impl Scene {
                layout(
                    Key(1),
                    Props::new()
                        .bg(Theme::DARK.background)
                        .size(Length::Fill(1), Length::Fill(1))
                        .padding(EdgeInsets::all(12)),
                    move |root| {
                        root.column(
                            Key(5),
                            Props::new().size(Length::Fill(1), Length::Content).gap(8),
                            |col| {
                                col.button(
                                    Key(2),
                                    Theme::DARK.primary_button().text(TextRef::Static("Open")),
                                )?;
                                col.button(
                                    Key(3),
                                    Theme::DARK.secondary_button().text(TextRef::Static("BG")),
                                )
                            },
                        )?;
                        if root.optional(m.presence.is_mounted()) {
                            Dialog::confirm("Yes", "No").presence(&m.presence).show(
                                root,
                                DialogKeys::new([Key(10), Key(11), Key(12), Key(13)]),
                                Theme::DARK,
                            )?;
                        }
                        Ok(())
                    },
                )
            }
        }

        let font = Lf4Font::from_bytes(TEST_LF4).unwrap();
        let mut storage = Storage::new();
        let mut engine = Engine::<ConfirmPresenceApp>::new_in_place(
            &mut storage,
            ConfirmPresenceModel {
                bg_hits: 0,
                confirmed: 0,
                presence: OverlayPresence::IDLE,
            },
            font,
            Rect::new(0, 0, 320, 240),
            InstantMs(0),
        )
        .unwrap();

        let click_rect = |r: Rect| Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
        let open_pt = click_rect(
            engine
                .active_tree()
                .node_by_key(Key(2))
                .unwrap()
                .layout_rect,
        );
        let bg_pt = click_rect(
            engine
                .active_tree()
                .node_by_key(Key(3))
                .unwrap()
                .layout_rect,
        );

        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: open_pt,
                },
                InstantMs(10),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: open_pt,
                },
                InstantMs(20),
                false,
            )
            .unwrap();
        assert!(engine.model().presence.is_open());
        engine.try_advance(InstantMs(68), false).unwrap();
        let mid_open_w = engine
            .active_tree()
            .node_by_key(Key(11))
            .unwrap()
            .layout_rect
            .w;
        assert!(
            mid_open_w < 204,
            "expected mid-enter width < 204, got {mid_open_w}"
        );

        engine.try_advance(InstantMs(220), false).unwrap();
        let full_w = engine
            .active_tree()
            .node_by_key(Key(11))
            .unwrap()
            .layout_rect
            .w;
        let full_alpha = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .props
            .overlay_alpha;
        assert_eq!(full_w, 204);
        assert_eq!(
            dialog_panel_layout(
                320,
                &Theme::DARK.with_typography(crate::tokens::Typography {
                    body: FontId::Display28,
                    ..crate::tokens::Typography::STANDARD
                })
            )
            .1,
            296
        );
        assert!(full_alpha > 0);

        let no_pt = click_rect(
            engine
                .active_tree()
                .node_by_key(Key(13))
                .unwrap()
                .layout_rect,
        );
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: no_pt,
                },
                InstantMs(230),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: no_pt,
                },
                InstantMs(240),
                false,
            )
            .unwrap();
        assert!(engine.model().presence.is_closing());

        engine.try_advance(InstantMs(272), false).unwrap();
        let closing_panel = engine.active_tree().node_by_key(Key(11)).unwrap();
        let closing_scrim = engine.active_tree().node_by_key(Key(10)).unwrap();
        assert!(closing_panel.layout_rect.w > 0 && closing_panel.layout_rect.w < full_w);
        assert!(closing_scrim.props.overlay_alpha < full_alpha);
        assert_eq!(engine.active_tree().trapping_overlay_count(), 0);
        assert_eq!(
            closing_scrim.props.overlay_policy(),
            OverlayPolicy::Modeless
        );

        // Background controls remain interactive while the dialog finishes fading/shrinking out.
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(2),
                    pos: bg_pt,
                },
                InstantMs(280),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(2),
                    pos: bg_pt,
                },
                InstantMs(290),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().bg_hits, 1);

        engine.try_advance(InstantMs(420), false).unwrap();
        assert!(!engine.model().presence.is_mounted());
        assert!(engine.active_tree().node_by_key(Key(10)).is_none());
    }

    #[test]
    fn static_pinyin_dict_query_with_prefix_handles_multibyte_utf8_safely() {
        let mut out = [""; 4];
        assert_eq!(
            DEFAULT_PINYIN_DICT.query_with_prefix("中文", false, 0, &mut out),
            (0, false, "中文".len())
        );
        let (n, _more, matched) =
            DEFAULT_PINYIN_DICT.query_with_prefix("nihao中文", false, 0, &mut out);
        assert!(n > 0 && matched <= "nihao".len());
    }
}
