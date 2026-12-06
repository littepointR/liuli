//! Prepared outlines in a 1024 × 1024 view box. Caller-owned storage works in flash or RAM.
use crate::{
    capacity::BuildError,
    geometry::{Point, Rect},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathVerb {
    Move(u16, u16),
    Line(u16, u16),
    Quad((u16, u16), (u16, u16)),
    Cubic((u16, u16), (u16, u16), (u16, u16)),
    Close,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathPaint {
    Fill(FillRule),
    /// Width in view-box units, with round caps and joins.
    Stroke(u16),
}

const FILL_ONLY_BIT: u16 = 0x8000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PathEdge {
    pub(crate) from: (u16, u16),
    to_packed: (u16, u16),
}
impl PathEdge {
    pub const EMPTY: Self = Self {
        from: (0, 0),
        to_packed: (0, 0),
    };

    #[inline]
    pub(crate) const fn new(from: (u16, u16), to: (u16, u16), fill_only: bool) -> Self {
        Self {
            from,
            to_packed: (to.0 | if fill_only { FILL_ONLY_BIT } else { 0 }, to.1),
        }
    }

    #[inline]
    pub(crate) const fn to(self) -> (u16, u16) {
        (self.to_packed.0 & !FILL_ONLY_BIT, self.to_packed.1)
    }

    #[inline]
    pub(crate) const fn fill_only(self) -> bool {
        (self.to_packed.0 & FILL_ONLY_BIT) != 0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Path<'a> {
    pub edges: &'a [PathEdge],
}
pub struct PreparedPath<const N: usize> {
    edges: [PathEdge; N],
    len: usize,
}

impl<const N: usize> PreparedPath<N> {
    /// Flatten curves once. Each curve is sampled at `steps` equal parameter intervals.
    /// All coordinates must lie within 0..=1024. Open contours are closed for fills only.
    pub const fn prepare(verbs: &[PathVerb], steps: u8) -> Result<Self, BuildError> {
        let mut path = Self {
            edges: [PathEdge::EMPTY; N],
            len: 0,
        };
        if steps == 0 {
            return Err(BuildError::InvalidRange);
        }
        let mut first = None;
        let mut last = (0, 0);
        let mut i = 0;
        while i <= verbs.len() {
            let end = i == verbs.len();
            let v = if end { PathVerb::Close } else { verbs[i] };
            if end || matches!(v, PathVerb::Move(..) | PathVerb::Close) {
                if let Some(p) = first {
                    if !path.add(last, p, end || !matches!(v, PathVerb::Close)) {
                        return Err(BuildError::PathEdges);
                    }
                    last = p;
                }
                first = None;
            }
            if end {
                break;
            }
            let (a, b, c, parts) = match v {
                PathVerb::Move(x, y) => {
                    if x > 1024 || y > 1024 {
                        return Err(BuildError::InvalidRange);
                    }
                    first = Some((x, y));
                    last = (x, y);
                    i += 1;
                    continue;
                }
                PathVerb::Close => {
                    i += 1;
                    continue;
                }
                PathVerb::Line(x, y) => ((x, y), (x, y), (x, y), 1u32),
                PathVerb::Quad(a, b) => (a, b, b, steps as u32),
                PathVerb::Cubic(a, b, c) => (a, b, c, steps as u32),
            };
            if first.is_none()
                || a.0 > 1024
                || a.1 > 1024
                || b.0 > 1024
                || b.1 > 1024
                || c.0 > 1024
                || c.1 > 1024
            {
                return Err(BuildError::InvalidRange);
            }
            let start = last;
            let mut t = 1;
            while t <= parts {
                let p = match v {
                    PathVerb::Quad(..) => {
                        lerp(lerp(start, a, t, parts), lerp(a, b, t, parts), t, parts)
                    }
                    PathVerb::Cubic(..) => lerp(
                        lerp(lerp(start, a, t, parts), lerp(a, b, t, parts), t, parts),
                        lerp(lerp(a, b, t, parts), lerp(b, c, t, parts), t, parts),
                        t,
                        parts,
                    ),
                    _ => a,
                };
                if !path.add(last, p, false) {
                    return Err(BuildError::PathEdges);
                }
                last = p;
                t += 1;
            }
            i += 1;
        }
        Ok(path)
    }
    const fn add(&mut self, from: (u16, u16), to: (u16, u16), fill_only: bool) -> bool {
        if from.0 == to.0 && from.1 == to.1 {
            return true;
        }
        if self.len == N {
            return false;
        }
        self.edges[self.len] = PathEdge::new(from, to, fill_only);
        self.len += 1;
        true
    }
    pub const fn path(&self) -> Path<'_> {
        Path {
            edges: self.edges.split_at(self.len).0,
        }
    }
}
const fn lerp(a: (u16, u16), b: (u16, u16), t: u32, n: u32) -> (u16, u16) {
    (
        ((a.0 as u32 * (n - t) + b.0 as u32 * t + n / 2) / n) as u16,
        ((a.1 as u32 * (n - t) + b.1 as u32 * t + n / 2) / n) as u16,
    )
}

#[derive(Clone)]
pub struct EdgeIter<'a> {
    cmds: &'a [crate::paint::PaintCmd],
    edges: &'a [PathEdge],
}

impl<'a> EdgeIter<'a> {
    #[inline]
    pub const fn from_slice(edges: &'a [PathEdge]) -> Self {
        Self { cmds: &[], edges }
    }

    #[inline]
    pub const fn from_cmds(cmds: &'a [crate::paint::PaintCmd]) -> Self {
        Self { cmds, edges: &[] }
    }
}

impl<'a> Iterator for EdgeIter<'a> {
    type Item = &'a PathEdge;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some((first, rest)) = self.edges.split_first() {
                self.edges = rest;
                return Some(first);
            }
            let (cmd, rest) = self.cmds.split_first()?;
            self.cmds = rest;
            if let crate::paint::PaintCmd::PathEdges { len, edges } = cmd {
                self.edges = &edges[..usize::from(*len).min(edges.len())];
            }
        }
    }
}

