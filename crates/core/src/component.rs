//! Composable, allocation-free descriptions of a view's maximum live tree.
//! A component's type describes all branches, even when the initial model is empty.
use crate::capacity::BuildError;
use crate::geometry::Size;
use crate::props::{Props, Root};
use crate::view::{Children, Key, NodeKind, NodeProps, NumericRange, ViewBuilder};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Demand {
    pub nodes: usize,
    pub text_slots: usize,
    /// Root and leaf each count as one level.
    pub depth: usize,
}

// Keep host planning scratch bounded. Larger immutable sets use the literal
// range in each page record. Devices carry no planner scratch array.
const PLAN_RANGES: usize = if cfg!(all(feature = "scene-planner", not(target_os = "none"))) {
    u8::MAX as usize
} else {
    0
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedRangeList {
    entries: [NumericRange; PLAN_RANGES],
    count: u8,
}

impl FixedRangeList {
    pub fn extra(&self) -> &[NumericRange] {
        &self.entries[..self.count as usize]
    }

    const fn insert(&mut self, range: NumericRange) -> bool {
        if range.same(NumericRange::DEFAULT) {
            return true;
        }
        let mut i = 0;
        while i < self.count as usize {
            if self.entries[i].same(range) {
                return true;
            }
            i += 1;
        }
        if i == self.entries.len() {
            return false;
        }
        self.entries[i] = range;
        self.count += 1;
        true
    }
}

/// Storage plan for numeric bounds across all reachable pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangePlan {
    #[default]
    Inline,
    Fixed(FixedRangeList),
    /// Each static page stores its own non-default bounds directly.
    PageLocal,
}

impl RangePlan {
    pub const DEFAULT: Self = Self::Fixed(FixedRangeList {
        count: 0,
        entries: [NumericRange::DEFAULT; PLAN_RANGES],
    });
    pub const fn with(mut self, range: NumericRange) -> Self {
        if let Self::Fixed(ref mut list) = self
            && !list.insert(range)
        {
            return Self::PageLocal;
        }
        self
    }
    pub const fn merge(mut self, other: Self) -> Self {
        let (list, rhs) = match (&mut self, &other) {
            (Self::Inline, _) | (_, Self::Inline) => return Self::Inline,
            (Self::PageLocal, _) | (_, Self::PageLocal) => return Self::PageLocal,
            (Self::Fixed(list), Self::Fixed(rhs)) => (list, rhs),
        };
        let mut i = 0;
        while i < rhs.count as usize {
            if !list.insert(rhs.entries[i]) {
                return Self::PageLocal;
            }
            i += 1;
        }
        self
    }
}

/// Auxiliary fixed-capacity pool peaks derived alongside [`Demand`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuxDemand {
    pub effects: usize,
    pub part_styles: usize,
    /// Maximum distinct (role, state) pairs on one styled node.
    pub part_states: usize,
    /// Peak number of native control classes overridden in one theme.
    pub theme_overrides: Option<usize>,
    pub layout_extras: usize,
    pub overlays: usize,
    pub text_bytes: usize,
    pub sparklines: usize,
    pub node_kinds_mask: u32,
    /// All reachable node kinds came from fixed topology declarations.
    pub fixed_node_kinds: bool,
    /// Node kinds with a declared content icon. Canvas painters can draw icons independently.
    pub content_icon_kinds: u32,
    /// Maximum number of simultaneously mounted properties, including legacy scenes.
    pub property_bindings: usize,
    /// Bitsets of reachable source IDs and locally patched node kinds.
    pub output_sources: u32,
    /// Reachable subscriber tables: bit 0 for fixed pages, bit 1 for dynamic views.
    pub output_route_modes: u8,
    pub output_kinds: u32,
    /// Node kinds with a bound palette, independent of value properties on the same kind.
    pub output_palette_kinds: u32,
    /// Node kinds whose own paint behavior must be replayed for a bound property.
    pub output_behavior_kinds: u32,
    pub output_widget_kinds: u32,
    pub output_selectors: bool,
    /// Numeric storage proven across all reachable page declarations.
    pub ranges: RangePlan,
    /// An animated part painter may add or remove its final overlay.
    pub animation_tail: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FullDemand {
    pub tree: Demand,
    pub aux: AuxDemand,
}

