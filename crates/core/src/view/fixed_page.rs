//! A fixed page describes its node order, literal properties and binding targets once.
use super::{Children, FixedNode, FixedTree, Key, NodeKind, NodeProps, ViewBuilder};
use crate::{
    capacity::BuildError,
    output::{Output, OutputValues},
    props::{Appearance, Column, FixedLeaf, PageTheme, Props, Root},
};

type Outputs = [Option<&'static Output>; 2];

/// A node in a fixed page's preorder. Parent keys are resolved at compile time.
/// The macro uses this array internally; callers cannot supply the array.
///
/// ```compile_fail
/// use liuli_core::{fixed_page, props::Props, view::{fixed_page::PageNode, Key}};
/// fixed_page! { static OLD = [PageNode::root(Key(1), Props::new())]; }
/// ```
#[derive(Copy, Clone)]
pub struct PageNode {
    node: FixedNode,
    base: NodeProps,
    appearance: Option<Appearance>,
    outputs: Outputs,
}

impl PageNode {
    /// Declare the root with the properties accepted by a root container.
    pub const fn root(key: Key, props: Props<Root>) -> Self {
        Self {
            node: FixedNode::root(key),
            appearance: Some(props.appearance),
            base: props.container_props(),
            outputs: [None; 2],
        }
    }

    #[doc(hidden)]
    pub const fn raw_root(key: Key, props: NodeProps) -> Self {
        Self {
            node: FixedNode::root(key),
            appearance: None,
            base: props,
            outputs: [None; 2],
        }
    }

    pub const fn column(key: Key, parent: Key, props: Props<Column>) -> Self {
        Self {
            appearance: Some(props.appearance),
            ..Self::child(key, parent, NodeKind::Column, props.container_props())
        }
    }

    /// Declare a low-level child using the native node property record.
    pub const fn child(key: Key, parent: Key, kind: NodeKind, props: NodeProps) -> Self {
        Self {
            node: FixedNode::child(key, kind, parent),
            appearance: None, // Raw nodes carry a complete native declaration.
            base: props,
            outputs: [None; 2],
        }
    }

    pub const fn leaf(key: Key, parent: Key, leaf: FixedLeaf) -> Self {
        Self {
            node: FixedNode::child(key, leaf.kind(), parent),
            appearance: Some(leaf.appearance),
            base: leaf.props(),
            outputs: leaf.programs(),
        }
    }
    #[doc(hidden)]
    pub const fn named(key: Key, parent: Key, kind: NodeKind, props: NodeProps) -> Self {
        Self {
            appearance: Some(Appearance::EMPTY),
            ..Self::child(key, parent, kind, props)
        }
    }
    #[doc(hidden)]
    pub const fn literals(&mut self, explicit: u32) -> &mut NodeProps {
        if let Some(appearance) = &mut self.appearance {
            appearance.fields |= explicit;
        }
        &mut self.base
    }
    #[doc(hidden)]
    pub const fn with_output(mut self, program: &'static Output) -> Self {
        assert!(
            self.add_output(program),
            "wrong output target or overlapping output properties"
        );
        self
    }
    #[doc(hidden)]
    pub fn try_output(mut self, program: &'static Output) -> Result<Self, BuildError> {
        if self.add_output(program) {
            Ok(self)
        } else {
            Err(BuildError::InvalidKind)
        }
    }
    const fn add_output(&mut self, program: &'static Output) -> bool {
        let slot = program.uses_palette() as usize;
        if self.node.kind().is_container()
            || self.node.kind() as u8 != program.kind() as u8
            || self.outputs[slot].is_some()
            || matches!(self.outputs[1-slot],Some(p) if p.uses_widget() || program.uses_widget())
        {
            return false;
        }
        self.outputs[slot] = Some(program);
        true
    }
    #[doc(hidden)]
    pub fn mount_empty(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: &dyn PageTheme,
        values: OutputValues<'_>,
    ) -> Result<(), BuildError> {
        let kind = self.node.kind();
        let props = self.styled(theme);
        if kind.is_container() {
            ui.container(key, kind, props, |_| Ok(()))
        } else {
            ui.leaf(key, kind, props)?;
            let slot = usize::from(ui.builder.draft.count) - 1;
            for program in self.outputs.iter().flatten() {
                ui.mount_output(slot, key, values, program)?;
            }
            Ok(())
        }
    }
    #[doc(hidden)]
    pub fn mount_container<'a>(
        &self,
        ui: &mut Children<'a, '_>,
        key: Key,
        theme: &dyn PageTheme,
        children: impl FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        ui.container(key, self.node.kind(), self.styled(theme), children)
    }
    #[doc(hidden)]
    pub fn mount_root<'a>(
        &self,
        out: &mut ViewBuilder<'a>,
        key: Key,
        theme: &dyn PageTheme,
        children: impl FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        out.scoped_container(key, NodeKind::Root, self.styled(theme), children)
    }
    #[doc(hidden)]
    pub fn styled(&self, theme: &dyn PageTheme) -> NodeProps {
        let mut props = self.base;
        if let Some(mut appearance) = self.appearance {
            appearance.apply(self.node.kind(), &mut props, theme);
        }
        if let Some(transitions) = props.transitions {
            transitions.apply(self.node.kind(), &mut props, theme.transition_defaults());
        }
        props
    }
    pub(super) const fn base(&self) -> &NodeProps {
        &self.base
    }

    fn project<const N: usize, D: PageDefinition<N>>(
        slot: usize,
        kind: NodeKind,
        range: super::NumericRange,
        theme: &dyn PageTheme,
    ) -> NodeProps {
        let mut props = NodeProps::page_literal::<N, D>(slot, range);
        let declaration = const {
            let mut fields = [None; N];
            let mut i = 0;
            while i < N {
                fields[i] = D::NODES[i].appearance;
                i += 1;
            }
            fields
        }[slot];
        if let Some(mut appearance) = declaration {
            appearance.apply(kind, &mut props, theme);
        }
        if let Some(transitions) = props.transitions {
            transitions.apply(kind, &mut props, theme.transition_defaults());
        }
        props
    }
}

