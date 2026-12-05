//! A surface's geometry is shared by painting, content clipping, shadows and optional hit testing.
use crate::{
    bitmap::Bitmap,
    geometry::{Point, Rect},
    path::{EdgeIter, FillRule, Path, PathPaint, coverage},
};

/// Independent per-corner radii in logical pixels `[top_left, top_right, bottom_right, bottom_left]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CornerRadii {
    pub top_left: u8,
    pub top_right: u8,
    pub bottom_right: u8,
    pub bottom_left: u8,
}

impl CornerRadii {
    pub const ZERO: Self = Self::uniform(0);

    #[inline]
    pub const fn new(top_left: u8, top_right: u8, bottom_right: u8, bottom_left: u8) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    #[inline]
    pub const fn uniform(r: u8) -> Self {
        Self::new(r, r, r, r)
    }

    #[inline]
    pub const fn top(r: u8) -> Self {
        Self::new(r, r, 0, 0)
    }

    #[inline]
    pub const fn bottom(r: u8) -> Self {
        Self::new(0, 0, r, r)
    }

    #[inline]
    pub const fn left(r: u8) -> Self {
        Self::new(r, 0, 0, r)
    }

    #[inline]
    pub const fn right(r: u8) -> Self {
        Self::new(0, r, r, 0)
    }

    #[inline]
    pub const fn to_array(self) -> [u8; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    #[inline]
    pub const fn is_uniform(self) -> Option<u8> {
        if self.top_left == self.top_right
            && self.top_right == self.bottom_right
            && self.bottom_right == self.bottom_left
        {
            Some(self.top_left)
        } else {
            None
        }
    }

    #[inline]
    pub const fn max(self) -> u8 {
        let a = if self.top_left > self.top_right {
            self.top_left
        } else {
            self.top_right
        };
        let b = if self.bottom_right > self.bottom_left {
            self.bottom_right
        } else {
            self.bottom_left
        };
        if a > b { a } else { b }
    }

    /// Inset all four corner radii by `width` pixels, saturating at zero.
    #[inline]
    pub const fn inset(self, width: u8) -> Self {
        Self::new(
            self.top_left.saturating_sub(width),
            self.top_right.saturating_sub(width),
            self.bottom_right.saturating_sub(width),
            self.bottom_left.saturating_sub(width),
        )
    }

    /// Expand every non-zero corner radius by `outer` pixels while keeping `0` seam corners sharp.
    #[inline]
    pub const fn expand_nonzero(self, outer: u8) -> Self {
        Self::new(
            if self.top_left > 0 {
                self.top_left.saturating_add(outer)
            } else {
                0
            },
            if self.top_right > 0 {
                self.top_right.saturating_add(outer)
            } else {
                0
            },
            if self.bottom_right > 0 {
                self.bottom_right.saturating_add(outer)
            } else {
                0
            },
            if self.bottom_left > 0 {
                self.bottom_left.saturating_add(outer)
            } else {
                0
            },
        )
    }

    /// Horizontal `(left, right)` insets required so a bottom bar of thickness `bar_h` stays inside rounded bottom corners.
    #[inline]
    pub fn bottom_chord_insets(self, bar_h: u32) -> (u32, u32) {
        let chord = |r_u8: u8| -> u32 {
            let r = u32::from(r_u8);
            if r == 0 || bar_h >= r {
                return 0;
            }
            let dy = r - 1;
            let span = isqrt_u32_local(r * r - dy * dy);
            r.saturating_sub(span)
        };
        (chord(self.bottom_left), chord(self.bottom_right))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    /// Use the node's resolved corner radius, including local theme overrides.
    Surface,
    Rectangle,
    Rounded(u8),
    Circle,
    Capsule,
    Path(&'static Path<'static>, FillRule),
    /// Smooth corner curve using the node's resolved radius.
    SmoothSurface,
    /// Smooth corner curve using a fixed radius.
    SmoothRounded(u8),
    /// Independent per-corner radii.
    Corners(CornerRadii),
}
impl Outline {
    /// Resolve logical dimensions after layout, in the same coordinates as the input rectangle.
    pub fn bounds_and_radius(self, rect: Rect, radius: u8) -> (Rect, u32) {
        let side = rect.w.min(rect.h);
        match self {
            Self::Circle => (
                Rect::new(
                    rect.x.saturating_add_unsigned((rect.w - side) / 2),
                    rect.y.saturating_add_unsigned((rect.h - side) / 2),
                    side,
                    side,
                ),
                side / 2,
            ),
            Self::Capsule => (rect, side / 2),
            Self::Rounded(r) | Self::SmoothRounded(r) => (rect, u32::from(r).min(side / 2)),
            Self::Surface | Self::SmoothSurface => (rect, u32::from(radius).min(side / 2)),
            Self::Corners(c) => (rect, u32::from(c.max()).min(side / 2)),
            _ => (rect, 0),
        }
    }
    pub fn coverage(self, rect: Rect, radius: u8, p: Point) -> u8 {
        let (rect, r) = self.bounds_and_radius(rect, radius);
        if !rect.contains_point(p) {
            return 0;
        }
        match self {
            Self::Path(path, rule) => coverage(
                EdgeIter::from_slice(path.edges),
                rect,
                p,
                PathPaint::Fill(rule),
            ),
            Self::Corners(c) => smooth_rounded_coverage(rect, c, false, p),
            #[cfg(feature = "surfaces")]
            Self::SmoothSurface => {
                smooth_rounded_coverage(rect, CornerRadii::uniform(radius), true, p)
            }
            #[cfg(feature = "surfaces")]
            Self::SmoothRounded(rad) => {
                smooth_rounded_coverage(rect, CornerRadii::uniform(rad), true, p)
            }
            _ => rounded_coverage(rect, r, p),
        }
    }
}

/// Resolved geometric silhouette of a widget body or part, unifying [`Outline`], dynamic
/// corner morphing, asymmetric [`CornerRadii`], squircle smoothness, and wide capsules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySilhouette {
    /// Bounding box after [`Outline`] centering/shrinking (for example [`Outline::Circle`]).
    pub bounds: Rect,
    /// Authoritative outline variant (preserving [`Outline::Path`] when path-shaped).
    pub outline: Outline,
    /// Resolved uniform corner radius in pixels (supports `> 255` for wide capsules and circles).
    pub radius: u32,
    /// Explicit or morphed per-corner radii when asymmetric or smooth-morphed.
    pub corners: Option<CornerRadii>,
    /// Whether corners follow the continuous squircle curve.
    pub smooth: bool,
}

impl BodySilhouette {
    /// Clamped per-corner radii (`[u8; 4]`) suitable for [`CornerRadii`]-based rasterizers.
    #[inline]
    pub fn effective_corners(&self) -> CornerRadii {
        let max_side = (self.bounds.w.min(self.bounds.h) / 2).min(255) as u8;
        if let Some(c) = self.corners {
            CornerRadii::new(
                c.top_left.min(max_side),
                c.top_right.min(max_side),
                c.bottom_right.min(max_side),
                c.bottom_left.min(max_side),
            )
        } else {
            CornerRadii::uniform((self.radius.min(255) as u8).min(max_side))
        }
    }

