//! Explicit, allocation-free grid tracks for forms and shared-axis layouts.
use crate::{
    capacity::BuildError,
    geometry::{Rect, Size},
    node::RetainedTree,
    view::{Align, Length, NodeKind, SlotLink},
};

/// Maximum rows or columns in one template. Grids may be nested.
pub const MAX_GRID_TRACKS: usize = 16;
pub(crate) const ENABLED: usize = crate::capacity::has_kind(NodeKind::Grid) as usize;
pub(crate) const INTRINSIC_AXES: usize = 2 * ENABLED;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GridTrack {
    Px(u16),
    Content,
    /// A nonzero share of the space left after fixed and content tracks.
    Fr(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridCell {
    pub column: u8,
    pub row: u8,
    pub column_span: u8,
    pub row_span: u8,
}
impl GridCell {
    /// Zero-based origins. Both spans must be positive and fit the template.
    pub const fn new(column: u8, row: u8, column_span: u8, row_span: u8) -> Self {
        Self {
            column,
            row,
            column_span,
            row_span,
        }
    }
    fn range(self, axis: usize) -> (usize, usize) {
        if axis == 0 {
            (self.column.into(), self.column_span.into())
        } else {
            (self.row.into(), self.row_span.into())
        }
    }
}

/// A static template can be selected per build for responsive layouts.
/// Direct children occupy successive cells, including hidden children. Trailing cells may be
/// omitted. Cells may overlap intentionally, with normal child paint and hit order.
/// Fixed tracks take precedence over content. On shortage, tracks of the same kind shrink
/// proportionally. Fractional tracks share the remainder. On an unbounded scroll axis they
/// size to content. Rounding assigns spare pixels to earlier logical tracks, including in RTL.
#[derive(Debug, Eq, PartialEq)]
pub struct GridTemplate {
    pub columns: &'static [GridTrack],
    pub rows: &'static [GridTrack],
    pub cells: &'static [GridCell],
}

/// Switch a track grid to this template at the inclusive content-box width.
#[cfg(feature = "responsive-grid")]
#[derive(Debug, Eq, PartialEq)]
pub struct GridBreakpoint {
    pub min_width: u16,
    pub template: &'static GridTemplate,
}

impl GridTemplate {
    pub(crate) fn needs_intrinsic(tracks: &[GridTrack], limit: u32) -> bool {
        // The layout engine uses MAX/4 for the unbounded scrolling dimension.
        tracks.iter().any(|track| {
            matches!(track, GridTrack::Content)
                || (limit >= u32::MAX / 8 && matches!(track, GridTrack::Fr(_)))
        })
    }

    pub(crate) fn validate(&self) -> Result<(), BuildError> {
        for tracks in [self.columns, self.rows] {
            if tracks.len() > MAX_GRID_TRACKS {
                return Err(BuildError::ItemLimit);
            }
            if tracks.is_empty() || tracks.contains(&GridTrack::Fr(0)) {
                return Err(BuildError::InvalidRange);
            }
        }
        for cell in self.cells {
            for (axis, tracks) in [self.columns, self.rows].into_iter().enumerate() {
                let (start, span) = cell.range(axis);
                if span == 0 || start + span > tracks.len() {
                    return Err(BuildError::InvalidRange);
                }
            }
        }
        Ok(())
    }
}

/// Hidden siblings still consume their cell. Portal overlays belong to a separate layout tree.
struct PlacedCells<'a> {
    next: SlotLink,
    cells: core::slice::Iter<'a, GridCell>,
}
impl<'a> PlacedCells<'a> {
    fn new(tree: &RetainedTree, grid: usize, template: &'a GridTemplate) -> Self {
        Self {
            next: tree.nodes[grid].first_child,
            cells: template.cells.iter(),
        }
    }
    fn next(&mut self, tree: &RetainedTree) -> Option<(usize, GridCell)> {
        while let Some(i) = self.next.get() {
            let node = &tree.nodes[i];
            self.next = node.next_sibling;
            if crate::node::HAS_OVERLAY_POOL && node.kind == NodeKind::Modal {
                continue;
            }
            let cell = *self.cells.next()?;
            if node.props.visible() {
                return Some((i, cell));
            }
        }
        None
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum TrackClass {
    Fixed,
    Content,
    Fraction,
}
impl TrackClass {
    fn weight(self, track: GridTrack, intrinsic: u32) -> Option<u32> {
        match (self, track) {
            (Self::Fixed, GridTrack::Px(_)) | (Self::Content, GridTrack::Content) => {
                Some(intrinsic)
            }
            (Self::Fraction, GridTrack::Fr(weight)) => Some(u32::from(weight)),
            _ => None,
        }
    }
}

struct Axis {
    sizes: [u32; MAX_GRID_TRACKS],
    gap: u32,
}
impl Axis {
    fn interval(&self, start: usize, span: usize) -> (u32, u32) {
        let extent = |tracks: &[u32], gaps: usize| {
            tracks
                .iter()
                .copied()
                .fold(gaps as u32 * self.gap, u32::saturating_add)
        };
        let origin = extent(&self.sizes[..start], start);
        let size = extent(&self.sizes[start..start + span], span - 1);
        (origin, size)
    }

    fn solve(
        tree: &RetainedTree,
        grid: usize,
        template: &GridTemplate,
        axis: usize,
        limit: u32,
    ) -> Self {
        let props = &tree.nodes[grid].props;
        let tracks = if axis == 0 {
            template.columns
        } else {
            template.rows
        };
        let requested_gap = if axis == 1 && props.line_spacing > 0 {
            props.line_spacing as u32
        } else {
            props.gap.into()
        };
        let gaps = tracks.len() as u32 - 1;
        let gap = if gaps > 0 {
            requested_gap.min(limit / gaps)
        } else {
            0
        };
        let mut result = Self {
            sizes: [0; MAX_GRID_TRACKS],
            gap,
        };
        for (i, track) in tracks.iter().enumerate() {
            if let GridTrack::Px(px) = track {
                result.sizes[i] = (*px).into();
            }
        }
        // Scroll constraints use MAX/4 as their unbounded maximum.
        let definite = limit < u32::MAX / 8;
        // Resolve single-track contributions before spanning items. Ascending span length
        // preserves the smaller spans' requirements when a wider spanning item is added.
        let spans = if GridTemplate::needs_intrinsic(tracks, limit) {
            tracks.len()
        } else {
            0
        };
        for span in 1..=spans {
            let mut cells = PlacedCells::new(tree, grid, template);
            while let Some((child, cell)) = cells.next(tree) {
                let (start, count) = cell.range(axis);
                if count != span {
                    continue;
                }
                let covered = &tracks[start..start + span];
                if definite && covered.iter().any(|t| matches!(t, GridTrack::Fr(_))) {
                    continue;
                }
                let flexible = covered
                    .iter()
                    .filter(|t| !matches!(t, GridTrack::Px(_)))
                    .count() as u32;
                if flexible == 0 {
                    continue;
                }
                let requested = tree.nodes[child].grid_intrinsic[axis];
                let extra = requested.saturating_sub(result.interval(start, span).1);
                let mut distributed = 0;
                for (offset, track) in covered.iter().enumerate() {
                    if !matches!(track, GridTrack::Px(_)) {
                        result.sizes[start + offset] +=
                            extra / flexible + u32::from(distributed < extra % flexible);
                        distributed += 1;
                    }
                }
            }
        }
        if definite {
            let mut available = limit - gap * gaps;
            for class in [TrackClass::Fixed, TrackClass::Content, TrackClass::Fraction] {
                let total: u64 = tracks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &track)| class.weight(track, result.sizes[i]))
                    .map(u64::from)
                    .sum();
                if total == 0 {
                    continue;
                }
                let allocated = if class == TrackClass::Fraction {
                    available
                } else {
                    u64::from(available).min(total) as u32
                };
                available -= allocated;
                let mut cumulative = 0u64;
                let mut previous = 0;
                for (i, &track) in tracks.iter().enumerate() {
                    let Some(weight) = class.weight(track, result.sizes[i]) else {
                        continue;
                    };
                    cumulative += u64::from(weight);
                    let end = (u64::from(allocated) * cumulative).div_ceil(total) as u32;
                    result.sizes[i] = end - previous;
                    previous = end;
                }
            }
        }
        result
    }
}

pub(crate) fn save_intrinsic(tree: &mut RetainedTree, child: u16, axis: usize, fill: Option<u16>) {
    let i = usize::from(child);
    let margin = tree.layout_extras.get(i).margin;
    let n = &mut tree.nodes[i];
    let (len, preferred) = if axis == 0 {
        (
            &mut n.props.width,
            n.measured_size.width.saturating_add(margin.horizontal()),
        )
    } else {
        (
            &mut n.props.height,
            n.measured_size.height.saturating_add(margin.vertical()),
        )
    };
    n.grid_intrinsic[axis] = preferred;
    if let Some(weight) = fill {
        *len = crate::view::PackedLength::pack(Length::Fill(weight)).with_aux4(len.aux4());
        n.last_measure = crate::node::CachedConstraints::NONE;
    }
}

/// Store the next child constraint in its temporary ink rectangle. The normal arrange pass
/// reconstructs ink from the child's actual layout, as for custom containers.
pub(crate) fn assign_axis(
    tree: &mut RetainedTree,
    grid: usize,
    template: &GridTemplate,
    axis: usize,
    limit: u32,
) -> u32 {
    let solved = Axis::solve(tree, grid, template, axis, limit);
    let mut cells = PlacedCells::new(tree, grid, template);
    while let Some((i, cell)) = cells.next(tree) {
        let node = &mut tree.nodes[i];
        let (start, span) = cell.range(axis);
        let extent = solved.interval(start, span).1;
        if axis == 0 {
            node.ink_rect.w = extent;
        } else {
            node.ink_rect.h = extent;
        }
    }
    solved
        .interval(
            0,
            if axis == 0 {
                template.columns.len()
            } else {
                template.rows.len()
            },
        )
        .1
}

pub(crate) fn arrange(
    tree: &mut RetainedTree,
    grid: usize,
    template: &GridTemplate,
    content: Rect,
) {
    let columns = Axis::solve(tree, grid, template, 0, content.w);
    let rows = Axis::solve(tree, grid, template, 1, content.h);
    let props = &tree.nodes[grid].props;
    let rtl = props.is_rtl();
    let align = props.align_cross();
    let mut cells = PlacedCells::new(tree, grid, template);
    while let Some((i, cell)) = cells.next(tree) {
        let n = &tree.nodes[i];
        let (x, width) = columns.interval(cell.column.into(), cell.column_span.into());
        let (y, height) = rows.interval(cell.row.into(), cell.row_span.into());
        let m = tree.layout_extras.get(i).margin;
        let avail = Size::new(
            width.saturating_sub(m.horizontal()),
            height.saturating_sub(m.vertical()),
        );
        let w = if align == Align::Stretch || matches!(n.props.width_len(), Length::Fill(_)) {
            avail.width
        } else {
            n.measured_size.width.min(avail.width)
        };
        let h = if matches!(n.props.height_len(), Length::Fill(_)) {
            avail.height
        } else {
            n.measured_size.height.min(avail.height)
        };
        let dx = match align {
            Align::Center => (avail.width - w) / 2,
            Align::End => avail.width - w,
            _ => 0,
        };
        let local_x = i64::from(x) + i64::from(m.left) + i64::from(dx);
        let left = if rtl {
            i64::from(content.w) - local_x - i64::from(w)
        } else {
            local_x
        };
        let screen_x =
            (i64::from(content.x) + left).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        tree.nodes[i].ink_rect = Rect::new(
            screen_x,
            (i64::from(content.y) + i64::from(y) + i64::from(m.top))
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            w,
            h,
        );
    }
}