#[doc(hidden)]
pub trait PageDefinition<const N: usize> {
    const NODES: [PageNode; N];
}

/// A range-bearing declaration slot, in preorder. The generated macro keeps
/// exactly one row for each non-default numeric payload.
#[derive(Copy, Clone)]
struct PageRange {
    slot: crate::capacity::RawSlot,
    #[cfg(liuli_indexed_ranges)]
    index: u8,
    #[cfg(any(not(liuli_fixed_ranges), liuli_direct_ranges))]
    value: super::NumericRange,
}

// A declaration may be checked against a smaller, explicitly supplied node
// budget. Slots beyond that budget cannot mount and must never alias a live slot.
const fn page_slot(slot: usize) -> crate::capacity::RawSlot {
    if slot < crate::capacity::MAX_NODES {
        slot as crate::capacity::RawSlot
    } else {
        crate::capacity::RawSlot::MAX
    }
}

const fn page_ranges<const N: usize, const K: usize>(nodes: &[PageNode; N]) -> [PageRange; K] {
    let mut result = [PageRange {
        slot: 0,
        #[cfg(liuli_indexed_ranges)]
        index: 0,
        #[cfg(any(not(liuli_fixed_ranges), liuli_direct_ranges))]
        value: super::NumericRange::DEFAULT,
    }; K];
    let mut i = 0;
    let mut item = 0;
    while i < N {
        let value = nodes[i].base.numeric_range();
        if !value.same(super::NumericRange::DEFAULT) {
            result[item] = PageRange {
                slot: page_slot(i),
                // Zero marks a literal outside an explicitly supplied product
                // plan. Mounting rejects it, even if that page was never sampled.
                #[cfg(liuli_indexed_ranges)]
                index: match value.table_index() {
                    Some(index) => index,
                    None => 0,
                },
                #[cfg(any(not(liuli_fixed_ranges), liuli_direct_ranges))]
                value,
            };
            item += 1;
        }
        i += 1;
    }
    assert!(item == K);
    result
}