impl Path<'_> {
    /// A conservative fully filled horizontal interval common to every scanline
    /// from `top` through `bottom` (inclusive). Empty if the centre is outside
    /// or an edge might cross it. Works for holes and either winding rule.
    pub fn opaque_span(
        self,
        rect: Rect,
        top: i32,
        bottom: i32,
        rule: FillRule,
    ) -> core::ops::Range<i32> {
        if rect.is_empty() || top < rect.y || bottom < top || i64::from(bottom) >= rect.bottom64() {
            return 0..0;
        }
        let first = sample(top, rect.y, rect.h, 1);
        let last = sample(bottom, rect.y, rect.h, 3);
        let (mut left, mut right) = (0, 1024u16);
        let mut winding = 0;
        for edge in self.edges {
            let (ax, ay) = edge.from;
            let (bx, by) = edge.to();
            let ymin = 4 * i32::from(ay.min(by));
            let ymax = 4 * i32::from(ay.max(by));
            if ymin > last || ymax < first {
                continue;
            }
            if ax.max(bx) < 512 {
                left = left.max(ax.max(bx));
            } else if ax.min(bx) > 512 {
                right = right.min(ax.min(bx));
                // Path can also be a borrowed slice of prepared edges. Do not
                // assume entering and leaving edges are paired at a vertex.
                if ay != by && ((first < ymin && ymin <= last) || (first < ymax && ymax <= last)) {
                    return 0..0;
                }
                if ymin <= first && first < ymax {
                    winding += if by > ay { 1 } else { -1 };
                }
            } else {
                return 0..0;
            }
        }
        if winding == 0 || (rule == FillRule::EvenOdd && winding % 2 == 0) {
            return 0..0;
        }
        // Round towards the interior. Includes a sample on a left edge, but
        // never one on a right edge (the same half-open rule as coverage_span).
        let x0 = (u64::from(left) * u64::from(rect.w)).div_ceil(1024);
        let x1 = u64::from(right) * u64::from(rect.w) / 1024;
        rect.x.saturating_add_unsigned(x0 as u32)..rect.x.saturating_add_unsigned(x1 as u32)
    }

    pub fn contains(self, rect: Rect, p: Point, rule: FillRule) -> bool {
        rect.contains_point(p)
            && contains(
                EdgeIter::from_slice(self.edges),
                sample(p.x, rect.x, rect.w, 2),
                sample(p.y, rect.y, rect.h, 2),
                PathPaint::Fill(rule),
            )
    }
}
#[inline(never)]
fn sample_far(pixel: i32, origin: i32, ext: u32, quarter: u8) -> i32 {
    (((i64::from(pixel) - i64::from(origin)) * 4 + i64::from(quarter)) * 1024)
        .div_euclid(i64::from(ext))
        .clamp(-65536, 65536) as i32
}

