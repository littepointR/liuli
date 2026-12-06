use crate::BandTarget;
use liuli_core::{
    composition::mul_a4,
    dither::bayer_4x4,
    effects::Shadow,
    geometry::{Point, Rect, Rgb565, rgb565_to_u16},
    path::{self, PathPaint},
};

/// Generate horizontal coverage spans. Each edge contributes a winding change
/// at its intersection with a sub-scanline. No edge list is rebuilt per band.
#[inline(never)]
pub(crate) fn draw_path(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    edges: path::EdgeIter<'_>,
    paint: PathPaint,
    color: Rgb565,
    global_alpha: u8,
) {
    if !liuli_core::capacity::PATHS || global_alpha == 0 {
        return;
    }
    let is_invert = global_alpha == liuli_core::paint::INVERT_ALPHA;
    let ga = if is_invert { 15 } else { global_alpha.min(15) };
    let band = target.band_rect();
    let area = band.intersect(clip).intersect(rect);
    let raw = rgb565_to_u16(color);
    for row in 0..area.h {
        let y = area.y.saturating_add_unsigned(row);
        for tile in (0..area.w).step_by(32) {
            let x = area.x.saturating_add_unsigned(tile);
            let n = (area.w - tile).min(32) as usize;
            let mut alpha = [0; 32];
            path::coverage_span(
                edges.clone(),
                rect,
                Point::new(x, y),
                paint,
                &mut alpha[..n],
            );
            let start = (y - band.y) as usize * band.w as usize + (x - band.x) as usize;
            if is_invert {
                for (i, &cov) in alpha[..n].iter().enumerate() {
                    if cov >= 8 {
                        target.invert_pixel(start + i);
                    }
                }
                continue;
            }
            let mut i = 0;
            while i < n {
                let cov = if ga == 15 {
                    alpha[i]
                } else {
                    mul_a4(alpha[i], ga)
                };
                if cov == 15 {
                    let first = i;
                    while i < n
                        && (if ga == 15 {
                            alpha[i]
                        } else {
                            mul_a4(alpha[i], ga)
                        }) == 15
                    {
                        i += 1
                    }
                    target.words_mut()[start + first..start + i].fill(raw);
                    target.set_opaque_span(start + first, i - first);
                } else {
                    if cov != 0 {
                        target.blend_pixel_a4(start + i, raw, cov);
                    }
                    i += 1
                }
            }
        }
    }
}

pub(crate) enum ShadowCaster<'a> {
    Rounded(u32),
    Path(liuli_core::path::Path<'a>, liuli_core::path::FillRule),
}

impl ShadowCaster<'_> {
    #[inline]
    fn fill_span(&self, rect: Rect, origin: Point, out: &mut [u8]) {
        match *self {
            Self::Rounded(radius) => {
                for (i, slot) in out.iter_mut().enumerate() {
                    *slot = liuli_core::composition::rounded_coverage(
                        rect,
                        radius,
                        Point::new(origin.x.saturating_add_unsigned(i as u32), origin.y),
                    );
                }
            }
            Self::Path(path, rule) => {
                let solid = path.opaque_span(rect, origin.y, origin.y, rule);
                if solid.contains(&origin.x)
                    && i64::from(origin.x) + out.len() as i64 <= i64::from(solid.end)
                {
                    out.fill(15);
                } else {
                    path::coverage_span(
                        path::EdgeIter::from_slice(path.edges),
                        rect,
                        origin,
                        PathPaint::Fill(rule),
                        out,
                    );
                }
            }
        }
    }
}

