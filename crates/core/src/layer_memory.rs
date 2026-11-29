//! Optional bounded storage for both transactional command lists of one engine.
//! All page payloads and their maps are reserved when the pool is constructed.
use crate::{capacity::BuildError, surface::Plane, view::Key};
use alloc::{rc::Rc, vec::Vec};
use core::{
    cell::{Cell, RefCell},
    mem::size_of,
    ops::{Deref, DerefMut},
};

const FANOUT: usize = 16;
fn slots<T>(n: usize) -> Result<Vec<T>, BuildError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| BuildError::LayerPixels)?;
    Ok(v)
}
enum Page<T: 'static> {
    Owned(Vec<T>),
    Supplied(&'static mut [T]),
}
impl<T> Deref for Page<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        match self {
            Self::Owned(v) => v,
            Self::Supplied(v) => v,
        }
    }
}
impl<T> DerefMut for Page<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        match self {
            Self::Owned(v) => v,
            Self::Supplied(v) => v,
        }
    }
}

type Leaf<T> = Vec<Page<T>>;
type Map<T> = Vec<Leaf<T>>;
/// Storage for two-level page maps. A live plane can have at most one partial leaf.
struct IndexLayout {
    handles: usize,
    leaves: usize,
    leaves_per_map: usize,
}
impl IndexLayout {
    fn new(pages: usize, handles: usize) -> Self {
        let handles = handles.min(pages);
        let leaves_per_map = pages.div_ceil(FANOUT);
        Self {
            handles,
            leaves: pages.min(leaves_per_map.saturating_add(handles)),
            leaves_per_map,
        }
    }
    fn bytes<T: 'static>(&self, pages: usize) -> Option<usize> {
        let entries = self.leaves.checked_mul(FANOUT)?.checked_add(pages)?;
        let leaves = self
            .handles
            .checked_mul(self.leaves_per_map)?
            .checked_add(self.leaves)?;
        entries
            .checked_mul(size_of::<Page<T>>())?
            .checked_add(leaves.checked_mul(size_of::<Leaf<T>>())?)?
            .checked_add(self.handles.checked_mul(size_of::<Map<T>>())?)
    }
}
struct Bank<T: 'static> {
    free: Vec<Page<T>>,
    leaves: Vec<Leaf<T>>,
    maps: Vec<Map<T>>,
    shift: u32,
    metadata: usize,
}
impl<T: Default + Copy> Bank<T> {
    fn new(
        page_len: usize,
        count: usize,
        handles: usize,
        storage: Option<&'static mut [T]>,
    ) -> Result<Self, BuildError> {
        if !page_len.is_power_of_two() {
            return Err(BuildError::InvalidRange);
        }
        let total = page_len.checked_mul(count).ok_or(BuildError::LayerPixels)?;
        let mut free = slots(count)?;
        if let Some(data) = storage {
            if data.len() != total {
                return Err(BuildError::InvalidRange);
            }
            for page in data.chunks_exact_mut(page_len) {
                free.push(Page::Supplied(page));
            }
        } else {
            for _ in 0..count {
                let mut page = slots(page_len)?;
                page.resize(page_len, T::default());
                free.push(Page::Owned(page));
            }
        }
        let index = IndexLayout::new(count, handles);
        let mut leaves = slots(index.leaves)?;
        for _ in 0..index.leaves {
            leaves.push(slots(FANOUT)?);
        }
        let mut maps = slots(index.handles)?;
        for _ in 0..index.handles {
            maps.push(slots(index.leaves_per_map)?);
        }
        let metadata = free.capacity() * size_of::<Page<T>>()
            + leaves.capacity() * size_of::<Leaf<T>>()
            + maps.capacity() * size_of::<Map<T>>()
            + leaves
                .iter()
                .map(|v| v.capacity() * size_of::<Page<T>>())
                .sum::<usize>()
            + maps
                .iter()
                .map(|v| v.capacity() * size_of::<Leaf<T>>())
                .sum::<usize>();
        Ok(Self {
            free,
            leaves,
            maps,
            shift: page_len.trailing_zeros(),
            metadata,
        })
    }
    fn acquire(bank: &Rc<RefCell<Self>>, len: usize) -> Result<Plane<T>, BuildError> {
        if len == 0 {
            return Ok(Plane::default());
        }
        let mut b = bank.borrow_mut();
        let shift = b.shift;
        let pages = len.div_ceil(1usize << shift);
        if pages > b.free.len() || b.maps.is_empty() || pages.div_ceil(FANOUT) > b.leaves.len() {
            return Err(BuildError::LayerPixels);
        }
        let mut map = b.maps.pop().unwrap();
        let mut remaining = pages;
        while remaining > 0 {
            let n = remaining.min(FANOUT);
            let mut leaf = b.leaves.pop().unwrap();
            for _ in 0..n {
                let mut page = b.free.pop().unwrap();
                page.fill(T::default());
                leaf.push(page);
            }
            map.push(leaf);
            remaining -= n;
        }
        Ok(Plane::leased(Lease {
            bank: bank.clone(),
            map,
            len,
            shift,
        }))
    }
}
pub(crate) struct Lease<T: 'static> {
    bank: Rc<RefCell<Bank<T>>>,
    map: Map<T>,
    len: usize,
    shift: u32,
}
impl<T> Lease<T> {
    pub(crate) fn len(&self) -> usize {
        self.len
    }
    #[inline]
    pub(crate) fn span(&self, i: usize) -> &[T] {
        if i == self.len {
            return &[];
        }
        assert!(i < self.len);
        let p = i >> self.shift;
        let off = i & ((1usize << self.shift) - 1);
        let page = &self.map[p / FANOUT][p % FANOUT];
        &page[off..off + (self.len - i).min(page.len() - off)]
    }
    #[inline]
    pub(crate) fn span_mut(&mut self, i: usize) -> &mut [T] {
        if i == self.len {
            return &mut [];
        }
        assert!(i < self.len);
        let p = i >> self.shift;
        let off = i & ((1usize << self.shift) - 1);
        let page = &mut self.map[p / FANOUT][p % FANOUT];
        let n = (self.len - i).min(page.len() - off);
        &mut page[off..off + n]
    }
}
impl<T> Drop for Lease<T> {
    fn drop(&mut self) {
        let mut bank = self.bank.borrow_mut();
        for mut leaf in self.map.drain(..) {
            bank.free.append(&mut leaf);
            bank.leaves.push(leaf);
        }
        bank.maps.push(core::mem::take(&mut self.map));
    }
}