impl FullDemand {
    pub const fn enclosed(self) -> Self {
        Self {
            tree: self.tree.enclosed(),
            // The enclosing node's kind and raw properties are supplied by its caller.
            aux: AuxDemand {
                fixed_node_kinds: false,
                ranges: RangePlan::Inline,
                ..self.aux
            },
        }
    }
    pub const fn repeated(self, n: usize) -> Self {
        Self {
            tree: self.tree.repeated(n),
            aux: self.aux.repeated(n),
        }
    }
    const fn ranges_with(self, other: Self) -> RangePlan {
        match (self.tree.nodes, other.tree.nodes) {
            (0, _) => other.aux.ranges,
            (_, 0) => self.aux.ranges,
            _ => self.aux.ranges.merge(other.aux.ranges),
        }
    }
    const fn fixed_kinds_with(self, other: Self) -> bool {
        (self.tree.nodes == 0 || self.aux.fixed_node_kinds)
            && (other.tree.nodes == 0 || other.aux.fixed_node_kinds)
    }
    pub const fn siblings(self, other: Self) -> Self {
        Self {
            tree: self.tree.siblings(other.tree),
            aux: AuxDemand {
                fixed_node_kinds: self.fixed_kinds_with(other),
                ranges: self.ranges_with(other),
                ..self.aux.siblings(other.aux)
            },
        }
    }
    pub const fn alternative(self, other: Self) -> Self {
        Self {
            tree: self.tree.alternative(other.tree),
            aux: AuxDemand {
                fixed_node_kinds: self.fixed_kinds_with(other),
                ranges: self.ranges_with(other),
                ..self.aux.alternative(other.aux)
            },
        }
    }

    /// Print the host build protocol for this application, including its output pools.
    pub fn report(&self) -> impl core::fmt::Display + '_ {
        core::fmt::from_fn(|f| {
            let d = self.tree;
            writeln!(
                f,
                "liuli-capacity-v1 {} {} {}",
                d.nodes, d.depth, d.text_slots
            )?;
            let (fixed, ranges): (u8, &[NumericRange]) = match &self.aux.ranges {
                RangePlan::Fixed(list) => (1, list.extra()),
                RangePlan::Inline => (0, &[]),
                RangePlan::PageLocal => (1, &[]),
            };
            // The journal is indexed by u8. Larger branches use a full transaction.
            write!(
                f,
                "liuli-aux-v1 MAX_PROPERTY_BINDINGS={} MAX_OUTPUT_SOURCES={} USED_OUTPUT_SOURCES={} USED_OUTPUT_KINDS={} USED_PALETTE_KINDS={} USED_BEHAVIOR_KINDS={} USED_WIDGET_KINDS={} OUTPUT_SELECTORS={} OUTPUT_ANIMATION_TAIL={} OUTPUT_PALETTE={} FIXED_RANGES={} RANGE_COUNT={} DIRECT_RANGES={} OUTPUT_ROUTE_MODES={}",
                self.aux.property_bindings.min(254),
                self.aux.output_sources.count_ones(),
                self.aux.output_sources,
                self.aux.output_kinds,
                self.aux.output_palette_kinds,
                self.aux.output_behavior_kinds,
                self.aux.output_widget_kinds,
                u8::from(self.aux.output_selectors),
                u8::from(self.aux.animation_tail),
                u8::from(self.aux.output_palette_kinds & crate::capacity::PALETTE_PATCH_KINDS != 0),
                fixed,
                ranges.len(),
                u8::from(matches!(self.aux.ranges, RangePlan::PageLocal)),
                // Handwritten demand reports can specify outputs without a fixed descriptor.
                if self.aux.output_route_modes == 0 && self.aux.output_sources != 0 {
                    2
                } else {
                    self.aux.output_route_modes
                }
            )?;
            write!(f, " MAX_PART_STATES={}", self.aux.part_states)?;
            if let Some(count) = self.aux.theme_overrides {
                write!(f, " MAX_THEME_OVERRIDES={count}")?;
            }
            for (index, range) in ranges.iter().enumerate() {
                write!(
                    f,
                    " RANGE_{index}_MIN={} RANGE_{index}_MAX={} RANGE_{index}_STEP={}",
                    range.min, range.max, range.step
                )?;
            }
            if self.aux.fixed_node_kinds {
                write!(
                    f,
                    " USED_NODE_KINDS={} USED_CONTENT_ICON_KINDS={}",
                    self.aux.node_kinds_mask, self.aux.content_icon_kinds
                )?;
            }
            Ok(())
        })
    }
}

