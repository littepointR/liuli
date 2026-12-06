//! Effects are attached to stable keys and never change measurement or stacking order.
use crate::{
    capacity::{BuildError, MAX_NODES, RawSlot},
    geometry::{Point, Rect, Rgb565},
    node::RetainedTree,
    time::Easing,
};

/// Logical pixel offsets, falloff width and 4-bit opacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    pub color: Rgb565,
    pub x: i8,
    pub y: i8,
    pub blur: u8,
    pub opacity: u8,
}

impl Shadow {
    pub const DITHER_BIT: u8 = 0x80;

    #[inline]
    pub const fn with_dither(mut self, dither: bool) -> Self {
        if dither {
            self.opacity |= Self::DITHER_BIT;
        } else {
            self.opacity &= !Self::DITHER_BIT;
        }
        self
    }

    #[inline]
    pub const fn dither(self) -> bool {
        (self.opacity & Self::DITHER_BIT) != 0
    }

    #[inline]
    pub const fn alpha(self) -> u8 {
        self.opacity & 0x7F
    }

    pub fn bounds(self, rect: Rect) -> Rect {
        rect.translate(self.x.into(), self.y.into())
            .expand(self.blur.into())
    }
    pub fn pressed(self, amount: u8) -> Self {
        self.pressed_scaled(amount, 15)
    }
    /// Compress shadow offsets and blur proportionally to `amount` (0..=15)
    /// up to `max_shrink` out of 30 (`15` = 50% compression, `30` = collapse to zero).
    pub fn pressed_scaled(self, amount: u8, max_shrink: u8) -> Self {
        let shrink = ((u16::from(amount.min(15)) * u16::from(max_shrink.min(30)) + 7) / 15) as i16;
        let scale = 30 - shrink;
        Self {
            x: (i16::from(self.x) * scale / 30) as i8,
            y: (i16::from(self.y) * scale / 30) as i8,
            blur: (i16::from(self.blur) * scale / 30) as u8,
            ..self
        }
    }

    /// Apply press depth response: compresses standard shadows, or lifts (`is_lift`) MD1 raised buttons/FABs.
    pub fn apply_press_depth(self, amount: u8, depth: PressDepth) -> Self {
        if !depth.is_enabled() {
            return self;
        }
        if cfg!(feature = "surfaces") && depth.is_lift() {
            let amt = i16::from(amount.min(15));
            let boost_blur = ((u16::from(depth.scale()) * amt as u16 + 7) / 15) as u8;
            let boost_xy = ((amt + 2) / 4) as i8;
            let nx = if self.x < 0 {
                self.x.saturating_sub(boost_xy)
            } else if self.x > 0 {
                self.x.saturating_add(boost_xy)
            } else {
                0
            };
            let ny = if self.y < 0 {
                self.y.saturating_sub(boost_xy)
            } else {
                self.y.saturating_add(boost_xy)
            };
            Self {
                x: nx,
                y: ny,
                blur: self.blur.saturating_add(boost_blur),
                ..self
            }
        } else {
            self.pressed_scaled(amount, depth.scale())
        }
    }
}

/// Shadow compression profile when a decorated node or descendant is pressed.
/// All-zero (`DEFAULT`) matches the standard 120 ms EaseOutCubic 50% compression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressDepth {
    duration_ms: u16,
    scale: u8,
    mode: u8,
}

impl PressDepth {
    pub const DEFAULT: Self = Self {
        duration_ms: 0,
        scale: 0,
        mode: 0,
    };
    pub const OFF: Self = Self {
        duration_ms: 0,
        scale: 0,
        mode: 1,
    };

    /// Custom press compression: `scale` in `0..=30` (`15` = 50%, `0` disables).
    #[inline]
    pub const fn custom(duration_ms: u16, scale: u8, easing: Easing) -> Self {
        if scale == 0 {
            return Self::OFF;
        }
        let clamped = if scale > 30 { 30 } else { scale };
        let mode = 2 + easing as u8;
        Self {
            duration_ms,
            scale: clamped,
            mode,
        }
    }

    /// Elevated press-lift profile (MD1 raised button / FAB response on press).
    #[inline]
    pub const fn lift(duration_ms: u16, extra_blur: u8, easing: Easing) -> Self {
        let clamped = if extra_blur > 24 { 24 } else { extra_blur };
        Self {
            duration_ms,
            scale: clamped,
            mode: 0x80 | (2 + easing as u8),
        }
    }

    #[inline]
    pub const fn is_lift(self) -> bool {
        (self.mode & 0x80) != 0
    }

    #[inline]
    pub const fn is_enabled(self) -> bool {
        let raw = self.mode & 0x7F;
        raw != 1 && (raw == 0 || self.is_lift() || self.scale > 0)
    }

    #[inline]
    pub const fn duration_ms(self) -> u16 {
        match self.mode {
            0 => 120,
            1 => 0,
            _ => self.duration_ms,
        }
    }

    #[inline]
    pub const fn scale(self) -> u8 {
        match self.mode {
            0 => 15,
            1 => 0,
            _ => self.scale,
        }
    }

    #[inline]
    pub const fn easing(self) -> Easing {
        match self.mode & 0x7F {
            0 | 1 => Easing::EaseOutCubic,
            n => Easing::from_id(n - 2),
        }
    }
}

impl Default for PressDepth {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A plane rotating about its vertical centre. One complete turn is 256 units.
/// Positive angles bring the left edge nearer. The projected plane fits its layout box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Projection(pub u8);

/// The inverse mapping for a vertical screen column. Rendering reuses the
/// horizontal perspective solve for every pixel in that column.
#[derive(Clone, Copy)]
pub struct ProjectedColumn {
    x: i32,
    top: i32,
    height: u32,
    gain: i32,
    fit: i32,
}

impl ProjectedColumn {
    #[inline(always)]
    pub const fn x(self) -> i32 {
        self.x
    }

