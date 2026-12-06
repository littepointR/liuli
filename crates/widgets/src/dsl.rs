//! Control names for `page!`. Import these alongside `liuli::prelude::*`.
//! Each name re-exports its builder and its compile-time property declaration.
#[cfg(feature = "widget-behaviors")]
pub use crate::slider_readout as SliderReadout;
pub use crate::{
    accordion_header as AccordionHeader, badge_button as BadgeButton, banner as Banner,
    calendar as Calendar, checkbox as Checkbox, color_temp_slider as ColorTempSlider,
    data_table as DataTable, date_picker as DatePicker, dialog_component as Dialog,
    dialog_with_presence as DialogWithPresence, dropdown as Dropdown,
    duration_picker as DurationPicker, duration_picker_sized as DurationPickerSized,
    empty_state as EmptyState, form_row as FormRow, hex_input as HexInput,
    inputs::checkbox_enabled as CheckboxEnabled, ipv4_input as Ipv4Input,
    marquee_label as MarqueeLabel, meter as Meter, multi_line_editor as MultiLineEditor,
    number_editor as NumberEditor, pin_input as PinInput, pin_input_sized as PinInputSized,
    qr_code as QrCode, radio as Radio, range_slider as RangeSlider, rich_text as RichText,
    rich_text_with_input as RichTextWithInput, roller as Roller, selector as Selector,
    soft_keyboard as SoftKeyboard, soft_keyboard_measured as SoftKeyboardMeasured,
    soft_keyboard_nodes as SoftKeyboardNodes, softkey_bar as SoftkeyBar, spin_box as SpinBox,
    spinner as Spinner, tab_strip as TabStrip, tabs::tabs as Tabs, text_box as TextBox,
    text_box_with_focus as TextBoxWithFocus, ticked_slider as TickedSlider,
    time_picker as TimePicker, toast as Toast, tree_row as TreeRow, virtual_list as VirtualList,
    virtual_list_fill as VirtualListFill, virtual_list_with_policy as VirtualListWithPolicy,
    weekday_repeat as WeekdayRepeat, wizard_steps as WizardSteps,
    wizard_steps_row as WizardStepsRow,
};
#[cfg(feature = "interactive-overlays")]
pub use crate::{
    anchored_popover as AnchoredPopover, anchored_popover_with_policy as AnchoredPopoverWithPolicy,
    dropdown_with_presence as DropdownWithPresence, variable_virtual_list as VariableVirtualList,
    variable_virtual_list_fill as VariableVirtualListFill,
};
pub use liuli::core::part_style::Gauge;

use crate::{SurfaceSpec, Theme, ThemedUi, tokens::EffectsConfig};
use liuli::prelude::*;

/// Dial geometry and colors come from the control and theme unless overridden.
#[liuli::page_widget(name = Gauge)]
#[allow(clippy::too_many_arguments)]
pub fn page_gauge(
    ui: &mut Children<'_, '_>,
    key: Key,
    theme: impl core::borrow::Borrow<Theme>,
    spec: Option<crate::GaugeSpec<'static>>,
    value: Option<i16>,
    range: Option<core::ops::RangeInclusive<i16>>,
    dial: Option<&'static crate::GaugeDial>,
    diameter: Option<u16>,
    ticks: Option<u8>,
    label: Option<TextRef>,
    parts: Parts<Gauge>,
    transitions: Option<&'static liuli::core::view::Transitions>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let base = spec.unwrap_or_default();
    let (min, max) = range.map_or((base.min, base.max), |r| r.into_inner());
    let spec = crate::GaugeSpec {
        min,
        max,
        value: value.unwrap_or(base.value),
        dial: dial.unwrap_or(base.dial),
        diameter: diameter.unwrap_or(base.diameter),
        ticks: ticks.unwrap_or(base.ticks),
        label: label.unwrap_or(base.label),
    };
    let mut props = crate::data::gauge_props(spec, theme, parts)?;
    if let Some(transitions) = transitions {
        transitions.apply(NodeKind::Custom, &mut props, theme.transition_defaults());
    }
    ui.custom(key, props)
}

#[liuli::page_widget(ThemedUi, name = Card)]
pub fn card(
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    spec: SurfaceSpec,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.card(key, spec, content)
}

#[liuli::page_widget(ThemedUi, name = SurfaceColumn)]
pub fn surface_column(
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    spec: SurfaceSpec,
    base: NodeProps,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.surface_column(key, spec, base, content)
}

#[liuli::page_widget(ThemedUi, name = ThemeScope)]
pub fn theme_scope(
    ui: &mut ThemedUi<'_, '_, '_>,
    style: impl core::borrow::Borrow<Theme>,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.with_theme(style, content)
}

