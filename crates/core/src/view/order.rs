//! The page walk visits a parent, its visible children in paint order, then
//! its exit decorations. Flash sites carry all their links. Live trees can
//! retain a z-order cursor per open container.
use super::{BuildError, PageSite};

pub trait PageOrder {
    fn first_child(&mut self, parent: u16, depth: usize) -> Result<Option<u16>, BuildError>;
    fn next_sibling(&mut self, parent: u16, child: u16, depth: usize) -> Option<u16>;
    fn parent(&self, child: u16) -> u16;
}

#[derive(Clone, Copy)]
pub struct PageVisit {
    pub slot: u16,
    pub depth: usize,
    pub entering: bool,
}

pub fn walk_page<const EXIT: bool>(
    graph: &mut impl PageOrder, root: u16,
    mut visit: impl FnMut(PageVisit) -> Result<bool, BuildError>,
) -> Result<(), BuildError> {
    let mut depth = 0;
    let mut slot = root;
    loop {
        if visit(PageVisit { slot, depth, entering: true })? {
            if let Some(child) = graph.first_child(slot, depth)? {
                depth += 1;
                slot = child;
                continue;
            }
            if EXIT { visit(PageVisit { slot, depth, entering: false })?; }
        }
        loop {
            if slot == root { return Ok(()); }
            let parent = graph.parent(slot);
            if let Some(next) = graph.next_sibling(parent, slot, depth - 1) {
                slot = next;
                break;
            }
            slot = parent;
            depth -= 1;
            if EXIT { visit(PageVisit { slot, depth, entering: false })?; }
        }
    }
}

/// All indices in an embedded view omit its enclosing page root.
pub struct DeclaredOrder<'a> {
    pub(super) sites: &'a [PageSite],
    pub(super) base: u16,
}

impl PageOrder for DeclaredOrder<'_> {
    fn first_child(&mut self, parent: u16, _: usize) -> Result<Option<u16>, BuildError> {
        let child = parent + 1;
        Ok((child < self.sites[usize::from(parent)].subtree_end - self.base).then_some(child))
    }
    fn next_sibling(&mut self, parent: u16, child: u16, _: usize) -> Option<u16> {
        let next = self.sites[usize::from(child)].subtree_end;
        (next < self.sites[usize::from(parent)].subtree_end).then_some(next - self.base)
    }
    fn parent(&self, child: u16) -> u16 { self.sites[usize::from(child)].parent - self.base }
}