    /// Whether this silhouette is a wide uniform capsule/circle whose radius exceeds `u8::MAX`
    /// or equals half the minor dimension without asymmetric corners.
    #[inline]
    pub const fn is_wide_capsule(&self) -> bool {
        self.corners.is_none() && !self.smooth && self.radius > 255
    }

    /// Inset the silhouette uniformly by `(inset_x, inset_y)`, shrinking corner radii accordingly.
    #[inline]
    pub fn inset_xy(self, inset_x: u32, inset_y: u32) -> Self {
        let shrink = inset_x.min(inset_y);
        let shrink_u8 = shrink.min(255) as u8;
        let bounds = self.bounds.inset(inset_x, inset_y, inset_x, inset_y);
        let side_half = bounds.w.min(bounds.h) / 2;
        Self {
            bounds,
            outline: self.outline,
            radius: self.radius.saturating_sub(shrink).min(side_half),
            corners: self.corners.map(|c| c.inset(shrink_u8)),
            smooth: self.smooth,
        }
    }

    /// Expand the silhouette outward by `outer` pixels (used for focus rings and hit-slop).
    #[inline]
    pub fn expand(self, outer: u32) -> Self {
        if outer == 0 || self.bounds.is_empty() {
            return self;
        }
        let outer_u8 = outer.min(255) as u8;
        Self {
            bounds: self.bounds.expand(outer),
            outline: self.outline,
            radius: if self.radius > 0 {
                self.radius.saturating_add(outer)
            } else {
                0
            },
            corners: self.corners.map(|c| c.expand_nonzero(outer_u8)),
            smooth: self.smooth,
        }
    }