#[liuli::page_widget(ThemedUi, name = EffectsScope)]
pub fn effects_scope(
    ui: &mut ThemedUi<'_, '_, '_>,
    effects: EffectsConfig,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.with_effects(effects, content)
}

#[liuli::page_widget(ThemedUi, name = ToggleRow)]
pub fn toggle_row(
    ui: &mut ThemedUi<'_, '_, '_>,
    row_key: Key,
    label_key: Key,
    toggle_key: Key,
    label: TextRef,
    checked: impl crate::value::WidgetValue<bool>,
) -> Result<(), BuildError> {
    ui.toggle_row(row_key, label_key, toggle_key, label, checked)
}

#[liuli::page_widget(ThemedUi, name = DateField)]
pub fn date_field(
    ui: &mut ThemedUi<'_, '_, '_>,
    controller: &crate::date_field::DateField,
) -> Result<(), BuildError> {
    controller.field(ui)
}

#[liuli::page_widget(name = DateFieldOverlay)]
pub fn date_field_overlay(
    ui: &mut Children<'_, '_>,
    controller: &crate::date_field::DateField,
    theme: impl core::borrow::Borrow<Theme>,
    labels: &crate::date_field::DateFieldLabels<'_>,
    day_fields: impl FnMut(&mut Children<'_, '_>, Key) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    controller.overlay_with_day_fields(ui, *theme.borrow(), labels, day_fields)
}

#[liuli::page_widget(name = SelectableTable)]
pub fn selectable_table<C: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    table: &'static crate::SelectableTable,
    values: OutputValues<'_>,
    cols: &[crate::TableColumn],
    rows: &[&[C]],
    row_height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    table.show(ui, values, cols, rows, row_height, theme)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = NavigationDrawer)]
pub fn navigation_drawer(
    ui: &mut Children<'_, '_>,
    controller: &crate::overlays::NavigationDrawer,
    keys: [Key; 4],
    items: &[(Key, TextRef, IconKind)],
    viewport_width: u16,
    theme: impl core::borrow::Borrow<Theme>,
    content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    controller.view(ui, keys, items, viewport_width, theme, content)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = BottomSheet)]
pub fn bottom_sheet<const N: usize>(
    ui: &mut Children<'_, '_>,
    controller: &crate::overlays::BottomSheet<N>,
    keys: [Key; 3],
    theme: impl core::borrow::Borrow<Theme>,
    content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    controller.view_responsive(ui, keys, theme, content)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = RefreshIndicator)]
pub fn refresh_indicator(
    ui: &mut Children<'_, '_>,
    controller: &crate::scroll_ext::PullToRefresh,
    key: Key,
    label_key: Key,
    idle_text: TextRef,
    refreshing_text: TextRef,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    controller.indicator_view(ui, key, label_key, idle_text, refreshing_text, theme)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = CollapsingHeader)]
pub fn collapsing_header(
    ui: &mut Children<'_, '_>,
    controller: &crate::scroll_ext::CollapsingHeader,
    key: Key,
    props: NodeProps,
    content: impl FnOnce(&mut Children<'_, '_>, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    controller.view(ui, key, props, content)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = SwipeDismiss)]
pub fn swipe_dismiss(
    ui: &mut Children<'_, '_>,
    controller: &crate::physics::SwipeDismiss,
    key: Key,
    props: NodeProps,
    content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    controller.view(ui, key, props, content)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = OverscrollGlow)]
pub fn overscroll_glow(
    ui: &mut Children<'_, '_>,
    controller: &crate::scroll_ext::OverscrollGlow,
    key: Key,
    width: Length,
    height: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    controller.view(ui, key, width, height, theme)
}

#[liuli::page_widget(name = TabsPanel)]
pub fn tabs_panel<Id: Copy + Eq, M>(
    ui: &mut Children<'_, '_>,
    key: Key,
    tabs: &crate::Tabs<'_, Id, M>,
    model: &M,
    props: NodeProps,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    tabs.panel(ui, key, props, model, theme)
}

#[liuli::page_widget(name = TabbedPages)]
pub fn tabbed_pages<Id: Copy + Eq, M>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 2],
    tabs: &crate::Tabs<'_, Id, M>,
    model: &M,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    tabs.view(ui, keys, model, theme)
}

#[cfg(feature = "menu")]
#[liuli::page_widget(component, name = Menu)]
pub fn menu_view<'a, A: Copy + 'a, const N: usize, const H: u16, const R: u16, const D: usize>(
    menu: crate::Menu<'a, A, N, H, R>,
    state: &'a crate::MenuState<D>,
    theme: impl core::borrow::Borrow<Theme> + 'a,
) -> impl liuli::component::Component + 'a {
    menu.component(state, theme)
}