    #[inline(always)]
    pub fn contains_y_norm(self, norm: i32) -> bool {
        if self.fit == 0 {
            return true;
        }
        if norm >= 0 {
            norm * self.gain < 1024 * self.fit
        } else {
            (-norm) * self.gain < 1025 * self.fit
        }
    }

    #[inline]
    pub fn at(self, y: i32) -> Option<Point> {
        let norm = Projection::row_norm(self.top, self.height, y)?;
        if self.fit == 0 {
            return Some(Point::new(self.x, y));
        }
        let v = norm * self.gain / self.fit;
        if !(-1024..1024).contains(&v) {
            return None;
        }
        let row = (i64::from(v + 1024) * i64::from(self.height)) >> 11;
        Some(Point::new(self.x, (i64::from(self.top) + row) as i32))
    }

    /// Evaluate the inverse perspective mapping using a precomputed row normal and fit reciprocal.
    /// Produces the exact same result as [`Self::at`] without a per-pixel division.
    #[inline]
    pub fn at_norm(self, y: i32, norm: i32, fit_recip: u32) -> Option<Point> {
        if self.fit == 0 {
            return Some(Point::new(self.x, y));
        }
        let prod = norm * self.gain;
        let q = ((u64::from(prod.unsigned_abs()) * u64::from(fit_recip)) >> 34) as i32;
        let v = if prod < 0 { -q } else { q };
        if !(-1024..1024).contains(&v) {
            return None;
        }
        let row = if self.height <= (u32::MAX >> 11) {
            i64::from(((v + 1024) as u32 * self.height) >> 11)
        } else {
            (i64::from(v + 1024) * i64::from(self.height)) >> 11
        };
        Some(Point::new(self.x, (i64::from(self.top) + row) as i32))
    }
}

impl Projection {
    /// Precompute the normalized vertical offset for scanline `y` inside `[rect_y, rect_y + rect_h)`.
    #[inline]
    pub fn row_norm(rect_y: i32, rect_h: u32, y: i32) -> Option<i32> {
        let dy = i64::from(y) - i64::from(rect_y);
        if dy < 0 || dy >= i64::from(rect_h) {
            return None;
        }
        // A normal display fits the fixed-point numerator in a native register.
        // Retain the exact same rounding for arbitrarily tall logical rectangles.
        let normalized = if rect_h <= (i32::MAX / 1024) as u32 {
            ((2 * dy as i32 + 1 - rect_h as i32) * 1024).div_euclid(rect_h as i32)
        } else {
            ((2 * dy + 1 - i64::from(rect_h)) * 1024).div_euclid(i64::from(rect_h)) as i32
        };
        Some(normalized)
    }

    /// Precompute the Q34 ceiling reciprocal of `fit` for [`ProjectedColumn::at_norm`].
    #[inline]
    pub fn fit_recip(self) -> u32 {
        if self.0 == 0 {
            return 0;
        }
        let sin = i64::from(crate::bitmap::sine(self.0)) / 16;
        let fit = (3 * 1024 - sin.abs()) as u64;
        (1u64 << 34).div_ceil(fit) as u32
    }

    /// Map a point on the unprojected plane into its projected screen position inside `rect`.
    #[inline]
    pub fn project_point(self, rect: Rect, p: Point) -> Point {
        if self.0 == 0 || rect.w == 0 || rect.h == 0 {
            return p;
        }
        const Q: i64 = 1024;
        let sin = i64::from(crate::bitmap::sine(self.0)) / 16;
        let cos = i64::from(crate::bitmap::sine(self.0.wrapping_add(64))) / 16;
        let fit = 3 * Q - sin.abs();
        let w = i64::from(rect.w);
        let h = i64::from(rect.h);
        let u = ((2 * (i64::from(p.x) - i64::from(rect.x)) - w) * Q) / w;
        let v = ((2 * (i64::from(p.y) - i64::from(rect.y)) - h) * Q) / h;
        let denom = (3 * Q * Q + u * sin).max(1);
        let xs_norm = (u * cos * fit) / denom;
        let gain = (3 * Q + (u * sin) / Q).max(1);
        let ys_norm = (v * fit) / gain;
        let sx = rect.x + (((xs_norm + Q) * w + Q) / (2 * Q)) as i32;
        let sy = rect.y + (((ys_norm + Q) * h + Q) / (2 * Q)) as i32;
        Point::new(sx, sy)
    }

    /// Map a screen pixel centre back to the plane. Input and rendering share the rounding.
    pub fn unproject(self, rect: Rect, p: Point) -> Option<Point> {
        self.column(rect, p.x)?.at(p.y)
    }

    #[inline]
    pub fn column(self, rect: Rect, screen_x: i32) -> Option<ProjectedColumn> {
        let dx = i64::from(screen_x) - i64::from(rect.x);
        let w = i64::from(rect.w);
        if dx < 0 || dx >= w || rect.h == 0 {
            return None;
        }
        let mut column = ProjectedColumn {
            x: screen_x,
            top: rect.y,
            height: rect.h,
            gain: 0,
            fit: 0,
        };
        if self.0 == 0 {
            return Some(column);
        }
        let sin = i32::from(crate::bitmap::sine(self.0)) / 16;
        let cos = i32::from(crate::bitmap::sine(self.0.wrapping_add(64))) / 16;
        if cos == 0 {
            return None;
        }
        const Q: i32 = 1024;
        let x = if rect.w <= (i32::MAX / Q) as u32 {
            ((2 * dx as i32 + 1 - rect.w as i32) * Q).div_euclid(rect.w as i32)
        } else {
            ((2 * dx + 1 - w) * i64::from(Q)).div_euclid(w) as i32
        };
        let fit = 3 * Q - sin.abs();
        let denominator = cos * fit - x * sin;
        if denominator == 0 {
            return None;
        }
        let num = (3 * (Q as u32) * (Q as u32)) * x.unsigned_abs();
        let mag = num / denominator.unsigned_abs();
        let neg = (x < 0) ^ (denominator < 0);
        if mag > Q as u32 || (!neg && mag == Q as u32) {
            return None;
        }
        let u = if neg { -(mag as i32) } else { mag as i32 };
        let col_dx = if rect.w <= (u32::MAX >> 11) {
            i64::from(((u + Q) as u32 * rect.w) >> 11)
        } else {
            (i64::from(u + Q) * w) >> 11
        };
        column.x = (i64::from(rect.x) + col_dx) as i32;
        column.gain = 3 * Q + (u * sin) / Q;
        column.fit = fit;
        Some(column)
    }
}

/// Blending mode applied when compositing an isolated [`Layer`] over its backdrop.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerBlend {
    #[default]
    Normal = 1,
    PlusLighter = 2,
    Multiply = 3,
}