/// Box-filter alpha, treating samples outside the caster as transparent.
/// Evaluates horizontal spans into a small tile buffer with separable sliding sums
/// so work per output pixel stays O(1) in blur radius for both SDF and path casters.
#[inline(never)]
pub(crate) fn coverage_shadow_caster(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    shadow: Shadow,
    caster: ShadowCaster<'_>,
) {
    let op = shadow.alpha();
    let dither = shadow.dither();
    let band = target.band_rect();
    let area = shadow.bounds(rect).intersect(clip).intersect(band);
    if area.is_empty() || op == 0 {
        return;
    }
    let r = i32::from(shadow.blur);
    let denom = (2 * r + 1) * (2 * r + 1);
    let raw = rgb565_to_u16(shadow.color);
    let band_w = band.w as usize;

    let safe_bounds = r <= 16
        && i64::from(area.x) - i64::from(shadow.x) - i64::from(r) > i64::from(i32::MIN) + 128
        && i64::from(area.x) + i64::from(area.w) - i64::from(shadow.x) + i64::from(r)
            < i64::from(i32::MAX) - 128
        && i64::from(area.y) - i64::from(shadow.y) - i64::from(r) > i64::from(i32::MIN) + 128
        && i64::from(area.y) + i64::from(area.h) - i64::from(shadow.y) + i64::from(r)
            < i64::from(i32::MAX) - 128;

    if safe_bounds {
        let r_usize = r as usize;
        let k_win = 2 * r_usize + 1;
        let mut col_sums = [0i16; 64];
        let mut row_buf = [0u8; 64];
        let opaque = match caster {
            ShadowCaster::Path(path, rule) => path.opaque_span(
                rect,
                area.y - i32::from(shadow.y) - r,
                (area.bottom64() - 1 - i64::from(shadow.y) + i64::from(r)) as i32,
                rule,
            ),
            ShadowCaster::Rounded(_) => 0..0,
        };
        for chunk_dx in (0..area.w).step_by(32) {
            let chunk_x0 = area.x + chunk_dx as i32;
            let chunk_w = (area.w - chunk_dx).min(32) as usize;
            let first = chunk_x0 - i32::from(shadow.x);
            let sx_base = first - r;
            let cols = chunk_w + 2 * r_usize;
            // The entire blur kernel lies on an opaque part of the caster.
            if sx_base >= opaque.start && sx_base + cols as i32 <= opaque.end {
                for row in 0..area.h {
                    let offset = (area.y + row as i32 - band.y) as usize * band_w
                        + (chunk_x0 - band.x) as usize;
                    for x in 0..chunk_w {
                        target.blend_pixel_a4(offset + x, raw, op);
                    }
                }
                continue;
            }
            col_sums[..cols].fill(0);

            let update_row = |col_sums: &mut [i16], row_buf: &mut [u8], v: i64, sign: i16| {
                if rect.is_empty() || v < rect.top64() || v >= rect.bottom64() {
                    return;
                }
                let sx_end = i64::from(sx_base) + cols as i64;
                let l = i64::from(sx_base).max(rect.left64());
                let r_excl = sx_end.min(rect.right64());
                if l >= r_excl {
                    return;
                }
                let len = (r_excl - l) as usize;
                let off = (l - i64::from(sx_base)) as usize;
                caster.fill_span(rect, Point::new(l as i32, v as i32), &mut row_buf[..len]);
                for i in 0..len {
                    col_sums[off + i] += sign * i16::from(row_buf[i]);
                }
            };

            for row in 0..area.h {
                let y = area.y + row as i32;
                let sy = y - i32::from(shadow.y);
                if row == 0 {
                    let top = i64::from(sy - r).max(rect.top64());
                    let bottom = (i64::from(sy + r) + 1).min(rect.bottom64());
                    for v in top..bottom {
                        update_row(&mut col_sums, &mut row_buf, v, 1);
                    }
                } else {
                    let prev_sy = sy - 1;
                    update_row(&mut col_sums, &mut row_buf, i64::from(prev_sy - r), -1);
                    update_row(&mut col_sums, &mut row_buf, i64::from(sy + r), 1);
                }

                let mut sum: i32 = col_sums[..k_win].iter().map(|&c| i32::from(c)).sum();
                let offset = (y - band.y) as usize * band_w + (chunk_x0 - band.x) as usize;
                for x in 0..chunk_w {
                    let base = ((sum + denom / 2) / denom) as u8;
                    let a = if cfg!(feature = "surfaces") && dither {
                        let gx = chunk_x0 + x as i32;
                        let prod =
                            u16::from(base) * u16::from(op) + u16::from(bayer_4x4(gx, y)) / 2;
                        (prod / 15).min(u16::from(op)) as u8
                    } else {
                        mul_a4(base, op)
                    };
                    if a != 0 {
                        target.blend_pixel_a4(offset + x, raw, a);
                    }
                    if x + 1 < chunk_w {
                        sum += i32::from(col_sums[x + k_win]) - i32::from(col_sums[x]);
                    }
                }
            }
        }
        return;
    }

    let mut px = [0u8; 1];
    for row in 0..area.h {
        let y = area.y.saturating_add_unsigned(row);
        let sy = y.saturating_sub(i32::from(shadow.y));
        let top = i64::from(sy.saturating_sub(r)).max(rect.top64());
        let bottom = (i64::from(sy.saturating_add(r)) + 1).min(rect.bottom64());
        let offset = (y - band.y) as usize * band_w + (area.x - band.x) as usize;
        for x in 0..area.w {
            let gx = area.x.saturating_add_unsigned(x);
            let sx0 = gx.saturating_sub(i32::from(shadow.x));
            let left = i64::from(sx0.saturating_sub(r)).max(rect.left64());
            let right = (i64::from(sx0.saturating_add(r)) + 1).min(rect.right64());
            let mut sum = 0i32;
            for v in top..bottom {
                for u in left..right {
                    caster.fill_span(rect, Point::new(u as i32, v as i32), &mut px);
                    sum += i32::from(px[0]);
                }
            }
            let base = ((sum + denom / 2) / denom) as u8;
            let a = if cfg!(feature = "surfaces") && dither {
                let prod = u16::from(base) * u16::from(op) + u16::from(bayer_4x4(gx, y)) / 2;
                (prod / 15).min(u16::from(op)) as u8
            } else {
                mul_a4(base, op)
            };
            if a != 0 {
                target.blend_pixel_a4(offset + x as usize, raw, a);
            }
        }
    }
}