impl PageRange {
    fn value(self) -> Option<super::NumericRange> {
        #[cfg(liuli_indexed_ranges)]
        {
            let i = self.index.checked_sub(1)?;
            Some(crate::capacity::FIXED_NUMERIC_RANGES[usize::from(i)])
        }
        #[cfg(all(liuli_fixed_ranges, not(liuli_page_ranges)))]
        {
            None
        }
        #[cfg(any(not(liuli_fixed_ranges), liuli_direct_ranges))]
        {
            Some(self.value)
        }
    }
}

#[cfg(liuli_page_ranges)]
#[inline]
fn range_at(rows: &[PageRange], slot: usize) -> super::NumericRange {
    rows.binary_search_by_key(&slot, |row| usize::from(row.slot))
        .ok()
        .and_then(|i| rows[i].value())
        .unwrap_or(super::NumericRange::DEFAULT)
}

/// Declare a fixed page whose constant properties can be shared across nodes.
/// The page is the root. Children are stored in preorder; braces determine
/// parentage. `NAME!();` inside an `App` impl connects the page's inputs and events.
///
/// ```
/// use liuli_core::{fixed_page, view::Key};
///
/// fixed_page! {
///     pub page STATUS(Key(1)) {
///         Column(Key(2)) {
///             gap: 4;
///             Label(Key(3)) { text: "Ready"; }
///             Button(Key(4)) { text: "Start"; }
///         }
///     }
/// }
/// ```
///
/// `for i in 0..COUNT { ... }` repeats at compile time. `Native(KEY) { kind: …;
/// props: …; }` embeds a native [`NodeKind`] with [`NodeProps`].
///
/// ```compile_fail
/// use liuli_core::{fixed_page, view::Key};
/// fixed_page! { page BAD { Label { range: 0..=10; } } }
/// ```
///
/// ```compile_fail
/// use liuli_core::fixed_page;
/// fixed_page! { page BAD { Button { changed(v) => v; } } }
/// ```
///
/// ```compile_fail
/// use liuli_core::{fixed_page, output_sources};
/// struct Model { level: i16 }
/// output_sources! { struct Fields for Model { Level: i16 => level } }
/// fixed_page! { page BAD { inputs: Fields; Slider { value: missing; } } }
/// ```
///
/// ```compile_fail
/// use liuli_core::fixed_page;
/// fn variable(count: usize) {
///     fixed_page! { page BAD { for i in 0..count { Label {} } } }
/// }
/// ```
#[macro_export]
macro_rules! fixed_page {
    ($($page:tt)*) => {
        $crate::output::page_declaration! { [$crate] $($page)* }
    };
}

/// A page with runtime structure, keyed rows and composable widgets.
/// Uses the same node and action syntax as [`fixed_page!`]. Fixed declarations
/// still produce a [`FixedPage`]. Runtime rows require a stable root key.
///
/// ```compile_fail
/// use liuli_core::page;
/// page! { page INVALID { for i in 0..3 bounded(3) { Button { } } } }
/// ```
///
/// ```compile_fail
/// use liuli_core::page;
/// page! { page INVALID { Toggle { toggled => (); toggled => (); } } }
/// ```
#[macro_export]
macro_rules! page {
    (interactions($model:ident) { $($routes:tt)* }) => {
        $crate::output::interaction_declaration! { [$crate] $model { $($routes)* } }
    };
    ($($page:tt)*) => {
        $crate::output::dynamic_declaration! { [$crate] $($page)* }
    };
}