/// Apply integer saturation (`saturation_q3`, where `8` = `1.0x`, `0..=24`) and deterministic
/// spatial micro-grain (`noise_alpha` in `0..=15`) to an RGB565 word at screen pixel `(gx, gy)`.
#[inline]
pub fn apply_backdrop_grade(raw: u16, saturation_q3: u8, noise_alpha: u8, gx: i32, gy: i32) -> u16 {
    if saturation_q3 == 8 && noise_alpha == 0 {
        return raw;
    }
    let r5 = i32::from(raw >> 11);
    let mut g6 = i32::from((raw >> 5) & 0x3F);
    let b5 = i32::from(raw & 0x1F);
    let mut r6 = (r5 << 1) | (r5 >> 4);
    let mut b6 = (b5 << 1) | (b5 >> 4);

    if saturation_q3 != 8 {
        let sat = i32::from(saturation_q3.min(24));
        let y6 = (r6 * 19 + g6 * 38 + b6 * 7 + 32) >> 6;
        r6 = (y6 + (((r6 - y6) * sat + if r6 >= y6 { 4 } else { -4 }) >> 3)).clamp(0, 63);
        g6 = (y6 + (((g6 - y6) * sat + if g6 >= y6 { 4 } else { -4 }) >> 3)).clamp(0, 63);
        b6 = (y6 + (((b6 - y6) * sat + if b6 >= y6 { 4 } else { -4 }) >> 3)).clamp(0, 63);
    }

    if noise_alpha > 0 {
        let mut h = (gx as u32).wrapping_mul(0x9E37_79B1) ^ (gy as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        h = h.wrapping_mul(0xC2B2_AE35);
        h ^= h >> 16;
        let signed = ((h & 31) as i32) - 16; // -16..=15
        let na = i32::from(noise_alpha.min(15));
        let delta6 = (signed * na) / 24;
        r6 = (r6 + delta6).clamp(0, 63);
        g6 = (g6 + delta6).clamp(0, 63);
        b6 = (b6 + delta6).clamp(0, 63);
    }

    let rr = (r6 >> 1).clamp(0, 31) as u16;
    let rg = g6.clamp(0, 63) as u16;
    let rb = (b6 >> 1).clamp(0, 31) as u16;
    (rr << 11) | (rg << 5) | rb
}

/// Blend an RGB565 foreground pixel over a background pixel with 4-bit alpha (`0..=15`) using `mode`.
#[inline]
pub fn blend_layer_mode_u16(fg_raw: u16, bg_raw: u16, alpha_a4: u8, mode: LayerBlend) -> u16 {
    let a = alpha_a4.min(15);
    if a == 0 {
        return bg_raw;
    }
    let fr = u32::from(fg_raw >> 11);
    let fg_g = u32::from((fg_raw >> 5) & 0x3F);
    let fb = u32::from(fg_raw & 0x1F);
    let br = u32::from(bg_raw >> 11);
    let bg_g = u32::from((bg_raw >> 5) & 0x3F);
    let bb = u32::from(bg_raw & 0x1F);
    let a32 = u32::from(a);

    match mode {
        LayerBlend::Normal => {
            if a == 15 {
                return fg_raw;
            }
            let inv = 15 - a32;
            let r = ((fr * a32 + br * inv + 7) * 4370) >> 16;
            let g = ((fg_g * a32 + bg_g * inv + 7) * 4370) >> 16;
            let b = ((fb * a32 + bb * inv + 7) * 4370) >> 16;
            ((r << 11) | (g << 5) | b) as u16
        }
        LayerBlend::PlusLighter => {
            let dr = ((fr * a32 + 7) * 4370) >> 16;
            let dg = ((fg_g * a32 + 7) * 4370) >> 16;
            let db = ((fb * a32 + 7) * 4370) >> 16;
            let r = (br + dr).min(31);
            let g = (bg_g + dg).min(63);
            let b = (bb + db).min(31);
            ((r << 11) | (g << 5) | b) as u16
        }
        LayerBlend::Multiply => {
            let mr = (br * fr + 15) / 31;
            let mg = (bg_g * fg_g + 31) / 63;
            let mb = (bb * fb + 15) / 31;
            if a == 15 {
                return ((mr << 11) | (mg << 5) | mb) as u16;
            }
            let inv = 15 - a32;
            let r = ((mr * a32 + br * inv + 7) * 4370) >> 16;
            let g = ((mg * a32 + bg_g * inv + 7) * 4370) >> 16;
            let b = ((mb * a32 + bb * inv + 7) * 4370) >> 16;
            ((r << 11) | (g << 5) | b) as u16
        }
    }
}

/// Isolate the decorated node and all its descendants as one transparent surface.
/// Backdrop radius is in logical pixels (0..=24). Its input includes preceding siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub opacity: u8,
    pub projection: Projection,
    pub backdrop_radius: u8,
    pub tint_color: Rgb565,
    pub tint_alpha: u8,
    pub scale_permille: u16,
    pub saturation_q3: u8,
    pub noise_alpha: u8,
    pub blend_mode: LayerBlend,
}
impl Layer {
    pub const OPAQUE: Self = Self {
        opacity: 15,
        projection: Projection(0),
        backdrop_radius: 0,
        tint_color: Rgb565::new(0, 0, 0),
        tint_alpha: 0,
        scale_permille: 1000,
        saturation_q3: 8,
        noise_alpha: 0,
        blend_mode: LayerBlend::Normal,
    };