impl AuxDemand {
    pub const EMPTY: Self = Self {
        effects: 0,
        part_styles: 0,
        part_states: 0,
        theme_overrides: None,
        layout_extras: 0,
        overlays: 0,
        text_bytes: 0,
        sparklines: 0,
        node_kinds_mask: 0,
        fixed_node_kinds: false,
        content_icon_kinds: 0,
        property_bindings: 0,
        output_sources: 0,
        output_route_modes: 0,
        output_kinds: 0,
        output_palette_kinds: 0,
        output_behavior_kinds: 0,
        output_widget_kinds: 0,
        output_selectors: false,
        ranges: RangePlan::Inline,
        animation_tail: false,
    };
    /// Include a binding that can be mounted by this component, even when its row is absent.
    #[cfg(feature = "output-routing")]
    pub const fn output(program: &crate::output::Output) -> Self {
        let kind = 1 << program.kind() as u8;
        Self {
            property_bindings: 1,
            output_sources: program.sources(),
            output_route_modes: 2,
            output_kinds: if program.uses_palette() || program.uses_behavior() {
                0
            } else {
                kind
            },
            output_palette_kinds: if program.uses_palette() { kind } else { 0 },
            output_behavior_kinds: if program.uses_behavior() && !program.uses_widget() {
                kind
            } else {
                0
            },
            output_widget_kinds: if program.uses_widget() { kind } else { 0 },
            output_selectors: program.has_selector(),
            node_kinds_mask: kind,
            ..Self::EMPTY
        }
    }
    pub const fn with_effects(mut self, effects: usize) -> Self {
        self.effects = effects;
        self
    }
    pub const fn with_part_styles(mut self, part_styles: usize) -> Self {
        self.part_styles = part_styles;
        self
    }
    pub const fn with_part_states(mut self, part_states: usize) -> Self {
        self.part_states = part_states;
        self
    }
    pub const fn with_layout_extras(mut self, layout_extras: usize) -> Self {
        self.layout_extras = layout_extras;
        self
    }
    pub const fn with_overlays(mut self, overlays: usize) -> Self {
        self.overlays = overlays;
        self
    }
    pub const fn with_text_bytes(mut self, text_bytes: usize) -> Self {
        self.text_bytes = text_bytes;
        self
    }
    pub const fn with_sparklines(mut self, sparklines: usize) -> Self {
        self.sparklines = sparklines;
        self
    }
    pub const fn siblings(self, other: Self) -> Self {
        Self {
            property_bindings: self
                .property_bindings
                .saturating_add(other.property_bindings),
            output_sources: self.output_sources | other.output_sources,
            output_route_modes: self.output_route_modes | other.output_route_modes,
            output_kinds: self.output_kinds | other.output_kinds,
            output_palette_kinds: self.output_palette_kinds | other.output_palette_kinds,
            output_behavior_kinds: self.output_behavior_kinds | other.output_behavior_kinds,
            output_widget_kinds: self.output_widget_kinds | other.output_widget_kinds,
            output_selectors: self.output_selectors | other.output_selectors,
            ranges: self.ranges.merge(other.ranges),
            animation_tail: self.animation_tail | other.animation_tail,
            part_states: maximum(self.part_states, other.part_states),
            theme_overrides: optional_maximum(self.theme_overrides, other.theme_overrides),
            effects: self.effects.saturating_add(other.effects),
            part_styles: self.part_styles.saturating_add(other.part_styles),
            layout_extras: self.layout_extras.saturating_add(other.layout_extras),
            overlays: self.overlays.saturating_add(other.overlays),
            text_bytes: self.text_bytes.saturating_add(other.text_bytes),
            sparklines: self.sparklines.saturating_add(other.sparklines),
            node_kinds_mask: self.node_kinds_mask | other.node_kinds_mask,
            fixed_node_kinds: self.fixed_node_kinds && other.fixed_node_kinds,
            content_icon_kinds: self.content_icon_kinds | other.content_icon_kinds,
        }
    }
    pub const fn alternative(self, other: Self) -> Self {
        Self {
            property_bindings: maximum(self.property_bindings, other.property_bindings),
            output_sources: self.output_sources | other.output_sources,
            output_route_modes: self.output_route_modes | other.output_route_modes,
            output_kinds: self.output_kinds | other.output_kinds,
            output_palette_kinds: self.output_palette_kinds | other.output_palette_kinds,
            output_behavior_kinds: self.output_behavior_kinds | other.output_behavior_kinds,
            output_widget_kinds: self.output_widget_kinds | other.output_widget_kinds,
            output_selectors: self.output_selectors | other.output_selectors,
            ranges: self.ranges.merge(other.ranges),
            animation_tail: self.animation_tail | other.animation_tail,
            part_states: maximum(self.part_states, other.part_states),
            theme_overrides: optional_maximum(self.theme_overrides, other.theme_overrides),
            effects: maximum(self.effects, other.effects),
            part_styles: maximum(self.part_styles, other.part_styles),
            layout_extras: maximum(self.layout_extras, other.layout_extras),
            overlays: maximum(self.overlays, other.overlays),
            text_bytes: maximum(self.text_bytes, other.text_bytes),
            sparklines: maximum(self.sparklines, other.sparklines),
            node_kinds_mask: self.node_kinds_mask | other.node_kinds_mask,
            fixed_node_kinds: self.fixed_node_kinds && other.fixed_node_kinds,
            content_icon_kinds: self.content_icon_kinds | other.content_icon_kinds,
        }
    }
    pub const fn repeated(self, limit: usize) -> Self {
        if limit == 0 {
            Self::EMPTY
        } else {
            Self {
                property_bindings: self.property_bindings.saturating_mul(limit),
                output_sources: self.output_sources,
                output_route_modes: self.output_route_modes,
                output_kinds: self.output_kinds,
                output_palette_kinds: self.output_palette_kinds,
                output_behavior_kinds: self.output_behavior_kinds,
                output_widget_kinds: self.output_widget_kinds,
                output_selectors: self.output_selectors,
                ranges: self.ranges,
                animation_tail: self.animation_tail,
                part_states: self.part_states,
                theme_overrides: self.theme_overrides,
                effects: self.effects.saturating_mul(limit),
                part_styles: self.part_styles.saturating_mul(limit),
                layout_extras: self.layout_extras.saturating_mul(limit),
                overlays: self.overlays.saturating_mul(limit),
                text_bytes: self.text_bytes.saturating_mul(limit),
                sparklines: self.sparklines.saturating_mul(limit),
                node_kinds_mask: self.node_kinds_mask,
                fixed_node_kinds: self.fixed_node_kinds,
                content_icon_kinds: self.content_icon_kinds,
            }
        }
    }
}

