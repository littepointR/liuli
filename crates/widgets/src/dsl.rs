//! Control names for `page!`. Import these alongside `liuli::prelude::*`.
//! Each name re-exports its builder and its compile-time property declaration.
#[cfg(feature = "interactive-overlays")]
pub use crate::AnchoredPopover;
#[cfg(feature = "page-transitions")]
pub use crate::PageStage;
#[cfg(feature = "widget-behaviors")]
pub use crate::slider_readout as SliderReadout;
pub use crate::{
    Card, Checkbox, Dialog, Dropdown, DurationPicker, FormRow, Gauge, PinInput, RichText,
    SoftKeyboard, SurfaceColumn, Tabs, TextBox, TreeRow, VirtualList,
};
pub use crate::{
    accordion_header as AccordionHeader, badge_button as BadgeButton, banner as Banner,
    calendar as Calendar, color_temp_slider as ColorTempSlider, data_table as DataTable,
    date_picker as DatePicker, empty_state as EmptyState, hex_input as HexInput,
    ipv4_input as Ipv4Input, marquee_label as MarqueeLabel, meter as Meter,
    multi_line_editor as MultiLineEditor, number_editor as NumberEditor, qr_code as QrCode,
    radio as Radio, range_slider as RangeSlider, roller as Roller, selector as Selector,
    soft_keyboard_nodes as SoftKeyboardNodes, softkey_bar as SoftkeyBar, spin_box as SpinBox,
    spinner as Spinner, ticked_slider as TickedSlider, time_picker as TimePicker, toast as Toast,
    weekday_repeat as WeekdayRepeat, wizard_steps as WizardSteps,
    wizard_steps_row as WizardStepsRow,
};

use crate::{SurfaceSpec, Theme, ThemedUi, tokens::EffectsConfig};
use liuli::prelude::*;

/// Dial geometry and colors come from the control and theme unless overridden.
#[liuli::page_widget(name = Gauge)]
#[allow(clippy::too_many_arguments)]
pub fn page_gauge(
    ui: &mut Children<'_, '_>,
    key: Key,
    theme: impl core::borrow::Borrow<Theme>,
    value: Option<i16>,
    range: Option<core::ops::RangeInclusive<i16>>,
    dial: Option<&'static crate::GaugeDial>,
    diameter: Option<u16>,
    ticks: Option<u8>,
    label: Option<TextRef>,
    parts: Parts<liuli::core::part_style::Gauge>,
    transitions: Option<&'static liuli::core::view::Transitions>,
) -> Result<(), BuildError> {
    let mut gauge = crate::Gauge::new(value.unwrap_or(0)).with_parts(parts);
    if let Some(range) = range {
        gauge = gauge.range(range);
    }
    if let Some(dial) = dial {
        gauge = gauge.dial(dial);
    }
    if let Some(diameter) = diameter {
        gauge = gauge.diameter(diameter);
    }
    if let Some(ticks) = ticks {
        gauge = gauge.ticks(ticks);
    }
    if let Some(label) = label {
        gauge = gauge.label(label);
    }
    if let Some(transitions) = transitions {
        gauge = gauge.transitions(transitions);
    }
    gauge.show(ui, key, theme)
}

#[liuli::page_widget(name = Dialog)]
#[allow(clippy::too_many_arguments)]
pub fn page_dialog(
    ui: &mut Children<'_, '_>,
    keys: crate::DialogKeys,
    confirm: TextRef,
    title: Option<TextRef>,
    body: Option<TextRef>,
    cancel: Option<TextRef>,
    destructive: Option<bool>,
    cancel_first: Option<bool>,
    presence: Option<&crate::OverlayPresence>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut dialog = crate::Dialog::alert(confirm);
    if let Some(title) = title {
        dialog = dialog.title(title);
    }
    if let Some(body) = body {
        dialog = dialog.body(body);
    }
    if let Some(cancel) = cancel {
        dialog = dialog.cancel(cancel);
    }
    if let Some(destructive) = destructive {
        dialog = dialog.destructive(destructive);
    }
    if let Some(cancel_first) = cancel_first {
        dialog = dialog.cancel_first(cancel_first);
    }
    if let Some(presence) = presence {
        dialog.presence(presence).show(ui, keys, theme)
    } else {
        ui.show(dialog.component(keys, theme))
    }
}