    #[inline]
    pub const fn with_opacity(mut self, opacity: u8) -> Self {
        self.opacity = opacity;
        self
    }

    #[inline]
    pub const fn with_projection(mut self, projection: Projection) -> Self {
        self.projection = projection;
        self
    }

    #[inline]
    pub const fn with_backdrop_radius(mut self, backdrop_radius: u8) -> Self {
        self.backdrop_radius = backdrop_radius;
        self
    }

    #[inline]
    pub const fn with_tint(mut self, tint_color: Rgb565, tint_alpha: u8) -> Self {
        self.tint_color = tint_color;
        self.tint_alpha = tint_alpha;
        self
    }

    #[inline]
    pub const fn with_scale_permille(mut self, scale_permille: u16) -> Self {
        self.scale_permille = scale_permille;
        self
    }

    #[inline]
    pub const fn with_saturation_q3(mut self, saturation_q3: u8) -> Self {
        self.saturation_q3 = saturation_q3;
        self
    }

    #[inline]
    pub const fn with_noise(mut self, noise_alpha: u8) -> Self {
        self.noise_alpha = noise_alpha;
        self
    }

    #[inline]
    pub const fn with_blend_mode(mut self, blend_mode: LayerBlend) -> Self {
        self.blend_mode = blend_mode;
        self
    }

    #[inline]
    pub const fn has_backdrop_filter(self) -> bool {
        self.backdrop_radius > 0 || self.saturation_q3 != 8 || self.noise_alpha > 0
    }

    /// Screen bounding box covered by this layer after 2D scaling around `rect`'s center.
    #[inline]
    pub fn output_bounds(self, rect: Rect) -> Rect {
        if self.scale_permille == 1000 || rect.is_empty() {
            return rect;
        }
        let s = u64::from(self.scale_permille);
        let sw = ((u64::from(rect.w) * s + 500) / 1000).max(1) as u32;
        let sh = ((u64::from(rect.h) * s + 500) / 1000).max(1) as u32;
        let sx = rect
            .x
            .saturating_add(((rect.w as i64 - sw as i64) / 2) as i32);
        let sy = rect
            .y
            .saturating_add(((rect.h as i64 - sh as i64) / 2) as i32);
        Rect::new(sx, sy, sw, sh)
    }

    /// Map a child sub-rectangle in `layer_rect`'s local coordinates into `layer`'s screen coordinates.
    #[inline]
    pub fn project_subrect(self, layer_rect: Rect, sub: Rect) -> Rect {
        if sub.is_empty() || layer_rect.is_empty() {
            return Rect::ZERO;
        }
        let mut proj = if self.projection.0 == 0 {
            sub
        } else {
            let x1 = sub.right64().saturating_sub(1) as i32;
            let y1 = sub.bottom64().saturating_sub(1) as i32;
            let corners = [
                self.projection
                    .project_point(layer_rect, Point::new(sub.x, sub.y)),
                self.projection
                    .project_point(layer_rect, Point::new(x1, sub.y)),
                self.projection
                    .project_point(layer_rect, Point::new(sub.x, y1)),
                self.projection
                    .project_point(layer_rect, Point::new(x1, y1)),
            ];
            let min_x = corners.iter().map(|p| p.x).min().unwrap_or(sub.x);
            let min_y = corners.iter().map(|p| p.y).min().unwrap_or(sub.y);
            let max_x = corners.iter().map(|p| p.x).max().unwrap_or(x1);
            let max_y = corners.iter().map(|p| p.y).max().unwrap_or(y1);
            Rect::new(
                min_x,
                min_y,
                (max_x.saturating_sub(min_x).saturating_add(1)).max(1) as u32,
                (max_y.saturating_sub(min_y).saturating_add(1)).max(1) as u32,
            )
        };
        if self.scale_permille != 1000 {
            let out = self.output_bounds(layer_rect);
            let lw = i64::from(layer_rect.w.max(1));
            let lh = i64::from(layer_rect.h.max(1));
            let ow = i64::from(out.w);
            let oh = i64::from(out.h);
            let nx0 =
                out.x + (((i64::from(proj.x) - i64::from(layer_rect.x)) * ow + lw / 2) / lw) as i32;
            let ny0 =
                out.y + (((i64::from(proj.y) - i64::from(layer_rect.y)) * oh + lh / 2) / lh) as i32;
            let nx1 =
                out.x + (((proj.right64() - i64::from(layer_rect.x)) * ow + lw / 2) / lw) as i32;
            let ny1 =
                out.y + (((proj.bottom64() - i64::from(layer_rect.y)) * oh + lh / 2) / lh) as i32;
            proj = Rect::new(
                nx0,
                ny0,
                (nx1.saturating_sub(nx0)).max(1) as u32,
                (ny1.saturating_sub(ny0)).max(1) as u32,
            );
        }
        proj
    }