// Coordinates in quarter view-box units. Pixel samples are independent of band boundaries.
pub fn sample(pixel: i32, origin: i32, extent: u32, quarter: u8) -> i32 {
    let ext = extent.max(1);
    if let Some(d) = pixel.checked_sub(origin)
        && d.unsigned_abs() < (1 << 17)
        && ext <= i32::MAX as u32
    {
        let num = (d * 4 + i32::from(quarter)) * 1024;
        return num.div_euclid(ext as i32).clamp(-65536, 65536);
    }
    sample_far(pixel, origin, ext, quarter)
}
// Round caps, including zero-length segments. Shared by hit testing and the span painter.
#[inline]
fn within_stroke(px: i32, py: i32, dx: i32, dy: i32, r: i32) -> bool {
    let (px, py, dx, dy, r) = (
        i64::from(px),
        i64::from(py),
        i64::from(dx),
        i64::from(dy),
        i64::from(r),
    );
    let dot = px * dx + py * dy;
    let len = dx * dx + dy * dy;
    if dot <= 0 {
        px * px + py * py <= r * r
    } else if dot >= len {
        (px - dx) * (px - dx) + (py - dy) * (py - dy) <= r * r
    } else {
        let cross = px * dy - py * dx;
        cross * cross <= r * r * len
    }
}
pub fn contains<'a>(
    edges: impl Iterator<Item = &'a PathEdge>,
    x: i32,
    y: i32,
    paint: PathPaint,
) -> bool {
    let mut winding = 0i32;
    for edge in edges {
        let to = edge.to();
        let (ax, ay) = (i32::from(edge.from.0) * 4, i32::from(edge.from.1) * 4);
        let (bx, by) = (i32::from(to.0) * 4, i32::from(to.1) * 4);
        let (dx, dy) = (bx - ax, by - ay);
        match paint {
            PathPaint::Fill(_) => {
                if (ay > y) == (by > y) {
                    continue;
                }
                let cross = dx * (y - ay) - dy * (x - ax);
                if dy > 0 && cross > 0 {
                    winding += 1
                } else if dy < 0 && cross < 0 {
                    winding -= 1
                }
            }
            PathPaint::Stroke(width) => {
                if edge.fill_only() || width == 0 {
                    continue;
                }
                let r = i32::from(width) * 2;
                if x < ax.min(bx) - r
                    || x > ax.max(bx) + r
                    || y < ay.min(by) - r
                    || y > ay.max(by) + r
                {
                    continue;
                }
                if within_stroke(x - ax, y - ay, dx, dy, r) {
                    return true;
                }
            }
        }
    }
    match paint {
        PathPaint::Fill(FillRule::EvenOdd) => winding % 2 != 0,
        PathPaint::Fill(FillRule::NonZero) => winding != 0,
        PathPaint::Stroke(_) => false,
    }
}

