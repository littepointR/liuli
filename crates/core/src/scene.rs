//! A complete application view. The same declaration is used to build and size it.
use crate::{
    capacity::BuildError,
    component::{AuxDemand, Component, Demand, FullDemand},
    props::{Props, Root},
    view::{Children, Key, ViewBuilder},
};

// Exceeding the small patch journal always uses normal full reconciliation.
#[doc(hidden)]
pub const LOCAL_PROPERTIES: usize = crate::capacity::MAX_PROPERTY_BINDINGS;

pub trait Scene<S = ()> {
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    fn output_owner(&self) -> Option<core::any::TypeId> {
        None
    }
    #[doc(hidden)]
    fn template(&self) -> usize {
        0
    }
    #[doc(hidden)]
    fn layout_state(&self) -> Option<&S> {
        None
    }
    #[doc(hidden)]
    fn properties(&self, _out: &mut dyn Properties) -> Result<(), BuildError> {
        Ok(())
    }

    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError>;

    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    #[doc(hidden)]
    fn planning_demand(&self) -> Option<FullDemand> {
        self.static_full_demand()
    }
    fn static_demand(&self) -> Option<Demand> {
        None
    }
    fn static_full_demand(&self) -> Option<FullDemand> {
        self.static_demand().map(|tree| FullDemand {
            tree,
            aux: AuxDemand::EMPTY,
        })
    }
}

/// Routes a mounted scene or fragment's semantic input using its current model.
/// Decoding does not build the scene, allocate nodes or run painters.
#[cfg(feature = "output-routing")]
pub trait ActionRoute<M> {
    fn dispatch(&self, event: crate::input::UiAction) -> Option<M>;
}

/// The widget supplies its content parent and the theme in force there.
/// Ordinary children inherit their enclosing declaration's theme.
#[cfg(feature = "output-routing")]
pub trait PageSlot<T> {
    type Theme;
    fn with_content<R>(
        &mut self,
        inherited: &T,
        content: impl FnOnce(&mut Children<'_, '_>, &Self::Theme) -> R,
    ) -> R;
}

#[cfg(feature = "output-routing")]
impl<T> PageSlot<T> for Children<'_, '_> {
    type Theme = T;
    fn with_content<R>(
        &mut self,
        inherited: &T,
        content: impl FnOnce(&mut Children<'_, '_>, &T) -> R,
    ) -> R {
        content(self, inherited)
    }
}

/// Children declared independently of a parent. The parent's output reader
/// initializes their bindings, including during capacity planning.
#[cfg(feature = "output-routing")]
pub trait Fragment<M, T = ()>: ActionRoute<M> {
    fn mount(
        self,
        ui: &mut Children<'_, '_>,
        theme: &T,
        values: crate::output::OutputValues<'_>,
    ) -> Result<(), BuildError>;
}

#[cfg(feature = "output-routing")]
struct Routed<B, D>(B, D);

#[cfg(feature = "output-routing")]
impl<B, D: Fn(crate::input::UiAction) -> Option<M>, M> ActionRoute<M> for Routed<B, D> {
    fn dispatch(&self, event: crate::input::UiAction) -> Option<M> {
        (self.1)(event)
    }
}

