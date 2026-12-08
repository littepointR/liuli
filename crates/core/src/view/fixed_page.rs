//! A fixed page describes its node order, literal properties and binding targets once.
use super::{Children, FixedNode, FixedTree, Key, NodeKind, NodeProps, PageContent, PageBody, ViewBuilder};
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
    literal_content: bool,
}

impl PageNode {
    const fn tree<const N: usize>(nodes: &[Self; N]) -> FixedTree<N> {
        let mut declaration = [FixedNode::root(Key(0)); N];
        let mut i = 0;
        while i < N {
            declaration[i] = nodes[i].node;
            i += 1;
        }
        let mut tree = FixedTree::new(declaration);
        let mut literal = 0;
        i = 0;
        while i < N {
            if nodes[i].literal_content {
                tree.sites[i].literal = literal;
                literal += 1;
            }
            if let Some(appearance) = nodes[i].appearance {
                tree.sites[i].label_variant = appearance.label_variant;
            }
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(program) = nodes[i].outputs[j] {
                    tree.sites[i].sources |= program.sources();
                }
                j += 1;
            }
            i += 1;
        }
        tree
    }

    #[doc(hidden)]
    pub const fn literal_table<const L: usize>(nodes: &[Self]) -> [PageContent; L] {
        let mut literals = [PageContent::Text(""); L];
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            let kind = nodes[i].node.kind();
            if nodes[i].literal_content {
                let content = match kind {
                    NodeKind::Label => match nodes[i].base.text {
                        super::TextRef::Static(value) => PageContent::Text(value),
                        _ => panic!("expected a static label"),
                    },
                    NodeKind::ProgressBar => PageContent::Progress(nodes[i].base.value),
                    _ => panic!("invalid literal leaf"),
                };
                literals[count] = content;
                count += 1;
            }
            i += 1;
        }
        assert!(count == L, "literal count differs from the page declaration");
        literals
    }

    #[doc(hidden)]
    pub const fn with_literal_content(mut self) -> Self {
        self.literal_content = true;
        self
    }

    #[doc(hidden)]
    pub const fn literal_count(nodes: &[Self]) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            count += nodes[i].literal_content as usize;
            i += 1;
        }
        count
    }

    /// Extract only leaf bindings, without linking a retained layout or style projector.
    #[doc(hidden)]
    pub const fn output_plan<const B: usize>(nodes: &[Self], subscribers: &'static [u32]) -> PageOutputs<B> {
        let mut entries = [None; B];
        let mut count = 0;
        let mut i = 0;
        while i < nodes.len() {
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(output) = nodes[i].outputs[j] {
                    entries[count] = Some((nodes[i].node.key, output));
                    count += 1;
                }
                j += 1;
            }
            i += 1;
        }
        assert!(count == B);
        PageOutputs { entries, subscribers }
    }

    /// Declare the root with the properties accepted by a root container.
    pub const fn root(key: Key, props: Props<Root>) -> Self {
        Self {
            node: FixedNode::root(key),
            appearance: Some(props.appearance),
            base: props.container_props(),
            outputs: [None; 2],
            literal_content: false,
        }
    }

    #[doc(hidden)]
    pub const fn raw_root(key: Key, props: NodeProps) -> Self {
        Self {
            node: FixedNode::root(key),
            appearance: None,
            base: props,
            outputs: [None; 2],
            literal_content: false,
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
            literal_content: false,
        }
    }

    pub const fn leaf(key: Key, parent: Key, leaf: FixedLeaf) -> Self {
        Self {
            node: FixedNode::child(key, leaf.kind(), parent),
            appearance: Some(leaf.appearance),
            base: leaf.props(),
            outputs: leaf.programs(),
            literal_content: false,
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
    const CONTENT: Result<&'static [PageContent], &'static str> =
        Err("fixed page has no embedded content declaration");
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

    const fn source_mask(nodes: &[Self]) -> u32 {
        let mut mask = 0;
        let mut i = 0;
        while i < nodes.len() {
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(program) = nodes[i].outputs[j] {
                    mask |= program.sources();
                }
                j += 1;
            }
            i += 1;
        }
        mask
    }

    #[doc(hidden)]
    pub const fn output_words(nodes: &[Self]) -> usize {
        let n = Self::binding_count(nodes);
        if n == 0 { 0 } else { 1 + Self::source_mask(nodes).count_ones() as usize * n.div_ceil(32) }
    }

    /// Header and bitmap rows for fixed outputs, indexed by their source fields.
    #[doc(hidden)]
    pub const fn subscriber_table<const W: usize>(nodes: &[Self]) -> [u32; W] {
        let mut words = [0; W];
        if W == 0 { return words; }
        assert!(W == Self::output_words(nodes));
        let mask = Self::source_mask(nodes);
        words[0] = mask;
        let stride = Self::binding_count(nodes).div_ceil(32);
        let mut i = 0;
        let mut ordinal = 0;
        while i < nodes.len() {
            let mut j = 0;
            while j < nodes[i].outputs.len() {
                if let Some(program) = nodes[i].outputs[j] {
                    let mut bits = program.sources();
                    while bits != 0 {
                        let bit = 1u32 << bits.trailing_zeros();
                        let row = (mask & (bit-1)).count_ones() as usize;
                        words[1 + row * stride + ordinal/32] |= 1 << (ordinal%32);
                        bits &= bits-1;
                    }
                    ordinal += 1;
                }
                j += 1;
            }
            i += 1;
        }
        words
    }

    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    const fn sources(nodes: &[Self]) -> Option<u32> {
        let mask = Self::source_mask(nodes);
        let count = Self::binding_count(nodes);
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

fn subscriber_row(words: &[u32], source: usize, stride: usize) -> Option<&[u32]> {
    let bit = 1u32.checked_shl(u32::try_from(source).ok()?)?;
    let mask = *words.first()?;
    if mask & bit == 0 { return None; }
    let row = (mask & (bit - 1)).count_ones() as usize;
    let start = 1 + row * stride;
    Some(&words[start..start + stride])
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
    tree: &'static FixedTree<N>,
    content: Result<&'static PageBody, &'static str>,
    ink_outputs: bool,
    project: fn(usize, NodeKind, super::NumericRange, &dyn PageTheme) -> NodeProps,
    ranges: [PageRange; R],
    bindings: &'static PageOutputs<B>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    range_plan: crate::component::RangePlan,
}

/// Display adapter for a named page. Full-theme targets omit the two-ink budget.
pub trait PageTarget<P: 'static> {
    type Mounted;
    const INK_BYTES: usize;
    fn ink_budget(&self) -> Option<usize>;
    fn mount_ink(self, body: &'static PageBody) -> Self::Mounted;
    fn mount_retained(self, page: &'static P) -> Self::Mounted;
}

/// Bound leaf programs of one page, in declaration order.
pub struct PageOutputs<const B: usize> {
    entries: [Option<(Key, &'static Output)>; B],
    subscribers: &'static [u32],
}

impl<const B: usize> PageOutputs<B> {
    pub const fn len(&self) -> usize { B }

    pub const fn is_empty(&self) -> bool { B == 0 }

    const fn ink_compatible(&self) -> bool {
        let mut i = 0;
        while i < B {
            if let Some((_, output)) = self.entries[i]
                && (output.uses_widget() || output.uses_behavior() || output.uses_palette()
                    || !matches!(output.kind(), NodeKind::Label | NodeKind::ProgressBar)) {
                return false;
            }
            i += 1;
        }
        true
    }

    pub const fn target_count(&self, kind: NodeKind) -> usize {
        let mut count = 0;
        let mut previous = None;
        let mut i = 0;
        while i < B {
            if let Some((key, output)) = self.entries[i]
                && output.kind() as u8 == kind as u8
                && !matches!(previous, Some(prev) if prev == key.0)
            {
                previous = Some(key.0);
                count += 1;
            }
            i += 1;
        }
        count
    }

    /// Unique bound destinations of this kind, in page order. A text and
    /// palette on the same label share one destination.
    pub const fn targets<const N: usize>(&self, kind: NodeKind) -> [Key; N] {
        let mut keys = [Key(0); N];
        let mut count = 0;
        let mut i = 0;
        while i < B {
            if let Some((key, output)) = self.entries[i]
                && output.kind() as u8 == kind as u8
                && (count == 0 || keys[count - 1].0 != key.0)
            {
                keys[count] = key;
                count += 1;
            }
            i += 1;
        }
        assert!(count == N, "destination count differs from the page declaration");
        keys
    }

    /// The programs authored on a mounted leaf, in declaration order.
    pub fn for_target(&self, target: Key) -> impl Iterator<Item = &'static Output> + '_ {
        self.entries.iter().flatten().filter_map(move |&(key, program)| (target == key).then_some(program))
    }

    /// A batch visits each subscribed output once, including multi-field programs.
    pub fn write(
        &self,
        changed: u32,
        values: OutputValues<'_>,
        destination: &mut dyn crate::scene::Properties,
    ) -> Result<(), BuildError> {
        if self.subscribers.is_empty() {
            for &(key, program) in self.entries.iter().flatten() {
                if program.sources() & changed != 0 { program.emit(values, key, destination)?; }
            }
            return Ok(());
        }
        let active = self.subscribers.first().copied().unwrap_or(0) & changed;
        if active == 0 { return Ok(()); }
        let stride = B.div_ceil(32);
        crate::output::visit_subscribers(B, active, &[],
            |source| subscriber_row(self.subscribers, source, stride),
            |index| {
                let (key, program) = self.entries[index].unwrap();
                program.emit(values, key, destination)
            },
        )
    }

    /// Initialize every binding, including programs with no mutable inputs.
    pub fn mount(&self, values: OutputValues<'_>, destination: &mut dyn crate::scene::Properties) -> Result<(), BuildError> {
        for &(key, program) in self.entries.iter().flatten() {
            program.emit(values, key, destination)?;
        }
        Ok(())
    }
}

impl<const N: usize, const B: usize, const W: usize, const R: usize> FixedPage<N, B, W, R> {
    pub const fn outputs(&self) -> &'static PageOutputs<B> { self.bindings }

    /// Mount on the supplied display. Inspect the declaration and the target's
    /// available page RAM before allocating either representation.
    pub fn mount_in<T: PageTarget<Self>>(&'static self, target: T) -> T::Mounted {
        if target.ink_budget().is_some_and(|bytes| T::INK_BYTES <= bytes)
            && self.ink_outputs && let Ok(body) = self.content {
            target.mount_ink(body)
        } else {
            target.mount_retained(self)
        }
    }

    pub const fn body(&self) -> PageBody {
        match self.content { Ok(body) => *body, Err(reason) => panic!("{}", reason) }
    }

    const fn ink_body<D: PageDefinition<N>>() -> Result<PageBody, &'static str> {
        let literals = match D::CONTENT { Ok(literals) => literals, Err(reason) => return Err(reason) };
        let sites = const { &PageNode::tree(&D::NODES) }.sites.split_at(1).1;
        if sites.is_empty() || !matches!(sites[0].kind, NodeKind::Row | NodeKind::Column)
            || sites[0].subtree_end as usize != N {
            return Err("direct layout requires one row or column root");
        }
        Ok(PageBody { sites, literals })
    }

    /// Embed a declared page inside an existing container. A component outlet
    /// may consume its site; ordinary nodes use the page's native properties
    /// and the same binding programs as a standalone mount.
    pub fn mount_children(
        &'static self, ui: &mut Children<'_, '_>, values: OutputValues<'_>, theme: &dyn PageTheme,
        mut outlet: impl FnMut(&mut Children<'_, '_>, super::PageSite, &mut NodeProps) -> Result<bool, BuildError>,
    ) -> Result<(), BuildError> {
        self.execute::<true>(ui.builder, values, theme, &mut outlet)
    }

    /// Interpret the preorder once. A whole page can publish the precompiled
    /// links directly. An outlet may expand into multiple native slots when
    /// embedded, so its parent is resolved on the builder's existing stack.
    fn execute<const EMBEDDED: bool>(
        &'static self, out: &mut ViewBuilder<'_>, values: OutputValues<'_>, theme: &dyn PageTheme,
        outlet: &mut impl FnMut(&mut Children<'_, '_>, super::PageSite, &mut NodeProps) -> Result<bool, BuildError>,
    ) -> Result<(), BuildError> {
        let mut binding = 0;
        let mut range_cursor = 0;
        let mut order = super::DeclaredOrder { sites: &self.tree.sites, base: 0 };
        super::walk_page::<EMBEDDED>(&mut order, 0, |visit| {
            let slot = usize::from(visit.slot);
            let site = self.tree.sites[slot];
            if !visit.entering {
                if slot != 0 && site.kind.is_container() { out.end()?; }
                return Ok(true);
            }
            let mut range = super::NumericRange::DEFAULT;
            if let Some(row) = self.ranges.get(range_cursor)
                && usize::from(row.slot) == slot {
                range_cursor += 1;
                range = row.value().ok_or_else(|| out.fail(BuildError::InvalidRange))?;
            }
            let start = binding;
            while let Some(Some((key, _))) = self.bindings.entries.get(binding)
                && *key == site.key { binding += 1; }
            if EMBEDDED && slot == 0 { return Ok(true); }
            out.operation_key = Some(site.key);
            let mut props = (self.project)(slot, site.kind, range, theme);
            let actual = usize::from(out.draft.count);
            if EMBEDDED {
                if outlet(&mut Children { builder: out }, site, &mut props)? {
                    if binding != start || site.kind.is_container() {
                        return Err(out.fail(BuildError::InvalidKind));
                    }
                    return Ok(false);
                }
                if site.kind.is_container() {
                    out.begin(site.key, site.kind, props)?;
                } else {
                    out.leaf(site.key, site.kind, props)?;
                }
            } else {
                #[cfg(liuli_fixed_ranges)]
                if !range.same(super::NumericRange::DEFAULT)
                    && (!site.kind.uses_numeric_bounds(props.ranged_value)
                        || range.min > range.max || range.step <= 0)
                {
                    return Err(out.fail(BuildError::InvalidRange));
                }
                let (parent, previous) = self.tree.links(slot);
                out.insert_node(site.key, site.kind, &props, parent, previous, self.tree.within_depth(slot), true)?;
            }
            for &(_, program) in self.bindings.entries[start..binding].iter().flatten() {
                Children { builder: out }.mount_output(actual, site.key, values, program)?;
            }
            Ok(true)
        })
    }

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
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let mut ranges = crate::component::RangePlan::DEFAULT;
        let mut i = 0;
        while i < N {
            let p = &nodes[i].base;
            if matches!(nodes[i].node.kind(), NodeKind::Slider)
                || matches!(p.pointer_capture, crate::input::PointerCaptureMode::LinearX)
            {
                assert!(p.min <= p.max && p.step > 0, "invalid fixed numeric range");
            }
            if matches!(nodes[i].node.kind(), NodeKind::ProgressBar | NodeKind::Sparkline) {
                assert!(p.min <= p.max, "invalid fixed numeric bounds");
            }
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            {
                let range = p.numeric_range();
                let supported = range.same(super::NumericRange::DEFAULT)
                    || (nodes[i].node.kind().uses_numeric_bounds(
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
        let bindings = &const { PageNode::output_plan::<B>(&D::NODES,
                &const { PageNode::subscriber_table::<W>(&D::NODES) }) };
        Self {
            tree: &const { PageNode::tree(&D::NODES) },
            content: const { match &const { Self::ink_body::<D>() } { Ok(body) => Ok(body), Err(reason) => Err(reason) } },
            ink_outputs: bindings.ink_compatible(),
            bindings,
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
        if B == 0 { Some(0) } else { self.bindings.subscribers.first().copied() }
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn subscribers(&self, source: usize) -> Option<&[u32]> {
        subscriber_row(self.bindings.subscribers, source, B.div_ceil(32))
    }
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn program(&self, index: usize) -> Option<&'static Output> {
        self.bindings.entries.get(index).copied().flatten().map(|(_, program)| program)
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
        self.execute::<false>(out, values, theme, &mut |_, _, _| Ok(false))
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
