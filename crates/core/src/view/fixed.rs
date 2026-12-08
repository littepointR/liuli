use super::{Key, NodeKind, SlotLink, PageSite};

/// A node in the preorder declaration of a whole, fixed page.
#[derive(Copy, Clone)]
pub(super) struct FixedNode {
    pub(super) key: Key,
    kind: NodeKind,
    pub(super) parent: Option<Key>,
}

impl FixedNode {
    pub const fn root(key: Key) -> Self {
        Self {
            key,
            kind: NodeKind::Root,
            parent: None,
        }
    }

    pub const fn child(key: Key, kind: NodeKind, parent: Key) -> Self {
        Self {
            key,
            kind,
            parent: Some(parent),
        }
    }

    pub const fn kind(&self) -> NodeKind {
        self.kind
    }
}

const NONE: u16 = u16::MAX;

// Sort only the keys during const evaluation. Four byte passes also fit rustc's
// default const-evaluation limit for a page at the 4096-node product limit.
const fn assert_unique<const N: usize>(nodes: &[FixedNode; N]) {
    let mut keys = [0u32; N];
    let mut sorted = [0u32; N];
    let mut i = 0;
    while i < N {
        keys[i] = nodes[i].key.0;
        i += 1;
    }
    let mut shift = 0;
    while shift < 32 {
        let mut offsets = [0usize; 256];
        i = 0;
        while i < N {
            offsets[((keys[i] >> shift) & 255) as usize] += 1;
            i += 1;
        }
        let mut end = 0;
        i = 0;
        while i < offsets.len() {
            let count = offsets[i];
            offsets[i] = end;
            end += count;
            i += 1;
        }
        i = 0;
        while i < N {
            let digit = ((keys[i] >> shift) & 255) as usize;
            sorted[offsets[digit]] = keys[i];
            offsets[digit] += 1;
            i += 1;
        }
        core::mem::swap(&mut keys, &mut sorted);
        shift += 8;
    }
    i = 1;
    while i < N {
        assert!(keys[i] != keys[i - 1], "duplicate fixed page key");
        i += 1;
    }
}

/// Compile one preorder for both retained slot storage and flash-resident pages.
pub(super) struct Hierarchy<const N: usize> {
    links: [(u16, u16); N],
    first_depth_error: u16,
}

pub(super) const fn hierarchy<const N: usize>(nodes: &[FixedNode; N]) -> Hierarchy<N> {
    assert!(N > 0 && N <= NONE as usize, "invalid fixed page size");
    assert_unique(nodes);
    assert!(nodes[0].parent.is_none() && matches!(nodes[0].kind, NodeKind::Root), "expected root");
    let mut result = Hierarchy { links: [(NONE, NONE); N], first_depth_error: NONE };
    let mut depth = 0usize;
    let mut index = 1;
    while index < N {
        let node = nodes[index];
        assert!(!matches!(node.kind, NodeKind::Root), "nested fixed page root");
        let parent = node.parent.expect("missing fixed page parent");
        let mut ancestor = (index - 1) as u16;
        let mut previous = NONE;
        while nodes[ancestor as usize].key.0 != parent.0 {
            previous = ancestor;
            ancestor = result.links[ancestor as usize].0;
            assert!(ancestor != NONE, "fixed page parent is outside the open ancestry");
            depth -= 1;
        }
        assert!(nodes[ancestor as usize].kind.is_container(), "fixed page parent is a leaf");
        depth += 1;
        if depth >= crate::capacity::MAX_DEPTH && result.first_depth_error == NONE {
            result.first_depth_error = index as u16;
        }
        result.links[index] = (ancestor, previous);
        index += 1;
    }
    result
}

/// Preorder keys and their resolved links. Only the const evaluator needs the
/// open ancestors' full-width indices. Mounted pages use the product slot width.
pub(super) struct FixedTree<const N: usize> {
    pub(super) sites: [PageSite; N],
    first_depth_error: u16,
}

impl<const N: usize> FixedTree<N> {
    pub const fn new(nodes: [FixedNode; N]) -> Self {
        let ancestry = hierarchy(&nodes);
        let mut sites = [PageSite {
            key: Key(0), kind: NodeKind::Root, parent: NONE, previous: NONE, subtree_end: 0, literal: NONE, sources: 0, state_index: 0,
            label_variant: crate::props::LabelVariant::Paragraph,
        }; N];
        let mut meters = 0;
        let mut outlets = 0;
        let mut i = 0;
        while i < N {
            sites[i].state_index = match nodes[i].kind {
                NodeKind::ProgressBar => { meters += 1; meters - 1 }
                NodeKind::Custom => { outlets += 1; outlets - 1 }
                _ => 0,
            };
            sites[i].subtree_end = (i + 1) as u16;
            sites[i].key = nodes[i].key;
            sites[i].kind = nodes[i].kind;
            (sites[i].parent, sites[i].previous) = ancestry.links[i];
            i += 1;
        }
        while i > 1 {
            i -= 1;
            let parent = sites[i].parent as usize;
            if sites[i].subtree_end > sites[parent].subtree_end {
                sites[parent].subtree_end = sites[i].subtree_end;
            }
        }
        Self { sites, first_depth_error: ancestry.first_depth_error }
    }

    pub const fn within_depth(&self, slot: usize) -> bool {
        slot < self.first_depth_error as usize
    }

    pub const fn links(&self, slot: usize) -> (SlotLink, SlotLink) {
        let site = self.sites[slot];
        (link(site.parent), link(site.previous))
    }
}

const fn link(slot: u16) -> SlotLink {
    match SlotLink::from_slot_u16(slot) {
        Some(link) => link,
        None => SlotLink::NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_tree_resolves_nested_and_sibling_links() {
        const TREE: FixedTree<4> = FixedTree::new([
            FixedNode::root(Key(9)),
            FixedNode::child(Key(8), NodeKind::Row, Key(9)),
            FixedNode::child(Key(7), NodeKind::Slider, Key(8)),
            FixedNode::child(Key(4), NodeKind::Label, Key(9)),
        ]);
        assert_eq!(TREE.within_depth(2), crate::capacity::MAX_DEPTH > 2);
        assert_eq!(TREE.links(2).0.get(), Some(1));
        assert_eq!(TREE.links(3).1.get(), Some(1));
    }
}
