use crate::geometry::{Point, Rect, Size};

/// Stable identifier for a logical sub-part within a widget.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct PartId(pub u16);

/// Widget-local bounding rectangle for a single resolved sub-part.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PartRect {
    pub id: PartId,
    pub rect: Rect,
}

impl PartRect {
    pub const ZERO: Self = Self {
        id: PartId(0),
        rect: Rect::ZERO,
    };

    #[inline]
    pub const fn new(id: PartId, rect: Rect) -> Self {
        Self { id, rect }
    }
}

/// Caller-provided stack buffer into which [`WidgetParts::resolve_parts`] pushes sub-part rects.
pub struct PartSlots<'a> {
    buf: &'a mut [PartRect],
    len: usize,
}

impl<'a> PartSlots<'a> {
    #[inline]
    pub fn new(buf: &'a mut [PartRect]) -> Self {
        Self { buf, len: 0 }
    }

    #[inline]
    pub fn push(&mut self, id: PartId, rect: Rect) -> bool {
        let Some(slot) = self.buf.get_mut(self.len) else {
            return false;
        };
        *slot = PartRect { id, rect };
        self.len += 1;
        true
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn as_slice(&self) -> &[PartRect] {
        &self.buf[..self.len]
    }

    #[inline]
    pub fn rect(&self, id: PartId) -> Option<Rect> {
        self.as_slice()
            .iter()
            .rev()
            .find(|p| p.id == id)
            .map(|p| p.rect)
    }

    /// Hit-test in reverse push order so later (topmost) parts win on overlap.
    #[inline]
    pub fn hit(&self, local: Point) -> Option<PartId> {
        self.as_slice()
            .iter()
            .rev()
            .find(|p| p.rect.contains_point(local))
            .map(|p| p.id)
    }
}

/// Stack-allocated resolved map of up to `N` widget sub-part rectangles.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PartMap<const N: usize> {
    items: [PartRect; N],
    len: usize,
}

impl<const N: usize> Default for PartMap<N> {
    #[inline]
    fn default() -> Self {
        Self {
            items: [PartRect::ZERO; N],
            len: 0,
        }
    }
}

impl<const N: usize> PartMap<N> {
    #[inline]
    pub fn resolve<P: WidgetParts + ?Sized>(parts: &P, size: Size, rtl: bool) -> Self {
        let mut items = [PartRect::ZERO; N];
        let len = {
            let mut slots = PartSlots::new(&mut items);
            parts.resolve_parts(size, rtl, &mut slots);
            slots.len()
        };
        Self { items, len }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn as_slice(&self) -> &[PartRect] {
        &self.items[..self.len]
    }

    #[inline]
    pub fn rect(&self, id: PartId) -> Option<Rect> {
        self.as_slice()
            .iter()
            .rev()
            .find(|p| p.id == id)
            .map(|p| p.rect)
    }

    /// Hit-test in reverse push order so later (topmost) parts win on overlap.
    #[inline]
    pub fn hit(&self, local: Point) -> Option<PartId> {
        self.as_slice()
            .iter()
            .rev()
            .find(|p| p.rect.contains_point(local))
            .map(|p| p.id)
    }

    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'_, PartRect> {
        self.as_slice().iter()
    }
}

/// Shared sub-part geometry resolver used by both paint and pointer hit-testing.
pub trait WidgetParts {
    fn resolve_parts(&self, size: Size, rtl: bool, out: &mut PartSlots<'_>);

    #[inline]
    fn part_rect(&self, size: Size, rtl: bool, id: PartId) -> Option<Rect> {
        PartMap::<64>::resolve(self, size, rtl).rect(id)
    }

    #[inline]
    fn hit_part(&self, size: Size, rtl: bool, local: Point) -> Option<PartId> {
        PartMap::<64>::resolve(self, size, rtl).hit(local)
    }
}