impl PageNode {
    #[doc(hidden)]
    pub const fn range_count(nodes: &[Self]) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            if !nodes[i]
                .base
                .numeric_range()
                .same(super::NumericRange::DEFAULT)
            {
                count += 1;
            }
            i += 1;
        }
        count
    }

    #[doc(hidden)]
    pub const fn binding_count(nodes: &[Self]) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            count +=
                nodes[i].outputs[0].is_some() as usize + nodes[i].outputs[1].is_some() as usize;
            i += 1;
        }
        count
    }

    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    const fn sources(nodes: &[Self]) -> Option<u32> {
        let mut mask = 0;
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(program) = nodes[i].outputs[j] {
                    count += 1;
                    mask |= program.sources();
                }
                j += 1;
            }
            i += 1;
        }
        if count > crate::scene::LOCAL_PROPERTIES {
            return None;
        }
        let mut rest = mask;
        while rest != 0 {
            if crate::capacity::output_source_slot(rest.trailing_zeros() as usize).is_none() {
                return None;
            }
            rest &= rest - 1;
        }
        Some(mask)
    }

    #[doc(hidden)]
    pub const fn subscriber_words(nodes: &[Self]) -> usize {
        #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
        if let Some(mask) = Self::sources(nodes) {
            let bindings = Self::binding_count(nodes);
            if bindings != 0 {
                return 1 + mask.count_ones() as usize * bindings.div_ceil(32);
            }
        }
        let _ = nodes;
        0
    }
}

struct BindingTable<const B: usize, const W: usize> {
    slots: [crate::capacity::RawSlot; B],
    programs: [Option<&'static Output>; B],
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    subscribers: [u32; W],
}

impl<const B: usize, const W: usize> BindingTable<B, W> {
    const fn new(nodes: &[PageNode]) -> Self {
        #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
        let active = PageNode::sources(nodes);
        let mut table = Self {
            slots: [0; B],
            programs: [None; B],
            #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
            subscribers: [0; W],
        };
        // Only a routable, nonempty page has a header. Its mask precedes one
        // row per active source, ordered by source number.
        #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
        if let Some(mask) = active
            && B != 0
        {
            assert!(W == 1 + mask.count_ones() as usize * B.div_ceil(32));
            table.subscribers[0] = mask;
        } else {
            assert!(W == 0);
        }
        assert!(nodes.len() <= u16::MAX as usize);
        let mut i = 0;
        let mut ordinal = 0;
        while i < nodes.len() {
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(program) = nodes[i].outputs[j] {
                    table.slots[ordinal] = page_slot(i);
                    table.programs[ordinal] = Some(program);
                    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
                    if let Some(mask) = active {
                        let mut bits = program.sources();
                        while bits != 0 {
                            let bit = 1u32 << bits.trailing_zeros();
                            let row = (mask & (bit - 1)).count_ones() as usize;
                            table.subscribers[1 + row * B.div_ceil(32) + ordinal / 32] |=
                                1 << (ordinal % 32);
                            bits &= bits - 1;
                        }
                    }
                    ordinal += 1;
                }
                j += 1;
            }
            i += 1;
        }
        assert!(ordinal == B);
        table
    }