impl Demand {
    pub const EMPTY: Self = Self {
        nodes: 0,
        text_slots: 0,
        depth: 0,
    };
    pub const LEAF: Self = Self {
        nodes: 1,
        text_slots: 1,
        depth: 1,
    };
    pub const fn siblings(self, other: Self) -> Self {
        Self {
            text_slots: self.text_slots.saturating_add(other.text_slots),
            nodes: self.nodes.saturating_add(other.nodes),
            depth: maximum(self.depth, other.depth),
        }
    }
    pub const fn alternative(self, other: Self) -> Self {
        Self {
            text_slots: maximum(self.text_slots, other.text_slots),
            nodes: maximum(self.nodes, other.nodes),
            depth: maximum(self.depth, other.depth),
        }
    }
    pub const fn repeated(self, limit: usize) -> Self {
        if limit == 0 {
            Self::EMPTY
        } else {
            Self {
                text_slots: self.text_slots.saturating_mul(limit),
                nodes: self.nodes.saturating_mul(limit),
                depth: self.depth,
            }
        }
    }
    pub const fn enclosed(self) -> Self {
        Self {
            text_slots: self.text_slots,
            nodes: self.nodes.saturating_add(1),
            depth: self.depth.saturating_add(1),
        }
    }
}

const fn optional_maximum(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(a), Some(b)) => Some(maximum(a, b)),
        (Some(n), None) | (None, Some(n)) => Some(n),
        (None, None) => None,
    }
}
const fn maximum(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// Third-party composite controls can return `impl Component` built with these
/// combinators. Implementors rendering imperatively must bound every emitted branch.
pub trait Component {
    const DEMAND: Demand;
    const AUX_DEMAND: AuxDemand = AuxDemand::EMPTY;
    /// A viewport-dependent bound also applies when this component is in an inactive branch.
    const DEMAND_USES_VIEWPORT: bool = false;
    fn demand_for_viewport(_viewport: Size) -> FullDemand {
        FullDemand {
            tree: Self::DEMAND,
            aux: Self::AUX_DEMAND,
        }
    }
    /// UTF-8 pool bytes for this instance, including off-screen and unopened content.
    /// An unbounded data-dependent component uses usize::MAX in its static text demand.
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        Self::text_bytes_without_data(viewport)
    }
    fn text_bytes_without_data(viewport: Size) -> Result<usize, BuildError> {
        let bytes = Self::demand_for_viewport(viewport).aux.text_bytes;
        if bytes == usize::MAX {
            Err(BuildError::TextBudgetRequired)
        } else {
            Ok(bytes)
        }
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError>;
}

#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub trait OutputProgram {
    const OUTPUT: &'static crate::output::Output;
}

