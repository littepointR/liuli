use embedded_graphics::pixelcolor::Rgb565;
use liuli_core::dither::rgb565_lerp_dithered;
use liuli_core::geometry::{Point, Rect, rgb565_to_u16};
use liuli_core::paint::{GRADIENT_DIAGONAL, GRADIENT_VERTICAL};
use liuli_text::blend_rgb565_a4_u16;

/// Target pixel + optional alpha buffer sink for band and full-screen rasterizers.
pub trait PixelSink {
    /// Isolated RGB+A4 surfaces retain their own gradient dithering phase during composition.
    fn local_gradient_phase(&self) -> bool {
        false
    }
    fn put_opaque(&mut self, idx: usize, fg_raw: u16);
    fn blend_a4(&mut self, idx: usize, fg_raw: u16, cov: u8);
    fn invert(&mut self, idx: usize);
}

impl PixelSink for &mut [u16] {
    #[inline(always)]
    fn put_opaque(&mut self, idx: usize, fg_raw: u16) {
        self[idx] = fg_raw;
    }

    #[inline(always)]
    fn blend_a4(&mut self, idx: usize, fg_raw: u16, cov: u8) {
        self[idx] = blend_rgb565_a4_u16(fg_raw, self[idx], cov);
    }

    #[inline(always)]
    fn invert(&mut self, idx: usize) {
        self[idx] ^= 0xFFFF;
    }
}

const SIN_Q12: [i16; 91] = [
    0, 71, 143, 214, 286, 357, 428, 499, 570, 641, 711, 782, 852, 921, 991, 1060, 1129, 1198, 1266,
    1334, 1401, 1468, 1534, 1600, 1666, 1731, 1796, 1860, 1923, 1986, 2048, 2110, 2171, 2231, 2290,
    2349, 2408, 2465, 2522, 2578, 2633, 2687, 2741, 2793, 2845, 2896, 2946, 2996, 3044, 3091, 3138,
    3183, 3228, 3271, 3314, 3355, 3396, 3435, 3474, 3511, 3547, 3582, 3617, 3650, 3681, 3712, 3742,
    3770, 3798, 3824, 3849, 3873, 3896, 3917, 3937, 3956, 3974, 3991, 4006, 4021, 4034, 4046, 4056,
    4065, 4074, 4080, 4086, 4090, 4094, 4095, 4096,
];

const TAN_Q12: [u16; 46] = [
    0, 71, 143, 215, 286, 358, 431, 503, 576, 649, 722, 796, 871, 946, 1021, 1098, 1175, 1252,
    1331, 1410, 1491, 1572, 1655, 1739, 1824, 1910, 1998, 2087, 2178, 2270, 2365, 2461, 2559, 2660,
    2763, 2868, 2976, 3087, 3200, 3317, 3437, 3561, 3688, 3820, 3955, 4096,
];