    /// Map a screen coordinate back into `rect`'s unscaled, unprojected layout coordinate space.
    #[inline]
    pub fn unproject(self, rect: Rect, screen_pt: Point) -> Option<Point> {
        let p = if self.scale_permille == 1000 {
            screen_pt
        } else {
            let out = self.output_bounds(rect);
            if !out.contains_point(screen_pt) {
                return None;
            }
            let dx = i64::from(screen_pt.x) - i64::from(out.x);
            let dy = i64::from(screen_pt.y) - i64::from(out.y);
            let px = rect.x + (((dx * 2 + 1) * i64::from(rect.w)) / (2 * i64::from(out.w))) as i32;
            let py = rect.y + (((dy * 2 + 1) * i64::from(rect.h)) / (2 * i64::from(out.h))) as i32;
            let mapped = Point::new(px, py);
            if !rect.contains_point(mapped) {
                return None;
            }
            mapped
        };
        self.projection.unproject(rect, p)
    }
}
impl Default for Layer {
    fn default() -> Self {
        Self::OPAQUE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SurfaceStyle {
    pub composition: Option<&'static crate::composition::SurfaceComposition>,
    pub shadow: Option<Shadow>,
    pub press_depth: PressDepth,
    #[cfg(feature = "layers")]
    pub layer: Option<Layer>,
    #[cfg(feature = "surfaces")]
    pub ambient_shadow: Option<Shadow>,
    #[cfg(feature = "surfaces")]
    pub reveal: Option<(i16, i16, u16)>,
}
impl SurfaceStyle {
    pub const FLAT: Self = Self {
        composition: None,
        shadow: None,
        press_depth: PressDepth::DEFAULT,
        #[cfg(feature = "layers")]
        layer: None,
        #[cfg(feature = "surfaces")]
        ambient_shadow: None,
        #[cfg(feature = "surfaces")]
        reveal: None,
    };
    pub const fn has_layers_support() -> bool {
        cfg!(feature = "layers")
    }
    #[inline]
    pub const fn with_composition(
        mut self,
        composition: &'static crate::composition::SurfaceComposition,
    ) -> Self {
        self.composition = Some(composition);
        self
    }
    pub const fn with_shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }
    /// Attach both key and ambient shadows for layered elevation (e.g. MD1 2-6-16dp).
    #[inline]
    #[allow(unused_mut)]
    pub const fn with_dual_shadow(mut self, key: Shadow, _ambient: Shadow) -> Self {
        self.shadow = Some(key);
        #[cfg(feature = "surfaces")]
        {
            self.ambient_shadow = Some(_ambient);
        }
        self
    }
    /// Apply an analytic circular reveal clip centered at `(cx_permille, cy_permille)` in node box coordinates.
    #[inline]
    #[allow(unused_mut)]
    pub const fn reveal(mut self, _cx_permille: i16, _cy_permille: i16, _radius_px: u16) -> Self {
        #[cfg(feature = "surfaces")]
        {
            self.reveal = Some((_cx_permille, _cy_permille, _radius_px));
        }
        self
    }
    #[inline]
    pub const fn with_press_depth(mut self, press_depth: PressDepth) -> Self {
        self.press_depth = press_depth;
        self
    }
    #[inline]
    #[allow(unused_mut)]
    pub const fn with_layer(mut self, _layer: Layer) -> Self {
        #[cfg(feature = "layers")]
        {
            self.layer = Some(_layer);
        }
        self
    }
    pub fn layer(self) -> Option<Layer> {
        #[cfg(feature = "layers")]
        {
            self.layer
        }
        #[cfg(not(feature = "layers"))]
        {
            None
        }
    }
}

pub use crate::capacity::MAX_EFFECTS;

const EFFECTS_BINDING_BYTES: usize = match MAX_EFFECTS {
    0 => 0,
    1..=15 => MAX_NODES.div_ceil(2),
    _ => MAX_NODES,
};

#[derive(Clone, Copy)]
pub struct Effects {
    bindings: [u8; EFFECTS_BINDING_BYTES],
    slots: [RawSlot; MAX_EFFECTS],
    items: [SurfaceStyle; MAX_EFFECTS],
    len: [u8; (MAX_EFFECTS != 0) as usize],
}
impl Effects {
    pub const EMPTY: Self = Self {
        bindings: [0; EFFECTS_BINDING_BYTES],
        slots: [0; MAX_EFFECTS],
        items: [SurfaceStyle::FLAT; MAX_EFFECTS],
        len: [0; (MAX_EFFECTS != 0) as usize],
    };
    #[inline]
    pub fn len(&self) -> usize {
        usize::from(self.len.first().copied().unwrap_or(0))
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    fn id(&self, node: usize) -> u8 {
        match MAX_EFFECTS {
            0 => 0,
            1..=15 => (self.bindings[node / 2] >> ((node % 2) * 4)) & 15,
            _ => self.bindings[node],
        }
    }
    #[inline]
    fn bind(&mut self, node: usize, id: u8) {
        if MAX_EFFECTS == 0 {
            return;
        }
        if MAX_EFFECTS > 15 {
            self.bindings[node] = id;
            return;
        }
        let shift = (node % 2) * 4;
        let packed = &mut self.bindings[node / 2];
        *packed = (*packed & !(15 << shift)) | (id << shift);
    }
    pub(crate) fn remap_bindings_in_place(&mut self, draft_to_cand: &[RawSlot]) {
        if MAX_EFFECTS == 0 || self.is_empty() {
            return;
        }
        let draft_bindings = self.bindings;
        self.bindings.fill(0);
        for (i, &slot) in draft_to_cand.iter().enumerate() {
            let id = match MAX_EFFECTS {
                0 => 0,
                1..=15 => (draft_bindings[i / 2] >> ((i % 2) * 4)) & 15,
                _ => draft_bindings[i],
            };
            if id != 0 {
                self.bind(usize::from(slot), id);
            }
        }
        let len = self.len();
        for slot in &mut self.slots[..len] {
            *slot = draft_to_cand[usize::from(*slot)];
        }
    }
    pub fn styles(&self) -> &[SurfaceStyle] {
        &self.items[..self.len()]
    }
    pub fn slots_and_styles(&self) -> (&[RawSlot], &[SurfaceStyle]) {
        let len = self.len();
        (&self.slots[..len], &self.items[..len])
    }
    #[inline]
    pub fn get(&self, node: usize) -> SurfaceStyle {
        self.id(node)
            .checked_sub(1)
            .map_or(SurfaceStyle::FLAT, |i| self.items[usize::from(i)])
    }
    pub(crate) fn add(&mut self, node: usize, style: SurfaceStyle) -> Result<(), BuildError> {
        #[cfg(feature = "surfaces")]
        let amb_bad = style.ambient_shadow.is_some_and(|s| s.alpha() > 15);
        #[cfg(not(feature = "surfaces"))]
        let amb_bad = false;
        if style.shadow.is_some_and(|s| s.alpha() > 15)
            || amb_bad
            || (!style.press_depth.is_lift() && style.press_depth.scale() > 30)
            || (style.press_depth.is_lift() && style.press_depth.scale() > 24)
            || style.layer().is_some_and(|s| {
                s.opacity > 15
                    || s.backdrop_radius > 24
                    || s.tint_alpha > 15
                    || !(250..=2000).contains(&s.scale_permille)
                    || s.saturation_q3 > 24
                    || s.noise_alpha > 15
            })
        {
            return Err(BuildError::InvalidRange);
        }
        #[cfg(feature = "surfaces")]
        let has_amb = style.ambient_shadow.is_some();
        #[cfg(not(feature = "surfaces"))]
        let has_amb = false;
        #[cfg(feature = "surfaces")]
        let has_reveal = style.reveal.is_some();
        #[cfg(not(feature = "surfaces"))]
        let has_reveal = false;
        if (!crate::capacity::SHADOWS && (style.shadow.is_some() || has_amb))
            || (!crate::capacity::MASKS
                && (has_reveal || style.composition.is_some_and(|c| c.masks_content())))
            || (!cfg!(feature = "surfaces")
                && style.composition.is_some_and(|c| {
                    matches!(
                        c.mask,
                        crate::composition::Mask::Corners(_)
                            | crate::composition::Mask::Circular { .. }
                    )
                }))
        {
            return Err(BuildError::UnsupportedEffect);
        }
        if !cfg!(feature = "layers")
            && (style.shadow.is_some() || has_amb)
            && style
                .composition
                .is_some_and(|c| c.shadow_source == crate::composition::ShadowSource::Content)
        {
            return Err(BuildError::UnsupportedEffect);
        }
        if self.id(node) != 0 {
            return Err(BuildError::DuplicateKey);
        }
        if style.composition.is_none()
            && style.shadow.is_none()
            && !has_amb
            && !has_reveal
            && style.layer().is_none()
        {
            return Ok(());
        }
        let used = self.len();
        let entry = self.items.get_mut(used).ok_or(BuildError::Effects)?;
        *entry = style;
        self.slots[used] = node as RawSlot;
        self.bind(node, (used + 1) as u8);
        if let Some(n) = self.len.first_mut() {
            *n += 1;
        }
        Ok(())
    }
    #[cfg(feature = "layers")]
    pub(crate) fn animate_layer_transform(
        &mut self,
        node: usize,
        opacity: u8,
        turn: u8,
        scale_permille: u16,
    ) -> Result<(), BuildError> {
        if opacity > 15 || !(250..=2000).contains(&scale_permille) {
            return Err(BuildError::InvalidRange);
        }
        if opacity == 15 && turn == 0 && scale_permille == 1000 {
            return Ok(());
        }
        let mut style = self.get(node);
        let mut layer = style.layer.unwrap_or(Layer::OPAQUE);
        layer.opacity = ((u16::from(layer.opacity) * u16::from(opacity) + 7) / 15) as u8;
        layer.projection.0 = layer.projection.0.wrapping_add(turn);
        layer.scale_permille =
            (((u32::from(layer.scale_permille) * u32::from(scale_permille) + 500) / 1000) as u16)
                .clamp(250, 2000);
        style.layer = Some(layer);
        if let Some(i) = self.id(node).checked_sub(1) {
            self.items[usize::from(i)] = style;
            Ok(())
        } else {
            self.add(node, style)
        }
    }
}

#[inline]
pub(crate) fn effect_ink_bounds(rect: Rect, style: &SurfaceStyle) -> Rect {
    let mut output = if let Some(layer) = style.layer() {
        rect.union(layer.project_subrect(rect, rect))
    } else {
        rect
    };
    if let Some(shadow) = style.shadow {
        let eff = if cfg!(feature = "surfaces")
            && style.press_depth.is_enabled()
            && style.press_depth.is_lift()
        {
            shadow.apply_press_depth(15, style.press_depth)
        } else {
            shadow
        };
        output = output.union(eff.bounds(rect));
    }
    #[cfg(feature = "surfaces")]
    if let Some(amb) = style.ambient_shadow {
        output = output.union(amb.bounds(rect));
    }
    output
}

impl RetainedTree {
    /// Screen-space damage rectangle for `slot`, mapping through `slot` and any ancestor `Layer` transforms.
    pub fn screen_visible_rect(&self, slot: u16) -> Rect {
        let idx = usize::from(slot);
        if idx >= MAX_NODES || !self.nodes[idx].occupied {
            return Rect::ZERO;
        }
        self.projected_rect(slot, self.nodes[idx].visible_rect)
    }