/// Attach an output to a keyed leaf in a typed component. The same output
/// contributes its static demand even when an enclosing branch or row is absent.
#[cfg(feature = "output-routing")]
#[macro_export]
macro_rules! bind_component {
    ($child:expr, $key:expr, $values:expr, $program:expr $(,)?) => {{
        struct Program;
        impl $crate::component::OutputProgram for Program {
            const OUTPUT: &'static $crate::output::Output = $program;
        }
        $crate::component::bound_component::<_, Program>($child, $key, $values)
    }};
}
#[cfg(feature = "output-routing")]
pub use crate::bind_component as bind;

#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub fn bound_component<C: Component, P: OutputProgram>(
    child: C,
    key: Key,
    values: crate::output::OutputValues<'_>,
) -> impl Component {
    struct Bound<'a, C, P>(
        C,
        Key,
        crate::output::OutputValues<'a>,
        core::marker::PhantomData<P>,
    );
    impl<C: Component, P: OutputProgram> Component for Bound<'_, C, P> {
        const DEMAND: Demand = C::DEMAND;
        const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.siblings(AuxDemand::output(P::OUTPUT));
        const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
        fn demand_for_viewport(viewport: Size) -> FullDemand {
            let mut demand = C::demand_for_viewport(viewport);
            demand.aux = demand.aux.siblings(AuxDemand::output(P::OUTPUT));
            demand
        }
        fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
            self.0.planned_text_bytes(viewport)
        }
        fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
            ui.render_component(self.0)?;
            ui.bind_output(self.1, self.2, P::OUTPUT)
        }
    }
    Bound(child, key, values, core::marker::PhantomData::<P>)
}

/// Reserve a product-defined UTF-8 pool budget for a component whose future
/// data can change or whose declaration can be absent during planning.
/// The host checks provided data and the runtime checks each rendered window.
pub fn with_text_budget<const BYTES: usize, C: Component>(child: C) -> impl Component {
    struct Budget<const BYTES: usize, C>(C);
    impl<const BYTES: usize, C: Component> Component for Budget<BYTES, C> {
        const DEMAND: Demand = C::DEMAND;
        const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.with_text_bytes(BYTES);
        const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
        fn demand_for_viewport(viewport: Size) -> FullDemand {
            let mut demand = C::demand_for_viewport(viewport);
            demand.aux.text_bytes = BYTES;
            demand
        }
        fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
            match self.0.planned_text_bytes(viewport) {
                Ok(required) if required > BYTES => Err(BuildError::TextBytes),
                Ok(_) | Err(BuildError::TextBudgetRequired) => Ok(BYTES),
                Err(error) => Err(error),
            }
        }
        fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
            ui.render_with_text_limit(self.0, BYTES)
        }
    }
    const {
        assert!(BYTES <= u16::MAX as usize);
    }
    Budget::<BYTES, C>(child)
}

/// Declare expected worst-case auxiliary pool usage on an arbitrary component wrapper.
pub fn with_aux<
    const EFFECTS: usize,
    const PART_STYLES: usize,
    const LAYOUT_EXTRAS: usize,
    const OVERLAYS: usize,
    C: Component,
>(
    component: C,
) -> impl Component {
    WithAux::<EFFECTS, PART_STYLES, LAYOUT_EXTRAS, OVERLAYS, C>(component)
}
struct WithAux<
    const EFFECTS: usize,
    const PART_STYLES: usize,
    const LAYOUT_EXTRAS: usize,
    const OVERLAYS: usize,
    C,
>(C);
impl<const E: usize, const P: usize, const L: usize, const O: usize, C> WithAux<E, P, L, O, C> {
    const EXTRA: AuxDemand = AuxDemand {
        effects: E,
        part_styles: P,
        layout_extras: L,
        overlays: O,
        ..AuxDemand::EMPTY
    };
}
impl<
    const EFFECTS: usize,
    const PART_STYLES: usize,
    const LAYOUT_EXTRAS: usize,
    const OVERLAYS: usize,
    C: Component,
> Component for WithAux<EFFECTS, PART_STYLES, LAYOUT_EXTRAS, OVERLAYS, C>
{
    const DEMAND: Demand = C::DEMAND;
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.siblings(Self::EXTRA);
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        let mut demand = C::demand_for_viewport(viewport);
        demand.aux = demand.aux.siblings(Self::EXTRA);
        demand
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        self.0.planned_text_bytes(viewport)
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.render_component(self.0)
    }
}

