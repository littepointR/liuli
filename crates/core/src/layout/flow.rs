//! Stack-free layout for statically declared row/column trees.
use crate::geometry::{Rect, Size};
use crate::view::{Align, EdgeInsets, Justify};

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

impl FlowNode for crate::view::PageSite {
    fn parent(&self) -> usize { self.content_parent() }
    fn axis(&self) -> Option<Axis> {
        use crate::view::NodeKind;
        match self.kind {
            NodeKind::Row => Some(Axis::Horizontal),
            NodeKind::Column => Some(Axis::Vertical),
            _ => None,
        }
    }
    fn grows(&self, axis: Axis) -> bool {
        use crate::view::NodeKind;
        match self.kind {
            NodeKind::Column | NodeKind::Custom => true,
            NodeKind::Row | NodeKind::ProgressBar => axis == Axis::Horizontal,
            _ => false,
        }
    }
}

/// Allocation state of one line. It is kept on the layout stack only while
/// that row or column is being visited.
#[derive(Clone, Copy)]
pub(super) struct LineCursor {
    pub cursor: i64,
    pub remaining: u32,
    pub w_total: u32,
    pub rem_left: u32,
    pub extra_gap: u16,
    pub extra_gap_rem: u16,
}

impl LineCursor {
    pub const EMPTY: Self = Self {
        cursor: 0, remaining: 0, w_total: 1, rem_left: 0, extra_gap: 0, extra_gap_rem: 0,
    };

    /// Resolve the complete line from measured children. The iterator can read
    /// Flash declaration slots or retained sibling links without an intermediate list.
    #[inline]
    pub(super) fn start(
        axis: Axis, bounds: Rect, rtl: bool, justify: Justify,
        children: impl Iterator<Item = (Option<u32>, u32)> + Clone,
        gaps: impl FnOnce(u32) -> u32,
    ) -> Self {
        let mut count = 0u32;
        let mut fixed = 0u32;
        let mut total_weight = 0u32;
        let mut fills = 0u32;
        for (weight, outer) in children.clone() {
            count += 1;
            if let Some(weight) = weight {
                total_weight += weight;
                fills += 1;
            } else {
                fixed = fixed.saturating_add(outer);
            }
        }
        let extent = if axis == Axis::Horizontal { bounds.w } else { bounds.h };
        let remaining = extent.saturating_sub(fixed.saturating_add(gaps(count)));
        let w_total = total_weight.max(1);
        let rem_left = if fills == total_weight {
            remaining % w_total
        } else {
            remaining - children.filter_map(|(weight, _)| weight)
                .map(|weight| weighted_share(remaining, weight, w_total)).sum::<u32>()
        };
        let (lead, extra_gap, extra_gap_rem) = if total_weight == 0 && count != 0 && remaining != 0 {
            let cnt = count;
            match justify {
                Justify::Start => (0i64, 0u16, 0u16),
                Justify::Center => ((remaining / 2) as i64, 0, 0),
                Justify::End => (remaining as i64, 0, 0),
                Justify::SpaceBetween => {
                    if cnt > 1 {
                        let gaps = cnt - 1;
                        (
                            0,
                            (remaining / gaps).min(u16::MAX as u32) as u16,
                            (remaining % gaps).min(u16::MAX as u32) as u16,
                        )
                    } else {
                        (0, 0, 0)
                    }
                }
                Justify::SpaceAround => {
                    let unit = remaining / cnt;
                    let rem = remaining % cnt;
                    (
                        (unit / 2) as i64,
                        unit.min(u16::MAX as u32) as u16,
                        rem.min(u16::MAX as u32) as u16,
                    )
                }
                Justify::SpaceEvenly => {
                    let gaps = cnt + 1;
                    let unit = remaining / gaps;
                    let rem = remaining % gaps;
                    let lead = u32::from(rem > 0);
                    (
                        (unit + lead) as i64,
                        unit.min(u16::MAX as u32) as u16,
                        rem.saturating_sub(lead).min(u16::MAX as u32) as u16,
                    )
                }
            }
        } else { (0, 0, 0) };
        let cursor = if axis == Axis::Horizontal && rtl { i64::from(bounds.w) - lead } else { lead };
        Self { cursor, remaining, w_total, rem_left, extra_gap, extra_gap_rem }
    }

    pub(super) fn next(
        &mut self, axis: Axis, bounds: Rect, rtl: bool, margin: EdgeInsets, weight: Option<u32>,
        measured: Size, natural_outer: u32, fill_cross: bool, align: Align, gap: i64,
        baseline: impl FnOnce(u32) -> i64,
    ) -> Rect {
        let horizontal = axis == Axis::Horizontal;
        let (natural_main, natural_cross, main_margin) = if horizontal {
            (measured.width, measured.height, margin.horizontal())
        } else { (measured.height, measured.width, margin.vertical()) };
        let (main, outer) = if let Some(weight) = weight {
            let extra = u32::from(self.rem_left != 0);
            self.rem_left -= extra;
            let outer = weighted_share(self.remaining, weight, self.w_total) + extra;
            (outer.saturating_sub(main_margin), outer)
        } else {
            (natural_main, natural_outer)
        };
        let rect = axis.child_rect(bounds, self.cursor, rtl, margin, main, outer, natural_cross,
            fill_cross, align, baseline);
        let extra = u16::from(self.extra_gap_rem != 0);
        self.extra_gap_rem -= extra;
        let step = i64::from(outer) + gap + i64::from(self.extra_gap) + i64::from(extra);
        self.cursor += if horizontal && rtl { -step } else { step };
        rect
    }
}

