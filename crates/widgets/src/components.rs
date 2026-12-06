//! Capacity-aware forms of the standard composite widgets. Single-node controls
//! such as a gauge or checkbox can be used directly with `component::single`.
use crate::{
    CalendarState, DatePickerState, DropdownState, Ipv4InputState, PinInputState, RangeSliderState,
    SpinBoxState, TabLayout, TableColumn, Theme, TimePickerState, WeekdayRepeatState,
};
use liuli::{
    component::{AuxDemand, Component, Demand},
    prelude::*,
};

/// Internal bridge for existing builder bodies. The declaration counts the same
/// header, row and item groups regardless of the initial model.
struct Choices<const N: usize, F, const PANEL: bool>(Key, usize, F);
impl<const N: usize, F, const PANEL: bool> Component for Choices<N, F, PANEL>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    const DEMAND: Demand = if PANEL {
        Demand::LEAF
            .siblings(Demand::LEAF.repeated(N).enclosed())
            .enclosed()
    } else {
        Demand::LEAF.repeated(N).enclosed()
    };
    const AUX_DEMAND: AuxDemand = {
        let overlay_n = if PANEL && cfg!(feature = "interactive-overlays") {
            1
        } else {
            0
        };
        AuxDemand::EMPTY
            .with_overlays(overlay_n)
            .with_layout_extras(overlay_n)
            .with_effects(overlay_n)
            .with_part_styles(2)
    };
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if self.1 > N {
            return Err(ui.business_limit(self.0));
        }
        (self.2)(ui)
    }
}

pub fn selector<const OPTIONS: usize>(
    key: Key,
    items: &[(Key, TextRef)],
    selected: Key,
    theme: Theme,
) -> impl Component {
    Choices::<OPTIONS, _, false>(key, items.len(), move |ui: &mut Children<'_, '_>| {
        crate::selector(ui, key, items, selected, theme)
    })
}

pub fn dropdown<'a, const OPTIONS: usize, O: Copy + Into<TextRef>>(
    keys: [Key; 3],
    item_base: u32,
    options: &'a [O],
    state: DropdownState,
    theme: Theme,
) -> impl Component + 'a {
    Choices::<OPTIONS, _, true>(keys[0], options.len(), move |ui: &mut Children<'_, '_>| {
        crate::Dropdown::new(options, state).show(ui, keys, item_base, theme)
    })
}

pub fn tabs<const TABS: usize>(
    key: Key,
    items: &[(Key, TextRef)],
    selected: Key,
    layout: TabLayout,
    theme: Theme,
) -> impl Component {
    Choices::<TABS, _, false>(key, items.len(), move |ui: &mut Children<'_, '_>| {
        crate::Tabs::new(items, selected)
            .layout(layout)
            .show(ui, key, theme)
    })
}

struct Panel<C>(Key, Key, NodeProps, C);
impl<C: Component> Component for Panel<C> {
    const DEMAND: Demand = C::DEMAND.enclosed();
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND;
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> liuli::component::FullDemand {
        C::demand_for_viewport(viewport).enclosed()
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        self.3.planned_text_bytes(viewport)
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.tab_panel(self.0, self.1, self.2, |p| p.render_component(self.3))
    }
}
pub fn tab_panel(
    key: Key,
    selected: Key,
    props: NodeProps,
    page: impl Component,
) -> impl Component {
    Panel(key, selected, props, page)
}

struct Table<'a, C, const ROWS: usize, const COLS: usize> {
    key: Key,
    cols: &'a [TableColumn; COLS],
    rows: &'a [&'a [C]],
    selected: Option<usize>,
    height: u16,
    theme: Theme,
}
impl<C: Copy + Into<TextRef>, const ROWS: usize, const COLS: usize> Component
    for Table<'_, C, ROWS, COLS>
{
    const DEMAND: Demand = Demand::LEAF
        .repeated(COLS)
        .enclosed()
        .repeated(ROWS.saturating_add(1))
        .enclosed();
    const AUX_DEMAND: AuxDemand =
        AuxDemand::EMPTY.with_part_styles(if cfg!(feature = "surfaces") { 2 } else { 0 });
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if self.rows.len() > ROWS {
            return Err(ui.business_limit(self.key));
        }
        crate::data_table(
            ui,
            self.key.0,
            self.cols,
            self.rows,
            self.selected,
            self.height,
            self.theme,
        )
    }
}
/// Columns follow the supplied array; only the business row limit needs a value.
pub fn data_table<'a, C: Copy + Into<TextRef>, const ROWS: usize, const COLS: usize>(
    key: Key,
    cols: &'a [TableColumn; COLS],
    rows: &'a [&'a [C]],
    selected: Option<usize>,
    height: u16,
    theme: Theme,
) -> impl Component + 'a {
    Table::<C, ROWS, COLS> {
        key,
        cols,
        rows,
        selected,
        height,
        theme,
    }
}

struct SingleLeaf<F>(F);
impl<F> Component for SingleLeaf<F>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    const DEMAND: Demand = Demand::LEAF;
    const AUX_DEMAND: AuxDemand = AuxDemand::EMPTY.with_layout_extras(1);
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        (self.0)(ui)
    }
}

pub fn spin_box(key: Key, state: SpinBoxState, width: Length, theme: Theme) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| crate::spin_box(ui, key, state, width, theme))
}

pub fn date_picker(
    key: Key,
    state: DatePickerState,
    width: Length,
    height: u16,
    theme: Theme,
) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| {
        crate::date_picker(ui, key, state, width, height, theme)
    })
}

pub fn time_picker(
    key: Key,
    state: TimePickerState,
    width: Length,
    height: u16,
    theme: Theme,
) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| {
        crate::time_picker(ui, key, state, width, height, theme)
    })
}

pub fn calendar(
    key: Key,
    state: CalendarState,
    width: Length,
    height: u16,
    theme: Theme,
) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| {
        crate::calendar(ui, key, state, width, height, theme)
    })
}

pub fn weekday_repeat(
    key: Key,
    state: WeekdayRepeatState,
    width: Length,
    theme: Theme,
) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| crate::weekday_repeat(ui, key, state, width, theme))
}

pub fn pin_input<const N: usize>(
    key: Key,
    state: &PinInputState<N>,
    width: Length,
    theme: Theme,
) -> impl Component + '_ {
    SingleLeaf(move |ui: &mut Children<'_, '_>| {
        crate::PinInput::new(state, width).show(ui, key, theme)
    })
}

pub fn ipv4_input(key: Key, state: Ipv4InputState, width: Length, theme: Theme) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| crate::ipv4_input(ui, key, state, width, theme))
}

pub fn range_slider(
    key: Key,
    state: RangeSliderState,
    width: Length,
    theme: Theme,
) -> impl Component {
    SingleLeaf(move |ui: &mut Children<'_, '_>| crate::range_slider(ui, key, state, width, theme))
}