pub(crate) fn root<C: Component>(
    out: &mut ViewBuilder<'_>,
    key: Key,
    props: Props<Root>,
    children: C,
) -> Result<(), BuildError> {
    // A viewport-dependent root is planned for the supplied product viewport.
    // Its actual emissions are checked by the builder on every target.
    const {
        let d = C::DEMAND.enclosed();
        let a = C::AUX_DEMAND;
        assert!(
            !crate::capacity::PLANNED
                || C::DEMAND_USES_VIEWPORT
                || (d.nodes <= crate::capacity::MAX_NODES
                    && d.depth <= crate::capacity::MAX_DEPTH
                    && d.text_slots <= crate::capacity::MAX_TEXT_SLOTS
                    && a.effects <= crate::capacity::MAX_EFFECTS
                    && a.part_styles <= crate::capacity::MAX_PART_STYLES
                    && a.part_states <= crate::capacity::MAX_PART_STATES
                    && match a.theme_overrides {
                        Some(n) => n <= crate::capacity::MAX_THEME_OVERRIDES,
                        None => true,
                    }
                    && a.layout_extras <= crate::capacity::MAX_LAYOUT_EXTRAS
                    && (a.text_bytes == usize::MAX
                        || a.text_bytes <= crate::capacity::MAX_TEXT_BYTES)
                    && a.overlays <= crate::node::OVERLAY_POOL),
            "target component declaration exceeds the host capacity plan"
        );
    }
    out.root(key, props, |ui| ui.render_component(children))
}

/// Adapts a one-node widget written against the imperative builder. Formatting,
/// revision and decoration calls can accompany the node. The key and arity are checked.
pub fn single<F>(key: Key, build: F) -> impl Component
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    Single(key, build)
}
struct Single<F>(Key, F);
impl<F> Component for Single<F>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    const DEMAND: Demand = Demand::LEAF;
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.single_node(self.0, self.1)
    }
}

impl<C: Component, const N: usize> Component for [C; N] {
    const DEMAND: Demand = C::DEMAND.repeated(N);
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.repeated(N);
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        C::demand_for_viewport(viewport).repeated(N)
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        self.iter().try_fold(0usize, |bytes, child| {
            Ok(bytes.saturating_add(child.planned_text_bytes(viewport)?))
        })
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        for child in self {
            ui.render_component(child)?;
        }
        Ok(())
    }
}

struct Leaf<P>(Key, NodeKind, P);
pub fn leaf<P: FnOnce() -> NodeProps>(key: Key, kind: NodeKind, props: P) -> impl Component {
    Leaf(key, kind, props)
}
impl<P: FnOnce() -> NodeProps> Component for Leaf<P> {
    const DEMAND: Demand = Demand::LEAF;
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.leaf(self.0, self.1, self.2())
    }
}

pub struct TextBuilder<'u, 'a, 'b>(&'u mut Children<'a, 'b>);
impl TextBuilder<'_, '_, '_> {
    pub fn format(
        &mut self,
        args: core::fmt::Arguments<'_>,
    ) -> Result<crate::view::TextRef, BuildError> {
        self.0.text_fmt(args)
    }
    pub fn copy(&mut self, text: &str) -> Result<crate::view::TextRef, BuildError> {
        self.0.text_dyn(text)
    }
}
struct TextLeaf<F>(Key, NodeKind, F);
pub fn text_leaf<F>(key: Key, kind: NodeKind, props: F) -> impl Component
where
    F: FnOnce(&mut TextBuilder<'_, '_, '_>) -> Result<NodeProps, BuildError>,
{
    TextLeaf(key, kind, props)
}
impl<F> Component for TextLeaf<F>
where
    F: FnOnce(&mut TextBuilder<'_, '_, '_>) -> Result<NodeProps, BuildError>,
{
    const DEMAND: Demand = Demand::LEAF;
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        let props = self.2(&mut TextBuilder(ui))?;
        ui.leaf(self.0, self.1, props)
    }
}

struct Container<P, C>(Key, NodeKind, P, C);
pub fn container<P: FnOnce() -> NodeProps, C: Component>(
    key: Key,
    kind: NodeKind,
    props: P,
    children: C,
) -> impl Component {
    Container(key, kind, props, children)
}
impl<P: FnOnce() -> NodeProps, C: Component> Component for Container<P, C> {
    const DEMAND: Demand = C::DEMAND.enclosed();
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND;
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        C::demand_for_viewport(viewport).enclosed()
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        self.3.planned_text_bytes(viewport)
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.branch(self.0, self.1, self.2(), |ui| ui.render_component(self.3))
    }
}