#[inline]
pub(super) fn weighted_share(remaining: u32, weight: u32, total: u32) -> u32 {
    if weight == 1 { remaining / total } else {
        (u64::from(remaining) * u64::from(weight) / u64::from(total)) as u32
    }
}

impl Axis {
    /// Allocate a measured row/column child. Margins, cross-axis fill,
    /// alignment and RTL are resolved here for both frozen and live siblings.
    fn child_rect(
        self, content: Rect, cursor: i64, rtl: bool, margin: EdgeInsets,
        main: u32, outer_main: u32, natural_cross: u32, fill_cross: bool, align: Align,
        baseline: impl FnOnce(u32) -> i64,
    ) -> Rect {
        let row = self == Self::Horizontal;
        let (available, margins) = if row {
            (content.h, margin.vertical())
        } else {
            (content.w, margin.horizontal())
        };
        let cross = if fill_cross || align == Align::Stretch {
            available.saturating_sub(margins)
        } else {
            natural_cross
        };
        let outer = cross.saturating_add(margins);
        let spare = available.saturating_sub(outer);
        let offset = match align {
            Align::Center => spare / 2,
            Align::End if row || !rtl => spare,
            Align::Start if !row && rtl => spare,
            Align::Baseline => baseline(outer).clamp(0, i64::from(spare)) as u32,
            _ => 0,
        };
        let (start, across) = if row {
            let start = if rtl { cursor - i64::from(outer_main) } else { cursor };
            (start + i64::from(margin.left), i64::from(offset) + i64::from(margin.top))
        } else {
            (cursor + i64::from(margin.top), i64::from(offset) + i64::from(margin.left))
        };
        self.place(content, start, across, main, cross)
    }

    /// Place a measured child in the container's main/cross coordinate system.
    /// Offsets include margins and may be negative for an RTL or scrolled origin.
    pub(super) fn place(self, bounds: Rect, main: i64, cross: i64, extent: u32, breadth: u32) -> Rect {
        fn coordinate(origin: i32, offset: i64) -> i32 {
            (i64::from(origin) + offset).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        }
        match self {
            Self::Horizontal => Rect::new(coordinate(bounds.x, main), coordinate(bounds.y, cross), extent, breadth),
            Self::Vertical => Rect::new(coordinate(bounds.x, cross), coordinate(bounds.y, main), breadth, extent),
        }
    }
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
        if let Some(axis) = items[i].axis() {
            arrange_children(items, rects, i, axis, gap);
        }
    }
}

/// Reuse a row's committed bounds when only its children's intrinsic widths changed.
/// A nested group needs its own bottom-up measurement and is left to the full allocator.
pub fn arrange_leaf_row<T: FlowNode>(
    items: &[T], rects: &mut [Rect], row: usize, gap: u16, mut measure: impl FnMut(usize) -> Size,
) -> bool {
    if items[row].axis() != Some(Axis::Horizontal)
        || items.iter().skip(row + 1).any(|item| item.parent() == row && item.axis().is_some())
    {
        return false;
    }
    for i in row + 1..items.len() {
        if items[i].parent() == row {
            rects[i] = Rect::from_point_size(crate::geometry::Point::zero(), measure(i));
        }
    }
    arrange_children(items, rects, row, Axis::Horizontal, u32::from(gap));
    true
}

fn arrange_children<T: FlowNode>(items: &[T], rects: &mut [Rect], i: usize, axis: Axis, gap: u32) {
    let row = axis == Axis::Horizontal;
    let b = rects[i];
    let extent = if row { b.w } else { b.h };
    let spacing = if row { gap } else { 0 };
    let children = items[i+1..].iter().zip(&rects[i+1..]).filter(|(item, _)| item.parent() == i);
    let mut line = LineCursor::start(axis, b, false, Justify::Start,
        children.map(|(item, rect)| (item.grows(axis).then_some(1), if row { rect.w } else { rect.h })),
        |count| spacing.saturating_mul(count.saturating_sub(1)));
    for j in i + 1..items.len() {
        if items[j].parent() != i { continue; }
        let mut size = rects[j].size();
        let left = extent.saturating_sub(line.cursor.min(i64::from(u32::MAX)) as u32);
        if row {
            size.width = size.width.min(left);
            size.height = size.height.min(b.h);
        } else { size.height = size.height.min(left); }
        rects[j] = line.next(axis, b, false, EdgeInsets::ZERO, items[j].grows(axis).then_some(1),
            size, if row { size.width } else { size.height }, !row || items[j].grows(Axis::Vertical),
            Align::Center, i64::from(spacing), |_| 0);
    }
}
