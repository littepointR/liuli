//! Composable, allocation-free descriptions of a view's maximum live tree.
//! A component's type describes all branches, even when the initial model is empty.
use crate::capacity::BuildError;
use crate::view::{Children, Key, NodeKind, NodeProps, ViewBuilder};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Demand {
    pub nodes: usize,
    pub text_slots: usize,
    /// Root and leaf each count as one level.
    pub depth: usize,
}

/// Auxiliary fixed-capacity pool peaks derived alongside [`Demand`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuxDemand {
    pub effects: usize,
    pub part_styles: usize,
    pub layout_extras: usize,
    pub overlays: usize,
    pub text_bytes: usize,
    pub sparklines: usize,
    pub node_kinds_mask: u32,
    pub uses_icons: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FullDemand {
    pub tree: Demand,
    pub aux: AuxDemand,
}

impl AuxDemand {
    pub const EMPTY: Self = Self {
        effects: 0,
        part_styles: 0,
        layout_extras: 0,
        overlays: 0,
        text_bytes: 0,
        sparklines: 0,
        node_kinds_mask: 0,
        uses_icons: false,
    };
    pub const fn with_effects(mut self, effects: usize) -> Self {
        self.effects = effects;
        self
    }
    pub const fn with_part_styles(mut self, part_styles: usize) -> Self {
        self.part_styles = part_styles;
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
            effects: self.effects.saturating_add(other.effects),
            part_styles: self.part_styles.saturating_add(other.part_styles),
            layout_extras: self.layout_extras.saturating_add(other.layout_extras),
            overlays: self.overlays.saturating_add(other.overlays),
            text_bytes: self.text_bytes.saturating_add(other.text_bytes),
            sparklines: self.sparklines.saturating_add(other.sparklines),
            node_kinds_mask: self.node_kinds_mask | other.node_kinds_mask,
            uses_icons: self.uses_icons || other.uses_icons,
        }
    }
    pub const fn alternative(self, other: Self) -> Self {
        Self {
            effects: maximum(self.effects, other.effects),
            part_styles: maximum(self.part_styles, other.part_styles),
            layout_extras: maximum(self.layout_extras, other.layout_extras),
            overlays: maximum(self.overlays, other.overlays),
            text_bytes: maximum(self.text_bytes, other.text_bytes),
            sparklines: maximum(self.sparklines, other.sparklines),
            node_kinds_mask: self.node_kinds_mask | other.node_kinds_mask,
            uses_icons: self.uses_icons || other.uses_icons,
        }
    }
    pub const fn repeated(self, limit: usize) -> Self {
        if limit == 0 {
            Self::EMPTY
        } else {
            Self {
                effects: self.effects.saturating_mul(limit),
                part_styles: self.part_styles.saturating_mul(limit),
                layout_extras: self.layout_extras.saturating_mul(limit),
                overlays: self.overlays.saturating_mul(limit),
                text_bytes: self.text_bytes.saturating_mul(limit),
                sparklines: self.sparklines.saturating_mul(limit),
                node_kinds_mask: self.node_kinds_mask,
                uses_icons: self.uses_icons,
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

const fn maximum(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// Third-party composite controls can return `impl Component` built with these
/// combinators. Implementors rendering imperatively must bound every emitted branch.
pub trait Component {
    const DEMAND: Demand;
    const AUX_DEMAND: AuxDemand = AuxDemand::EMPTY;
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError>;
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
impl<
    const EFFECTS: usize,
    const PART_STYLES: usize,
    const LAYOUT_EXTRAS: usize,
    const OVERLAYS: usize,
    C: Component,
> Component for WithAux<EFFECTS, PART_STYLES, LAYOUT_EXTRAS, OVERLAYS, C>
{
    const DEMAND: Demand = C::DEMAND;
    const AUX_DEMAND: AuxDemand = C::AUX_DEMAND.siblings(AuxDemand {
        effects: EFFECTS,
        part_styles: PART_STYLES,
        layout_extras: LAYOUT_EXTRAS,
        overlays: OVERLAYS,
        text_bytes: 0,
        sparklines: 0,
        node_kinds_mask: 0,
        uses_icons: false,
    });
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        self.0.render(ui)
    }
}

pub(crate) fn root<C: Component>(
    out: &mut ViewBuilder<'_>,
    key: Key,
    props: NodeProps,
    children: C,
) -> Result<(), BuildError> {
    const {
        let d = C::DEMAND.enclosed();
        let a = C::AUX_DEMAND;
        assert!(
            !crate::capacity::PLANNED
                || (d.nodes <= crate::capacity::MAX_NODES
                    && d.depth <= crate::capacity::MAX_DEPTH
                    && d.text_slots <= crate::capacity::MAX_TEXT_SLOTS
                    && a.effects <= crate::capacity::MAX_EFFECTS
                    && a.part_styles <= crate::capacity::MAX_PART_STYLES
                    && a.layout_extras <= crate::capacity::MAX_LAYOUT_EXTRAS
                    && a.text_bytes <= crate::capacity::MAX_TEXT_BYTES
                    && a.overlays <= crate::node::OVERLAY_POOL),
            "target component declaration exceeds the host capacity plan"
        );
    }
    out.root(key, props, |ui| children.render(ui))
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
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        for child in self {
            child.render(ui)?;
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
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.branch(self.0, self.1, self.2(), |ui| self.3.render(ui))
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
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        ui.overlay(self.0, self.1, self.2(), |ui| self.3.render(ui))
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
            fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
                $(self.$field.render(ui)?;)+ Ok(())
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
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if let Some(component) = self {
            component.render(ui)?;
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
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        match self {
            Self::First(a) => a.render(ui),
            Self::Second(b) => b.render(ui),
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
    fn render(mut self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        for (index, item) in self.1.into_iter().enumerate() {
            if index >= LIMIT {
                return Err(ui.business_limit(self.0));
            }
            self.2(item).render(ui)?;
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
    fn custom_container_rejects_first_visible_child_above_its_budget() {
        use crate::capacity::{MAX_CUSTOM_CHILDREN, MAX_NODES};
        if MAX_CUSTOM_CHILDREN + 3 > MAX_NODES {
            return;
        }
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut builder = ViewBuilder::new(&mut draft, &mut pools);
        let result = builder.root(Key(0), NodeProps::new(), |ui| {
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