struct Overlay<P, C>(Key, crate::view::OverlayPolicy, P, C);
/// Declare a portal overlay component contributing one entry to [`AuxDemand::overlays`].
pub fn overlay<P: FnOnce() -> NodeProps, C: Component>(
    key: Key,
    policy: crate::view::OverlayPolicy,
    props: P,
    children: C,
) -> impl Component {
    Overlay(key, policy, props, children)
}
impl<P: FnOnce() -> NodeProps, C: Component> Component for Overlay<P, C> {
    const DEMAND: Demand = C::DEMAND.enclosed();
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.siblings(AuxDemand::EMPTY.with_overlays(1));
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        let mut demand = C::demand_for_viewport(viewport).enclosed();
        demand.aux = demand.aux.siblings(AuxDemand::EMPTY.with_overlays(1));
        demand
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        self.3.planned_text_bytes(viewport)
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.overlay(self.0, self.1, self.2(), |ui| ui.render_component(self.3))
    }
}

impl Component for () {
    const DEMAND: Demand = Demand::EMPTY;
    fn render(self, _: &mut Children<'_, '_>) -> Result<(), BuildError> {
        Ok(())
    }
}
macro_rules! siblings {
    ($($t:ident $field:tt),+) => {
        impl<$($t: Component),+> Component for ($($t,)+) {
            const DEMAND: Demand = Demand::EMPTY$(.siblings($t::DEMAND))+;
            const AUX_DEMAND: AuxDemand = AuxDemand::EMPTY$(.siblings($t::AUX_DEMAND))+;
            const DEMAND_USES_VIEWPORT: bool = false $(|| $t::DEMAND_USES_VIEWPORT)+;
            fn demand_for_viewport(viewport: Size) -> FullDemand {
                FullDemand::default()$(.siblings($t::demand_for_viewport(viewport)))+
            }
            fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
                Ok(0usize$(.saturating_add(self.$field.planned_text_bytes(viewport)?))+)
            }
            fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
                $(ui.render_component(self.$field)?;)+ Ok(())
            }
        }
    };
}
siblings!(A 0, B 1);
siblings!(A 0, B 1, C 2);
siblings!(A 0, B 1, C 2, D 3);
siblings!(A 0, B 1, C 2, D 3, E 4);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
siblings!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

impl<C: Component> Component for Option<C> {
    const DEMAND: Demand = C::DEMAND;
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND;
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        C::demand_for_viewport(viewport)
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        match self {
            Some(child) => child.planned_text_bytes(viewport),
            None => C::text_bytes_without_data(viewport),
        }
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if let Some(component) = self {
            ui.render_component(component)?;
        }
        Ok(())
    }
}

/// Mount `child` only while `mounted` (typically [`crate::animation::Presence::is_mounted`]),
/// preserving bounded component capacity across enter and exit animations.
pub fn presence<C: Component>(mounted: bool, child: C) -> impl Component {
    if mounted { Some(child) } else { None }
}
pub enum Either<A, B> {
    First(A),
    Second(B),
}
impl<A: Component, B: Component> Component for Either<A, B> {
    const DEMAND: Demand = A::DEMAND.alternative(B::DEMAND);
    const AUX_DEMAND: AuxDemand = A::AUX_DEMAND.alternative(B::AUX_DEMAND);
    const DEMAND_USES_VIEWPORT: bool = A::DEMAND_USES_VIEWPORT || B::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        A::demand_for_viewport(viewport).alternative(B::demand_for_viewport(viewport))
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        match self {
            Self::First(a) => Ok(a
                .planned_text_bytes(viewport)?
                .max(B::text_bytes_without_data(viewport)?)),
            Self::Second(b) => Ok(b
                .planned_text_bytes(viewport)?
                .max(A::text_bytes_without_data(viewport)?)),
        }
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        match self {
            Self::First(a) => ui.render_component(a),
            Self::Second(b) => ui.render_component(b),
        }
    }
}