/// Capacities in physical blocks. Color and backdrop share the word bank; A4 uses the byte bank.
#[derive(Clone, Copy, Debug)]
pub struct BlockLayout {
    pub block_bytes: usize,
    pub rgb_blocks: usize,
    pub alpha_blocks: usize,
}
impl BlockLayout {
    /// Minimum pixel and bookkeeping allocations for an engine before reserving RAM.
    pub fn required_bytes(self) -> Result<(usize, usize), BuildError> {
        if self.block_bytes < 2 || !self.block_bytes.is_power_of_two() {
            return Err(BuildError::InvalidRange);
        }
        let slots = 2 * crate::capacity::MAX_EFFECTS;
        let pixels = self
            .rgb_blocks
            .checked_add(self.alpha_blocks)
            .and_then(|n| n.checked_mul(self.block_bytes))
            .ok_or(BuildError::LayerPixels)?;
        let color = IndexLayout::new(self.rgb_blocks, slots * 2)
            .bytes::<u16>(self.rgb_blocks)
            .ok_or(BuildError::LayerPixels)?;
        let alpha = IndexLayout::new(self.alpha_blocks, slots)
            .bytes::<u8>(self.alpha_blocks)
            .ok_or(BuildError::LayerPixels)?;
        let metadata = state_bytes(true)
            .checked_add(color)
            .and_then(|n| n.checked_add(alpha))
            .ok_or(BuildError::LayerPixels)?;
        Ok((pixels, metadata))
    }
    pub fn from_byte_budgets(
        block_bytes: usize,
        rgb: usize,
        alpha: usize,
    ) -> Result<Self, BuildError> {
        if block_bytes < 2
            || !block_bytes.is_power_of_two()
            || !rgb.is_multiple_of(block_bytes)
            || !alpha.is_multiple_of(block_bytes)
        {
            return Err(BuildError::InvalidRange);
        }
        Ok(Self {
            block_bytes,
            rgb_blocks: rgb / block_bytes,
            alpha_blocks: alpha / block_bytes,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerResource {
    PixelBudget,
    ColorOrBackdrop,
    Alpha,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerShortage {
    pub key: Key,
    pub resource: LayerResource,
    pub requested_bytes: usize,
    pub available_bytes: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerMemoryStats {
    pub budget_bytes: usize,
    pub occupied_bytes: usize,
    pub payload_bytes: usize,
    pub pool_metadata_bytes: usize,
    pub last_shortage: Option<LayerShortage>,
    #[cfg(feature = "raster-profile")]
    pub peak_occupied_bytes: usize,
}
struct Pools {
    color: Rc<RefCell<Bank<u16>>>,
    alpha: Rc<RefCell<Bank<u8>>>,
    layout: BlockLayout,
}
struct State {
    pools: Option<Pools>,
    limit: usize,
    bindings: Cell<usize>,
    occupied: Cell<usize>,
    payload: Cell<usize>,
    shortage: Cell<Option<LayerShortage>>,
    #[cfg(feature = "raster-profile")]
    peak: Cell<usize>,
}
fn state_bytes(blocks: bool) -> usize {
    let owner = size_of::<State>() + 2 * size_of::<usize>();
    if blocks {
        owner
            + size_of::<RefCell<Bank<u16>>>()
            + size_of::<RefCell<Bank<u8>>>()
            + 4 * size_of::<usize>()
    } else {
        owner
    }
}
/// A budget shared by both frame generations. Keep a clone to observe usage.
#[derive(Clone)]
pub struct LayerMemory(Rc<State>);
impl LayerMemory {
    fn new(limit: usize, pools: Option<Pools>) -> Self {
        Self(Rc::new(State {
            pools,
            limit,
            bindings: Cell::new(0),
            occupied: Cell::new(0),
            payload: Cell::new(0),
            shortage: Cell::new(None),
            #[cfg(feature = "raster-profile")]
            peak: Cell::new(0),
        }))
    }
    pub(crate) fn bind_pair(
        &self,
        current: [Option<&Binding>; 2],
    ) -> Result<[Binding; 2], BuildError> {
        let ours = current
            .into_iter()
            .flatten()
            .filter(|owner| Rc::ptr_eq(&self.0, &owner.memory.0))
            .count();
        if self.0.bindings.get() != ours {
            return Err(BuildError::InvalidRange);
        }
        self.0.bindings.set(ours + 2);
        Ok([
            Binding {
                memory: self.clone(),
            },
            Binding {
                memory: self.clone(),
            },
        ])
    }
    /// Budget payload across both generations. Surface allocation uses the global heap.
    pub fn contiguous(total_pixel_bytes: usize) -> Self {
        Self::new(total_pixel_bytes, None)
    }
    /// Preallocate pixel blocks and page maps. New frame reservations take only free blocks.
    pub fn blocks(layout: BlockLayout) -> Result<Self, BuildError> {
        Self::make(layout, None, None)
    }
    /// Partition BSP-owned slices into pages. Metadata is allocated once during startup.
    pub fn supplied(
        layout: BlockLayout,
        color: &'static mut [u16],
        alpha: &'static mut [u8],
    ) -> Result<Self, BuildError> {
        Self::make(layout, Some(color), Some(alpha))
    }
    fn make(
        layout: BlockLayout,
        color: Option<&'static mut [u16]>,
        alpha: Option<&'static mut [u8]>,
    ) -> Result<Self, BuildError> {
        let size = layout.block_bytes;
        let (limit, _) = layout.required_bytes()?;
        let slots = 2 * crate::capacity::MAX_EFFECTS;
        Ok(Self::new(
            limit,
            Some(Pools {
                color: Rc::new(RefCell::new(Bank::new(
                    size / 2,
                    layout.rgb_blocks,
                    slots * 2,
                    color,
                )?)),
                alpha: Rc::new(RefCell::new(Bank::new(
                    size,
                    layout.alpha_blocks,
                    slots,
                    alpha,
                )?)),
                layout,
            }),
        ))
    }
    pub fn budget_bytes(&self) -> usize {
        self.0.limit
    }
    pub fn stats(&self) -> LayerMemoryStats {
        let s = &self.0;
        LayerMemoryStats {
            budget_bytes: s.limit,
            payload_bytes: s.payload.get(),
            occupied_bytes: s.occupied.get(),
            pool_metadata_bytes: state_bytes(s.pools.is_some())
                + s.pools
                    .as_ref()
                    .map_or(0, |p| p.color.borrow().metadata + p.alpha.borrow().metadata),
            last_shortage: s.shortage.get(),
            #[cfg(feature = "raster-profile")]
            peak_occupied_bytes: s.peak.get(),
        }
    }
    pub(crate) fn check(
        &self,
        key: Key,
        resource: LayerResource,
        need: usize,
        avail: usize,
    ) -> Result<(), BuildError> {
        if need > avail {
            self.0.shortage.set(Some(LayerShortage {
                key,
                resource,
                requested_bytes: need,
                available_bytes: avail,
            }));
            Err(BuildError::LayerPixels)
        } else {
            Ok(())
        }
    }
    pub(crate) fn allocate(
        &self,
        key: Key,
        color: usize,
        alpha: usize,
        back: usize,
    ) -> Result<(Plane<u16>, Plane<u8>, Plane<u16>, Reservation), BuildError> {
        let payload = color
            .checked_add(back)
            .and_then(|n| n.checked_mul(2))
            .and_then(|n| n.checked_add(alpha))
            .ok_or(BuildError::LayerPixels)?;
        let s = &self.0;
        let (c, a, b, charged) = if let Some(p) = &s.pools {
            let z = p.layout.block_bytes;
            let words = (color * 2).div_ceil(z) + (back * 2).div_ceil(z);
            let bytes = alpha.div_ceil(z);
            self.check(
                key,
                LayerResource::ColorOrBackdrop,
                words.saturating_mul(z),
                p.color.borrow().free.len() * z,
            )?;
            self.check(
                key,
                LayerResource::Alpha,
                bytes.saturating_mul(z),
                p.alpha.borrow().free.len() * z,
            )?;
            (
                Bank::acquire(&p.color, color)?,
                Bank::acquire(&p.alpha, alpha)?,
                Bank::acquire(&p.color, back)?,
                (words + bytes) * z,
            )
        } else {
            self.check(
                key,
                LayerResource::PixelBudget,
                payload,
                s.limit.saturating_sub(s.occupied.get()),
            )?;
            (
                Plane::linear(color)?,
                Plane::linear(alpha)?,
                Plane::linear(back)?,
                payload,
            )
        };
        let n = s.occupied.get() + charged;
        s.occupied.set(n);
        s.payload.set(s.payload.get() + payload);
        #[cfg(feature = "raster-profile")]
        s.peak.set(s.peak.get().max(n));
        Ok((
            c,
            a,
            b,
            Reservation {
                owner: self.clone(),
                charged,
                payload,
            },
        ))
    }
}
/// Each map bank is dimensioned for exactly one pair of command lists.
pub(crate) struct Binding {
    memory: LayerMemory,
}
impl Deref for Binding {
    type Target = LayerMemory;
    fn deref(&self) -> &LayerMemory {
        &self.memory
    }
}
impl Drop for Binding {
    fn drop(&mut self) {
        let n = &self.memory.0.bindings;
        n.set(n.get() - 1);
    }
}
pub(crate) struct Reservation {
    owner: LayerMemory,
    charged: usize,
    payload: usize,
}
impl Drop for Reservation {
    fn drop(&mut self) {
        let s = &self.owner.0;
        s.occupied.set(s.occupied.get() - self.charged);
        s.payload.set(s.payload.get() - self.payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disjoint_free_pages_satisfy_a_larger_surface_without_moving_any_live_page() {
        let rgb = alloc::boxed::Box::leak(alloc::vec![0u16;64].into_boxed_slice());
        let alpha = alloc::boxed::Box::leak(alloc::vec![0u8;16].into_boxed_slice());
        let pool = LayerMemory::supplied(
            BlockLayout {
                block_bytes: 16,
                rgb_blocks: 8,
                alpha_blocks: 1,
            },
            rgb,
            alpha,
        )
        .unwrap();
        let mut layers = Vec::new();
        for k in 0..8 {
            let mut allocation = pool.allocate(Key(k), 8, 0, 0).unwrap();
            allocation.0[0] = k as u16 + 1;
            layers.push(Some(allocation));
        }
        for i in (0..8).step_by(2) {
            layers[i] = None;
        }
        let (plane, _, _, _charge) = pool.allocate(Key(12), 32, 0, 0).unwrap();
        let addresses: Vec<_> = (0..32)
            .step_by(8)
            .map(|i| plane.span(i).as_ptr().addr())
            .collect();
        assert!(addresses.windows(2).all(|a| a[0].abs_diff(a[1]) > 16));
        for i in (1..8).step_by(2) {
            assert_eq!(layers[i].as_ref().unwrap().0[0], i as u16 + 1);
        }
        assert!(pool.allocate(Key(19), 1, 0, 0).is_err());
        assert_eq!(
            pool.stats().last_shortage.unwrap(),
            LayerShortage {
                key: Key(19),
                resource: LayerResource::ColorOrBackdrop,
                requested_bytes: 16,
                available_bytes: 0
            }
        );
        assert_eq!(pool.stats().occupied_bytes, 128);
    }
    #[test]
    fn a_failed_alpha_reservation_does_not_consume_color_blocks() {
        let pool = LayerMemory::blocks(BlockLayout {
            block_bytes: 64,
            rgb_blocks: 5,
            alpha_blocks: 1,
        })
        .unwrap();
        assert!(pool.allocate(Key(1), 32, 65, 0).is_err());
        assert_eq!(pool.stats().occupied_bytes, 0);
        let lease = pool.allocate(Key(2), 32, 64, 128).unwrap();
        assert_eq!(pool.stats().occupied_bytes, 384);
        drop(lease);
        assert_eq!(pool.stats().occupied_bytes, 0);
    }
}