#[liuli::page_widget(name = FormRow)]
#[allow(clippy::too_many_arguments)]
pub fn page_form_row(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    title: TextRef,
    icon: Option<IconKind>,
    subtitle: Option<TextRef>,
    error: Option<TextRef>,
    value_text: Option<&str>,
    compact: Option<bool>,
    compact_below: Option<u16>,
    theme: impl core::borrow::Borrow<Theme>,
    trailing: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut row = crate::FormRow::new(title);
    if let Some(icon) = icon {
        row = row.icon(icon);
    }
    if let Some(subtitle) = subtitle {
        row = row.subtitle(subtitle);
    }
    if let Some(error) = error {
        row = row.error(error);
    }
    if let Some(value_text) = value_text {
        row = row.value_text(value_text);
    }
    if let Some(compact) = compact {
        row = row.compact(compact);
    }
    if let Some(compact_below) = compact_below {
        row = row.compact_below(compact_below);
    }
    row.show(ui, base_key, theme, trailing)
}

#[liuli::page_widget(name = TreeRow)]
#[allow(clippy::too_many_arguments)]
pub fn page_tree_row(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: TextRef,
    depth: Option<u8>,
    has_children: Option<bool>,
    expanded: Option<bool>,
    selected: Option<bool>,
    is_last_sibling: Option<bool>,
    icon: Option<IconKind>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut row = crate::TreeRow::new(label);
    if let Some(depth) = depth {
        row = row.depth(depth);
    }
    if let Some(has_children) = has_children {
        row = row.has_children(has_children);
    }
    if let Some(expanded) = expanded {
        row = row.expanded(expanded);
    }
    if let Some(selected) = selected {
        row = row.selected(selected);
    }
    if let Some(is_last_sibling) = is_last_sibling {
        row = row.is_last_sibling(is_last_sibling);
    }
    if let Some(icon) = icon {
        row = row.icon(icon);
    }
    row.show(ui, key, theme)
}

#[liuli::page_widget(ThemedUi, name = Card)]
pub fn page_card(
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    surface: Option<SurfaceSpec>,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut card = crate::Card::new();
    if let Some(surface) = surface {
        card = card.surface(surface);
    }
    card.show(ui, key, content)
}

#[liuli::page_widget(ThemedUi, name = SurfaceColumn)]
pub fn page_surface_column(
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    surface: Option<SurfaceSpec>,
    base: Option<NodeProps>,
    content: impl FnOnce(&mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut col = crate::SurfaceColumn::new();
    if let Some(surface) = surface {
        col = col.surface(surface);
    }
    if let Some(base) = base {
        col = col.base(base);
    }
    col.show(ui, key, content)
}

#[liuli::page_widget(name = Tabs)]
pub fn page_tabs(
    ui: &mut Children<'_, '_>,
    key: Key,
    items: &[(Key, TextRef)],
    selected: Key,
    layout: Option<crate::TabLayout>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut tabs = crate::Tabs::new(items, selected);
    if let Some(layout) = layout {
        tabs = tabs.layout(layout);
    }
    tabs.show(ui, key, theme)
}

#[liuli::page_widget(name = Checkbox)]
pub fn page_checkbox(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: TextRef,
    checked: bool,
    enabled: Option<bool>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut cb = crate::Checkbox::new(label, checked);
    if let Some(enabled) = enabled {
        cb = cb.enabled(enabled);
    }
    cb.show(ui, key, theme)
}

#[liuli::page_widget(name = Dropdown)]
#[allow(clippy::too_many_arguments)]
pub fn page_dropdown<O: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[O],
    state: crate::DropdownState,
    presence: Option<&crate::OverlayPresence>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut dd = crate::Dropdown::new(options, state);
    if let Some(presence) = presence {
        dd = dd.presence(presence);
    }
    dd.show(ui, keys, item_base_key, theme)
}

#[liuli::page_widget(name = PinInput)]
pub fn page_pin_input<const N: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: &crate::PinInputState<N>,
    width: Length,
    height: Option<u16>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut input = crate::PinInput::new(state, width);
    if let Some(height) = height {
        input = input.height(height);
    }
    input.show(ui, key, theme)
}

#[liuli::page_widget(name = DurationPicker)]
pub fn page_duration_picker(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: crate::DurationPickerState,
    width: Length,
    height: Option<u16>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut picker = crate::DurationPicker::new(state, width);
    if let Some(height) = height {
        picker = picker.height(height);
    }
    picker.show(ui, key, theme)
}

#[liuli::page_widget(name = TextBox)]
pub fn page_text_box<const CAP: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    editor: &crate::FixedTextEditor<CAP>,
    placeholder: &str,
    active: Option<bool>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut tb = crate::TextBox::new(editor, placeholder);
    if let Some(active) = active {
        tb = tb.active(active);
    }
    tb.show(ui, key, theme)
}

