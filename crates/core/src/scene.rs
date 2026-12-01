//! A complete application view. The same declaration is used to build and size it.
use crate::{
    capacity::BuildError,
    component::{AuxDemand, Component, Demand, FullDemand},
    view::{Children, Key, NodeProps, ViewBuilder},
};

pub trait Scene {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError>;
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

struct Composed<C>(Key, NodeProps, C);

/// A root composed of bounded controls. Inactive branches participate through their types.
pub fn scene<C: Component>(key: Key, props: NodeProps, children: C) -> impl Scene {
    Composed(key, props, children)
}

impl<C: Component> Scene for Composed<C> {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        crate::component::root(out, self.0, self.1, self.2)
    }
    fn static_demand(&self) -> Option<Demand> {
        Some(C::DEMAND.enclosed())
    }
    fn static_full_demand(&self) -> Option<FullDemand> {
        Some(FullDemand {
            tree: C::DEMAND.enclosed(),
            aux: C::AUX_DEMAND,
        })
    }
}

struct Layout<F>(Key, NodeProps, F);

/// A scoped layout. Declare structural alternatives with `Children::variant` and
/// additive optional content with `Children::optional`. Pure style choices need neither.
pub fn layout<F>(key: Key, props: NodeProps, children: F) -> impl Scene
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

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
mod planning {
    use super::*;
    use crate::node::ScenePools;
    use crate::view::{App, DraftTree};
    use alloc::vec::Vec;

    /// Mixed-radix traversal of the alternatives encountered on this path.
    /// Nested selections may have completely different lengths on the next path.
    #[derive(Default)]
    pub(crate) struct Choices {
        path: Vec<usize>,
        widths: Vec<usize>,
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

    /// Evaluate every declared structural alternative. Errors stop the build.
    pub fn capacity<A: App>(model: &A::Model) -> Result<Demand, BuildError> {
        Ok(capacity_full::<A>(model)?.tree)
    }

    /// Evaluate every declared structural alternative, returning both tree and auxiliary pool peaks.
    pub fn capacity_full<A: App>(model: &A::Model) -> Result<FullDemand, BuildError> {
        let mut choices = Choices::default();
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let static_full = A::view(model).static_full_demand();
        let mut peak = static_full.map_or(Demand::EMPTY, |b| b.tree);
        let mut aux_peak = static_full.map_or(AuxDemand::EMPTY, |b| b.aux);
        loop {
            let mut out = ViewBuilder::new(&mut draft, &mut pools);
            out.choices = Some(&mut choices);
            A::view(model).build(&mut out)?;
            out.finish()?;
            let mut current = Demand {
                nodes: usize::from(draft.count),
                ..Demand::EMPTY
            };
            let mut node_kinds_mask = 0u32;
            let mut uses_icons = false;
            for node in &draft.nodes[..current.nodes] {
                node_kinds_mask |= 1u32 << (node.kind as u8);
                if node.props.icon != crate::view::IconKind::None
                    || matches!(
                        node.kind,
                        crate::view::NodeKind::Custom | crate::view::NodeKind::CustomContainer
                    )
                {
                    uses_icons = true;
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
                text_bytes: usize::from(pools.text_len)
                    .saturating_add(choices.reserved_aux.text_bytes),
                sparklines: usize::from(pools.sparklines.count())
                    .saturating_add(choices.reserved_aux.sparklines),
                node_kinds_mask: node_kinds_mask | choices.reserved_aux.node_kinds_mask,
                uses_icons: uses_icons || choices.reserved_aux.uses_icons,
            };
            peak = peak.alternative(current);
            aux_peak = aux_peak.alternative(current_aux);
            choices.reserved = Demand::EMPTY;
            choices.reserved_aux = AuxDemand::EMPTY;
            if !choices.advance() {
                return Ok(FullDemand {
                    tree: peak,
                    aux: aux_peak,
                });
            }
        }
    }
}

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
pub(crate) use planning::Choices;
#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
pub use planning::{capacity, capacity_full};