pub struct Bounded<const LIMIT: usize>;
struct Rows<const LIMIT: usize, I, F>(Key, I, F);
impl<const LIMIT: usize> Bounded<LIMIT> {
    /// Owns no item storage. Supply keys derived from stable record IDs in `row`.
    pub fn rows<I, F, C>(key: Key, items: I, row: F) -> impl Component
    where
        I: IntoIterator,
        F: FnMut(I::Item) -> C,
        C: Component,
    {
        Rows::<LIMIT, _, _>(key, items, row)
    }
}
impl<const LIMIT: usize, I, F, C> Component for Rows<LIMIT, I, F>
where
    I: IntoIterator,
    F: FnMut(I::Item) -> C,
    C: Component,
{
    const DEMAND: Demand = C::DEMAND.repeated(LIMIT);
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.repeated(LIMIT);
    const DEMAND_USES_VIEWPORT: bool = C::DEMAND_USES_VIEWPORT;
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        C::demand_for_viewport(viewport).repeated(LIMIT)
    }
    fn render(mut self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        for (index, item) in self.1.into_iter().enumerate() {
            if index >= LIMIT {
                return Err(ui.business_limit(self.0));
            }
            ui.render_component(self.2(item))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::ScenePools;
    use crate::view::DraftTree;
    #[test]
    #[cfg(all(
        feature = "output-routing",
        feature = "scene-planner",
        not(target_os = "none")
    ))]
    fn output_plan_unions_sources_across_pages_and_bounds_inactive_rows() {
        use crate::geometry::Rgb565;
        use crate::input::UiAction;
        use crate::output::{Output, OutputValues, OutputView, Palette, Source, SourceValue};
        use crate::time::InstantMs;
        use crate::view::{App, Change};
        const COUNT: Source<i16> = Source::new(1);
        const LOAD: Source<i16> = Source::new(29);
        const TEXT: Output = crate::text_output!([n = COUNT], "{n}");
        const PROGRESS: Output = Output::progress(LOAD);
        const SLIDER_COLOR: Output = crate::output!(
            palette(NodeKind::Slider),
            [n = COUNT],
            Palette {
                foreground: Rgb565::new(n as u8, 0, 0),
                background: None,
                accent: Rgb565::new(0, 0, 0),
            }
        );

        struct Gauge<'a>(Key, OutputValues<'a>);
        impl Component for Gauge<'_> {
            const DEMAND: Demand = Demand::LEAF;
            const AUX_DEMAND: AuxDemand = AuxDemand::output(&PROGRESS);
            fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
                ui.output(self.0, NodeProps::new(), self.1, &PROGRESS)
            }
        }
        struct Pages;
        impl App for Pages {
            type Model = i16;
            type ViewState = ();
            type Msg = ();
            const OUTPUT_VIEW: Option<OutputView<i16, ()>> = Some(OutputView::new(
                |_| (),
                |n, _| Some(SourceValue::scalar(n)),
                |_, values, view| {
                    view.root(Key(1), crate::props::Props::new(), |ui| {
                        if ui.variant(false, &[false, true]) {
                            ui.show(None::<[Gauge<'_>; 3]>)
                        } else {
                            ui.output(Key(2), NodeProps::new(), values, &TEXT)?;
                            ui.output(Key(3), NodeProps::new(), values, &SLIDER_COLOR)
                        }
                    })
                },
            ));
            fn update(_: &mut i16, _: (), _: InstantMs) -> Change {
                Change::Unchanged
            }
            fn on_action(_: &i16, _: UiAction) -> Option<()> {
                None
            }
        }
        let plan = crate::scene::capacity_full::<Pages>(&5).unwrap();
        assert_eq!(plan.tree.nodes, 4);
        assert_eq!(plan.aux.property_bindings, 3);
        assert_eq!(plan.aux.output_sources, COUNT.mask() | LOAD.mask());
        let kinds = (1 << NodeKind::Label as u8) | (1 << NodeKind::ProgressBar as u8);
        assert_eq!(plan.aux.output_kinds, kinds);
        let slider_mask = 1 << NodeKind::Slider as u8;
        assert_eq!(AuxDemand::output(&SLIDER_COLOR).output_kinds, 0);
        assert_eq!(plan.aux.output_palette_kinds, slider_mask);
        assert_eq!(
            plan.aux.output_palette_kinds & crate::capacity::PALETTE_PATCH_KINDS,
            slider_mask
        );
        assert_eq!(
            plan.aux.node_kinds_mask,
            kinds | slider_mask | (1 << NodeKind::Root as u8)
        );
    }
    #[test]
    fn custom_container_rejects_first_visible_child_above_its_budget() {
        use crate::capacity::{MAX_CUSTOM_CHILDREN, MAX_NODES};
        if MAX_CUSTOM_CHILDREN + 3 > MAX_NODES {
            return;
        }
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut builder = ViewBuilder::new(&mut draft, &mut pools);
        let result = builder.root(Key(0), crate::props::Props::new(), |ui| {
            ui.custom_container(Key(1), NodeProps::new(), |c| {
                for i in 0..=MAX_CUSTOM_CHILDREN {
                    c.custom(Key(i as u32 + 2), NodeProps::new())?;
                }
                Ok(())
            })
        });
        assert_eq!(result, Err(BuildError::CustomChildren));
        assert_eq!(
            builder.operation_key(),
            Some(Key(MAX_CUSTOM_CHILDREN as u32 + 2))
        );
    }
}