    /// Parent slot for spatial projection, clipping, and scroll transforms (`None` at portaled `Modal` boundaries).
    #[inline]
    pub fn visual_parent_slot(&self, slot: u16) -> Option<u16> {
        let n = &self.nodes[usize::from(slot)];
        if crate::node::HAS_OVERLAY_POOL && n.kind == crate::view::NodeKind::Modal {
            None
        } else {
            n.parent.get_u16()
        }
    }

    /// Screen-space style bounds for `slot`, mapping its local style bounds through any ancestor `Layer` transforms.
    pub(crate) fn projected_style_bounds(&self, i: usize) -> Rect {
        if i >= MAX_NODES || !self.nodes[i].occupied {
            return Rect::ZERO;
        }
        let local = self.style_bounds(i);
        match self.visual_parent_slot(i as u16) {
            Some(parent) => self.projected_rect(parent, local),
            None => local,
        }
    }

    /// Propagate local invalidation through effects, including a filter's sampling halo.
    pub fn expand_effect_damage(&self, damage: &mut crate::damage::DamageSet, screen: Rect) {
        if damage.is_empty() || damage.is_full_screen() {
            return;
        }
        let (slots, styles) = self.effects.slots_and_styles();
        let mut expanded = [0u64; MAX_EFFECTS.div_ceil(64)];
        for _ in 0..styles.len() {
            let previous = expanded;
            for (i, (&slot, &style)) in slots.iter().zip(styles).enumerate() {
                let (word, bit) = (i >> 6, 1u64 << (i & 63));
                if expanded[word] & bit != 0 {
                    continue;
                }
                let node = &self.nodes[usize::from(slot)];
                if !node.occupied || !node.props.visible() {
                    continue;
                }
                // Clipping and an outline shadow do not spread a child's pixel change.
                // A change to the caster itself (e.g. press depth) still needs its halo.
                if style.layer().is_none()
                    && style.composition.is_none_or(|c| {
                        c.shadow_source == crate::composition::ShadowSource::Outline
                    })
                {
                    let caster = self.screen_visible_rect(u16::from(slot)).intersect(screen);
                    if !caster.is_empty()
                        && !damage
                            .as_slice()
                            .iter()
                            .any(|r| r.intersect(caster) == caster)
                    {
                        continue;
                    }
                }
                let local_output =
                    effect_ink_bounds(node.layout_rect, &style).intersect(node.clip_rect);
                let output = match self.visual_parent_slot(u16::from(slot)) {
                    Some(parent) => self.projected_rect(parent, local_output),
                    None => local_output,
                };
                if output.is_empty() {
                    continue;
                }
                let input =
                    output.expand(style.layer().map_or(0, |s| u32::from(s.backdrop_radius)));
                if damage.as_slice().iter().any(|r| r.intersects(input)) {
                    expanded[word] |= bit;
                    if !damage
                        .as_slice()
                        .iter()
                        .any(|r| r.intersect(output) == output)
                    {
                        damage.add(output, screen);
                    }
                }
            }
            if previous == expanded {
                break;
            }
        }
    }
    pub fn sync_press_depth(&self, anims: &mut crate::time::AnimPool, now: crate::time::InstantMs) {
        use crate::time::AnimProp::PressDepth;
        let (slots, styles) = self.effects.slots_and_styles();
        if styles.is_empty() {
            return;
        }
        let mut mask = crate::capacity::NodeMask::ZERO;
        for (i, n) in self.nodes.iter().enumerate() {
            if n.occupied && n.pressed {
                mask.set(i);
            }
        }
        for (&raw_slot, &style) in slots.iter().zip(styles) {
            if style.shadow.is_none()
                || !style.press_depth.is_enabled()
                || style.press_depth.duration_ms() == 0
            {
                continue;
            }
            let slot = u16::from(raw_slot);
            let node = &self.nodes[usize::from(raw_slot)];
            if !node.occupied {
                continue;
            }
            let key = node.key;
            let target = if self.subtree_pressed(slot, mask) {
                15
            } else {
                0
            };
            let rect = self.screen_visible_rect(slot);
            if target != anims.target_value(key, PressDepth).unwrap_or(0) {
                anims.start_with_easing(
                    key,
                    PressDepth,
                    0,
                    target,
                    now,
                    u32::from(style.press_depth.duration_ms()),
                    rect,
                    style.press_depth.easing(),
                );
            } else {
                anims.update_rect(key, PressDepth, rect);
            }
        }
    }
    fn subtree_pressed(&self, ancestor: u16, mut mask: crate::capacity::NodeMask) -> bool {
        while let Some(idx) = mask.pop_first() {
            if self.is_visual_descendant_of(idx as u16, ancestor) {
                return true;
            }
        }
        false
    }
    /// Pixel in the layout coordinates of a node, including its ancestor projections.
    pub fn local_point(&self, slot: u16, point: Point) -> Option<Point> {
        self.map_point(slot, point, false, 0)
    }
    pub(crate) fn hit_point(&self, slot: u16, point: Point) -> Option<Point> {
        self.map_point(slot, point, true, 0)
    }
    #[cfg(feature = "interactions")]
    pub(crate) fn hit_point_slop(&self, slot: u16, point: Point, slop: u32) -> Option<Point> {
        self.map_point(slot, point, true, slop)
    }
    fn map_point(&self, slot: u16, point: Point, for_hit: bool, leaf_slop: u32) -> Option<Point> {
        use crate::composition::HitArea;
        if self.effects.is_empty() {
            if for_hit {
                let mut current = Some(slot);
                while let Some(index) = current {
                    let slot_idx = usize::from(index);
                    let n = &self.nodes[slot_idx];
                    if let Some(g) = n.props.geometry
                        && g.hit == HitArea::Outline
                    {
                        let sil = n.static_silhouette(self.part_styles.get(slot_idx), None);
                        let eff_sil = if index == slot && leaf_slop > 0 {
                            sil.expand(leaf_slop)
                        } else {
                            sil
                        };
                        if eff_sil.coverage(point) < 8 {
                            return None;
                        }
                    }
                    current = self.visual_parent_slot(index);
                }
            }
            return Some(point);
        }
        let mut chain = [0u16; crate::capacity::MAX_DEPTH + 1];
        let mut count = 0;
        let mut current = Some(slot);
        while let Some(index) = current {
            *chain.get_mut(count)? = index;
            count += 1;
            current = self.visual_parent_slot(index);
        }
        let mut p = point;
        for &index in chain[..count].iter().rev() {
            let slot_idx = usize::from(index);
            let n = &self.nodes[slot_idx];
            let effect = self.effects.get(slot_idx);
            if let Some(layer) = effect.layer() {
                if layer.opacity == 0 || !n.clip_rect.contains_point(p) {
                    return None;
                }
                p = layer.unproject(n.layout_rect, p)?;
            }
            #[cfg(feature = "surfaces")]
            if for_hit
                && let Some((cx_pm, cy_pm, r_px)) = effect.reveal
                && (crate::composition::Mask::Circular {
                    center_x_permille: cx_pm,
                    center_y_permille: cy_pm,
                    radius_px: r_px,
                })
                .coverage(n.layout_rect, p)
                    < 8
            {
                return None;
            }
            if for_hit
                && let Some(comp) = effect.composition
                && !matches!(comp.mask, crate::composition::Mask::Opaque)
                && comp.mask.coverage(n.layout_rect, p) < 8
            {
                return None;
            }
            let outline_hit = match n.props.geometry.map(|g| g.hit) {
                Some(HitArea::Bounds) => false,
                Some(HitArea::Outline) => true,
                _ => effect.composition.is_some_and(|c| c.hit_outline),
            };
            if for_hit && outline_hit {
                let sil = n.static_silhouette(self.part_styles.get(slot_idx), effect.composition);
                let eff_sil = if index == slot && leaf_slop > 0 {
                    sil.expand(leaf_slop)
                } else {
                    sil
                };
                if eff_sil.coverage(p) < 8 {
                    return None;
                }
            }
        }
        Some(p)
    }