/// Coverage for consecutive pixels already clipped to `rect`. Uses 2x2 subpixel samples.
#[inline(never)]
pub fn coverage_span<'a, I: Iterator<Item = &'a PathEdge> + Clone>(
    edges: I,
    rect: Rect,
    origin: Point,
    paint: PathPaint,
    out: &mut [u8],
) {
    let PathPaint::Fill(rule) = paint else {
        let PathPaint::Stroke(width) = paint else {
            unreachable!()
        };
        if width == 0 || rect.is_empty() {
            out.fill(0);
            return;
        }
        let r = i32::from(width) * 2;
        let y0 = sample(origin.y, rect.y, rect.h, 1);
        let y1 = sample(origin.y, rect.y, rect.h, 3);
        let (y_lo, y_hi) = (y0.min(y1), y0.max(y1));
        for (tile, bytes) in out.chunks_mut(32).enumerate() {
            let x0 = origin.x.saturating_add_unsigned((tile * 32) as u32);
            let x_last = x0.saturating_add_unsigned((bytes.len().saturating_sub(1)) as u32);
            let tx0 = sample(x0, rect.x, rect.w, 1);
            let tx1 = sample(x_last, rect.x, rect.w, 3);
            let (x_lo, x_hi) = (tx0.min(tx1), tx0.max(tx1));
            bytes.fill(0);
            // Visit each edge once per tile. Four bits hold the union of covered
            // subpixel samples so joins, overlapping edges and caps blend only once.
            let mut samples = [(0, 0); 32];
            let mut sampled = false;
            for edge in edges.clone() {
                let to = edge.to();
                let (ax, ay) = (4 * i32::from(edge.from.0), 4 * i32::from(edge.from.1));
                let (bx, by) = (4 * i32::from(to.0), 4 * i32::from(to.1));
                let (left, right) = (ax.min(bx) - r, ax.max(bx) + r);
                let (top, bottom) = (ay.min(by) - r, ay.max(by) + r);
                if edge.fill_only() || y_hi < top || y_lo > bottom || x_hi < left || x_lo > right {
                    continue;
                }
                if !sampled {
                    for (i, pair) in samples[..bytes.len()].iter_mut().enumerate() {
                        let px = x0.saturating_add_unsigned(i as u32);
                        *pair = (sample(px, rect.x, rect.w, 1), sample(px, rect.x, rect.w, 3));
                    }
                    sampled = true;
                }
                let span = &samples[..bytes.len()];
                let first = span.partition_point(|&(_, x)| x < left);
                let end = span.partition_point(|&(x, _)| x <= right);
                for i in first..end {
                    if bytes[i] == 15
                        || !rect.contains_point(Point::new(
                            x0.saturating_add_unsigned(i as u32),
                            origin.y,
                        ))
                    {
                        continue;
                    }
                    for (iy, sy) in [y0, y1].into_iter().enumerate() {
                        if sy < top || sy > bottom {
                            continue;
                        }
                        for (ix, sx) in [span[i].0, span[i].1].into_iter().enumerate() {
                            let bit = 1 << (iy * 2 + ix);
                            if bytes[i] & bit == 0
                                && sx >= left
                                && sx <= right
                                && within_stroke(sx - ax, sy - ay, bx - ax, by - ay, r)
                            {
                                bytes[i] |= bit;
                            }
                        }
                    }
                }
            }
            for mask in bytes {
                *mask = (mask.count_ones() as u8 * 15 + 2) / 4;
            }
        }
        return;
    };
    if origin.y < rect.y || i64::from(origin.y) >= rect.bottom64() {
        out.fill(0);
        return;
    }
    for (tile, bytes) in out.chunks_mut(32).enumerate() {
        let x0 = origin.x.saturating_add_unsigned((tile * 32) as u32);
        let len = bytes.len() * 2;
        let mut samples = [0; 64];
        for (i, x) in samples[..len].iter_mut().enumerate() {
            *x = sample(
                x0.saturating_add_unsigned((i / 2) as u32),
                rect.x,
                rect.w,
                1 + 2 * (i % 2) as u8,
            )
        }
        bytes.fill(0);
        for sub_y in [1, 3] {
            let y = sample(origin.y, rect.y, rect.h, sub_y);
            let mut change = [0i32; 65];
            for edge in edges.clone() {
                let to = edge.to();
                let (mut ax, mut ay) = (4 * i32::from(edge.from.0), 4 * i32::from(edge.from.1));
                let (mut bx, mut by) = (4 * i32::from(to.0), 4 * i32::from(to.1));
                let sign = if ay > by {
                    core::mem::swap(&mut ax, &mut bx);
                    core::mem::swap(&mut ay, &mut by);
                    -1
                } else {
                    1
                };
                if y < ay || y >= by {
                    continue;
                }
                let cross = ax * (by - ay) + (bx - ax) * (y - ay);
                let end = samples[..len].partition_point(|x| x * (by - ay) < cross);
                change[0] += sign;
                change[end] -= sign;
            }
            let mut winding = 0;
            for i in 0..len {
                winding += change[i];
                if match rule {
                    FillRule::EvenOdd => winding % 2 != 0,
                    FillRule::NonZero => winding != 0,
                } {
                    bytes[i / 2] += 1
                }
            }
        }
        for (i, a) in bytes.iter_mut().enumerate() {
            let px = x0.saturating_add_unsigned(i as u32);
            *a = if px >= rect.x && i64::from(px) < rect.right64() {
                (*a * 15 + 2) / 4
            } else {
                0
            };
        }
    }
}