    /// Evaluate 4-bit AA coverage (`0..=15`) of point `p` against this silhouette.
    pub fn coverage(&self, p: Point) -> u8 {
        if !self.bounds.contains_point(p) {
            return 0;
        }
        if let Outline::Path(path, rule) = self.outline {
            return coverage(
                EdgeIter::from_slice(path.edges),
                self.bounds,
                p,
                PathPaint::Fill(rule),
            );
        }
        if self.corners.is_some() || self.smooth {
            return smooth_rounded_coverage(
                self.bounds,
                self.effective_corners(),
                self.smooth && cfg!(feature = "surfaces"),
                p,
            );
        }
        rounded_coverage(self.bounds, self.radius, p)
    }

    /// Horizontal `(left, right)` insets so a bottom bar of height `bar_h` stays inside bottom corners.
    #[inline]
    pub fn bottom_chord_insets(&self, bar_h: u32) -> (u32, u32) {
        self.effective_corners().bottom_chord_insets(bar_h)
    }
}

/// Evaluate 4x4 subpixel corner coverage with independent per-corner radii (`smooth` softens corners).
pub fn smooth_rounded_coverage(rect: Rect, radii: CornerRadii, smooth: bool, p: Point) -> u8 {
    if !rect.contains_point(p) {
        return 0;
    }
    let lx = (i64::from(p.x) - rect.left64()) as u32;
    let ly = (i64::from(p.y) - rect.top64()) as u32;
    let half_w = rect.w / 2;
    let half_h = rect.h / 2;
    let left = lx < half_w;
    let top = ly < half_h;
    let raw_r = match (left, top) {
        (true, true) => radii.top_left,
        (false, true) => radii.top_right,
        (false, false) => radii.bottom_right,
        (true, false) => radii.bottom_left,
    };
    let r = u32::from(raw_r).min(half_w).min(half_h);
    if r == 0 {
        return 15;
    }
    let cx = if left { lx } else { rect.w - 1 - lx };
    let cy = if top { ly } else { rect.h - 1 - ly };
    if cx >= r || cy >= r {
        return 15;
    }
    let dx = 4 * (r - cx) as i32;
    let dy = 4 * (r - cy) as i32;
    let limit = (4 * r as i32) * (4 * r as i32);
    let mut covered = 0u8;
    for a in [1, 3] {
        for b in [1, 3] {
            let u = (dx - a).max(0);
            let v = (dy - b).max(0);
            let dist = if smooth {
                // Squircle-blended radius: pulls corner slightly inside toward L2.4 look.
                u * u + v * v + ((u * v) >> 3)
            } else {
                u * u + v * v
            };
            covered += u8::from(dist <= limit);
        }
    }
    (covered * 15 + 2) / 4
}

pub fn round_corners_band(rect: Rect, radii: CornerRadii, smooth: bool, width: u8, p: Point) -> u8 {
    let outer = smooth_rounded_coverage(rect, radii, smooth, p);
    let w = u32::from(width);
    if w == 0 || outer == 0 {
        return outer;
    }
    let w_u8 = width;
    let inner = CornerRadii::new(
        radii.top_left.saturating_sub(w_u8),
        radii.top_right.saturating_sub(w_u8),
        radii.bottom_right.saturating_sub(w_u8),
        radii.bottom_left.saturating_sub(w_u8),
    );
    outer.saturating_sub(smooth_rounded_coverage(
        rect.inset(w, w, w, w),
        inner,
        smooth,
        p,
    ))
}

pub fn rounded_coverage(rect: Rect, r: u32, p: Point) -> u8 {
    if !rect.contains_point(p) {
        return 0;
    }
    let x = (i64::from(p.x) - rect.left64()) as u32;
    let y = (i64::from(p.y) - rect.top64()) as u32;
    let x = x.min(rect.w - 1 - x);
    let y = y.min(rect.h - 1 - y);
    if x >= r || y >= r {
        return 15;
    }
    // Keep the MCU's common case in 32-bit arithmetic. Large logical canvases
    // can extend far beyond the physical viewport.
    if r > 8191 {
        let dx = 4 * i128::from(r - x);
        let dy = 4 * i128::from(r - y);
        let limit = (4 * i128::from(r)).pow(2);
        let mut covered = 0;
        for a in [1, 3] {
            for b in [1, 3] {
                covered += u8::from((dx - a).pow(2) + (dy - b).pow(2) <= limit);
            }
        }
        return (covered * 15 + 2) / 4;
    }
    let dx = 4 * (r - x) as i32;
    let dy = 4 * (r - y) as i32;
    let limit = (4 * r) as i32;
    let mut n = 0;
    for a in [1, 3] {
        for b in [1, 3] {
            if (dx - a) * (dx - a) + (dy - b) * (dy - b) <= limit * limit {
                n += 1
            }
        }
    }
    (n * 15 + 2) / 4
}
pub fn round_band(rect: Rect, r: u32, width: u8, p: Point) -> u8 {
    let outer = rounded_coverage(rect, r, p);
    let w = u32::from(width);
    if w == 0 || outer == 0 {
        return outer;
    }
    outer.saturating_sub(rounded_coverage(
        rect.inset(w, w, w, w),
        r.saturating_sub(w),
        p,
    ))
}
/// Where a compound control places the part that receives its focus decoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartBounds {
    Inset(crate::view::EdgeInsets),
    /// Edges in 0..=1024 along each axis, relative to the control's layout.
    Relative {
        left: u16,
        top: u16,
        right: u16,
        bottom: u16,
    },
    /// Full region covered by the slider thumb and track at any value.
    SliderTravel,
    /// Centered switch capsule track region of a [`crate::view::NodeKind::Toggle`] control.
    ToggleTrack,
}
impl PartBounds {
    pub fn resolve(self, rect: Rect, parts: &crate::part_style::WidgetPartStyle) -> Rect {
        match self {
            Self::Inset(i) => {
                rect.inset(i.left.into(), i.top.into(), i.right.into(), i.bottom.into())
            }
            Self::Relative {
                left,
                top,
                right,
                bottom,
            } => {
                let scaled = |edge: u16, size: u32| {
                    ((u64::from(edge.min(1024)) * u64::from(size) + 512) / 1024) as u32
                };
                let (x, y) = (scaled(left, rect.w), scaled(top, rect.h));
                Rect::new(
                    rect.x.saturating_add_unsigned(x),
                    rect.y.saturating_add_unsigned(y),
                    scaled(right, rect.w).saturating_sub(x),
                    scaled(bottom, rect.h).saturating_sub(y),
                )
            }
            Self::SliderTravel => parts
                .slider_track_bounds(rect.size())
                .1
                .translate(rect.x, rect.y),
            Self::ToggleTrack => {
                let is_wide_row = rect.w.saturating_mul(2) > rect.h.saturating_mul(5);
                let (track_w, track_h) = if let Some(t) = parts.track_thickness() {
                    let th = rect.h.min(u32::from(t.max(4)));
                    let overhanging_knob =
                        parts.knob_size().is_some_and(|(_, kh)| u32::from(kh) > th);
                    let tw = if is_wide_row {
                        rect.w.min((th * 15 / 8).max(32))
                    } else if th < rect.h && !overhanging_knob && rect.w > th.saturating_mul(7) / 4
                    {
                        let margin = (((rect.h - th) * 2) / 3).min(6) & !1;
                        rect.w.saturating_sub(margin).max(th.saturating_mul(3) / 2)
                    } else {
                        rect.w
                    };
                    (tw, th)
                } else if is_wide_row {
                    let th = ((rect.h * 11) / 16).clamp(8.min(rect.h), rect.h);
                    let tw = ((th * 20) / 11).min(rect.w);
                    (tw, th)
                } else {
                    (rect.w, rect.h)
                };
                Rect::new(
                    rect.x + ((rect.w - track_w) / 2) as i32,
                    rect.y + ((rect.h - track_h) / 2) as i32,
                    track_w,
                    track_h,
                )
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusPart {
    pub part: crate::part_style::WidgetPart,
    pub bounds: PartBounds,
    pub outline: Outline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusTarget {
    Main,
    Part(&'static FocusPart),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitArea {
    /// Use the composition's hit policy when present, otherwise the layout bounds.
    Inherit,
    Bounds,
    Outline,
}
/// Angular travel in screen coordinates, clockwise from the positive x-axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialAngles {
    start_deg: i16,
    sweep_deg: i16,
}

impl DialAngles {
    pub const DEFAULT: Self = Self::new(135, 270);

    pub const fn new(start_deg: i16, sweep_deg: i16) -> Self {
        assert!(sweep_deg != 0 && sweep_deg >= -360 && sweep_deg <= 360);
        Self {
            start_deg: start_deg.rem_euclid(360),
            sweep_deg,
        }
    }

    pub const fn start_deg(self) -> i16 {
        self.start_deg
    }
    pub const fn sweep_deg(self) -> i16 {
        self.sweep_deg
    }

    /// Signed travel for a fraction of the scale, rounded to the nearest degree.
    pub fn travel(self, offset: u16, span: u16) -> i16 {
        let span = u32::from(span.max(1));
        let magnitude = (u32::from(self.sweep_deg.unsigned_abs()) * u32::from(offset).min(span)
            + span / 2)
            / span;
        magnitude as i16 * self.sweep_deg.signum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetGeometry {
    pub outline: Outline,
    pub focus: FocusTarget,
    pub hit: HitArea,
    pub dial: DialAngles,
    pub behavior: Option<&'static crate::part_style::WidgetBehavior>,
}
impl WidgetGeometry {
    pub const fn new(outline: Outline) -> Self {
        Self {
            outline,
            focus: FocusTarget::Main,
            hit: HitArea::Inherit,
            dial: DialAngles::DEFAULT,
            behavior: None,
        }
    }
    pub const fn with_behavior(
        mut self,
        behavior: &'static crate::part_style::WidgetBehavior,
    ) -> Self {
        self.behavior = Some(behavior);
        self
    }
    pub const SURFACE: Self = Self::new(Outline::Surface);
    pub const DIAL: Self = Self {
        hit: HitArea::Outline,
        ..Self::new(Outline::Circle)
    };
}
pub fn body_outline(
    geometry: Option<&WidgetGeometry>,
    composition: Option<&SurfaceComposition>,
) -> Outline {
    match geometry.map(|g| g.outline) {
        None | Some(Outline::Surface) => composition.map_or(Outline::Surface, |c| c.outline),
        Some(outline) => outline,
    }
}

/// Bounds, as well as the pixel-space offsets used to rasterize a focus stroke.
#[derive(Clone, Copy)]
pub struct FocusOutline {
    pub shape: Outline,
    pub body: Rect,
    pub bounds: Rect,
    pub radius: u32,
    pub outer: u8,
    pub corners: Option<CornerRadii>,
    pub smooth: bool,
}
impl FocusOutline {
    pub fn resolve(
        shape: Outline,
        rect: Rect,
        radius: u8,
        ring: crate::view::FocusRingStyle,
        clip: Rect,
    ) -> Self {
        Self::resolve_with_radii(shape, rect, radius, None, false, ring, clip)
    }

    /// Resolve focus outline geometry preserving explicit/morphed per-corner radii and squircle smoothness.
    pub fn resolve_with_radii(
        shape: Outline,
        rect: Rect,
        radius: u8,
        explicit_corners: Option<CornerRadii>,
        smooth_prop: bool,
        ring: crate::view::FocusRingStyle,
        clip: Rect,
    ) -> Self {
        let (body, mut r) = shape.bounds_and_radius(rect, radius);
        let mut corners = explicit_corners.or(match shape {
            Outline::Corners(c) => Some(c),
            _ => None,
        });
        let mut smooth =
            smooth_prop || matches!(shape, Outline::SmoothSurface | Outline::SmoothRounded(_));
        if let Some(c) = corners {
            let side_half = (body.w.min(body.h) / 2).min(255);
            r = u32::from(c.max()).min(side_half);
        }
        if !ring.rounded
            && matches!(
                shape,
                Outline::Surface
                    | Outline::Rounded(_)
                    | Outline::SmoothSurface
                    | Outline::SmoothRounded(_)
                    | Outline::Corners(_)
            )
        {
            r = 0;
            corners = None;
            smooth = false;
        }
        let max_off = i64::from(ring.offset.min(7));
        let (outer, bounds) = if body.is_empty() {
            (0u8, body)
        } else if r > 0 || corners.is_some() {
            let clearance = (body.left64() - clip.left64())
                .min(body.top64() - clip.top64())
                .min(clip.right64() - body.right64())
                .min(clip.bottom64() - body.bottom64());
            let d = clearance.clamp(0, max_off) as u8;
            (d, body.expand(u32::from(d)))
        } else {
            let ext_l = (body.left64() - clip.left64()).clamp(0, max_off) as u32;
            let ext_t = (body.top64() - clip.top64()).clamp(0, max_off) as u32;
            let ext_r = (clip.right64() - body.right64()).clamp(0, max_off) as u32;
            let ext_b = (clip.bottom64() - body.bottom64()).clamp(0, max_off) as u32;
            let d = ext_l.max(ext_t).max(ext_r).max(ext_b) as u8;
            (
                d,
                Rect::new(
                    body.x - ext_l as i32,
                    body.y - ext_t as i32,
                    body.w + ext_l + ext_r,
                    body.h + ext_t + ext_b,
                ),
            )
        };
        Self {
            shape,
            body,
            bounds,
            radius: if r > 0 { r + u32::from(outer) } else { 0 },
            outer,
            corners: corners.map(|c| c.expand_nonzero(outer)),
            smooth,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mask {
    Opaque,
    FadeBottom(u16),
    Alpha(&'static Bitmap),
    Corners(CornerRadii),
    Circular {
        center_x_permille: i16,
        center_y_permille: i16,
        radius_px: u16,
    },
}
impl Mask {
    pub fn coverage(self, rect: Rect, p: Point) -> u8 {
        if !rect.contains_point(p) {
            return 0;
        }
        match self {
            Self::Opaque | Self::FadeBottom(0) => 15,
            Self::FadeBottom(h) => {
                let span = i64::from(h).min(i64::from(rect.h));
                let remaining = rect.bottom64() - 1 - i64::from(p.y);
                ((remaining * 15 + span.saturating_sub(1) / 2) / (span - 1).max(1)).min(15) as u8
            }
            Self::Alpha(b) => b
                .sample_rgba(
                    (i64::from(p.x) - rect.left64()) as u32,
                    (i64::from(p.y) - rect.top64()) as u32,
                    rect.w,
                    rect.h,
                    0,
                )
                .map_or(0, |(_, a)| a),
            #[cfg(feature = "surfaces")]
            Self::Corners(radii) => smooth_rounded_coverage(rect, radii, false, p),
            #[cfg(feature = "surfaces")]
            Self::Circular {
                center_x_permille,
                center_y_permille,
                radius_px,
            } => {
                let cx =
                    (i64::from(rect.x) + i64::from(rect.w) * i64::from(center_x_permille) / 1000)
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                let cy =
                    (i64::from(rect.y) + i64::from(rect.h) * i64::from(center_y_permille) / 1000)
                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                circular_reveal_coverage(Point::new(cx, cy), radius_px, p)
            }
            #[cfg(not(feature = "surfaces"))]
            Self::Circular { radius_px: 0, .. } => 0,
            #[cfg(not(feature = "surfaces"))]
            Self::Corners(_) | Self::Circular { .. } => 15,
        }
    }
}

/// Analytic 4x4 circular distance coverage for circular reveal masks.
#[inline]
pub fn circular_reveal_coverage(center: Point, radius_px: u16, p: Point) -> u8 {
    if radius_px == 0 {
        return 0;
    }
    let dx = (i64::from(p.x) - i64::from(center.x)).abs();
    let dy = (i64::from(p.y) - i64::from(center.y)).abs();
    let r = i64::from(radius_px);
    if dx > r + 1 || dy > r + 1 {
        return 0;
    }
    if dx * dx + dy * dy <= r.saturating_sub(1).pow(2) {
        return 15;
    }
    let dx4 = 4 * dx;
    let dy4 = 4 * dy;
    let limit = (4 * r) * (4 * r);
    let mut covered = 0u8;
    for a in [-1i64, 1] {
        for b in [-1i64, 1] {
            let ux = dx4 + a;
            let uy = dy4 + b;
            covered += u8::from(ux * ux + uy * uy <= limit);
        }
    }
    (covered * 15 + 2) / 4
}
#[inline(always)]
pub fn get_a4(alpha: &[u8], i: usize) -> u8 {
    let byte = alpha[i >> 1];
    if (i & 1) == 0 { byte & 0x0F } else { byte >> 4 }
}

#[inline(always)]
pub fn set_a4(alpha: &mut [u8], i: usize, a: u8) {
    let slot = &mut alpha[i >> 1];
    if (i & 1) == 0 {
        *slot = (*slot & 0xF0) | (a & 0x0F);
    } else {
        *slot = (*slot & 0x0F) | (a << 4);
    }
}

pub const fn mul_a4(a: u8, b: u8) -> u8 {
    ((a as u16 * b as u16 + 7) / 15) as u8
}

#[inline]
const fn isqrt_u32_local(n: u32) -> u32 {
    if n < 2 {
        return n;
    }
    let mut x = 1u32 << (32 - n.leading_zeros()).div_ceil(2);
    loop {
        let next = (x + n / x) / 2;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Shape flag: evaluate [`CornerRadii`] with continuous squircle curvature.
pub const RADIAL_FLAG_SMOOTH: u8 = 1 << 0;
/// Shape flag: evaluate shape coverage as a wide uniform capsule (`side / 2`).
pub const RADIAL_FLAG_WIDE_CAPSULE: u8 = 1 << 1;
/// Shape flag: render a uniform-alpha AA disc (`inner_alpha`, `inner_color`) instead of linear radial falloff.
pub const RADIAL_FLAG_FLAT_DISC: u8 = 1 << 2;

/// Evaluate radial gradient or crisp ink-disc pixel clipped to a full [`CornerRadii`] / capsule / squircle silhouette.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn eval_radial_gradient_silhouette(
    rect: Rect,
    center_dx: i16,
    center_dy: i16,
    radius_px: u16,
    inner_color: crate::geometry::Rgb565,
    outer_color: crate::geometry::Rgb565,
    inner_alpha: u8,
    outer_alpha: u8,
    radii: CornerRadii,
    ring_width: u8,
    shape_flags: u8,
    phase: Point,
    p: Point,
) -> Option<(u16, u8)> {
    let smooth = (shape_flags & RADIAL_FLAG_SMOOTH) != 0;
    let wide_capsule = (shape_flags & RADIAL_FLAG_WIDE_CAPSULE) != 0;
    let flat_disc = (shape_flags & RADIAL_FLAG_FLAT_DISC) != 0;
    let cov_shape = if wide_capsule {
        let cap_r = rect.w.min(rect.h) / 2;
        if ring_width > 0 {
            round_band(rect, cap_r, ring_width, p)
        } else {
            rounded_coverage(rect, cap_r, p)
        }
    } else if ring_width > 0 {
        round_corners_band(rect, radii, smooth, ring_width, p)
    } else if radii.max() > 0 || smooth {
        smooth_rounded_coverage(rect, radii, smooth, p)
    } else if rect.contains_point(p) {
        15
    } else {
        0
    };
    if cov_shape == 0 {
        return None;
    }
    eval_radial_core(
        rect,
        center_dx,
        center_dy,
        radius_px,
        inner_color,
        outer_color,
        inner_alpha,
        outer_alpha,
        flat_disc,
        cov_shape,
        phase,
        p,
    )
}

/// Core radial falloff / flat-disc evaluator given pre-computed `cov_shape` (`1..=15`).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn eval_radial_core(
    rect: Rect,
    center_dx: i16,
    center_dy: i16,
    radius_px: u16,
    inner_color: crate::geometry::Rgb565,
    outer_color: crate::geometry::Rgb565,
    inner_alpha: u8,
    outer_alpha: u8,
    flat_disc: bool,
    cov_shape: u8,
    phase: Point,
    p: Point,
) -> Option<(u16, u8)> {
    let dx = i64::from(p.x) - (i64::from(rect.x) + i64::from(center_dx));
    let dy = i64::from(p.y) - (i64::from(rect.y) + i64::from(center_dy));
    let r = u32::from(radius_px.max(1));
    if flat_disc {
        let r_bound = i64::from(r) + 2;
        if dx.abs() > r_bound || dy.abs() > r_bound {
            return None;
        }
        let d2_q4 = ((dx * dx + dy * dy) * 16).clamp(0, i64::from(u32::MAX)) as u32;
        let d_q2 = isqrt_u32_local(d2_q4);
        let lim_q2 = r.saturating_mul(4).saturating_add(4);
        if d_q2 >= lim_q2 {
            return None;
        }
        let cov_disc = if d_q2 <= r.saturating_mul(4) {
            15
        } else {
            (((lim_q2 - d_q2) * 15 + 2) / 4) as u8
        };
        let a = mul_a4(cov_disc, inner_alpha.min(15));
        let eff_a = mul_a4(cov_shape, a);
        if eff_a == 0 {
            return None;
        }
        return Some((crate::geometry::rgb565_to_u16(inner_color), eff_a));
    }
    let d2 = (dx * dx + dy * dy).clamp(0, i64::from(u32::MAX)) as u32;
    let d = isqrt_u32_local(d2);
    let t = ((d * 256) / r).min(256);
    let a = ((i32::from(inner_alpha.min(15)) * (256 - t as i32)
        + i32::from(outer_alpha.min(15)) * t as i32
        + 128)
        >> 8)
        .clamp(0, 15) as u8;
    let eff_a = mul_a4(cov_shape, a);
    if eff_a == 0 {
        return None;
    }
    let raw = crate::dither::rgb565_lerp_dithered(
        crate::geometry::rgb565_to_u16(inner_color),
        crate::geometry::rgb565_to_u16(outer_color),
        t,
        p.x.wrapping_sub(phase.x),
        p.y.wrapping_sub(phase.y),
    );
    Some((raw, eff_a))
}

/// Evaluate a deterministic radial gradient fill or border ring pixel (`surfaces` feature).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn eval_radial_gradient_pixel(
    rect: Rect,
    center_dx: i16,
    center_dy: i16,
    radius_px: u16,
    inner_color: crate::geometry::Rgb565,
    outer_color: crate::geometry::Rgb565,
    inner_alpha: u8,
    outer_alpha: u8,
    corner_radius: u8,
    ring_width: u8,
    phase: Point,
    p: Point,
) -> Option<(u16, u8)> {
    eval_radial_gradient_silhouette(
        rect,
        center_dx,
        center_dy,
        radius_px,
        inner_color,
        outer_color,
        inner_alpha,
        outer_alpha,
        CornerRadii::uniform(corner_radius),
        ring_width,
        0,
        phase,
        p,
    )
}

/// Evaluate a deterministic linear-gradient border pixel with full [`CornerRadii`] / squircle / capsule support (`surfaces` feature).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn eval_gradient_border_silhouette(
    rect: Rect,
    start: crate::geometry::Rgb565,
    end: crate::geometry::Rgb565,
    direction: u8,
    radii: CornerRadii,
    border_width: u8,
    alpha: u8,
    smooth: bool,
    wide_capsule: bool,
    phase: Point,
    p: Point,
) -> Option<(u16, u8)> {
    if border_width == 0 || alpha == 0 {
        return None;
    }
    let cov = if wide_capsule {
        round_band(rect, rect.w.min(rect.h) / 2, border_width, p)
    } else {
        round_corners_band(rect, radii, smooth, border_width, p)
    };
    let eff_a = mul_a4(cov, alpha.min(15));
    if eff_a == 0 {
        return None;
    }
    let dw = (i64::from(rect.w) - 1).max(1);
    let dh = (i64::from(rect.h) - 1).max(1);
    let lx = i64::from(p.x) - i64::from(rect.x);
    let ly = i64::from(p.y) - i64::from(rect.y);
    let t = match direction {
        crate::paint::GRADIENT_VERTICAL => ((ly * 256) / dh).clamp(0, 256) as u32,
        crate::paint::GRADIENT_DIAGONAL => {
            let tx = ((lx * 256) / dw).clamp(0, 256) as u32;
            let ty = ((ly * 256) / dh).clamp(0, 256) as u32;
            (tx + ty) / 2
        }
        _ => ((lx * 256) / dw).clamp(0, 256) as u32,
    };
    let raw = crate::dither::rgb565_lerp_dithered(
        crate::geometry::rgb565_to_u16(start),
        crate::geometry::rgb565_to_u16(end),
        t,
        p.x.wrapping_sub(phase.x),
        p.y.wrapping_sub(phase.y),
    );
    Some((raw, eff_a))
}

/// Evaluate a deterministic linear-gradient rounded border pixel (`surfaces` feature).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn eval_gradient_border_pixel(
    rect: Rect,
    start: crate::geometry::Rgb565,
    end: crate::geometry::Rgb565,
    direction: u8,
    corner_radius: u8,
    border_width: u8,
    alpha: u8,
    phase: Point,
    p: Point,
) -> Option<(u16, u8)> {
    eval_gradient_border_silhouette(
        rect,
        start,
        end,
        direction,
        CornerRadii::uniform(corner_radius),
        border_width,
        alpha,
        false,
        false,
        phase,
        p,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowSource {
    Outline,
    Content,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceComposition {
    pub outline: Outline,
    pub clip_content: bool,
    pub mask: Mask,
    pub hit_outline: bool,
    /// Content-alpha shadows require the enhanced profile.
    pub shadow_source: ShadowSource,
}
impl SurfaceComposition {
    pub const DEFAULT: Self = Self {
        outline: Outline::Surface,
        clip_content: false,
        mask: Mask::Opaque,
        hit_outline: false,
        shadow_source: ShadowSource::Outline,
    };
    pub fn coverage(self, rect: Rect, radius: u8, p: Point) -> u8 {
        self.coverage_with(self.outline, rect, radius, p)
    }
    pub fn coverage_with(self, outline: Outline, rect: Rect, radius: u8, p: Point) -> u8 {
        self.coverage_with_smooth(outline, rect, radius, false, p)
    }
    pub fn coverage_with_smooth(
        self,
        outline: Outline,
        rect: Rect,
        radius: u8,
        smooth_prop: bool,
        p: Point,
    ) -> u8 {
        let eff_outline = if smooth_prop && matches!(outline, Outline::Surface) {
            Outline::SmoothSurface
        } else if smooth_prop && let Outline::Rounded(r) = outline {
            Outline::SmoothRounded(r)
        } else {
            outline
        };
        let clip = if self.clip_content {
            eff_outline.coverage(rect, radius, p)
        } else {
            15
        };
        mul_a4(clip, self.mask.coverage(rect, p))
    }
    pub const fn masks_content(self) -> bool {
        self.clip_content || !matches!(self.mask, Mask::Opaque)
    }
}