    /// Map a rectangle in `slot`'s layout space into final screen coordinates across all ancestor `Layer` transforms.
    pub fn projected_rect(&self, slot: u16, rect: Rect) -> Rect {
        if rect.is_empty() {
            return Rect::ZERO;
        }
        let mut cur = rect;
        let mut node_opt = Some(slot);
        while let Some(index) = node_opt {
            let slot_idx = usize::from(index);
            let n = &self.nodes[slot_idx];
            if !self.effects.is_empty()
                && let Some(layer) = self.effects.get(slot_idx).layer()
            {
                if layer.opacity == 0 {
                    return Rect::ZERO;
                }
                cur = layer.project_subrect(n.layout_rect, cur);
            }
            cur = cur.intersect(n.clip_rect);
            if cur.is_empty() {
                return Rect::ZERO;
            }
            node_opt = self.visual_parent_slot(index);
        }
        cur
    }

    /// Map `slot`'s layout rectangle into final screen coordinates across all ancestor `Layer` transforms.
    #[inline]
    pub fn projected_screen_rect(&self, slot: u16) -> Rect {
        let Some(n) = self.nodes.get(usize::from(slot)) else {
            return Rect::ZERO;
        };
        if !n.occupied {
            return Rect::ZERO;
        }
        self.projected_rect(slot, n.layout_rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_column_32bit_matches_i64_reference() {
        fn ref_column(proj: Projection, rect: Rect, screen_x: i32) -> Option<(i32, i32, i32)> {
            let dx = i64::from(screen_x) - i64::from(rect.x);
            let w = i64::from(rect.w);
            if dx < 0 || dx >= w || rect.h == 0 {
                return None;
            }
            if proj.0 == 0 {
                return Some((screen_x, 0, 0));
            }
            let sin = i64::from(crate::bitmap::sine(proj.0)) / 16;
            let cos = i64::from(crate::bitmap::sine(proj.0.wrapping_add(64))) / 16;
            if cos == 0 {
                return None;
            }
            const Q: i64 = 1024;
            let x = ((2 * dx + 1 - w) * Q).div_euclid(w);
            let fit = 3 * Q - sin.abs();
            let denominator = cos * fit - x * sin;
            if denominator == 0 {
                return None;
            }
            let u = (3 * Q * Q * x) / denominator;
            if !(-Q..Q).contains(&u) {
                return None;
            }
            Some((
                (i64::from(rect.x) + (((u + Q) * w) >> 11)) as i32,
                (3 * Q + u * sin / Q) as i32,
                fit as i32,
            ))
        }

        for w in [1u32, 9, 173, 240, 800] {
            let rect = Rect::new(15, 25, w, 120);
            for angle in 0u8..=255 {
                let proj = Projection(angle);
                for dx in 0..w {
                    let sx = rect.x + dx as i32;
                    let actual = proj.column(rect, sx).map(|c| (c.x, c.gain, c.fit));
                    let expected = ref_column(proj, rect, sx);
                    assert_eq!(actual, expected, "w={w} angle={angle} sx={sx}");
                }
            }
        }
    }

    #[test]
    fn projected_column_at_norm_matches_at_bit_for_bit() {
        let rect = Rect::new(40, 30, 173, 97);
        for angle in 0u8..=255 {
            let proj = Projection(angle);
            let fit_recip = proj.fit_recip();
            for x in [rect.x, rect.x + 1, rect.x + 86, rect.x + 172] {
                let col = proj.column(rect, x);
                for y in rect.y - 1..=rect.bottom64() as i32 {
                    let expected = col.and_then(|c| c.at(y));
                    let actual = col.and_then(|c| {
                        let norm = Projection::row_norm(rect.y, rect.h, y)?;
                        c.at_norm(y, norm, fit_recip)
                    });
                    assert_eq!(actual, expected, "angle={angle} x={x} y={y}");
                    if y >= rect.y && y < rect.bottom64() as i32 {
                        let norm = Projection::row_norm(rect.y, rect.h, y).unwrap();
                        if let Some(c) = col {
                            assert_eq!(
                                c.contains_y_norm(norm),
                                c.at(y).is_some(),
                                "contains_y_norm angle={angle} x={x} y={y}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn layer_project_subrect_and_projection_point_map_transforms() {
        let root = Rect::new(20, 40, 100, 80);
        let child = Rect::new(45, 60, 40, 20);

        let identity = Layer::OPAQUE;
        assert_eq!(identity.project_subrect(root, child), child);
        assert_eq!(
            Projection(0).project_point(root, Point::new(45, 60)),
            Point::new(45, 60)
        );

        let scaled_down = Layer::OPAQUE.with_scale_permille(500);
        assert_eq!(
            scaled_down.project_subrect(root, root),
            Rect::new(45, 60, 50, 40)
        );
        let scaled_sub = scaled_down.project_subrect(root, child);
        assert_eq!(scaled_sub.x, 58);
        assert_eq!(scaled_sub.y, 70);
        assert!(scaled_sub.w >= 20 && scaled_sub.h >= 10);

        let tilted = Layer::OPAQUE.with_projection(Projection(32));
        let proj_child = tilted.project_subrect(root, child);
        assert!(!proj_child.is_empty());
        assert!(proj_child.w <= root.w && proj_child.h <= root.h);
        let proj_pt = Projection(32).project_point(root, Point::new(70, 80));
        assert!(root.contains_point(proj_pt));
    }
}
