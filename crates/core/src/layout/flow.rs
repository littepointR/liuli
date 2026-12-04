//! Stack-free layout for statically declared row/column trees.
use crate::geometry::{Rect, Size};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

pub trait FlowNode {
    fn parent(&self) -> usize;
    /// Groups supply their direction. Leaves receive an intrinsic size from the caller.
    fn axis(&self) -> Option<Axis>;
    fn grows(&self, axis: Axis) -> bool;
}

fn coordinate(origin: i32, offset: u32) -> i32 {
    (i64::from(origin) + i64::from(offset)).min(i64::from(i32::MAX)) as i32
}

/// Measure leaves bottom-up, then allocate the supplied bounds top-down. Items
/// are in parent-before-child order, with a row or column at index zero. Each
/// item owns one scratch rectangle, reused for its final allocation.
pub fn arrange<T: FlowNode>(
    items: &[T],
    rects: &mut [Rect],
    bounds: Rect,
    row_gap: u16,
    mut measure: impl FnMut(usize) -> Size,
) {
    assert_eq!(items.len(), rects.len());
    if items.is_empty() {
        return;
    }
    let gap = u32::from(row_gap);
    for i in (0..items.len()).rev() {
        let size = if let Some(axis) = items[i].axis() {
            let mut size = Size::zero();
            let mut count = 0u32;
            for j in i + 1..items.len() {
                if items[j].parent() == i {
                    let r = rects[j];
                    count = count.saturating_add(1);
                    if axis == Axis::Horizontal {
                        size.width = size.width.saturating_add(r.w);
                        size.height = size.height.max(r.h);
                    } else {
                        size.height = size.height.saturating_add(r.h);
                        size.width = size.width.max(r.w);
                    }
                }
            }
            if axis == Axis::Horizontal {
                size.width = size
                    .width
                    .saturating_add(gap.saturating_mul(count.saturating_sub(1)));
            }
            size
        } else {
            measure(i)
        };
        rects[i] = Rect::from_point_size(crate::geometry::Point::zero(), size);
    }
    rects[0] = bounds;
    for i in 0..items.len() {
        let Some(axis) = items[i].axis() else {
            continue;
        };
        let row = axis == Axis::Horizontal;
        let b = rects[i];
        let extent = if row { b.w } else { b.h };
        let mut occupied = 0u32;
        let mut flex = 0u32;
        let mut count = 0u32;
        for j in i + 1..items.len() {
            if items[j].parent() == i {
                let natural = if row { rects[j].w } else { rects[j].h };
                let grows = items[j].grows(axis);
                if grows {
                    flex += 1;
                } else {
                    occupied = occupied.saturating_add(natural);
                }
                count += 1;
            }
        }
        let spacing = if row { gap } else { 0 };
        let mut spare = extent.saturating_sub(
            occupied.saturating_add(spacing.saturating_mul(count.saturating_sub(1))),
        );
        let mut cursor = 0u32;
        for j in i + 1..items.len() {
            if items[j].parent() == i {
                let natural = rects[j];
                let grows = items[j].grows(axis);
                let size = if grows {
                    let n = spare / flex;
                    spare -= n;
                    flex -= 1;
                    n
                } else if row {
                    natural.w
                } else {
                    natural.h
                };
                let size = size.min(extent.saturating_sub(cursor));
                rects[j] = if row {
                    let h = if items[j].grows(Axis::Vertical) {
                        b.h
                    } else {
                        b.h.min(natural.h)
                    };
                    Rect::new(
                        coordinate(b.x, cursor),
                        coordinate(b.y, (b.h - h) / 2),
                        size,
                        h,
                    )
                } else {
                    Rect::new(b.x, coordinate(b.y, cursor), b.w, size)
                };
                cursor = cursor.saturating_add(size).saturating_add(spacing);
            }
        }
    }
}