    #[inline]
    fn for_node(&self, slot: usize, cursor: &mut usize) -> &[Option<&'static Output>] {
        if B == 0 {
            return &[];
        }
        let start = *cursor;
        while self.slots.get(*cursor).copied().map(usize::from) == Some(slot) {
            *cursor += 1;
        }
        &self.programs[start..*cursor]
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn program(&self, index: usize) -> Option<&'static Output> {
        self.programs.get(index).copied().flatten()
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn active(&self) -> Option<u32> {
        if B == 0 {
            Some(0)
        } else {
            self.subscribers.first().copied()
        }
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn subscribers(&self, source: usize) -> Option<&[u32]> {
        let bit = 1u32.checked_shl(u32::try_from(source).ok()?)?;
        let mask = self.active()?;
        if mask & bit == 0 {
            return None;
        }
        let row = (mask & (bit - 1)).count_ones() as usize;
        let stride = B.div_ceil(32);
        let start = 1 + row * stride;
        Some(&self.subscribers[start..start + stride])
    }
}

pub(crate) trait MountFixedPage {
    fn mount(
        &'static self,
        values: OutputValues<'_>,
        out: &mut ViewBuilder<'_>,
        theme: &dyn PageTheme,
    ) -> Result<(), BuildError>;
}

/// A fixed page validates key uniqueness, container ancestry and literal slider
/// ranges during const evaluation. The same declaration supplies mounted outputs.
///
/// ```compile_fail
/// use liuli_core::{fixed_page, view::Key};
/// fixed_page! { page BAD(Key(1)) { Column(Key(1)) {} } }
/// ```
pub struct FixedPage<const N: usize, const B: usize, const W: usize, const R: usize> {
    tree: FixedTree<N>,
    project: fn(usize, NodeKind, super::NumericRange, &dyn PageTheme) -> NodeProps,
    ranges: [PageRange; R],
    bindings: BindingTable<B, W>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    range_plan: crate::component::RangePlan,
}

impl<const N: usize, const B: usize, const W: usize, const R: usize> FixedPage<N, B, W, R> {
    #[doc(hidden)]
    pub fn mount_themed(
        &'static self,
        values: OutputValues<'_>,
        out: &mut ViewBuilder<'_>,
        theme: &dyn PageTheme,
    ) -> Result<(), BuildError> {
        self.mount(values, out, theme)
    }
    #[doc(hidden)]
    pub const fn from_definition<D: PageDefinition<N>>() -> Self {
        let nodes = &D::NODES;
        assert!(N > 0, "empty fixed page");
        let mut tree = [nodes[0].node; N];
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let mut ranges = crate::component::RangePlan::DEFAULT;
        let mut i = 0;
        while i < N {
            tree[i] = nodes[i].node;
            let p = &nodes[i].base;
            if matches!(tree[i].kind(), NodeKind::Slider)
                || matches!(p.pointer_capture, crate::input::PointerCaptureMode::LinearX)
            {
                assert!(p.min <= p.max && p.step > 0, "invalid fixed numeric range");
            }
            if matches!(tree[i].kind(), NodeKind::ProgressBar | NodeKind::Sparkline) {
                assert!(p.min <= p.max, "invalid fixed numeric bounds");
            }
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            {
                let range = p.numeric_range();
                let supported = range.same(super::NumericRange::DEFAULT)
                    || (tree[i].kind().uses_numeric_bounds(
                        p.ranged_value
                            || matches!(
                                p.pointer_capture,
                                crate::input::PointerCaptureMode::LinearX
                            ),
                    ) && range.min <= range.max
                        && range.step > 0);
                ranges = if supported {
                    ranges.with(range)
                } else {
                    crate::component::RangePlan::Inline
                };
                let mut binding = 0;
                while binding < nodes[i].outputs.len() {
                    if let Some(program) = nodes[i].outputs[binding]
                        && !program.preserves_fixed_range()
                    {
                        ranges = crate::component::RangePlan::Inline;
                    }
                    binding += 1;
                }
            }
            i += 1;
        }
        Self {
            tree: FixedTree::new(tree),
            bindings: BindingTable::new(nodes),
            project: PageNode::project::<N, D>,
            ranges: page_ranges(nodes),
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            range_plan: ranges,
        }
    }
}

impl<const N: usize, const B: usize, const W: usize, const R: usize> super::FixedPageInfo
    for FixedPage<N, B, W, R>
{
    #[cfg(liuli_page_ranges)]
    fn numeric_range(&self, key: Key, hint: usize) -> super::NumericRange {
        if hint < N && self.tree.key(hint) == key {
            return range_at(&self.ranges, hint);
        }
        // Reconciliation can move a node. Only range-bearing nodes need a lookup.
        self.ranges
            .iter()
            .take_while(|r| r.slot != crate::capacity::RawSlot::MAX)
            .find(|r| self.tree.key(usize::from(r.slot)) == key)
            .and_then(|r| r.value())
            .unwrap_or(super::NumericRange::DEFAULT)
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn active_sources(&self) -> Option<u32> {
        self.bindings.active()
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn subscribers(&self, source: usize) -> Option<&[u32]> {
        self.bindings.subscribers(source)
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn program(&self, index: usize) -> Option<&'static Output> {
        self.bindings.program(index)
    }
}

impl<const N: usize, const B: usize, const W: usize, const R: usize> MountFixedPage
    for FixedPage<N, B, W, R>
{
    fn mount(
        &'static self,
        values: OutputValues<'_>,
        out: &mut ViewBuilder<'_>,
        theme: &dyn PageTheme,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            out.ranges = self.range_plan;
        }
        if out.draft.count != 0 || out.depth != 0 {
            return Err(out.fail(BuildError::MultipleRoots));
        }
        #[cfg(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes)))]
        {
            out.draft.fixed_page = Some(self);
        }
        let mut cursor = 0;
        let mut range_cursor = 0;
        for slot in 0..N {
            let key = self.tree.key(slot);
            let kind = self.tree.kind(slot);
            out.operation_key = Some(key);
            let range = if let Some(row) = self.ranges.get(range_cursor)
                && usize::from(row.slot) == slot
            {
                range_cursor += 1;
                row.value()
                    .ok_or_else(|| out.fail(BuildError::InvalidRange))?
            } else {
                super::NumericRange::DEFAULT
            };
            let props = (self.project)(slot, kind, range, theme);
            #[cfg(liuli_fixed_ranges)]
            if !range.same(super::NumericRange::DEFAULT)
                && (!kind.uses_numeric_bounds(props.ranged_value)
                    || range.min > range.max
                    || range.step <= 0)
            {
                return Err(out.fail(BuildError::InvalidRange));
            }
            let (parent, previous) = self.tree.links(slot);
            out.insert_node(
                key,
                kind,
                &props,
                parent,
                previous,
                self.tree.within_depth(slot),
                true,
            )?;
            for program in self.bindings.for_node(slot, &mut cursor).iter().flatten() {
                Children { builder: out }.mount_output(slot, key, values, program)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn compact_columns_reconstruct_low_level_literals_before_styling() {
    use crate::{
        geometry::Rgb565,
        part_style::{PartStyle, ResolvedParts, WidgetPart},
        style_source::StyleSource,
        view::TextRef,
    };

    const BASE: NodeProps = NodeProps::new();
    const CUSTOM: NodeProps = NodeProps {
        style_source: StyleSource::named("test").with_variant("meter").declared(),
        parts: ResolvedParts::new().apply_part(
            WidgetPart::Indicator,
            PartStyle::new().solid(Rgb565::new(1, 2, 3)),
        ),
        text: TextRef::Static("Meter"),
        letter_spacing: -1,
        smooth_corners: true,
        ..BASE
    };
    crate::fixed_page! {
        page PAGE(Key(1)) {
            Native(Key(2)) {
                kind: NodeKind::Custom;
                props: CUSTOM;
            }
            Native(Key(3)) {
                kind: NodeKind::Custom;
                props: BASE;
            }
        }
    }
    assert_eq!(
        (PAGE.project)(1, NodeKind::Custom, CUSTOM.numeric_range(), &()),
        CUSTOM
    );
    assert_eq!(
        (PAGE.project)(2, NodeKind::Custom, BASE.numeric_range(), &()),
        BASE
    );
}

#[cfg(all(test, liuli_output_routes, liuli_fixed_routes, liuli_dynamic_routes))]
#[test]
fn fixed_and_dynamic_mounts_write_only_their_own_program_storage() {
    use crate::{
        node::ScenePools,
        output::{Source, SourceValue},
        view::DraftTree,
    };
    const SOURCE: Source = Source::new(0);
    static VALUE: Output = Output::slider(SOURCE);
    crate::fixed_page! {
        page PAGE(Key(1)) {
            Slider(Key(2)) { value: &VALUE; }
        }
    }
    if crate::capacity::MAX_NODES < 2 || !crate::capacity::has_kind(NodeKind::Slider) {
        return;
    }
    let mut draft = alloc::boxed::Box::new(DraftTree::new());
    let mut pools = alloc::boxed::Box::new(ScenePools::new());
    let values = OutputValues::new(&|_| Some(SourceValue::scalar(&15i16)));

    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    out.root(Key(1), crate::props::Props::new(), |ui| {
        ui.output(Key(2), NodeProps::new(), values, &VALUE)
    })
    .unwrap();
    out.finish().unwrap();
    assert!(core::ptr::eq(draft.output_programs[0].unwrap(), &VALUE));

    // A canary beyond the live prefix detects capacity-wide resets and writes.
    let last = draft.output_programs.len() - 1;
    if last > 0 {
        draft.output_programs[last] = Some(&VALUE);
    }
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    PAGE.mount(values, &mut out, &()).unwrap();
    out.finish().unwrap();
    assert!(draft.output_programs[0].is_none());
    assert!(core::ptr::eq(draft.output_program(0).unwrap(), &VALUE));
    draft.reset();
    if last > 0 {
        assert!(draft.output_programs[last].is_some());
    }
    assert!(draft.output_program(last).is_none());
}

#[cfg(test)]
#[test]
fn a_too_deep_fixed_branch_reports_its_first_offending_key() {
    use crate::{capacity::MAX_DEPTH, node::ScenePools, view::DraftTree};
    const COUNT: usize = MAX_DEPTH + 2;
    struct Chain;
    impl PageDefinition<COUNT> for Chain {
        const NODES: [PageNode; COUNT] = {
            let mut nodes = [PageNode::root(Key(0), Props::new()); COUNT];
            let mut i = 1;
            while i < COUNT {
                nodes[i] = PageNode::column(Key(i as u32), Key(i as u32 - 1), Props::new());
                i += 1;
            }
            nodes
        };
    }
    static DEEP: FixedPage<COUNT, 0, 0, 0> = FixedPage::from_definition::<Chain>();
    if crate::capacity::MAX_NODES < MAX_DEPTH || !crate::capacity::has_kind(NodeKind::Column) {
        return;
    }
    let mut draft = alloc::boxed::Box::new(DraftTree::new());
    let mut pools = alloc::boxed::Box::new(ScenePools::new());
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    let result = DEEP.mount(OutputValues::new(&|_| None), &mut view, &());
    assert_eq!(result, Err(BuildError::Depth));
    assert_eq!(view.operation_key(), Some(Key(MAX_DEPTH as u32)));
}

#[cfg(test)]
#[test]
fn an_output_beyond_the_node_budget_never_aliases_a_mounted_slot() {
    use crate::{
        capacity::MAX_NODES,
        node::ScenePools,
        output::{Source, SourceValue},
        view::DraftTree,
    };
    const N: usize = 258;
    const VALUE: Output = Output::slider(Source::new(0));
    crate::fixed_page! {
        page PAGE(Key(0)) {
            for i in 0..N - 2 {
                Column(Key(1 + i as u32)) {}
            }
            Slider(Key((N - 1) as u32)) { value: &VALUE; }
        }
    }
    if crate::capacity::MAX_DEPTH < 2
        || !crate::capacity::has_kind(NodeKind::Column)
        || !crate::capacity::has_kind(NodeKind::Slider)
    {
        return;
    }
    let mut draft = alloc::boxed::Box::new(DraftTree::new());
    let mut pools = alloc::boxed::Box::new(ScenePools::new());
    let values = OutputValues::new(&|_| Some(SourceValue::scalar(&11i16)));
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    let result = PAGE.mount(values, &mut out, &());
    if MAX_NODES < N {
        assert_eq!(result, Err(BuildError::Nodes));
        assert_eq!(out.operation_key(), Some(Key(MAX_NODES as u32)));
        assert_eq!(draft.property_count, 0);
    } else {
        result.unwrap();
        assert_eq!(draft.property_count, 1);
        assert_eq!(draft.nodes[N - 1].props.value, 11);
    }
}