/// Box-filter alpha for general layered composition callbacks.
#[cfg(feature = "layers")]
pub(crate) fn coverage_shadow(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    shadow: Shadow,
    alpha: impl Fn(Point) -> u8,
) {
    let op = shadow.alpha();
    let dither = shadow.dither();
    let band = target.band_rect();
    let area = shadow.bounds(rect).intersect(clip).intersect(band);
    if area.is_empty() || op == 0 {
        return;
    }
    let r = i32::from(shadow.blur);
    let denom = (2 * r + 1) * (2 * r + 1);
    let raw = rgb565_to_u16(shadow.color);
    let band_w = band.w as usize;
    for row in 0..area.h {
        let y = area.y.saturating_add_unsigned(row);
        let sy = y.saturating_sub(i32::from(shadow.y));
        let column = |sx: i32| -> i32 {
            if i64::from(sx) < rect.left64() || i64::from(sx) >= rect.right64() {
                return 0;
            }
            let top = i64::from(sy.saturating_sub(r)).max(rect.top64());
            let bottom = (i64::from(sy.saturating_add(r)) + 1).min(rect.bottom64());
            (top..bottom)
                .map(|v| i32::from(alpha(Point::new(sx, v as i32))))
                .sum()
        };
        let first = area.x.saturating_sub(i32::from(shadow.x));
        let mut sum: i32 = (-r..=r).map(|dx| column(first.saturating_add(dx))).sum();
        let offset = (y - band.y) as usize * band_w + (area.x - band.x) as usize;
        for x in 0..area.w {
            let base = ((sum + denom / 2) / denom) as u8;
            let a = if cfg!(feature = "surfaces") && dither {
                let gx = area.x.saturating_add_unsigned(x);
                let prod = u16::from(base) * u16::from(op) + u16::from(bayer_4x4(gx, y)) / 2;
                (prod / 15).min(u16::from(op)) as u8
            } else {
                mul_a4(base, op)
            };
            if a != 0 {
                target.blend_pixel_a4(offset + x as usize, raw, a)
            }
            if x + 1 < area.w {
                let sx = first.saturating_add_unsigned(x);
                sum += column(sx.saturating_add(r + 1)) - column(sx.saturating_sub(r));
            }
        }
    }
}