pub fn row_is_opaque<'a, I: Iterator<Item = &'a PathEdge> + Clone>(
    edges: I,
    rect: Rect,
    y: i32,
    x_first_px: i32,
    x_last_px: i32,
    rule: FillRule,
) -> bool {
    if x_first_px > x_last_px
        || !rect.contains_point(Point::new(x_first_px, y))
        || !rect.contains_point(Point::new(x_last_px, y))
    {
        return false;
    }
    let x0 = i64::from(sample(x_first_px, rect.x, rect.w, 1));
    let x1 = i64::from(sample(x_last_px, rect.x, rect.w, 3));
    for sub_y in [1, 3] {
        let ys = i64::from(sample(y, rect.y, rect.h, sub_y));
        let mut winding = 0i32;
        for edge in edges.clone() {
            let to = edge.to();
            let (mut ax, mut ay) = (4 * i64::from(edge.from.0), 4 * i64::from(edge.from.1));
            let (mut bx, mut by) = (4 * i64::from(to.0), 4 * i64::from(to.1));
            let sign = if ay > by {
                core::mem::swap(&mut ax, &mut bx);
                core::mem::swap(&mut ay, &mut by);
                -1
            } else {
                1
            };
            if ys < ay || ys >= by {
                continue;
            }
            let dy = by - ay;
            let cross = ax * dy + (bx - ax) * (ys - ay);
            if x1 * dy < cross {
                winding += sign;
            } else if x0 * dy < cross {
                return false;
            }
        }
        let inside = match rule {
            FillRule::EvenOdd => winding % 2 != 0,
            FillRule::NonZero => winding != 0,
        };
        if !inside {
            return false;
        }
    }
    true
}