#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub fn fragment<B, D, M, T>(build: B, dispatch: D) -> impl Fragment<M, T>
where
    B: FnOnce(&mut Children<'_, '_>, &T, crate::output::OutputValues<'_>) -> Result<(), BuildError>,
    D: Fn(crate::input::UiAction) -> Option<M>,
{
    Routed(build, dispatch)
}

#[cfg(feature = "output-routing")]
impl<B, D, M, T> Fragment<M, T> for Routed<B, D>
where
    B: FnOnce(&mut Children<'_, '_>, &T, crate::output::OutputValues<'_>) -> Result<(), BuildError>,
    D: Fn(crate::input::UiAction) -> Option<M>,
{
    fn mount(
        self,
        ui: &mut Children<'_, '_>,
        theme: &T,
        values: crate::output::OutputValues<'_>,
    ) -> Result<(), BuildError> {
        (self.0)(ui, theme, values)
    }
}

#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub fn routed_scene<B, D, M>(build: B, dispatch: D) -> impl Scene + ActionRoute<M>
where
    B: FnOnce(&mut ViewBuilder<'_>) -> Result<(), BuildError>,
    D: Fn(crate::input::UiAction) -> Option<M>,
{
    Routed(build, dispatch)
}

#[cfg(feature = "output-routing")]
impl<B, D> Scene for Routed<B, D>
where
    B: FnOnce(&mut ViewBuilder<'_>) -> Result<(), BuildError>,
{
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        (self.0)(out)
    }
}

// Each monomorphization has its own closure type. The closure captures no
// data, so its TypeId is available even for an app with borrowed model data.
#[cfg(feature = "output-routing")]
pub(crate) fn app_owner<A: ?Sized>() -> core::any::TypeId {
    core::any::Any::type_id(&|| core::marker::PhantomData::<*const A>)
}

#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub fn owns_output<A: crate::view::App>(scene: &impl Scene<A::ViewState>) -> bool {
    scene.output_owner() == Some(app_owner::<A>())
}

/// Values declared by a scene, keyed by their mounted controls. The same declaration
/// initializes the full layout and supplies subsequent property transactions.
pub trait Properties {
    /// Capacity planning also visits the alternate pages declared by the layout.
    fn planning(&self) -> bool {
        false
    }
    fn text(&mut self, key: Key, value: core::fmt::Arguments<'_>) -> Result<(), BuildError>;
    /// Text stored by a built-in text-bearing node. The renderer keeps its text slot.
    fn text_for(
        &mut self,
        key: Key,
        kind: crate::view::NodeKind,
        text: core::fmt::Arguments<'_>,
    ) -> Result<(), BuildError> {
        if kind == crate::view::NodeKind::Label {
            self.text(key, text)
        } else {
            Err(BuildError::InvalidKind)
        }
    }
    #[cfg(feature = "output-routing")]
    fn slider(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        self.value(key, crate::view::NodeKind::Slider, value)
    }
    #[cfg(not(feature = "output-routing"))]
    fn slider(&mut self, key: Key, value: i16) -> Result<(), BuildError>;
    #[cfg(feature = "output-routing")]
    fn samples(
        &mut self,
        _key: Key,
        _copy: &dyn Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn samples_for(
        &mut self,
        key: Key,
        kind: crate::view::NodeKind,
        copy: &dyn Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        if kind == crate::view::NodeKind::Sparkline {
            self.samples(key, copy)
        } else {
            Err(BuildError::InvalidKind)
        }
    }
    #[cfg(feature = "output-routing")]
    fn widget(
        &mut self,
        _key: Key,
        _kind: crate::view::NodeKind,
        _update: crate::output::LeafUpdate<'_>,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn value(
        &mut self,
        _key: Key,
        _kind: crate::view::NodeKind,
        _value: i16,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn checked(
        &mut self,
        _key: Key,
        _kind: crate::view::NodeKind,
        _value: bool,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn foreground(
        &mut self,
        _key: Key,
        _kind: crate::view::NodeKind,
        _value: crate::geometry::Rgb565,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn palette(
        &mut self,
        _key: Key,
        _kind: crate::view::NodeKind,
        _value: crate::output::Palette,
    ) -> Result<(), BuildError> {
        Err(BuildError::InvalidKind)
    }
    #[cfg(feature = "output-routing")]
    fn progress(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        self.value(key, crate::view::NodeKind::ProgressBar, value)
    }
    #[cfg(feature = "output-routing")]
    fn toggle(&mut self, key: Key, checked: bool) -> Result<(), BuildError> {
        self.checked(key, crate::view::NodeKind::Toggle, checked)
    }
}

struct Bound<S, P> {
    state: S,
    layout: fn(&S, &mut ViewBuilder<'_>) -> Result<(), BuildError>,
    properties: P,
}

/// The layout function receives only its comparable inputs. Include structural
/// alternatives (including locale, style and viewport policy) in those inputs.
/// Declare model-dependent label text and slider values in `properties`.
pub fn property_scene<S, P>(
    state: S,
    layout: fn(&S, &mut ViewBuilder<'_>) -> Result<(), BuildError>,
    properties: P,
) -> impl Scene<S>
where
    P: Fn(&mut dyn Properties) -> Result<(), BuildError>,
{
    Bound {
        state,
        layout,
        properties,
    }
}

impl<S, P: Fn(&mut dyn Properties) -> Result<(), BuildError>> Scene<S> for Bound<S, P> {
    fn template(&self) -> usize {
        self.layout as usize
    }
    fn layout_state(&self) -> Option<&S> {
        Some(&self.state)
    }
    fn properties(&self, out: &mut dyn Properties) -> Result<(), BuildError> {
        (self.properties)(out)
    }
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        (self.layout)(&self.state, out)?;
        (self.properties)(out)
    }
}

struct Composed<C>(Key, Props<Root>, C);

/// A root composed of bounded controls. Inactive branches participate through their types.
pub fn scene<C: Component>(key: Key, props: Props<Root>, children: C) -> impl Scene {
    Composed(key, props, children)
}

impl<C: Component> Scene for Composed<C> {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if out.choices.is_some() {
            let full = out.component_demand::<C>().enclosed();
            out.choices.as_deref_mut().unwrap().root_demand = Some(full);
        }
        crate::component::root(out, self.0, self.1, self.2)
    }
    // The builder records the complete root bound for its actual viewport.
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    fn planning_demand(&self) -> Option<FullDemand> {
        None
    }
    fn static_demand(&self) -> Option<Demand> {
        Some(C::DEMAND.enclosed())
    }
    fn static_full_demand(&self) -> Option<FullDemand> {
        (C::AUX_DEMAND.text_bytes != usize::MAX).then_some(FullDemand {
            tree: C::DEMAND.enclosed(),
            aux: C::AUX_DEMAND,
        })
    }
}

struct Layout<F>(Key, Props<Root>, F);

/// Builder for the expression form of `page!`, including projected and page-scoped views.
#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub fn from_builder<F>(build: F) -> impl Scene
where
    F: FnOnce(&mut ViewBuilder<'_>) -> Result<(), BuildError>,
{
    struct Built<F>(F);
    impl<F: FnOnce(&mut ViewBuilder<'_>) -> Result<(), BuildError>> Scene for Built<F> {
        fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
            (self.0)(out)
        }
    }
    Built(build)
}

/// A scoped layout. Declare structural alternatives with `Children::variant` and
/// additive optional content with `Children::optional`. Pure style choices need neither.
pub fn layout<F>(key: Key, props: Props<Root>, children: F) -> impl Scene
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    Layout(key, props, children)
}

impl<F> Scene for Layout<F>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        out.root(self.0, self.1, self.2)
    }
}

/// Record theme construction demand even when a custom widget reads its defaults directly.
#[doc(hidden)]
#[inline]
pub fn observe_theme_overrides(count: usize) {
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    planning::THEME_PEAK.update(|peak| peak.max(count));
    #[cfg(not(all(feature = "scene-planner", not(target_os = "none"))))]
    let _ = count;
}

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
mod planning {
    use super::*;
    use crate::node::ScenePools;
    use crate::view::{App, DraftTree, NodeKind};
    use alloc::vec::Vec;
    extern crate std;
    std::thread_local! {
        pub(super) static THEME_PEAK: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }

    /// Mixed-radix traversal of the alternatives encountered on this path.
    /// Nested selections may have completely different lengths on the next path.
    #[derive(Default)]
    pub(crate) struct Choices {
        path: Vec<usize>,
        widths: Vec<usize>,
        pub(crate) root_demand: Option<FullDemand>,
        pub(crate) reserved: Demand,
        pub(crate) reserved_aux: AuxDemand,
    }
    impl Choices {
        pub(crate) fn select(&mut self, count: usize) -> usize {
            let index = self.widths.len();
            self.widths.push(count);
            *self.path.get(index).unwrap_or(&0)
        }
        fn advance(&mut self) -> bool {
            self.path.resize(self.widths.len(), 0);
            while let Some(width) = self.widths.pop() {
                let last = self.path.last_mut().unwrap();
                *last += 1;
                if *last < width {
                    self.widths.clear();
                    return true;
                }
                self.path.pop();
            }
            false
        }
    }

    use crate::geometry::Size;

    /// Evaluate every declared alternative of a viewport-independent scene.
    pub fn capacity<A: App>(model: &A::Model) -> Result<Demand, BuildError> {
        Ok(capacity_full::<A>(model)?.tree)
    }

    /// Evaluate a viewport-independent scene. Responsive scenes require [`capacity_full_for`].
    pub fn capacity_full<A: App>(model: &A::Model) -> Result<FullDemand, BuildError> {
        plan::<A>(model, None, None)
    }

    /// Evaluate all declared structural alternatives using the product viewport.
    /// Combine the peaks across supported sizes and application modes.
    pub fn capacity_full_for<A: App>(
        model: &A::Model,
        viewport: Size,
    ) -> Result<FullDemand, BuildError> {
        plan::<A>(model, Some(viewport), None)
    }

    /// Evaluate a scene whose structure also depends on the installed fonts.
    pub fn capacity_full_with_fonts<A: App>(
        model: &A::Model,
        viewport: Size,
        fonts: &(impl crate::layout::TextMeasurer + ?Sized),
    ) -> Result<FullDemand, BuildError> {
        plan::<A>(model, Some(viewport), Some(&|font| fonts.line_height(font)))
    }

    fn check_page_limits<A: App>(model: &A::Model, demand: &FullDemand) -> Result<(), BuildError> {
        let Some(limits) = std::env::var_os("LIULI_PAGE_LIMITS") else { return Ok(()) };
        let tree = &demand.tree;
        let aux = &demand.aux;
        for entry in limits.to_string_lossy().split_ascii_whitespace() {
            let Some((name, value)) = entry.split_once('=') else { continue };
            let (resource, required) = match name {
                "MAX_NODES" => ("nodes", tree.nodes),
                "MAX_DEPTH" => ("depth", tree.depth),
                "TEXT_SLOTS_LIMIT" => ("text slots", tree.text_slots),
                "MAX_TEXT_BYTES" => ("text bytes", aux.text_bytes),
                "MAX_LAYOUT_EXTRAS" => ("layout extras", aux.layout_extras),
                "MAX_EFFECTS" => ("effects", aux.effects),
                "MAX_MODALS" => ("overlays", aux.overlays),
                "MAX_SPARKLINES" => ("sparklines", aux.sparklines),
                "MAX_PART_STYLES" => ("part styles", aux.part_styles),
                "MAX_PART_STATES" => ("part states", aux.part_states),
                "MAX_THEME_OVERRIDES" => ("theme overrides", aux.theme_overrides.unwrap_or(0)),
                // Smaller output journals can reconcile the scene instead.
                _ => continue,
            };
            let available = value.parse().expect("integer board capacity");
            check_limit::<A>(model, resource, required, available)?;
        }
        Ok(())
    }

    fn check_limit<A: App>(model: &A::Model, resource: &'static str, required: usize, available: usize)
        -> Result<(), BuildError>
    {
        if required <= available { return Ok(()); }
        Err(BuildError::PageCapacity {
            app: core::any::type_name::<A>(), page: A::page_id(model), resource, required, available,
        })
    }

    /// Apply the command ceiling to a host render made by the board's planner.
    #[doc(hidden)]
    pub fn command_limit() -> Option<usize> {
        std::env::var("LIULI_PAGE_LIMITS").ok()?.split_ascii_whitespace()
            .find_map(|entry| entry.strip_prefix("MAX_COMMANDS=")?.parse().ok())
    }

    #[doc(hidden)]
    pub fn check_commands<A: App>(model: &A::Model, required: usize, available: usize)
        -> Result<(), BuildError>
    {
        check_limit::<A>(model, "paint commands", required, available)
    }

    fn plan<A: App>(
        model: &A::Model,
        viewport: Option<Size>,
        line_height: Option<&dyn Fn(crate::view::FontId) -> u32>,
    ) -> Result<FullDemand, BuildError> {
        let mut choices = Choices::default();
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let scene = A::view(model);
        let static_full = scene.planning_demand();
        let mut peak = static_full.map_or(Demand::EMPTY, |b| b.tree);
        let mut aux_peak = static_full.map_or(AuxDemand::EMPTY, |b| b.aux);
        // Only the application declaration certifies a closed topology.
        #[cfg(feature = "output-routing")]
        let fixed_layout =
            A::OUTPUT_VIEW.is_some_and(|p| p.is_fixed()) && super::owns_output::<A>(&scene);
        #[cfg(not(feature = "output-routing"))]
        let fixed_layout = false;
        let mut ranges = if fixed_layout {
            crate::component::RangePlan::DEFAULT
        } else {
            crate::component::RangePlan::Inline
        };
        loop {
            let mut out = ViewBuilder::new(&mut draft, &mut pools)
                .with_viewport(viewport.unwrap_or_default());
            if let Some(measure) = line_height {
                out = out.with_font_line_height(measure);
            }
            out.extra_text = Some(0);
            out.choices = Some(&mut choices);
            // The model may already contain properties resolved before A::view.
            // Keep that construction peak as a floor, and isolate sibling plans.
            let outer_peak = THEME_PEAK.get();
            let result = A::view(model).build(&mut out);
            let theme_overrides = THEME_PEAK.replace(outer_peak);
            if viewport.is_none() && out.viewport_read.get() {
                return Err(BuildError::ViewportRequired);
            }
            if line_height.is_none() && out.fonts_read.get() {
                return Err(BuildError::FontsRequired);
            }
            result?;
            let output_sources = out.output_sources;
            let output_kinds = out.output_kinds;
            let output_palette_kinds = out.output_palette_kinds;
            let output_behavior_kinds = out.output_behavior_kinds;
            let output_widget_kinds = out.output_widget_kinds;
            let output_selectors = out.output_selectors;
            ranges = ranges.merge(out.ranges);
            let extra_text = out.extra_text.unwrap();
            out.finish()?;
            let mut current = Demand {
                nodes: usize::from(draft.count),
                ..Demand::EMPTY
            };
            let mut node_kinds_mask = 0u32;
            let mut content_icon_kinds = 0;
            let mut part_states = choices.reserved_aux.part_states;
            let mut animation_tail = choices.reserved_aux.animation_tail;
            for (index, node) in draft.nodes[..current.nodes].iter().enumerate() {
                part_states = part_states.max(usize::from(pools.part_styles.get(index).rule_count));
                animation_tail |= node.motion.state() != crate::view::MotionState::None
                    && pools.part_styles.get(index).animation_tail;
                let kind_bit = 1u32 << (node.kind as u8);
                node_kinds_mask |= kind_bit;
                if node.props.icon != crate::view::IconKind::None
                    && matches!(
                        node.kind,
                        NodeKind::Label | NodeKind::Button | NodeKind::Tab
                    )
                {
                    content_icon_kinds |= kind_bit;
                }
                current.text_slots += usize::from(node.kind.uses_text_slot());
                let mut depth = 1;
                let mut parent = node.parent;
                while let Some(slot) = parent.get() {
                    depth += 1;
                    parent = draft.nodes[slot].parent;
                }
                current.depth = current.depth.max(depth);
            }
            current.nodes += choices.reserved.nodes;
            current.text_slots += choices.reserved.text_slots;
            current.depth = current.depth.max(choices.reserved.depth);
            let current_aux = AuxDemand {
                property_bindings: draft.property_count + choices.reserved_aux.property_bindings,
                output_route_modes: {
                    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
                    let fixed = draft
                        .fixed_page()
                        .and_then(|p| p.active_sources())
                        .is_some();
                    #[cfg(not(all(liuli_output_routes, liuli_fixed_routes)))]
                    let fixed = false;
                    let mounted = if output_sources == 0 {
                        0
                    } else if fixed {
                        1
                    } else {
                        2
                    };
                    mounted | choices.reserved_aux.output_route_modes
                },
                output_sources: output_sources | choices.reserved_aux.output_sources,
                output_kinds: output_kinds | choices.reserved_aux.output_kinds,
                output_behavior_kinds: output_behavior_kinds
                    | choices.reserved_aux.output_behavior_kinds,
                output_widget_kinds: output_widget_kinds | choices.reserved_aux.output_widget_kinds,
                output_selectors: output_selectors | choices.reserved_aux.output_selectors,
                ranges,
                animation_tail,
                part_states,
                theme_overrides: Some(
                    theme_overrides.max(choices.reserved_aux.theme_overrides.unwrap_or(0)),
                ),
                output_palette_kinds: output_palette_kinds
                    | choices.reserved_aux.output_palette_kinds,
                effects: pools
                    .effects
                    .len()
                    .saturating_add(choices.reserved_aux.effects),
                part_styles: pools
                    .part_styles
                    .used_count()
                    .saturating_add(choices.reserved_aux.part_styles),
                layout_extras: pools
                    .layout_extras
                    .len()
                    .saturating_add(choices.reserved_aux.layout_extras),
                overlays: draft
                    .overlay_count()
                    .saturating_add(choices.reserved_aux.overlays),
                text_bytes: usize::from(pools.text_len).saturating_add(extra_text),
                sparklines: usize::from(pools.sparklines.count())
                    .saturating_add(choices.reserved_aux.sparklines),
                node_kinds_mask: node_kinds_mask | choices.reserved_aux.node_kinds_mask,
                fixed_node_kinds: fixed_layout,
                content_icon_kinds: content_icon_kinds | choices.reserved_aux.content_icon_kinds,
            };
            // A property scene can mount a typed component root inside its layout
            // function. Its static bound may exceed the currently selected branch.
            if let Some(declared) = choices.root_demand.take() {
                peak = peak.alternative(declared.tree);
                aux_peak = aux_peak.alternative(declared.aux);
            }
            peak = peak.alternative(current);
            aux_peak = aux_peak.alternative(current_aux);
            choices.reserved = Demand::EMPTY;
            choices.reserved_aux = AuxDemand::EMPTY;
            if !choices.advance() {
                aux_peak.ranges = ranges;
                aux_peak.fixed_node_kinds = fixed_layout;
                let demand = FullDemand {
                    tree: peak,
                    aux: aux_peak,
                };
                check_page_limits::<A>(model, &demand)?;
                return Ok(demand);
            }
        }
    }
}

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
pub(crate) use planning::Choices;
#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
pub use planning::{capacity, capacity_full, capacity_full_for, capacity_full_with_fonts};
#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
#[doc(hidden)]
pub use planning::{check_commands, command_limit};