#[liuli::page_widget(name = RichText)]
pub fn page_rich_text(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: Option<u16>,
    input: Option<InputSpec>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut rt = crate::RichText::new(width);
    if let Some(height) = height {
        rt = rt.height(height);
    }
    if let Some(input) = input {
        rt = rt.input(input);
    }
    rt.show(ui, key, theme)
}

#[liuli::page_widget(name = SoftKeyboard)]
pub fn page_soft_keyboard(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: &crate::ImeState,
    height: u16,
    fonts: Option<&dyn liuli::core::layout::TextMeasurer>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let mut kb = crate::SoftKeyboard::new(state, height);
    if let Some(fonts) = fonts {
        kb = kb.fonts(fonts);
    }
    kb.show(ui, key, theme)
}

#[liuli::page_widget(name = VirtualList)]
#[allow(clippy::too_many_arguments)]
pub fn page_virtual_list(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    row_height: core::num::NonZeroU16,
    offset: i32,
    viewport: u16,
    policy: Option<ScrollPolicy>,
    row: impl FnMut(&mut Children<'_, '_>, u32) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut list = crate::VirtualList::new(count, row_height, offset, viewport);
    if let Some(policy) = policy {
        list = list.policy(policy);
    }
    list.show(ui, keys, row)
}

#[liuli::page_widget(name = VirtualListFill)]
#[allow(clippy::too_many_arguments)]
pub fn page_virtual_list_fill(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    row_height: core::num::NonZeroU16,
    state: &crate::VirtualListState,
    policy: Option<ScrollPolicy>,
    row: impl FnMut(&mut Children<'_, '_>, u32) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    crate::virtual_list_fill(
        ui,
        keys,
        count,
        row_height,
        state,
        policy.unwrap_or(ScrollPolicy::FREE),
        row,
    )
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = AnchoredPopover)]
pub fn page_anchored_popover(
    ui: &mut Children<'_, '_>,
    portal_key: Key,
    anchor: AnchorSpec,
    max_width: u16,
    policy: Option<OverlayPolicy>,
    theme: impl core::borrow::Borrow<Theme>,
    content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut popover = crate::AnchoredPopover::new(anchor, max_width);
    if let Some(policy) = policy {
        popover = popover.policy(policy);
    }
    popover.show(ui, portal_key, theme, content)
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = VariableVirtualList)]
#[allow(clippy::too_many_arguments)]
pub fn page_variable_virtual_list<const N: usize>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    cache: &crate::HeightCache<N>,
    offset: i32,
    viewport: u16,
    policy: Option<ScrollPolicy>,
    row: impl FnMut(&mut Children<'_, '_>, u32, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    crate::variable_virtual_list(
        ui,
        keys,
        count,
        cache,
        offset,
        viewport,
        policy.unwrap_or(ScrollPolicy::FREE),
        row,
    )
}

#[cfg(feature = "interactive-overlays")]
#[liuli::page_widget(name = VariableVirtualListFill)]
#[allow(clippy::too_many_arguments)]
pub fn page_variable_virtual_list_fill<const N: usize>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    cache: &crate::HeightCache<N>,
    state: &crate::VirtualListState,
    policy: Option<ScrollPolicy>,
    row: impl FnMut(&mut Children<'_, '_>, u32, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    crate::variable_virtual_list_fill(
        ui,
        keys,
        count,
        cache,
        state,
        policy.unwrap_or(ScrollPolicy::FREE),
        row,
    )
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
    tabs: &crate::TabController<'_, Id, M>,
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
    tabs: &crate::TabController<'_, Id, M>,
    model: &M,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    tabs.view(ui, keys, model, theme)
}

#[cfg(feature = "page-transitions")]
#[liuli::page_widget(name = PageStage)]
#[allow(clippy::too_many_arguments)]
pub fn page_stage(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Option<Length>,
    height: Option<Length>,
    bg: Option<Rgb565>,
    padding: Option<EdgeInsets>,
    gap: Option<u16>,
    props: Option<NodeProps>,
    content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let mut stage = match props {
        Some(p) => crate::PageStage::from_props(p),
        None => crate::PageStage::new(),
    };
    if let Some(w) = width {
        stage = stage.width(w);
    }
    if let Some(h) = height {
        stage = stage.height(h);
    }
    if let Some(bg) = bg {
        stage = stage.bg(bg);
    }
    if let Some(p) = padding {
        stage = stage.padding(p);
    }
    if let Some(g) = gap {
        stage = stage.gap(g);
    }
    stage.show(ui, key, content)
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