pub fn coverage<'a, I: Iterator<Item = &'a PathEdge> + Clone>(
    edges: I,
    rect: Rect,
    p: Point,
    paint: PathPaint,
) -> u8 {
    if !rect.contains_point(p) {
        return 0;
    }
    let mut count = 0;
    for sy in [1, 3] {
        let y = sample(p.y, rect.y, rect.h, sy);
        for sx in [1, 3] {
            if contains(edges.clone(), sample(p.x, rect.x, rect.w, sx), y, paint) {
                count += 1
            }
        }
    }
    (count * 15 + 2) / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ref(pixel: i32, origin: i32, extent: u32, quarter: u8) -> i32 {
        (((i64::from(pixel) - i64::from(origin)) * 4 + i64::from(quarter)) * 1024)
            .div_euclid(i64::from(extent.max(1)))
            .clamp(-65536, 65536) as i32
    }

    #[test]
    fn sample_matches_reference_inside_and_outside_range() {
        for &origin in &[-200_000, -10, 0, 40] {
            for &extent in &[1u32, 37, 250, 800] {
                for &px in &[
                    -250_000,
                    origin - 50,
                    origin,
                    origin + 13,
                    origin + 900,
                    300_000,
                ] {
                    for q in [1u8, 2, 3] {
                        assert_eq!(
                            sample(px, origin, extent, q),
                            sample_ref(px, origin, extent, q)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn coverage_span_and_row_is_opaque_match_scalar_coverage() {
        let cut: PreparedPath<8> = PreparedPath::prepare(
            &[
                PathVerb::Move(80, 0),
                PathVerb::Line(944, 0),
                PathVerb::Line(1024, 80),
                PathVerb::Line(1024, 944),
                PathVerb::Line(944, 1024),
                PathVerb::Line(80, 1024),
                PathVerb::Line(0, 944),
                PathVerb::Line(0, 80),
                PathVerb::Close,
            ],
            1,
        )
        .unwrap();
        let notch: PreparedPath<24> = PreparedPath::prepare(
            &[
                PathVerb::Move(0, 0),
                PathVerb::Line(368, 0),
                PathVerb::Quad((412, 0), (432, 220)),
                PathVerb::Quad((512, 620), (592, 220)),
                PathVerb::Quad((612, 0), (656, 0)),
                PathVerb::Line(1024, 0),
                PathVerb::Line(1024, 1024),
                PathVerb::Line(0, 1024),
                PathVerb::Close,
            ],
            4,
        )
        .unwrap();
        let rect = Rect::new(12, 20, 96, 80);
        let clip_x0 = 4;
        let clip_x1 = rect.x + rect.w as i32 + 6;
        let span_w = (clip_x1 - clip_x0) as usize;
        let mut span = [0u8; 128];
        for p in [cut.path(), notch.path()] {
            for paint in [
                PathPaint::Fill(FillRule::NonZero),
                PathPaint::Fill(FillRule::EvenOdd),
                PathPaint::Stroke(0),
                PathPaint::Stroke(24),
            ] {
                for y in (rect.y - 2)..=(rect.y + rect.h as i32 + 1) {
                    coverage_span(
                        p.edges.iter(),
                        rect,
                        Point::new(clip_x0, y),
                        paint,
                        &mut span[..span_w],
                    );
                    for dx in 0..span_w {
                        let expected = coverage(
                            p.edges.iter(),
                            rect,
                            Point::new(clip_x0 + dx as i32, y),
                            paint,
                        );
                        assert_eq!(span[dx], expected, "y={y} dx={dx} paint={paint:?}");
                    }
                    if let PathPaint::Fill(rule) = paint {
                        for top in [y, y - 3] {
                            for x in p.opaque_span(rect, top, y, rule) {
                                assert!((top..=y).all(|row| coverage(
                                    p.edges.iter(),
                                    rect,
                                    Point::new(x, row),
                                    paint
                                ) == 15));
                            }
                        }
                        for (x0, x1) in [
                            (rect.x, rect.x + rect.w as i32 - 1),
                            (rect.x + 12, rect.x + 70),
                            (clip_x0, clip_x1),
                        ] {
                            let all_opaque = (x0..=x1).all(|px| {
                                coverage(p.edges.iter(), rect, Point::new(px, y), paint) == 15
                            });
                            let fast = row_is_opaque(p.edges.iter(), rect, y, x0, x1, rule);
                            if fast {
                                assert!(
                                    all_opaque,
                                    "false positive row_is_opaque at y={y} [{x0}..={x1}]"
                                );
                            }
                            if rect.contains_point(Point::new(x0, y))
                                && rect.contains_point(Point::new(x1, y))
                                && p.edges.len() <= 8
                            {
                                // Chamfered octagon interior scanlines should report opaque.
                                if y >= rect.y + 12
                                    && y <= rect.y + rect.h as i32 - 14
                                    && x0 >= rect.x + 2
                                    && x1 <= rect.x + rect.w as i32 - 3
                                {
                                    assert!(fast, "expected opaque scanline at y={y}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn opaque_span_respects_holes_and_open_edge_slices_across_rows() {
        use PathVerb::*;
        let rings = PreparedPath::<8>::prepare(
            &[
                Move(0, 0),
                Line(1024, 0),
                Line(1024, 1024),
                Line(0, 1024),
                Close,
                Move(320, 300),
                Line(704, 300),
                Line(704, 724),
                Line(320, 724),
                Close,
            ],
            1,
        )
        .unwrap();
        let rect = Rect::new(-29, 11, 85, 49);
        let whole = rings.path();
        assert!(
            !whole
                .opaque_span(rect, 30, 33, FillRule::NonZero)
                .is_empty()
        );
        assert!(
            whole
                .opaque_span(rect, 30, 33, FillRule::EvenOdd)
                .is_empty()
        );
        for path in [
            whole,
            Path {
                edges: &whole.edges[5..6],
            },
        ] {
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                for top in 10..60 {
                    for x in path.opaque_span(rect, top, top + 7, rule) {
                        for y in top..=top + 7 {
                            assert_eq!(
                                coverage(
                                    path.edges.iter(),
                                    rect,
                                    Point::new(x, y),
                                    PathPaint::Fill(rule)
                                ),
                                15
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn sample_floors_negatives_and_fill_clips_outside_wide_rect() {
        assert!(sample(9, 10, 1200, 3) < 0);
        let full: PreparedPath<4> = PreparedPath::prepare(
            &[
                PathVerb::Move(0, 0),
                PathVerb::Line(1024, 0),
                PathVerb::Line(1024, 1024),
                PathVerb::Line(0, 1024),
                PathVerb::Close,
            ],
            1,
        )
        .unwrap();
        let rect = Rect::new(10, 10, 1200, 80);
        let mut out = [99u8; 4];
        coverage_span(
            full.edges.iter(),
            rect,
            Point::new(9, 20),
            PathPaint::Fill(FillRule::EvenOdd),
            &mut out,
        );
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 15);
    }
}