/// Exact integer floor(sqrt(n)) without floating point.
#[inline]
pub fn isqrt_u32(n: u32) -> u32 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let shift = (31 - n.leading_zeros()) & !1;
    let mut bit = 1u32 << shift;
    let mut res = 0u32;
    while bit != 0 {
        if x >= res + bit {
            x -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res
}

/// Exact integer floor(sqrt(n)) without floating point.
#[inline]
pub fn isqrt_u64(n: u64) -> u64 {
    if n <= u64::from(u32::MAX) {
        return u64::from(isqrt_u32(n as u32));
    }
    let mut x = n;
    let shift = (63 - n.leading_zeros()) & !1;
    let mut bit = 1u64 << shift;
    let mut res = 0u64;
    while bit != 0 {
        if x >= res + bit {
            x -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res
}

/// Returns `(sin_q12, cos_q12)` in `[-4096..=4096]` for `deg` (`0` = +X right, `90` = +Y down).
#[inline]
pub fn sin_cos_q12(deg: i32) -> (i32, i32) {
    let a = deg.rem_euclid(360) as usize;
    if a <= 90 {
        (i32::from(SIN_Q12[a]), i32::from(SIN_Q12[90 - a]))
    } else if a <= 180 {
        let k = 180 - a;
        (i32::from(SIN_Q12[k]), -i32::from(SIN_Q12[90 - k]))
    } else if a <= 270 {
        let k = a - 180;
        (-i32::from(SIN_Q12[k]), -i32::from(SIN_Q12[90 - k]))
    } else {
        let k = 360 - a;
        (-i32::from(SIN_Q12[k]), i32::from(SIN_Q12[90 - k]))
    }
}

/// Returns angle in Q4 degrees `[0..5760)` for screen vector `(dx, dy)` (`0` = +X, `1440` = +Y).
#[inline]
pub fn atan2_deg_q4(dy: i32, dx: i32) -> i32 {
    let ax = dx.unsigned_abs();
    let ay = dy.unsigned_abs();
    if ax == 0 && ay == 0 {
        return 0;
    }
    let (maj, min_v, swap) = if ax >= ay {
        (ax, ay, false)
    } else {
        (ay, ax, true)
    };
    let ratio = if min_v <= (u32::MAX >> 12) {
        ((min_v << 12) / maj).min(4096) as u16
    } else {
        (((u64::from(min_v) << 12) / u64::from(maj)).min(4096)) as u16
    };
    let mut lo = 0usize;
    let mut hi = 45usize;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if TAN_Q12[mid] <= ratio {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let frac_q4 = if lo >= 45 {
        0
    } else {
        let a0 = i32::from(TAN_Q12[lo]);
        let a1 = i32::from(TAN_Q12[lo + 1]);
        let span = (a1 - a0).max(1);
        ((i32::from(ratio) - a0) * 16 + span / 2) / span
    };
    let oct_q4 = (lo as i32) * 16 + frac_q4;
    let q0_q4 = if swap { 90 * 16 - oct_q4 } else { oct_q4 };
    match (dx >= 0, dy >= 0) {
        (true, true) => q0_q4,
        (false, true) => 180 * 16 - q0_q4,
        (false, false) => 180 * 16 + q0_q4,
        (true, false) => (360 * 16 - q0_q4).rem_euclid(360 * 16),
    }
}

#[inline(always)]
fn emit_px<S: PixelSink + ?Sized>(sink: &mut S, idx: usize, fg: u16, cov: u8) {
    if cov == 0 {
        return;
    }
    if cov >= 15 {
        sink.put_opaque(idx, fg);
    } else {
        sink.blend_a4(idx, fg, cov);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_line<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    p0: Point,
    p1: Point,
    clip: Rect,
    color: Rgb565,
    width: u8,
    aa: bool,
) {
    draw_line_alpha(sink, buf_rect, p0, p1, clip, color, width, aa, 15);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_line_alpha<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    p0: Point,
    p1: Point,
    clip: Rect,
    color: Rgb565,
    width: u8,
    aa: bool,
    alpha: u8,
) {
    let alpha = alpha.min(15);
    if width == 0 || alpha == 0 {
        return;
    }
    let pad = i32::from(width) / 2 + 2;
    let x0 = p0.x.min(p1.x).saturating_sub(pad);
    let y0 = p0.y.min(p1.y).saturating_sub(pad);
    let x1 = p0.x.max(p1.x).saturating_add(pad + 1);
    let y1 = p0.y.max(p1.y).saturating_add(pad + 1);
    let bounds = Rect::new(
        x0,
        y0,
        x1.saturating_sub(x0).max(0) as u32,
        y1.saturating_sub(y0).max(0) as u32,
    );
    let eff = bounds.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let fg = rgb565_to_u16(color);
    let stride = buf_rect.w as usize;
    let vx = i64::from(p1.x) - i64::from(p0.x);
    let vy = i64::from(p1.y) - i64::from(p0.y);
    let len_sq = vx * vx + vy * vy;
    let len_q4 = isqrt_u64((len_sq as u64).saturating_mul(256)).max(1) as i64;
    let half_w_q4 = i64::from(width) * 8;
    let bound_q4 = if aa { half_w_q4 + 8 } else { half_w_q4 + 1 };
    let bound_sq = bound_q4 * bound_q4;
    let cross_limit = bound_q4.saturating_mul(len_q4);

    let gx0 = eff.x;
    let gx1 = eff.x + eff.w as i32;
    let gy0 = eff.y;
    let gy1 = eff.y + eff.h as i32;

    for gy in gy0..gy1 {
        let row_off = ((gy - buf_rect.y) as usize) * stride;
        let wy = i64::from(gy) - i64::from(p0.y);
        let wy1 = i64::from(gy) - i64::from(p1.y);
        for gx in gx0..gx1 {
            let wx = i64::from(gx) - i64::from(p0.x);
            let dist_q4 = if len_sq == 0 {
                let d2 = (wx * 16) * (wx * 16) + (wy * 16) * (wy * 16);
                if d2 >= bound_sq {
                    continue;
                }
                isqrt_u64(d2 as u64) as i64
            } else {
                let dot = wx * vx + wy * vy;
                if dot <= 0 {
                    let d2 = (wx * 16) * (wx * 16) + (wy * 16) * (wy * 16);
                    if d2 >= bound_sq {
                        continue;
                    }
                    isqrt_u64(d2 as u64) as i64
                } else if dot >= len_sq {
                    let wx1 = i64::from(gx) - i64::from(p1.x);
                    let d2 = (wx1 * 16) * (wx1 * 16) + (wy1 * 16) * (wy1 * 16);
                    if d2 >= bound_sq {
                        continue;
                    }
                    isqrt_u64(d2 as u64) as i64
                } else {
                    let cross = (wx * vy - wy * vx).abs();
                    let scaled = cross.saturating_mul(256);
                    if scaled >= cross_limit {
                        continue;
                    }
                    if scaled <= i64::from(u32::MAX) && len_q4 <= i64::from(u32::MAX) {
                        i64::from((scaled as u32) / (len_q4 as u32))
                    } else {
                        scaled / len_q4
                    }
                }
            };
            let cov = if aa {
                (half_w_q4 + 8 - dist_q4).clamp(0, 15) as u8
            } else if dist_q4 <= half_w_q4 {
                15
            } else {
                0
            };
            let cov = if alpha == 15 {
                cov
            } else {
                liuli_core::composition::mul_a4(cov, alpha)
            };
            if cov > 0 {
                let idx = row_off + (gx - buf_rect.x) as usize;
                emit_px(sink, idx, fg, cov);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_circle<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    clip: Rect,
    fill: Option<Rgb565>,
    border_color: Option<Rgb565>,
    border_width: u8,
) {
    draw_circle_alpha(
        sink,
        buf_rect,
        center,
        radius,
        clip,
        fill,
        border_color,
        border_width,
        15,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_circle_alpha<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    clip: Rect,
    fill: Option<Rgb565>,
    border_color: Option<Rgb565>,
    border_width: u8,
    alpha: u8,
) {
    let alpha = alpha.min(15);
    let bw = if border_color.is_some() && border_width > 0 {
        i32::from(border_width).min(i32::from(radius) + 1)
    } else {
        0
    };
    if (fill.is_none() && bw == 0) || alpha == 0 {
        return;
    }
    let bound_r = i64::from(radius) + 2;
    let x0 = (i64::from(center.x) - bound_r).max(i64::from(buf_rect.x).max(i64::from(clip.x)));
    let y0 = (i64::from(center.y) - bound_r).max(i64::from(buf_rect.y).max(i64::from(clip.y)));
    let x1 = (i64::from(center.x) + bound_r + 1).min(buf_rect.right64().min(clip.right64()));
    let y1 = (i64::from(center.y) + bound_r + 1).min(buf_rect.bottom64().min(clip.bottom64()));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let eff = Rect::new(
        x0 as i32,
        y0 as i32,
        (x1 - x0).min(i64::from(u32::MAX)) as u32,
        (y1 - y0).min(i64::from(u32::MAX)) as u32,
    );
    let stride = buf_rect.w as usize;
    let r_outer_q4 = if radius == 0 {
        0
    } else {
        i64::from(radius) * 16 + 8
    };
    let r_inner_q4 = r_outer_q4 - i64::from(bw) * 16;
    let r_outer_max_sq = (r_outer_q4 + 8) * (r_outer_q4 + 8);
    let fill_u16 = fill.map(rgb565_to_u16);
    let border_u16 = border_color.filter(|_| bw > 0).map(rgb565_to_u16);
    let r_solid_sq_excl = if border_u16.is_none() && r_outer_q4 >= 7 {
        (r_outer_q4 - 6) * (r_outer_q4 - 6)
    } else {
        0
    };
    let r_hole_sq_excl = if border_u16.is_some() && r_inner_q4 >= 7 {
        (r_inner_q4 - 6) * (r_inner_q4 - 6)
    } else {
        0
    };

    let gx0 = eff.x;
    let gx1 = eff.x + eff.w as i32;
    let gy0 = eff.y;
    let gy1 = eff.y + eff.h as i32;

    for gy in gy0..gy1 {
        let row_off = ((gy - buf_rect.y) as usize) * stride;
        let dy_q4 = (i64::from(gy) - i64::from(center.y)) * 16;
        let dy2 = dy_q4 * dy_q4;
        for gx in gx0..gx1 {
            let dx_q4 = (i64::from(gx) - i64::from(center.x)) * 16;
            let dist_sq = dx_q4 * dx_q4 + dy2;
            if dist_sq >= r_outer_max_sq {
                continue;
            }
            if dist_sq < r_solid_sq_excl || dist_sq < r_hole_sq_excl {
                if let Some(fcol) = fill_u16 {
                    emit_px(sink, row_off + (gx - buf_rect.x) as usize, fcol, alpha);
                }
                continue;
            }
            let dist_q4 = isqrt_u64(dist_sq as u64) as i64;
            let cov_outer = (r_outer_q4 + 8 - dist_q4).clamp(0, 15) as u8;
            if cov_outer == 0 {
                continue;
            }
            let cov_outer_a = if alpha == 15 {
                cov_outer
            } else {
                liuli_core::composition::mul_a4(cov_outer, alpha)
            };
            let idx = row_off + (gx - buf_rect.x) as usize;
            match (fill_u16, border_u16) {
                (Some(fcol), Some(bcol)) => {
                    let cov_inner = (r_inner_q4 + 8 - dist_q4).clamp(0, 15) as u8;
                    if cov_inner >= 15 {
                        emit_px(sink, idx, fcol, alpha);
                    } else if cov_inner == 0 {
                        emit_px(sink, idx, bcol, cov_outer_a);
                    } else {
                        let b_frac = ((cov_outer.saturating_sub(cov_inner) as u16) * 15
                            / u16::from(cov_outer)) as u8;
                        let mixed = blend_rgb565_a4_u16(bcol, fcol, b_frac);
                        emit_px(sink, idx, mixed, cov_outer_a);
                    }
                }
                (Some(fcol), None) => emit_px(sink, idx, fcol, cov_outer_a),
                (None, Some(bcol)) => {
                    let cov_inner = (r_inner_q4 + 8 - dist_q4).clamp(0, 15) as u8;
                    let bcov = cov_outer.saturating_sub(cov_inner);
                    let bcov = if alpha == 15 {
                        bcov
                    } else {
                        liuli_core::composition::mul_a4(bcov, alpha)
                    };
                    emit_px(sink, idx, bcol, bcov);
                }
                (None, None) => {}
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arc<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    start_deg: i16,
    sweep_deg: i16,
    width: u8,
    cap_round: bool,
    clip: Rect,
    color: Rgb565,
) {
    draw_arc_alpha(
        sink, buf_rect, center, radius, start_deg, sweep_deg, width, cap_round, clip, color, 15,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arc_alpha<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    start_deg: i16,
    sweep_deg: i16,
    width: u8,
    cap_round: bool,
    clip: Rect,
    color: Rgb565,
    alpha: u8,
) {
    draw_arc_edges(
        sink, buf_rect, center, radius, start_deg, sweep_deg, width, cap_round, clip, color, alpha,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arc_edges<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    start_deg: i16,
    sweep_deg: i16,
    width: u8,
    cap_round: bool,
    clip: Rect,
    color: Rgb565,
    alpha: u8,
    edge_width: u8,
) {
    let raw = rgb565_to_u16(color);
    raster_arc(
        sink,
        buf_rect,
        center,
        radius,
        start_deg,
        sweep_deg,
        width,
        cap_round,
        clip,
        alpha,
        edge_width,
        ArcInk::Solid(raw),
    );
}

#[derive(Clone, Copy)]
enum ArcInk {
    Solid(u16),
    #[cfg(feature = "surfaces")]
    Ramp {
        gradient: &'static liuli_core::fill::Gradient,
        phase: Point,
        start: i32,
        sign: i32,
        range: i64,
    },
}

#[cfg(feature = "surfaces")]
impl ArcInk {
    fn color_at(
        self,
        point: Point,
        center: Point,
        radius: u16,
        travel: i32,
        angle: Option<i32>,
    ) -> u16 {
        use liuli_core::fill::GradientDirection;
        let (gradient, phase, start, sign, range) = match self {
            Self::Solid(color) => return color,
            Self::Ramp {
                gradient,
                phase,
                start,
                sign,
                range,
            } => (gradient, phase, start, sign, range),
        };
        let (x, y) = (point.x, point.y);
        let dx = x - center.x;
        let dy = y - center.y;
        let r = i64::from(radius);
        let (pos, span) = match gradient.direction {
            GradientDirection::Horizontal => (i64::from(dx) + r, 2 * r),
            GradientDirection::Vertical => (i64::from(dy) + r, 2 * r),
            GradientDirection::AlongTrack => {
                let angle = ((angle.unwrap_or_else(|| atan2_deg_q4(dy, dx)) - start) * sign)
                    .rem_euclid(360 * 16);
                // Outside the painted sector, round caps take their nearest endpoint's color.
                let pos = if angle > travel && 360 * 16 - angle < angle - travel {
                    0
                } else {
                    angle.min(travel)
                };
                (i64::from(pos), range)
            }
        };
        ramp_color(
            gradient,
            pos,
            span,
            x.wrapping_sub(phase.x),
            y.wrapping_sub(phase.y),
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn raster_arc<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    center: Point,
    radius: u16,
    start_deg: i16,
    sweep_deg: i16,
    width: u8,
    cap_round: bool,
    clip: Rect,
    alpha: u8,
    edge_width: u8,
    ink: ArcInk,
) {
    let alpha = alpha.min(15);
    if width == 0 || sweep_deg == 0 || alpha == 0 {
        return;
    }
    let bound_r = i64::from(radius) + i64::from(width) + 2;
    let x0 = (i64::from(center.x) - bound_r).max(i64::from(buf_rect.x).max(i64::from(clip.x)));
    let y0 = (i64::from(center.y) - bound_r).max(i64::from(buf_rect.y).max(i64::from(clip.y)));
    let x1 = (i64::from(center.x) + bound_r + 1).min(buf_rect.right64().min(clip.right64()));
    let y1 = (i64::from(center.y) + bound_r + 1).min(buf_rect.bottom64().min(clip.bottom64()));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let eff = Rect::new(
        x0 as i32,
        y0 as i32,
        (x1 - x0).min(i64::from(u32::MAX)) as u32,
        (y1 - y0).min(i64::from(u32::MAX)) as u32,
    );
    let stride = buf_rect.w as usize;
    let r_q4 = i64::from(radius) * 16;
    let half_w_q4 = i64::from(width) * 8;
    let r_max_q4 = r_q4 + half_w_q4 + 10;
    let r_max_sq = r_max_q4 * r_max_q4;
    let r_min_q4 = (r_q4 - half_w_q4 - 10).max(0);
    let r_min_sq = r_min_q4 * r_min_q4;
    let cap_max_q4 = half_w_q4 + 8;
    let cap_max_sq = cap_max_q4 * cap_max_q4;
    let full_ring = i32::from(sweep_deg).abs() >= 360;

    let (norm_start_deg, norm_sweep_deg) = if sweep_deg < 0 {
        (
            (i32::from(start_deg) + i32::from(sweep_deg)).rem_euclid(360),
            (-i32::from(sweep_deg)).min(360),
        )
    } else {
        (
            i32::from(start_deg).rem_euclid(360),
            i32::from(sweep_deg).min(360),
        )
    };
    let end_deg = (norm_start_deg + norm_sweep_deg).rem_euclid(360);
    let start_q4 = norm_start_deg * 16;
    let sweep_q4 = norm_sweep_deg * 16;

    let (ss, sc) = sin_cos_q12(norm_start_deg);
    let (es, ec) = sin_cos_q12(end_deg);
    let p_start_x_q4 = i64::from(center.x) * 16 + ((i64::from(radius) * i64::from(sc)) >> 8);
    let p_start_y_q4 = i64::from(center.y) * 16 + ((i64::from(radius) * i64::from(ss)) >> 8);
    let p_end_x_q4 = i64::from(center.x) * 16 + ((i64::from(radius) * i64::from(ec)) >> 8);
    let p_end_y_q4 = i64::from(center.y) * 16 + ((i64::from(radius) * i64::from(es)) >> 8);

    let gx0 = eff.x;
    let gx1 = eff.x + eff.w as i32;
    let gy0 = eff.y;
    let gy1 = eff.y + eff.h as i32;

    for gy in gy0..gy1 {
        let row_off = ((gy - buf_rect.y) as usize) * stride;
        let dy64 = i64::from(gy) - i64::from(center.y);
        let dy_q4 = dy64 * 16;
        let dy2 = dy_q4 * dy_q4;
        let gy_q4 = i64::from(gy) * 16;
        for gx in gx0..gx1 {
            let dx64 = i64::from(gx) - i64::from(center.x);
            let dx_q4 = dx64 * 16;
            let dist_sq = dx_q4 * dx_q4 + dy2;
            if dist_sq > r_max_sq || (r_min_q4 > 0 && dist_sq < r_min_sq) {
                continue;
            }
            let dist_q4 = isqrt_u64(dist_sq as u64) as i64;
            let radial_diff_q4 = (dist_q4 - r_q4).abs();
            let coverage = |distance: i64| {
                let outer = (half_w_q4 + 8 - distance).clamp(0i64, 15);
                if edge_width == 0 || u16::from(edge_width) * 2 >= u16::from(width) {
                    return outer as u8;
                }
                let inner = (half_w_q4 - i64::from(edge_width) * 16 + 8 - distance).clamp(0, 15);
                (outer - inner) as u8
            };
            let radial_cov = coverage(radial_diff_q4);
            if radial_cov == 0 && !cap_round {
                continue;
            }
            let angle = if full_ring {
                None
            } else {
                Some(atan2_deg_q4(dy64 as i32, dx64 as i32))
            };
            let in_sector = angle.is_none_or(|th_q4| {
                let mut rel_q4 = th_q4 - start_q4;
                if rel_q4 < 0 {
                    rel_q4 += 360 * 16;
                }
                rel_q4 <= sweep_q4
            });
            let cov = if in_sector {
                radial_cov
            } else if cap_round {
                let gx_q4 = i64::from(gx) * 16;
                let dsx = gx_q4 - p_start_x_q4;
                let dsy = gy_q4 - p_start_y_q4;
                let dex = gx_q4 - p_end_x_q4;
                let dey = gy_q4 - p_end_y_q4;
                let d_cap_sq = (dsx * dsx + dsy * dsy).min(dex * dex + dey * dey);
                if d_cap_sq >= cap_max_sq {
                    continue;
                }
                let d_cap_q4 = isqrt_u64(d_cap_sq as u64) as i64;
                coverage(d_cap_q4)
            } else {
                0
            };
            let cov = if alpha == 15 {
                cov
            } else {
                liuli_core::composition::mul_a4(cov, alpha)
            };
            if cov > 0 {
                let idx = row_off + (gx - buf_rect.x) as usize;
                #[cfg(feature = "surfaces")]
                let color = ink.color_at(Point::new(gx, gy), center, radius, sweep_q4, angle);
                #[cfg(not(feature = "surfaces"))]
                let ArcInk::Solid(color) = ink;
                emit_px(sink, idx, color, cov);
            }
        }
    }
}

#[cfg(feature = "surfaces")]
pub fn draw_part_fill<S: PixelSink>(sink: &mut S, band: Rect, cmd: &liuli_core::paint::PaintCmd) {
    use liuli_core::composition::{BodySilhouette, CornerRadii, Outline};
    use liuli_core::paint::PaintCmd;
    let (rect, clip, gradient, outline, corners, smooth) = match *cmd {
        PaintCmd::RampRect {
            rect,
            clip,
            gradient,
            span,
            rtl,
            radius,
        } => return draw_ramp_rect(sink, band, rect, clip, gradient, span, rtl, radius),
        PaintCmd::RampArc {
            center,
            clip,
            gradient,
            angles,
            sweep,
            radius,
            width,
        } => {
            return draw_ramp_arc(
                sink, band, center, clip, gradient, angles, sweep, radius, width,
            );
        }
        PaintCmd::RampCorners {
            rect,
            clip,
            gradient,
            radii: [tl, tr, br, bl],
            smooth,
        } => (
            rect,
            clip,
            gradient,
            Outline::Surface,
            Some(CornerRadii::new(tl, tr, br, bl)),
            smooth,
        ),
        PaintCmd::RampPath {
            rect,
            clip,
            gradient,
            path,
            rule,
        } => (
            rect,
            clip.to_rect(),
            gradient,
            Outline::Path(path, rule),
            None,
            false,
        ),
        _ => return,
    };
    let shape = BodySilhouette {
        bounds: rect,
        radius: 0,
        corners,
        smooth,
        outline,
    };
    let area = rect.intersect(clip).intersect(band);
    let phase = if sink.local_gradient_phase() {
        rect.top_left()
    } else {
        Point::zero()
    };
    for y in area.top64()..area.bottom64() {
        for x in area.left64()..area.right64() {
            let coverage = shape.coverage(Point::new(x as i32, y as i32));
            if coverage != 0 {
                let (pos, span) =
                    if gradient.direction == liuli_core::fill::GradientDirection::Vertical {
                        (y - rect.top64(), rect.h - 1)
                    } else {
                        (x - rect.left64(), rect.w - 1)
                    };
                let raw = ramp_color(
                    gradient,
                    pos,
                    i64::from(span),
                    (x as i32).wrapping_sub(phase.x),
                    (y as i32).wrapping_sub(phase.y),
                );
                let index = ((y - band.top64()) * i64::from(band.w) + x - band.left64()) as usize;
                emit_px(sink, index, raw, coverage);
            }
        }
    }
}

#[cfg(feature = "surfaces")]
fn ramp_color(
    gradient: &liuli_core::fill::Gradient,
    offset: i64,
    span: i64,
    x: i32,
    y: i32,
) -> u16 {
    let span = span.max(1);
    let pos = offset.clamp(0, span) * 255;
    let stops = gradient.stops();
    let upper = stops
        .partition_point(|&(stop, _)| i64::from(stop) * span < pos)
        .max(1);
    let (a, start) = stops[upper - 1];
    let (b, end) = stops[upper];
    let t = (pos - i64::from(a) * span) * 256 / (i64::from(b - a) * span);
    rgb565_lerp_dithered(rgb565_to_u16(start), rgb565_to_u16(end), t as u32, x, y)
}

#[cfg(feature = "surfaces")]
#[allow(clippy::too_many_arguments)]
fn draw_ramp_rect<S: PixelSink>(
    sink: &mut S,
    band: Rect,
    rect: Rect,
    clip: Rect,
    gradient: &liuli_core::fill::Gradient,
    span: u32,
    rtl: bool,
    radius: u16,
) {
    use liuli_core::fill::GradientDirection;
    let area = rect.intersect(clip).intersect(band);
    let r = u32::from(radius).min(rect.w / 2).min(rect.h / 2);
    let origin = rect.left64()
        - if rtl {
            i64::from(span.saturating_sub(rect.w))
        } else {
            0
        };
    let scale = i64::from(span.saturating_sub(1));
    let phase = if sink.local_gradient_phase() {
        Point::new(origin as i32, rect.y)
    } else {
        Point::zero()
    };
    for y in area.top64()..area.bottom64() {
        let dy = (y - rect.top64()) as u32;
        let inset = i64::from(crate::raster::corner_inset(r, dy.min(rect.h - 1 - dy)));
        for x in
            area.left64().max(rect.left64() + inset)..area.right64().min(rect.right64() - inset)
        {
            let dx = x - origin;
            let (pos, length) = match gradient.direction {
                GradientDirection::Vertical => (i64::from(dy), i64::from(rect.h - 1)),
                GradientDirection::AlongTrack if rtl => (scale - dx, scale),
                _ => (dx, scale),
            };
            let raw = ramp_color(
                gradient,
                pos,
                length,
                (x as i32).wrapping_sub(phase.x),
                (y as i32).wrapping_sub(phase.y),
            );
            sink.put_opaque(
                ((y - band.top64()) * i64::from(band.w) + x - band.left64()) as usize,
                raw,
            );
        }
    }
}

#[cfg(feature = "surfaces")]
#[allow(clippy::too_many_arguments)]
fn draw_ramp_arc<S: PixelSink>(
    sink: &mut S,
    band: Rect,
    center: Point,
    clip: Rect,
    gradient: &'static liuli_core::fill::Gradient,
    angles: liuli_core::composition::DialAngles,
    sweep: i16,
    radius: u16,
    width: u8,
) {
    let phase = if sink.local_gradient_phase() {
        center
    } else {
        Point::zero()
    };
    raster_arc(
        sink,
        band,
        center,
        radius,
        angles.start_deg(),
        sweep,
        width,
        true,
        clip,
        15,
        0,
        ArcInk::Ramp {
            gradient,
            phase,
            start: i32::from(angles.start_deg()) * 16,
            sign: i32::from(angles.sweep_deg().signum()),
            range: i64::from(angles.sweep_deg().unsigned_abs()) * 16,
        },
    );
}

/// Rasterize a linear upper boundary a row at a time. The visible interval of
/// each scan line uses integer inequalities equivalent to truncating the edge
/// interpolation toward its left endpoint.
#[cfg(feature = "surfaces")]
#[allow(clippy::too_many_arguments)]
pub fn draw_gradient_area<S: PixelSink + ?Sized>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    left_y: i32,
    right_y: i32,
    phase_x: u8,
    start: Rgb565,
    end: Rgb565,
) {
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let phase = u32::from(phase_x & 3);
    let basis = Rect::new(
        rect.x.saturating_sub(phase as i32),
        rect.y,
        rect.w.saturating_add(phase),
        rect.h,
    );
    let dy = i64::from(right_y) - i64::from(left_y);
    let w = u64::from(rect.w);
    let mut y = eff.top64().max(i64::from(left_y.min(right_y)));
    while y < eff.bottom64() {
        let mut left = eff.left64();
        let mut right = eff.right64();
        if dy > 0 && y < i64::from(right_y) {
            let rise = (y - i64::from(left_y) + 1) as u64;
            right = right.min(rect.left64() + (rise * w).div_ceil(dy as u64) as i64);
        } else if dy < 0 && y < i64::from(left_y) {
            let rise = (i64::from(left_y) - y) as u64;
            left = left.max(rect.left64() + (rise * w).div_ceil(dy.unsigned_abs()) as i64);
        }
        if right > left {
            let row = Rect::new(left as i32, y as i32, (right - left) as u32, 1);
            draw_gradient_rect(sink, buf_rect, basis, row, start, end, GRADIENT_VERTICAL, 0);
        }
        y += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_gradient_rect<S: PixelSink + ?Sized>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    start: Rgb565,
    end: Rgb565,
    direction: u8,
    radius: u8,
) {
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let s_raw = rgb565_to_u16(start);
    let e_raw = rgb565_to_u16(end);

    let r = i32::from(radius)
        .min((rect.w / 2) as i32)
        .min((rect.h / 2) as i32);
    let r_sq = r * r;
    let dw = (i64::from(rect.w) - 1).max(1);
    let dh = (i64::from(rect.h) - 1).max(1);
    let stride = buf_rect.w as usize;

    let phase = if sink.local_gradient_phase() {
        rect.top_left()
    } else {
        Point::zero()
    };
    for py in 0..eff.h {
        let y = eff.y + py as i32;
        let ly = i64::from(y) - i64::from(rect.y);
        let dst_row = (y - buf_rect.y) as usize * stride;
        let ty = if direction == GRADIENT_VERTICAL || direction == GRADIENT_DIAGONAL {
            ((ly * 256) / dh).clamp(0, 256) as u32
        } else {
            0
        };
        let row_phases = (direction == GRADIENT_VERTICAL).then(|| {
            [
                rgb565_lerp_dithered(s_raw, e_raw, ty, 0, y.wrapping_sub(phase.y)),
                rgb565_lerp_dithered(s_raw, e_raw, ty, 1, y.wrapping_sub(phase.y)),
                rgb565_lerp_dithered(s_raw, e_raw, ty, 2, y.wrapping_sub(phase.y)),
                rgb565_lerp_dithered(s_raw, e_raw, ty, 3, y.wrapping_sub(phase.y)),
            ]
        });

        let r64 = i64::from(r);
        let h64 = i64::from(rect.h);
        let dy_corner = if r64 > 0 {
            if ly < r64 {
                Some((r64 - ly) as i32)
            } else if ly >= h64 - r64 {
                Some((ly - (h64 - r64 - 1)) as i32)
            } else {
                None
            }
        } else {
            None
        };

        let w64 = i64::from(rect.w);
        for px in 0..eff.w {
            let x = eff.x + px as i32;
            let lx = i64::from(x) - i64::from(rect.x);
            if let Some(dyc) = dy_corner {
                let dxc = if lx < r64 {
                    Some((r64 - lx) as i32)
                } else if lx >= w64 - r64 {
                    Some((lx - (w64 - r64 - 1)) as i32)
                } else {
                    None
                };
                if let Some(dx) = dxc
                    && dx * dx + dyc * dyc > r_sq
                {
                    continue;
                }
            }
            let raw = match row_phases {
                Some(phases) => phases[(x.wrapping_sub(phase.x) & 3) as usize],
                None => {
                    let tx = ((lx * 256) / dw).clamp(0, 256) as u32;
                    let t = if direction == GRADIENT_DIAGONAL {
                        (tx + ty) / 2
                    } else {
                        tx
                    };
                    rgb565_lerp_dithered(
                        s_raw,
                        e_raw,
                        t,
                        x.wrapping_sub(phase.x),
                        y.wrapping_sub(phase.y),
                    )
                }
            };
            let idx = dst_row + (x - buf_rect.x) as usize;
            sink.put_opaque(idx, raw);
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn draw_smooth_rounded_rect<S: PixelSink>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    fill: Option<Rgb565>,
    border_color: Option<Rgb565>,
    radii: [u8; 4],
    border_width: u8,
    smooth: bool,
    alpha: u8,
) {
    if alpha == 0 {
        return;
    }
    let is_invert = alpha == liuli_core::paint::INVERT_ALPHA;
    let ga = if is_invert { 15 } else { alpha.min(15) };
    let bw = if !is_invert && border_color.is_some() && border_width > 0 {
        border_width
    } else {
        0
    };
    if fill.is_none() && bw == 0 {
        return;
    }
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let cr = liuli_core::composition::CornerRadii::new(radii[0], radii[1], radii[2], radii[3]);
    let fill_raw = fill.map(rgb565_to_u16);
    let border_raw = border_color.filter(|_| bw > 0).map(rgb565_to_u16);
    let inner_rect = rect.inset(u32::from(bw), u32::from(bw), u32::from(bw), u32::from(bw));
    let inner_cr = liuli_core::composition::CornerRadii::new(
        radii[0].saturating_sub(bw),
        radii[1].saturating_sub(bw),
        radii[2].saturating_sub(bw),
        radii[3].saturating_sub(bw),
    );
    let max_r = i32::from(cr.max())
        .min((rect.w / 2) as i32)
        .min((rect.h / 2) as i32);
    let core_pad = i64::from(max_r.max(i32::from(bw)));
    let core_x0 = (rect.left64() + core_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let core_x1 =
        (rect.right64() - core_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let core_y0 = (rect.top64() + core_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let core_y1 =
        (rect.bottom64() - core_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let stride = buf_rect.w as usize;

    for gy in eff.y..eff.y + eff.h as i32 {
        let row_off = ((gy - buf_rect.y) as usize) * stride;
        let in_y_core = gy >= core_y0 && gy < core_y1;
        let mut gx = eff.x;
        let end_x = eff.x + eff.w as i32;
        while gx < end_x {
            if in_y_core && gx >= core_x0 && gx < core_x1 {
                let span_end = core_x1.min(end_x);
                if let Some(fcol) = fill_raw {
                    if is_invert {
                        for x in gx..span_end {
                            sink.invert(row_off + (x - buf_rect.x) as usize);
                        }
                    } else if ga >= 15 {
                        for x in gx..span_end {
                            sink.put_opaque(row_off + (x - buf_rect.x) as usize, fcol);
                        }
                    } else {
                        for x in gx..span_end {
                            emit_px(sink, row_off + (x - buf_rect.x) as usize, fcol, ga);
                        }
                    }
                }
                gx = span_end;
                continue;
            }
            let p = Point::new(gx, gy);
            let cov_outer = liuli_core::composition::smooth_rounded_coverage(rect, cr, smooth, p);
            if cov_outer != 0 {
                let idx = row_off + (gx - buf_rect.x) as usize;
                if is_invert {
                    if cov_outer >= 8 {
                        sink.invert(idx);
                    }
                } else {
                    let scale = |c: u8| {
                        if ga >= 15 {
                            c
                        } else {
                            liuli_core::composition::mul_a4(c, ga)
                        }
                    };
                    match (fill_raw, border_raw) {
                        (Some(fcol), Some(bcol)) => {
                            let cov_inner = liuli_core::composition::smooth_rounded_coverage(
                                inner_rect, inner_cr, smooth, p,
                            );
                            if cov_inner >= 15 {
                                emit_px(sink, idx, fcol, ga);
                            } else if cov_inner == 0 {
                                emit_px(sink, idx, bcol, scale(cov_outer));
                            } else {
                                let b_frac = ((cov_outer.saturating_sub(cov_inner) as u16) * 15
                                    / u16::from(cov_outer))
                                    as u8;
                                let mixed = blend_rgb565_a4_u16(bcol, fcol, b_frac);
                                emit_px(sink, idx, mixed, scale(cov_outer));
                            }
                        }
                        (Some(fcol), None) => emit_px(sink, idx, fcol, scale(cov_outer)),
                        (None, Some(bcol)) => {
                            let cov_inner = liuli_core::composition::smooth_rounded_coverage(
                                inner_rect, inner_cr, smooth, p,
                            );
                            emit_px(sink, idx, bcol, scale(cov_outer.saturating_sub(cov_inner)));
                        }
                        (None, None) => {}
                    }
                }
            }
            gx += 1;
        }
    }
}

/// Rasterize `PaintCmd::RadialGradient` into `sink` using `liuli-core` exact evaluators.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn draw_radial_gradient<S: PixelSink + ?Sized>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    center_dx: i16,
    center_dy: i16,
    radius_px: u16,
    inner_color: Rgb565,
    outer_color: Rgb565,
    inner_alpha: u8,
    outer_alpha: u8,
    radii: [u8; 4],
    ring_width: u8,
    shape_flags: u8,
) {
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let cr = liuli_core::composition::CornerRadii::new(radii[0], radii[1], radii[2], radii[3]);
    let phase = if sink.local_gradient_phase() {
        rect.top_left()
    } else {
        Point::zero()
    };
    let stride = buf_rect.w as usize;
    for py in 0..eff.h {
        let y = eff.y + py as i32;
        let dst_row = (y - buf_rect.y) as usize * stride;
        for px in 0..eff.w {
            let x = eff.x + px as i32;
            if let Some((raw, a)) = liuli_core::composition::eval_radial_gradient_silhouette(
                rect,
                center_dx,
                center_dy,
                radius_px,
                inner_color,
                outer_color,
                inner_alpha,
                outer_alpha,
                cr,
                ring_width,
                shape_flags,
                phase,
                Point::new(x, y),
            ) {
                emit_px(sink, dst_row + (x - buf_rect.x) as usize, raw, a);
            }
        }
    }
}

/// Rasterize `PaintCmd::PathRadial` into `sink` using 32px stack coverage tiles.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn draw_path_radial<S: PixelSink + ?Sized>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    path: &'static liuli_core::path::Path<'static>,
    rule: liuli_core::path::FillRule,
    center_dx: i16,
    center_dy: i16,
    radius_px: u16,
    inner_color: Rgb565,
    outer_color: Rgb565,
    inner_alpha: u8,
    outer_alpha: u8,
    ring_width: u8,
    flat_disc: bool,
) {
    if !liuli_core::capacity::PATHS {
        return;
    }
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() {
        return;
    }
    let phase = if sink.local_gradient_phase() {
        rect.top_left()
    } else {
        Point::zero()
    };
    let stride = buf_rect.w as usize;
    for row in 0..eff.h {
        let y = eff.y + row as i32;
        let dst_row = (y - buf_rect.y) as usize * stride;
        for tile in (0..eff.w).step_by(32) {
            let x = eff.x + tile as i32;
            let n = (eff.w - tile).min(32) as usize;
            let mut cov = [0u8; 32];
            if ring_width > 0 {
                liuli_core::path_ring::coverage_span(
                    *path,
                    rule,
                    rect,
                    Point::new(x, y),
                    0,
                    -(ring_width.min(7) as i8),
                    &mut cov[..n],
                );
            } else {
                liuli_core::path::coverage_span(
                    liuli_core::path::EdgeIter::from_slice(path.edges),
                    rect,
                    Point::new(x, y),
                    liuli_core::path::PathPaint::Fill(rule),
                    &mut cov[..n],
                );
            }
            for (i, &c) in cov[..n].iter().enumerate() {
                if c == 0 {
                    continue;
                }
                let px = x + i as i32;
                if let Some((raw, a)) = liuli_core::composition::eval_radial_core(
                    rect,
                    center_dx,
                    center_dy,
                    radius_px,
                    inner_color,
                    outer_color,
                    inner_alpha,
                    outer_alpha,
                    flat_disc,
                    c,
                    phase,
                    Point::new(px, y),
                ) {
                    emit_px(sink, dst_row + (px - buf_rect.x) as usize, raw, a);
                }
            }
        }
    }
}

/// Rasterize `PaintCmd::GradientBorder` into `sink` using `liuli-core` exact evaluators.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn draw_gradient_border<S: PixelSink + ?Sized>(
    sink: &mut S,
    buf_rect: Rect,
    rect: Rect,
    clip: Rect,
    start: Rgb565,
    end: Rgb565,
    direction: u8,
    radii: [u8; 4],
    border_width: u8,
    alpha_flags: u8,
) {
    let alpha = alpha_flags & 0x0F;
    let smooth = (alpha_flags & 0x10) != 0;
    let wide_capsule = (alpha_flags & 0x20) != 0;
    let eff = rect.intersect(clip).intersect(buf_rect);
    if eff.is_empty() || alpha == 0 || border_width == 0 {
        return;
    }
    let cr = liuli_core::composition::CornerRadii::new(radii[0], radii[1], radii[2], radii[3]);
    let phase = if sink.local_gradient_phase() {
        rect.top_left()
    } else {
        Point::zero()
    };
    let stride = buf_rect.w as usize;
    let max_r = if wide_capsule {
        (rect.w.min(rect.h) / 2).min(i32::MAX as u32) as i32
    } else {
        i32::from(cr.max())
            .min((rect.w / 2).min(i32::MAX as u32) as i32)
            .min((rect.h / 2).min(i32::MAX as u32) as i32)
    };
    let hole_x_pad = i64::from(max_r.max(i32::from(border_width)));
    let hole_y_pad = i64::from(border_width);
    let hole_x0 =
        (rect.left64() + hole_x_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let hole_x1 =
        (rect.right64() - hole_x_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let hole_y0 =
        (rect.top64() + hole_y_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let hole_y1 =
        (rect.bottom64() - hole_y_pad).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    for py in 0..eff.h {
        let y = eff.y + py as i32;
        let dst_row = (y - buf_rect.y) as usize * stride;
        let in_hole_y = y >= hole_y0 && y < hole_y1;
        let mut x = eff.x;
        let end_x = eff.x + eff.w as i32;
        while x < end_x {
            if in_hole_y && x >= hole_x0 && x < hole_x1 {
                x = hole_x1.min(end_x);
                continue;
            }
            if let Some((raw, a)) = liuli_core::composition::eval_gradient_border_silhouette(
                rect,
                start,
                end,
                direction,
                cr,
                border_width,
                alpha,
                smooth,
                wide_capsule,
                phase,
                Point::new(x, y),
            ) {
                emit_px(sink, dst_row + (x - buf_rect.x) as usize, raw, a);
            }
            x += 1;
        }
    }
}
