use super::{Key, NodeKind, SlotLink};

/// A node in the preorder declaration of a whole, fixed page.
#[derive(Copy, Clone)]
pub(super) struct FixedNode {
    key: Key,
    kind: NodeKind,
    parent: Option<Key>,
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

/// Preorder keys and their resolved links. Only the const evaluator needs the
/// open ancestors' full-width indices. Mounted pages use the product slot width.
pub(super) struct FixedTree<const N: usize> {
    keys: [Key; N],
    kinds: [NodeKind; N],
    links: [(SlotLink, SlotLink); N],
    first_depth_error: u16,
}

impl<const N: usize> FixedTree<N> {
    pub const fn new(nodes: [FixedNode; N]) -> Self {
        assert!(N > 0 && N <= NONE as usize, "invalid fixed page size");
        assert_unique(&nodes);
        let mut tree = Self {
            keys: [Key(0); N],
            kinds: [NodeKind::Root; N],
            links: [(SlotLink::NONE, SlotLink::NONE); N],
            first_depth_error: NONE,
        };
        let mut parents = [NONE; N];
        let mut depth = 0usize;
        let mut index = 0;
        while index < N {
            let node = nodes[index];
            tree.keys[index] = node.key;
            tree.kinds[index] = node.kind;
            if index == 0 {
                assert!(
                    node.parent.is_none() && matches!(node.kind, NodeKind::Root),
                    "expected root"
                );
            } else {
                assert!(
                    !matches!(node.kind, NodeKind::Root),
                    "nested fixed page root"
                );
                let Some(parent) = node.parent else {
                    panic!("missing fixed page parent")
                };
                let mut ancestor = (index - 1) as u16;
                let mut previous = NONE;
                while tree.keys[ancestor as usize].0 != parent.0 {
                    previous = ancestor;
                    ancestor = parents[ancestor as usize];
                    assert!(
                        ancestor != NONE,
                        "fixed page parent is outside the open ancestry"
                    );
                    depth -= 1;
                }
                assert!(
                    tree.kinds[ancestor as usize].is_container(),
                    "fixed page parent is a leaf"
                );
                depth += 1;
                if depth >= crate::capacity::MAX_DEPTH && tree.first_depth_error == NONE {
                    tree.first_depth_error = index as u16;
                }
                parents[index] = ancestor;
                tree.links[index] = (link(ancestor), link(previous));
            }
            index += 1;
        }
        tree
    }

    pub const fn within_depth(&self, slot: usize) -> bool {
        slot < self.first_depth_error as usize
    }

    pub const fn key(&self, slot: usize) -> Key {
        self.keys[slot]
    }

    pub const fn kind(&self, slot: usize) -> NodeKind {
        self.kinds[slot]
    }
    pub const fn links(&self, slot: usize) -> (SlotLink, SlotLink) {
        self.links[slot]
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
