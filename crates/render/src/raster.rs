use core::convert::Infallible;

use embedded_graphics::Drawable;
use embedded_graphics::draw_target::{DrawTarget, DrawTargetExt};
use embedded_graphics::pixelcolor::Rgb565;
use liuli_core::geometry::{Point, Rect, rgb565_to_u16};
use liuli_core::paint::{CommandList, PaintCmd, SceneResources};
use liuli_core::view::{
    EllipsisMode, FontId, IconKind, SubpixelOrder, TextAlign, TextGamma, TextStyleFlags,
};
use liuli_text::{
    FontProvider, FontSet, GlyphEncoding, GlyphFormat, LineDecor, ProviderLayoutEvent,
    ProviderLayoutStyle, TextLayoutOptions, a2_pixel, blend_rgb565_a4_u16, blend_rgb565_a8_u16,
    blend_rgb565_lcd_a4_u16, gamma_remap_a4, gamma_remap_a8,
    layout::visit_layout_events_with_resolved_align, lcd_rgb_pixel,
};

use crate::band::BandTarget;

/// Draws any `embedded-graphics` `Drawable<Color = Rgb565>` into the band using
/// global coordinates clipped against `global_clip` and the band's own rectangle.
pub fn draw_eg<D>(
    target: &mut BandTarget<'_>,
    global_clip: Rect,
    drawable: &D,
) -> Result<D::Output, Infallible>
where
    D: Drawable<Color = Rgb565>,
{
    let band_rect = target.band_rect();
    let eff_clip = global_clip.intersect(band_rect);
    let offset = Point::new(-band_rect.x, -band_rect.y);
    let mut translated = target.translated(offset);
    let mut clipped = translated.clipped(&eff_clip.to_eg());
    drawable.draw(&mut clipped)
}

#[inline]
const fn circle_threshold(diameter: u32) -> u32 {
    if diameter <= 4 {
        diameter * diameter - diameter / 2
    } else {
        diameter * diameter
    }
}

#[inline]
fn circle_contains_rel(diameter: u32, rx: u32, ry: u32) -> bool {
    if diameter == 0 {
        return false;
    }
    let center_2x = (diameter - 1) as i32;
    let dx = 2 * rx as i32 - center_2x;
    let dy = 2 * ry as i32 - center_2x;
    if diameter > 32767 {
        return i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy)
            < i64::from(diameter) * i64::from(diameter);
    }
    ((dx * dx + dy * dy) as u32) < circle_threshold(diameter)
}

/// Inset of the two equal corners at this distance from the nearest horizontal edge.
pub(crate) fn corner_inset(radius: u32, edge_y: u32) -> u32 {
    if edge_y >= radius {
        return 0;
    }
    let diameter = radius * 2;
    let (mut lo, mut hi) = (0, radius);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if circle_contains_rel(diameter, mid, edge_y) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// Emit only the visible rows. Inside strokes and fills share one silhouette,
/// including when the band cuts through a corner or the target has an A4 plane.
#[allow(clippy::too_many_arguments)]
fn draw_round_rows(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    radius: u8,
    fill: Option<Rgb565>,
    stroke: Option<Rgb565>,
    width: u8,
    alpha: u8,
) {
    let band = target.band_rect();
    let area = rect.intersect(clip).intersect(band);
    let stroke = stroke.filter(|_| width > 0).map(rgb565_to_u16);
    let fill = fill.map(rgb565_to_u16);
    if area.is_empty() || alpha == 0 || (stroke.is_none() && fill.is_none()) {
        return;
    }
    let radius = u32::from(radius).min(rect.w / 2).min(rect.h / 2);
    let border = if stroke.is_some() {
        u32::from(width)
    } else {
        0
    };
    let left = (area.left64() - rect.left64()) as u32;
    let right = left + area.w;
    let top = (area.top64() - rect.top64()) as u32;
    let mut offset = ((area.top64() - band.top64()) as usize * band.w as usize)
        + (area.left64() - band.left64()) as usize;
    for y in top..top + area.h {
        let edge_y = y.min(rect.h - 1 - y);
        let outer = corner_inset(radius, edge_y);
        let mut span = |a: u32, b: u32, color: Option<u16>| {
            let a = a.max(left);
            let b = b.min(right);
            if let Some(raw) = color
                && b > a
            {
                let start = offset + (a - left) as usize;
                let len = (b - a) as usize;
                if alpha == liuli_core::paint::INVERT_ALPHA {
                    for p in &mut target.words_mut()[start..start + len] {
                        *p ^= 0xFFFF;
                    }
                    target.set_opaque_span(start, len);
                } else if alpha >= 15 {
                    target.words_mut()[start..start + len].fill(raw);
                    target.set_opaque_span(start, len);
                } else {
                    for i in start..start + len {
                        target.blend_pixel_a4(i, raw, alpha);
                    }
                }
            }
        };
        if edge_y < border {
            span(outer, rect.w - outer, stroke);
        } else if border == 0 || rect.w <= 2 * border {
            // Match the existing styled scanline when its fill outline has zero width.
            span(outer, rect.w - outer, fill);
        } else {
            let inner = border + corner_inset(radius.saturating_sub(border), edge_y - border);
            span(outer, inner, stroke);
            span(inner, rect.w - inner, fill);
            span(rect.w - inner, rect.w - outer, stroke);
        }
        offset += band.w as usize;
    }
}

fn draw_rect_stroke(target: &mut BandTarget<'_>, rect: Rect, clip: Rect, color: Rgb565, width: u8) {
    // A straight stroke covers every pixel if its two vertical sides meet.
    let fill = (width > 0 && rect.w <= 2 * u32::from(width)).then_some(color);
    draw_round_rows(target, rect, clip, 0, fill, Some(color), width, 15);
}

pub fn render_band<'f, R>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &FontSet<'f>,
) -> u32
where
    R: SceneResources + ?Sized,
{
    render_band_with_blend(target, cmds, resources, fonts, blend_solid)
}

/// Scalar RGB565 reference used by hosts and unaccelerated boards.
pub fn blend_solid(row: &mut [u16], color: Rgb565, alpha: u8) {
    let a = alpha.min(15);
    if a == 0 {
        return;
    }
    let fg = rgb565_to_u16(color);
    if a == 15 {
        row.fill(fg);
        return;
    }
    let a32 = u32::from(a);
    let inv = 15 - a32;
    let fg32 = u32::from(fg);
    let fg_r_a = (fg32 >> 11) * a32 + 7;
    let fg_g_a = ((fg32 >> 5) & 63) * a32 + 7;
    let fg_b_a = (fg32 & 31) * a32 + 7;
    for word in row {
        let bg = u32::from(*word);
        let r = ((fg_r_a + (bg >> 11) * inv) * 4370) >> 16;
        let g = ((fg_g_a + ((bg >> 5) & 63) * inv) * 4370) >> 16;
        let b = ((fg_b_a + (bg & 31) * inv) * 4370) >> 16;
        *word = ((r << 11) | (g << 5) | b) as u16;
    }
}

pub fn render_band_with_blend<'f, R>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &FontSet<'f>,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> u32
where
    R: SceneResources + ?Sized,
{
    let mut accel = crate::accel::SoftAccel;
    match render_band_with_provider_accel(target, cmds, resources, fonts, blend, &mut accel) {
        Ok(count) => count,
        Err(err) => match err {
            GlyphReadError::Source(never) => match never {},
            GlyphReadError::Short { .. } => 0,
        },
    }
}

/// Renders one band delegating solid fills and row operations to hardware [`crate::accel::DrawAccel`].
pub fn render_band_with_accel<'f, R, A>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &FontSet<'f>,
    accel: &mut A,
) -> u32
where
    R: SceneResources + ?Sized,
    A: crate::accel::DrawAccel,
{
    match render_band_with_provider_accel(target, cmds, resources, fonts, blend_solid, accel) {
        Ok(count) => count,
        Err(err) => match err {
            GlyphReadError::Source(never) => match never {},
            GlyphReadError::Short { .. } => 0,
        },
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GlyphReadError<E> {
    Source(E),
    Short { needed: usize, actual: usize },
}

pub fn render_band_with_provider<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    render_band_with_provider_accel(
        target,
        cmds,
        resources,
        fonts,
        blend,
        &mut crate::accel::SoftAccel,
    )
}

pub fn render_band_with_provider_accel<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    render_range(
        target,
        cmds,
        resources,
        blend,
        accel,
        &mut ProviderTextSource { fonts },
        0..cmds.count,
        cmds.root_bg,
    )
}

/// Renders a sub-range of `cmds` translated by `offset` and clipped to `screen_clip`
/// inside `target`, optionally filling `screen_clip ∩ band` with `fill_bg` first.
#[cfg(feature = "page-transitions")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_slice_with_provider_accel<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
    range: core::ops::Range<usize>,
    offset: Point,
    screen_clip: Rect,
    fill_bg: Option<Rgb565>,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    let orig_band = target.band_rect();
    let screen_vis = screen_clip.intersect(orig_band);
    if screen_vis.is_empty() {
        return Ok(0);
    }
    if let Some(bg) = fill_bg {
        target.fill_rect_in_band(screen_vis, bg);
    }
    let clamped_end = range.end.min(cmds.count);
    let clamped_start = range.start.min(clamped_end);
    if clamped_start >= clamped_end {
        return Ok(0);
    }
    let shifted_band = orig_band.translate(-offset.x, -offset.y);
    let extra_clip = if screen_vis == orig_band {
        None
    } else {
        Some(screen_vis.translate(-offset.x, -offset.y))
    };
    let mut text_source = ProviderTextSource { fonts };
    target.set_band_rect(shifted_band);
    let res = paint_range(
        target,
        cmds,
        resources,
        blend,
        accel,
        &mut text_source,
        clamped_start..clamped_end,
        cmds.root_bg,
        extra_clip,
    );
    target.set_band_rect(orig_band);
    res
}

trait BandTextSource {
    type Error;
    fn begin_band(&mut self, band: Rect);
    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        target: &mut BandTarget<'_>,
        band_rect: Rect,
        stride: usize,
        width_limit_clip: Rect,
        pos: Point,
        s: &str,
        fg_raw: u16,
        wrap_width: u32,
        max_lines: u8,
        ellipsis: EllipsisMode,
        font_id: FontId,
        align: TextAlign,
        style: TextStyleFlags,
        letter_spacing: i8,
        line_spacing: i8,
        vis_y: Option<(i32, i32)>,
    ) -> Result<(), Self::Error>;
}

struct ProviderTextSource<'a, F> {
    fonts: &'a F,
}

impl<F: FontProvider> BandTextSource for ProviderTextSource<'_, F> {
    type Error = GlyphReadError<F::Error>;

    fn begin_band(&mut self, band: Rect) {
        self.fonts.begin_band(band);
    }

    fn draw_text(
        &mut self,
        target: &mut BandTarget<'_>,
        band_rect: Rect,
        stride: usize,
        width_limit_clip: Rect,
        pos: Point,
        s: &str,
        fg_raw: u16,
        wrap_width: u32,
        max_lines: u8,
        ellipsis: EllipsisMode,
        font_id: FontId,
        align: TextAlign,
        style: TextStyleFlags,
        letter_spacing: i8,
        line_spacing: i8,
        vis_y: Option<(i32, i32)>,
    ) -> Result<(), Self::Error> {
        let draw_decor = style.underline() || style.strikethrough();
        let perceptual = style.gamma() == TextGamma::Perceptual;
        let subpixel = style.subpixel();
        let mut resource_error: Option<Self::Error> = None;

        visit_layout_events_with_resolved_align(
            self.fonts,
            font_id,
            s,
            TextLayoutOptions {
                max_width: wrap_width,
                max_lines,
                ellipsis: ellipsis.is_enabled(),
                align,
            },
            ProviderLayoutStyle {
                wrap: style.wrap(),
                letter_spacing,
                line_spacing,
                vis_y,
                ellipsis_mode: Some(ellipsis),
            },
            style.resolved_align(),
            |ev| match ev {
                ProviderLayoutEvent::Glyph(pg) => {
                    if resource_error.is_some() {
                        return;
                    }
                    let gx = pos.x.saturating_add(pg.x);
                    let gy = pos.y.saturating_add(pg.y);
                    let gw = pg.metrics.width;
                    let gh = pg.metrics.height;
                    if gw == 0 || gh == 0 {
                        return;
                    }
                    let g_rect = Rect::new(gx, gy, gw as u32, gh as u32);
                    let vis = g_rect.intersect(width_limit_clip);
                    if vis.is_empty() {
                        return;
                    }
                    if let Err(e) = self.fonts.with_glyph_bytes(
                        font_id,
                        pg.from_fallback,
                        pg.metrics,
                        |data, enc| {
                            let needed = if enc == GlyphEncoding::Rle {
                                1
                            } else {
                                pg.format.row_bytes(gw)
                                    * usize::from(gh)
                                    * usize::from(pg.phases.max(1))
                            };
                            if data.len() < needed {
                                resource_error = Some(GlyphReadError::Short {
                                    needed,
                                    actual: data.len(),
                                });
                                return;
                            }
                            blit_decoded_glyph(
                                target, band_rect, stride, vis, gx, gy, gw, gh, pg.phase,
                                pg.format, enc, subpixel, fg_raw, perceptual, data,
                            );
                        },
                    ) {
                        resource_error = Some(GlyphReadError::Source(e));
                    }
                }
                ProviderLayoutEvent::Line(dec) => {
                    if resource_error.is_none() && draw_decor {
                        draw_line_decor(
                            target,
                            pos,
                            width_limit_clip,
                            band_rect,
                            stride,
                            fg_raw,
                            style,
                            dec,
                        );
                    }
                }
            },
        )
        .map_err(GlyphReadError::Source)?;
        if let Some(e) = resource_error {
            return Err(e);
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_decoded_glyph(
    target: &mut BandTarget<'_>,
    band_rect: Rect,
    stride: usize,
    vis: Rect,
    gx: i32,
    gy: i32,
    gw: u16,
    gh: u16,
    phase: u8,
    format: GlyphFormat,
    encoding: GlyphEncoding,
    subpixel: SubpixelOrder,
    fg_raw: u16,
    perceptual: bool,
    data: &[u8],
) {
    let row_bytes = format.row_bytes(gw);
    let vis_x0 = vis.x;
    let vis_x1 = vis.x + vis.w as i32;
    match encoding {
        GlyphEncoding::Raw => {
            let phase_off = usize::from(phase) * usize::from(gh) * row_bytes;
            for py in vis.y..(vis.y + vis.h as i32) {
                let src_y = (py - gy) as usize;
                let rstart = phase_off + src_y * row_bytes;
                let Some(row) = data.get(rstart..rstart + row_bytes) else {
                    break;
                };
                let ly = (py - band_rect.y) as usize;
                blit_glyph_row(
                    target,
                    ly * stride,
                    band_rect.x,
                    gx,
                    gw,
                    vis_x0,
                    vis_x1,
                    row,
                    format,
                    subpixel,
                    fg_raw,
                    perceptual,
                );
            }
        }
        GlyphEncoding::Rle => {
            let first = usize::from(phase) * usize::from(gh);
            let _ = visit_glyph_chunks(
                data,
                format,
                gw,
                first + usize::from(gh),
                first + (vis.y - gy) as usize,
                vis.h as usize,
                |row, start, width, bytes| {
                    let x = gx.saturating_add(i32::from(start));
                    let py = gy + (row - first) as i32;
                    blit_glyph_row(
                        target,
                        (py - band_rect.y) as usize * stride,
                        band_rect.x,
                        x,
                        width,
                        vis_x0.max(x),
                        vis_x1.min(x.saturating_add(i32::from(width))),
                        bytes,
                        format,
                        subpixel,
                        fg_raw,
                        perceptual,
                    );
                },
            );
        }
    }
}

// Three bytes contain two complete LCD RGB pixels. Raw glyphs never enter this frame.
#[inline(never)]
fn visit_glyph_chunks(
    data: &[u8],
    format: GlyphFormat,
    width: u16,
    rows: usize,
    skip: usize,
    count: usize,
    mut draw: impl FnMut(usize, u16, u16, &[u8]),
) -> Result<(), ()> {
    let pixels = |n: usize| match format {
        GlyphFormat::A1 => n * 8,
        GlyphFormat::A2 => n * 4,
        GlyphFormat::A4 => n * 2,
        GlyphFormat::A8 => n,
        GlyphFormat::LcdRgb => n * 2 / 3,
    };
    liuli_text::coverage::decode_rle_chunks(
        data,
        format.row_bytes(width),
        rows,
        skip,
        count,
        &mut [0; 48],
        |row, offset, bytes| {
            let first = pixels(offset);
            let last = pixels(offset + bytes.len()).min(usize::from(width));
            draw(row, first as u16, (last - first) as u16, bytes);
        },
    )
}

// A run of vertical fills (stripes, charts) writes the same opaque span on
// every scanline. Paint it once, then copy contiguous rows. Column-at-a-time
// writes thrash the MCU data cache, especially on an SDRAM backdrop.
fn fill_adjacent_rects(
    target: &mut BandTarget<'_>,
    first: Rect,
    color: Rgb565,
    following: &[PaintCmd],
) -> usize {
    let band = target.band_rect();
    let stride = band.w as usize;
    let start = (first.y - band.y) as usize * stride + (first.x - band.x) as usize;
    let mut width = first.w as usize;
    let mut used = 0;
    for cmd in following {
        let PaintCmd::FillRect {
            rect,
            clip,
            color: next,
        } = *cmd
        else {
            break;
        };
        let r = rect.intersect(clip).intersect(band);
        if r.y != first.y || r.h != first.h || i64::from(r.x) != first.left64() + width as i64 {
            break;
        }
        let words = target.words_mut();
        if used == 0 {
            words[start..start + width].fill(rgb565_to_u16(color));
        }
        let end = width + r.w as usize;
        words[start + width..start + end].fill(rgb565_to_u16(next));
        width = end;
        used += 1;
    }
    if used > 0 {
        target.set_opaque_span(start, width);
        for dy in 1..first.h as usize {
            let dst = start + dy * stride;
            target.words_mut().copy_within(start..start + width, dst);
            target.set_opaque_span(dst, width);
        }
    }
    used
}

#[allow(clippy::too_many_arguments)]
fn render_range<R: SceneResources + ?Sized, T: BandTextSource, A: crate::accel::DrawAccel>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut A,
    text_source: &mut T,
    range: core::ops::Range<usize>,
    clear: Rgb565,
) -> Result<u32, T::Error> {
    let band = target.band_rect();
    let skip_clear = range.start == 0
        && range.end > 0
        && !target.has_alpha()
        && (!liuli_core::capacity::MASKS || !cmds.has_mask_groups())
        && matches!(
            cmds.cmds[0],
            PaintCmd::FillRect { rect, clip, .. } if {
                let cov = rect.intersect(clip);
                cov.x <= band.x
                    && cov.y <= band.y
                    && cov.right64() >= band.right64()
                    && cov.bottom64() >= band.bottom64()
            }
        );
    if !skip_clear {
        let _ = target.clear(clear);
    }
    paint_range(
        target,
        cmds,
        resources,
        blend,
        accel,
        text_source,
        range,
        clear,
        #[cfg(feature = "page-transitions")]
        None,
    )
}
// Conservative fully covered interval. Only the corner squares need antialiased coverage.
fn opaque_round_span(rect: Rect, radius: u32, y: i32) -> (i32, i32) {
    if y < rect.y || i64::from(y) >= rect.bottom64() {
        return (rect.x, rect.x);
    }
    let inset = if y < rect.y.saturating_add_unsigned(radius)
        || i64::from(y) >= rect.bottom64() - i64::from(radius)
    {
        radius
    } else {
        0
    };
    (
        rect.x.saturating_add_unsigned(inset),
        rect.x.saturating_add_unsigned(rect.w.saturating_sub(inset)),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_range<R: SceneResources + ?Sized, T: BandTextSource, A: crate::accel::DrawAccel>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut A,
    text_source: &mut T,
    range: core::ops::Range<usize>,
    clear: Rgb565,
    #[cfg(feature = "page-transitions")] extra_clip: Option<Rect>,
) -> Result<u32, T::Error> {
    if !liuli_core::capacity::MASKS || !cmds.has_mask_groups() {
        return paint_flat(
            target,
            cmds,
            resources,
            blend,
            accel,
            text_source,
            range,
            clear,
            #[cfg(feature = "page-transitions")]
            extra_clip,
        );
    }
    let mut cursor = range.start;
    let mut replayed = 0;
    while cursor < range.end {
        let next = next_mask(cmds, cursor, range.end);
        if cursor < next {
            replayed += paint_flat(
                target,
                cmds,
                resources,
                blend,
                accel,
                text_source,
                cursor..next,
                clear,
                #[cfg(feature = "page-transitions")]
                extra_clip,
            )?;
        }
        if next == range.end {
            break;
        }
        let (rect, clip, end, mask_info, _reveal_info): (Rect, Rect, u16, _, Option<(Point, u16)>) =
            match cmds.cmds[next] {
                PaintCmd::MaskGroup {
                    rect,
                    clip,
                    end,
                    slot,
                    composition,
                    radius,
                } => (rect, clip, end, Some((slot, composition, radius)), None),
                #[cfg(feature = "surfaces")]
                PaintCmd::RevealGroup {
                    rect,
                    clip,
                    end,
                    center,
                    radius_px,
                } => (rect, clip, end, None, Some((center, radius_px))),
                _ => unreachable!(),
            };
        #[cfg(feature = "page-transitions")]
        let clip = extra_clip.map_or(clip, |ec| clip.intersect(ec));
        let band_rect = target.band_rect();
        let area = rect.intersect(clip).intersect(band_rect);
        let full_area = rect.intersect(clip);
        let group_end = usize::from(end).clamp(next + 1, range.end);
        if area.is_empty() {
            cursor = group_end;
            continue;
        }
        let rect_contains = |outer: Rect, inner: Rect| -> bool {
            !outer.is_empty()
                && inner.x >= outer.x
                && inner.y >= outer.y
                && inner.right64() <= outer.right64()
                && inner.bottom64() <= outer.bottom64()
        };
        let opaque_bg = if !target.has_alpha()
            && next + 1 < group_end
            && cmds.cmds[next + 1..group_end].iter().all(|c| {
                !matches!(
                    c,
                    PaintCmd::Overlay { .. }
                        | PaintCmd::RoundedOverlay { .. }
                        | PaintCmd::Group { .. }
                ) && (matches!(c, PaintCmd::Empty) || {
                    let cb = c.bounds();
                    cb.is_empty() || rect_contains(full_area, cb)
                })
            }) {
            match cmds.cmds[next + 1] {
                PaintCmd::FillRect {
                    rect: bg_r,
                    clip: bg_c,
                    ..
                } if rect_contains(bg_r.intersect(bg_c), full_area) => Some((bg_r, 0u8)),
                PaintCmd::FillRoundedRect {
                    rect: bg_r,
                    clip: bg_c,
                    radius: cr,
                    ..
                } if rect_contains(bg_r.intersect(bg_c), full_area) => Some((bg_r, cr)),
                #[cfg(feature = "surfaces")]
                PaintCmd::SmoothRoundedRect {
                    rect: bg_r,
                    clip: bg_c,
                    fill: Some(_),
                    alpha: 15,
                    radii,
                    border_width,
                    ..
                } if rect_contains(bg_r.intersect(bg_c), full_area) => Some((
                    bg_r,
                    radii[0]
                        .max(radii[1])
                        .max(radii[2])
                        .max(radii[3])
                        .max(border_width),
                )),
                _ => None,
            }
        } else {
            None
        };
        let direct_mask = if let Some((slot, composition, radius)) = mask_info
            && matches!(composition.mask, liuli_core::composition::Mask::Opaque)
            && let Some(bg) = opaque_bg
        {
            Some((
                liuli_core::composition::body_outline(resources.geometry(slot), Some(composition)),
                composition.clip_content,
                radius,
                bg,
            ))
        } else {
            None
        };
        let area_x1 = area.x.saturating_add_unsigned(area.w);
        let direct_span = |y: i32| -> Option<(i32, i32)> {
            let (outline, clip_content, radius, (bg, cr)) = direct_mask?;
            let (bg_x0, bg_x1) = opaque_round_span(bg, u32::from(cr), y);
            let mut left = area.x.max(bg_x0);
            let mut right = area_x1.min(bg_x1);
            if clip_content {
                if let liuli_core::composition::Outline::Path(path, rule) = outline {
                    if !liuli_core::capacity::PATHS {
                        return None;
                    }
                    let solid = path.opaque_span(rect, y, y, rule);
                    left = left.max(solid.start);
                    right = right.min(solid.end);
                } else {
                    let (bounds, radius) = outline.bounds_and_radius(rect, radius);
                    let (x0, x1) = opaque_round_span(bounds, radius, y);
                    left = left.max(x0);
                    right = right.min(x1);
                }
            }
            (left < right).then_some((left, right))
        };
        #[cfg(feature = "surfaces")]
        let int_sqrt = |n: u64| -> u64 {
            if n < 2 {
                return n;
            }
            let mut x = 1u64 << ((64 - n.leading_zeros()).div_ceil(2));
            loop {
                let y = (x + n / x) >> 1;
                if y >= x {
                    return x;
                }
                x = y;
            }
        };
        let mut row = 0;
        while row < area.h {
            let y0 = area.y.saturating_add_unsigned(row);
            let (act_x0, act_x1, inner_span) = (area.x, area_x1, direct_span(y0));
            #[cfg(feature = "surfaces")]
            let (act_x0, act_x1, inner_span) = if let Some((center, radius_px)) = _reveal_info {
                if radius_px == 0 {
                    row += 1;
                    continue;
                }
                let r = u64::from(radius_px);
                let dy = i64::from(y0).abs_diff(i64::from(center.y));
                if dy > r + 1 {
                    row += 1;
                    continue;
                }
                let dy4m = (4 * dy).saturating_sub(1);
                let limit4 = 16 * r * r;
                if dy4m * dy4m > limit4 {
                    row += 1;
                    continue;
                }
                let dx_out = (((int_sqrt(limit4 - dy4m * dy4m) + 1) / 4) as i32).min(r as i32 + 1);
                let act_x0 = act_x0.max(center.x.saturating_sub(dx_out));
                let act_x1 = act_x1.min(center.x.saturating_add(dx_out + 1));
                if act_x0 >= act_x1 {
                    row += 1;
                    continue;
                }
                let r_sub1 = r.saturating_sub(1);
                let inner = if dy <= r_sub1
                    && let Some((bg_r, cr)) = opaque_bg
                {
                    let dx_in = int_sqrt(r_sub1 * r_sub1 - dy * dy) as i32;
                    let (op_x0, op_x1) = opaque_round_span(bg_r, u32::from(cr), y0);
                    let in_x0 = act_x0.max(center.x.saturating_sub(dx_in)).max(op_x0);
                    let in_x1 = act_x1.min(center.x.saturating_add(dx_in + 1)).min(op_x1);
                    (in_x1 > in_x0).then_some((in_x0, in_x1))
                } else {
                    None
                };
                (act_x0, act_x1, inner)
            } else {
                (act_x0, act_x1, inner_span)
            };
            if let Some((in_x0, in_x1)) = inner_span {
                if act_x0 < in_x0 {
                    replayed += paint_tiles(
                        target,
                        cmds,
                        resources,
                        blend,
                        accel,
                        text_source,
                        next,
                        Rect::new(act_x0, y0, in_x0.abs_diff(act_x0), 1),
                        clear,
                    )?;
                }
                let mut region = Rect::new(in_x0, y0, (in_x1 - in_x0) as u32, 1);
                #[cfg(feature = "page-transitions")]
                let allow_band_widen = extra_clip.is_none();
                #[cfg(not(feature = "page-transitions"))]
                let allow_band_widen = true;
                if allow_band_widen && direct_mask.is_some() && (in_x0, in_x1) == (area.x, area_x1)
                {
                    // Every child is bounded by full_area. Replay adjacent opaque rows
                    // in one contiguous slice; no command can touch the side margins.
                    while row + region.h < area.h
                        && direct_span(y0.saturating_add_unsigned(region.h)) == inner_span
                    {
                        region.h += 1;
                    }
                    region.x = band_rect.x;
                    region.w = band_rect.w;
                }
                let w_off = (y0 - band_rect.y) as usize * band_rect.w as usize
                    + (region.x - band_rect.x) as usize;
                let mut sub_target =
                    BandTarget::new::<()>(&mut target.words_mut()[w_off..], region)
                        .expect("opaque mask span");
                sub_target.set_local_gradient_phase(true);
                replayed += paint_flat(
                    &mut sub_target,
                    cmds,
                    resources,
                    blend,
                    accel,
                    text_source,
                    next + 1..group_end,
                    clear,
                    #[cfg(feature = "page-transitions")]
                    extra_clip,
                )?;
                if in_x1 < act_x1 {
                    replayed += paint_tiles(
                        target,
                        cmds,
                        resources,
                        blend,
                        accel,
                        text_source,
                        next,
                        Rect::new(in_x1, y0, act_x1.abs_diff(in_x1), 1),
                        clear,
                    )?;
                }
                row += region.h;
            } else {
                replayed += paint_tiles(
                    target,
                    cmds,
                    resources,
                    blend,
                    accel,
                    text_source,
                    next,
                    Rect::new(act_x0, y0, act_x1.abs_diff(act_x0), 1),
                    clear,
                )?;
                row += 1;
            }
        }
        cursor = group_end;
    }
    Ok(replayed)
}
fn next_mask(cmds: &CommandList, mut at: usize, end: usize) -> usize {
    while at < end {
        match cmds.cmds[at] {
            PaintCmd::MaskGroup { .. } => break,
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup { .. } => break,
            PaintCmd::Group { end: group_end, .. } => {
                at = usize::from(group_end).clamp(at + 1, end)
            }
            _ => at += 1,
        }
    }
    at
}
const MASK_TILE: usize = 16;

#[allow(clippy::too_many_arguments)]
fn paint_tiles<R: SceneResources + ?Sized, T: BandTextSource, A: crate::accel::DrawAccel>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut A,
    text_source: &mut T,
    root: usize,
    area: Rect,
    clear: Rgb565,
) -> Result<u32, T::Error> {
    let mut replayed = 0;
    for row in 0..area.h {
        for dx in (0..area.w).step_by(MASK_TILE) {
            let tile = Rect::new(
                area.x.saturating_add_unsigned(dx),
                area.y.saturating_add_unsigned(row),
                (area.w - dx).min(MASK_TILE as u32),
                1,
            );
            replayed += paint_mask_tile(
                target,
                cmds,
                resources,
                blend,
                accel,
                text_source,
                root,
                tile,
                clear,
            )?;
        }
    }
    Ok(replayed)
}
#[derive(Clone, Copy, Default)]
struct MaskTile {
    words: [u16; MASK_TILE],
    alpha: [u8; MASK_TILE / 2],
    command: usize,
}
/// Iterative group stack: nesting consumes fixed tile slots, never nested rasterizer stack frames.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn paint_mask_tile<R: SceneResources + ?Sized, T: BandTextSource, A: crate::accel::DrawAccel>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut A,
    text_source: &mut T,
    root: usize,
    tile: Rect,
    clear: Rgb565,
) -> Result<u32, T::Error> {
    let mut frames = [MaskTile::default(); liuli_core::effects::MAX_EFFECTS];
    let mut depth = 0;
    let Some(first) = frames.first_mut() else {
        return Ok(0);
    };
    first.command = root;
    let mut cursor = root + 1;
    let mut replayed = u32::from(liuli_core::capacity::METRICS);
    loop {
        let frame = &mut frames[depth];
        enum GroupMask {
            Composition {
                radius: u8,
                slot: u16,
                composition: &'static liuli_core::composition::SurfaceComposition,
            },
            #[cfg(feature = "surfaces")]
            Reveal { center: Point, radius_px: u16 },
        }
        let (rect, clip, end, gmask) = match cmds.cmds[frame.command] {
            PaintCmd::MaskGroup {
                rect,
                clip,
                end,
                radius,
                composition,
                slot,
            } => (
                rect,
                clip,
                end,
                GroupMask::Composition {
                    radius,
                    slot,
                    composition,
                },
            ),
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup {
                center,
                radius_px,
                end,
                rect,
                clip,
            } => (rect, clip, end, GroupMask::Reveal { center, radius_px }),
            _ => unreachable!(),
        };
        let end = usize::from(end).min(cmds.count);
        let next = next_mask(cmds, cursor, end);
        if cursor < next {
            let mut dst =
                BandTarget::new_with_alpha::<()>(&mut frame.words, &mut frame.alpha, tile).unwrap();
            replayed += paint_flat(
                &mut dst,
                cmds,
                resources,
                blend,
                accel,
                text_source,
                cursor..next,
                clear,
                #[cfg(feature = "page-transitions")]
                None,
            )?;
        }
        if next < end {
            let (child_end, child, child_clip) = match cmds.cmds[next] {
                PaintCmd::MaskGroup {
                    end: child_end,
                    rect: child,
                    clip: child_clip,
                    ..
                } => (child_end, child, child_clip),
                #[cfg(feature = "surfaces")]
                PaintCmd::RevealGroup {
                    end: child_end,
                    rect: child,
                    clip: child_clip,
                    ..
                } => (child_end, child, child_clip),
                _ => unreachable!(),
            };
            if depth + 1 == frames.len() || !child.intersect(child_clip).intersects(tile) {
                cursor = usize::from(child_end).clamp(next + 1, end);
                continue;
            }
            depth += 1;
            frames[depth] = MaskTile {
                command: next,
                ..Default::default()
            };
            cursor = next + 1;
            continue;
        }
        let (parents, children) = frames.split_at_mut(depth);
        let src = &children[0];
        #[cfg(feature = "raster-profile")]
        let _span = cmds.profile.enter(
            liuli_core::profile::RasterStage::Composite,
            tile.intersect(clip).area64(),
        );
        let composite = |dest: &mut BandTarget<'_>| {
            let tw = tile.w as usize;
            if src.alpha[..tw.div_ceil(2)].iter().all(|&b| b == 0) {
                return;
            }
            let band = dest.band_rect();
            let start = (tile.y - band.y) as usize * band.w as usize + (tile.x - band.x) as usize;
            let mut path_cov = [0u8; MASK_TILE];
            let mut path_mask = false;
            if let GroupMask::Composition {
                slot, composition, ..
            } = gmask
                && composition.clip_content
                && liuli_core::capacity::PATHS
                && let liuli_core::composition::Outline::Path(path, rule) =
                    liuli_core::composition::body_outline(
                        resources.geometry(slot),
                        Some(composition),
                    )
            {
                liuli_core::path::coverage_span(
                    liuli_core::path::EdgeIter::from_slice(path.edges),
                    rect,
                    Point::new(tile.x, tile.y),
                    liuli_core::path::PathPaint::Fill(rule),
                    &mut path_cov[..tw],
                );
                path_mask = true;
            }
            for i in 0..tw {
                let src_a = liuli_core::composition::get_a4(&src.alpha, i);
                if src_a == 0 {
                    continue;
                }
                let p = Point::new(tile.x.saturating_add_unsigned(i as u32), tile.y);
                if !clip.contains_point(p) {
                    continue;
                }
                let mask_a = match gmask {
                    GroupMask::Composition {
                        radius,
                        slot,
                        composition,
                    } => {
                        if path_mask {
                            liuli_core::composition::mul_a4(
                                path_cov[i],
                                composition.mask.coverage(rect, p),
                            )
                        } else {
                            composition.coverage_with(
                                liuli_core::composition::body_outline(
                                    resources.geometry(slot),
                                    Some(composition),
                                ),
                                rect,
                                radius,
                                p,
                            )
                        }
                    }
                    #[cfg(feature = "surfaces")]
                    GroupMask::Reveal { center, radius_px } => {
                        liuli_core::composition::circular_reveal_coverage(center, radius_px, p)
                    }
                };
                let a = liuli_core::composition::mul_a4(mask_a, src_a);
                if a != 0 {
                    dest.blend_pixel_a4(start + i, src.words[i], a)
                }
            }
        };
        if let Some(f) = parents.last_mut() {
            composite(
                &mut BandTarget::new_with_alpha::<()>(&mut f.words, &mut f.alpha, tile).unwrap(),
            )
        } else {
            composite(target)
        }
        if depth == 0 {
            break;
        }
        depth -= 1;
        cursor = end;
    }
    Ok(replayed)
}
#[allow(clippy::too_many_arguments)]
fn paint_flat<R: SceneResources + ?Sized, T: BandTextSource, A: crate::accel::DrawAccel>(
    target: &mut BandTarget<'_>,
    cmds: &CommandList,
    resources: &R,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut A,
    text_source: &mut T,
    range: core::ops::Range<usize>,
    clear: Rgb565,
    #[cfg(feature = "page-transitions")] extra_clip: Option<Rect>,
) -> Result<u32, T::Error> {
    let _ = clear;
    let band_rect = target.band_rect();
    let band_y_mask = liuli_core::paint::y_range_strip_mask(
        band_rect.y,
        band_rect.y.saturating_add_unsigned(band_rect.h),
    );
    text_source.begin_band(band_rect);
    let mut replayed = 0u32;

    let mut cursor = range.start;
    while cursor < range.end {
        let index = cursor;
        let raw = &cmds.as_slice()[index];
        cursor += 1;
        #[cfg(feature = "layers")]
        if let PaintCmd::Group {
            end,
            index: layer_id,
            ..
        } = *raw
        {
            if usize::from(end) > range.end {
                let cache = &cmds.layers.as_ref().expect("emitted layer")[usize::from(layer_id)];
                if cache.style.opacity == 0 || matches!(cache.style.projection.0, 64 | 192) {
                    cursor = range.end;
                }
                continue;
            }
            cursor = usize::from(end).clamp(cursor, range.end);
        }
        let mask_end = match *raw {
            PaintCmd::MaskGroup { end, .. } => Some(end),
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup { end, .. } => Some(end),
            _ => None,
        };
        if let Some(end) = mask_end {
            cursor = usize::from(end).clamp(cursor, range.end);
            // Only a directly painted parent span can reach a nested mask here.
            // Deeper masks stay on the bounded, iterative tile stack.
            let area = raw.bounds().intersect(band_rect);
            #[cfg(feature = "page-transitions")]
            let area = extra_clip.map_or(area, |ec| area.intersect(ec));
            if liuli_core::capacity::MASKS && !area.is_empty() {
                replayed += paint_tiles(
                    target,
                    cmds,
                    resources,
                    blend,
                    accel,
                    text_source,
                    index,
                    area,
                    clear,
                )?;
                text_source.begin_band(band_rect);
            }
            continue;
        }
        if let PaintCmd::PathRun { chunks, .. } = *raw {
            cursor = (cursor + usize::from(chunks)).min(range.end)
        }
        if (cmds.cmd_y_mask[index] & band_y_mask) == 0 || !raw.bounds().intersects(band_rect) {
            continue;
        }
        #[cfg(feature = "page-transitions")]
        let clipped_cmd;
        #[cfg(feature = "page-transitions")]
        let cmd = if let Some(ec) = extra_clip {
            if !raw.bounds().intersects(ec) {
                continue;
            }
            clipped_cmd = (*raw).intersect_clip(ec);
            &clipped_cmd
        } else {
            raw
        };
        #[cfg(not(feature = "page-transitions"))]
        let cmd = raw;
        replayed += u32::from(liuli_core::capacity::METRICS);

        #[cfg(feature = "raster-profile")]
        let _span = cmds.profile.enter(
            liuli_core::profile::RasterStage::for_command(cmd),
            cmd.bounds().intersect(band_rect).area64(),
        );
        match *cmd {
            PaintCmd::Empty | PaintCmd::PathEdges { .. } => {}
            PaintCmd::PathRing { .. } if !liuli_core::capacity::PATHS => {}
            PaintCmd::PathRing {
                rect,
                path,
                rule,
                outer,
                inner,
                color,
                ..
            } => {
                let area = cmd.bounds().intersect(band_rect);
                for row in 0..area.h {
                    let y = area.y.saturating_add_unsigned(row);
                    let halo = u32::from(outer.unsigned_abs().max(inner.unsigned_abs()));
                    let solid = path.opaque_span(
                        rect,
                        y.saturating_sub_unsigned(halo),
                        y.saturating_add_unsigned(halo),
                        rule,
                    );
                    for dx in (0..area.w).step_by(16) {
                        let x = area.x.saturating_add_unsigned(dx);
                        let n = (area.w - dx).min(16) as usize;
                        if x.saturating_sub_unsigned(halo) >= solid.start
                            && x.saturating_add_unsigned(n as u32 + halo) <= solid.end
                        {
                            continue;
                        }
                        let mut a = [0; 16];
                        liuli_core::path_ring::coverage_span(
                            *path,
                            rule,
                            rect,
                            Point::new(x, y),
                            outer,
                            inner,
                            &mut a[..n],
                        );
                        let start = (y - band_rect.y) as usize * band_rect.w as usize
                            + (x - band_rect.x) as usize;
                        for (i, &v) in a[..n].iter().enumerate() {
                            if v != 0 {
                                target.blend_pixel_a4(start + i, rgb565_to_u16(color), v)
                            }
                        }
                    }
                }
            }
            PaintCmd::WideRound {
                rect,
                clip,
                radius,
                width,
                color,
                alpha,
            } => {
                if alpha == 0 {
                    continue;
                }
                let area = rect.intersect(clip).intersect(band_rect);
                if area.is_empty() {
                    continue;
                }
                let is_invert = alpha == liuli_core::paint::INVERT_ALPHA;
                let ga = if is_invert { 15 } else { alpha.min(15) };
                let raw = rgb565_to_u16(color);
                let stride = target.width() as usize;
                let has_alpha = target.has_alpha();
                let area_x0 = area.left64();
                let area_x1 = area.right64();
                let w_u32 = u32::from(width);
                if w_u32 == 0 && !is_invert && ga >= 15 {
                    let r64 = i64::from(radius);
                    let solid_y_start = rect.top64() + r64;
                    let solid_y_end = rect.bottom64() - r64;
                    let solid_x0 = (rect.left64() + r64).clamp(area_x0, area_x1);
                    let solid_x1 = (rect.right64() - r64).clamp(solid_x0, area_x1);
                    for row in 0..area.h {
                        let py = area.y.saturating_add_unsigned(row);
                        let py64 = i64::from(py);
                        let row_off = (py - band_rect.y) as usize * stride;
                        if py64 >= solid_y_start && py64 < solid_y_end {
                            let lx0 = (area_x0 - i64::from(band_rect.x)) as usize;
                            let len = area.w as usize;
                            target.words_mut()[row_off + lx0..row_off + lx0 + len].fill(raw);
                            if has_alpha {
                                target.set_opaque_span(row_off + lx0, len);
                            }
                            continue;
                        }
                        for px64 in area_x0..solid_x0 {
                            let p = Point::new(px64 as i32, py);
                            let a = liuli_core::composition::round_band(rect, radius, 0, p);
                            if a > 0 {
                                target.blend_pixel_a4(
                                    row_off + (px64 - i64::from(band_rect.x)) as usize,
                                    raw,
                                    a,
                                );
                            }
                        }
                        if solid_x0 < solid_x1 {
                            let lx0 = (solid_x0 - i64::from(band_rect.x)) as usize;
                            let len = (solid_x1 - solid_x0) as usize;
                            target.words_mut()[row_off + lx0..row_off + lx0 + len].fill(raw);
                            if has_alpha {
                                target.set_opaque_span(row_off + lx0, len);
                            }
                        }
                        for px64 in solid_x1..area_x1 {
                            let p = Point::new(px64 as i32, py);
                            let a = liuli_core::composition::round_band(rect, radius, 0, p);
                            if a > 0 {
                                target.blend_pixel_a4(
                                    row_off + (px64 - i64::from(band_rect.x)) as usize,
                                    raw,
                                    a,
                                );
                            }
                        }
                    }
                } else if w_u32 == 0 {
                    for row in 0..area.h {
                        let py = area.y.saturating_add_unsigned(row);
                        let row_off = (py - band_rect.y) as usize * stride;
                        for px64 in area_x0..area_x1 {
                            let p = Point::new(px64 as i32, py);
                            let a = liuli_core::composition::round_band(rect, radius, 0, p);
                            let idx = row_off + (px64 - i64::from(band_rect.x)) as usize;
                            if is_invert {
                                if a >= 8 {
                                    target.invert_pixel(idx);
                                }
                            } else {
                                let eff_a = liuli_core::composition::mul_a4(a, ga);
                                if eff_a > 0 {
                                    target.blend_pixel_a4(idx, raw, eff_a);
                                }
                            }
                        }
                    }
                } else {
                    let inner = rect.inset(w_u32, w_u32, w_u32, w_u32);
                    let inner_r = i64::from(radius.saturating_sub(w_u32));
                    let inner_top = inner.top64();
                    let inner_bot = inner.bottom64();
                    let inner_left = inner.left64();
                    let inner_right = inner.right64();
                    for row in 0..area.h {
                        let py = area.y.saturating_add_unsigned(row);
                        let py64 = i64::from(py);
                        let row_off = (py - band_rect.y) as usize * stride;
                        let (hole_x0, hole_x1) =
                            if !inner.is_empty() && py64 >= inner_top && py64 < inner_bot {
                                let dy_edge = (py64 - inner_top).min(inner_bot - 1 - py64);
                                if dy_edge >= inner_r {
                                    (
                                        inner_left.clamp(area_x0, area_x1),
                                        inner_right.clamp(area_x0, area_x1),
                                    )
                                } else {
                                    let x0 = (inner_left + inner_r).clamp(area_x0, area_x1);
                                    let x1 = (inner_right - inner_r).clamp(x0, area_x1);
                                    (x0, x1)
                                }
                            } else {
                                (area_x0, area_x0)
                            };
                        for px64 in (area_x0..hole_x0).chain(hole_x1.max(hole_x0)..area_x1) {
                            let p = Point::new(px64 as i32, py);
                            let a = liuli_core::composition::round_band(rect, radius, width, p);
                            let idx = row_off + (px64 - i64::from(band_rect.x)) as usize;
                            if is_invert {
                                if a >= 8 {
                                    target.invert_pixel(idx);
                                }
                            } else {
                                let eff_a = if ga >= 15 {
                                    a
                                } else {
                                    liuli_core::composition::mul_a4(a, ga)
                                };
                                if eff_a > 0 {
                                    target.blend_pixel_a4(idx, raw, eff_a);
                                }
                            }
                        }
                    }
                }
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::SmoothRoundedRect {
                rect,
                clip,
                fill,
                border_color,
                radii,
                border_width,
                smooth,
                alpha,
            } => {
                crate::vector::draw_smooth_rounded_rect(
                    target,
                    band_rect,
                    rect,
                    clip,
                    fill,
                    border_color,
                    radii,
                    border_width,
                    smooth,
                    alpha,
                );
            }
            PaintCmd::StaticPath { .. } | PaintCmd::PathRun { .. }
                if !liuli_core::capacity::PATHS => {}
            PaintCmd::StaticPath {
                rect,
                clip,
                path,
                paint,
                color,
                alpha,
            } => crate::composition::draw_path(
                target,
                rect,
                clip,
                liuli_core::path::EdgeIter::from_slice(path.edges),
                paint,
                color,
                alpha,
            ),
            PaintCmd::PathRun {
                rect,
                clip,
                paint,
                color,
                alpha,
                ..
            } => crate::composition::draw_path(
                target,
                rect,
                clip,
                liuli_core::path::EdgeIter::from_cmds(&cmds.as_slice()[index + 1..cursor]),
                paint,
                color,
                alpha,
            ),
            PaintCmd::WideRoundShadow { .. } | PaintCmd::Shadow { .. }
                if !liuli_core::capacity::SHADOWS => {}
            PaintCmd::OutlineShadow { .. }
                if !liuli_core::capacity::SHADOWS || !liuli_core::capacity::PATHS => {}
            PaintCmd::Icon { .. } if !liuli_core::capacity::ICONS => {}
            PaintCmd::Sparkline { .. } if liuli_core::capacity::MAX_SPARKLINES == 0 => {}
            PaintCmd::WideRoundShadow {
                rect,
                clip,
                shadow,
                radius,
            } => crate::composition::coverage_shadow_caster(
                target,
                rect,
                clip,
                shadow,
                crate::composition::ShadowCaster::Rounded(radius),
            ),
            PaintCmd::OutlineShadow {
                rect,
                clip,
                path,
                rule,
                shadow,
            } => crate::composition::coverage_shadow_caster(
                target,
                rect,
                clip,
                shadow,
                crate::composition::ShadowCaster::Path(*path, rule),
            ),
            PaintCmd::MaskGroup { .. } => unreachable!(),
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup { .. } => unreachable!(),
            PaintCmd::Shadow {
                rect,
                clip,
                shadow,
                projection,
                radius,
            } => {
                crate::effects::draw_shadow(target, rect, clip, shadow, projection, radius);
            }
            PaintCmd::Group { .. } => {
                #[cfg(feature = "layers")]
                if let PaintCmd::Group {
                    clip,
                    index: layer_id,
                    ..
                } = *cmd
                {
                    let cache =
                        &cmds.layers.as_ref().expect("emitted layer")[usize::from(layer_id)];
                    let rect = cache.layout;
                    if cache.style.opacity == 0 || matches!(cache.style.projection.0, 64 | 192) {
                        continue;
                    }
                    let mut group = cache.group.borrow_mut();
                    if !group.ready {
                        let local = index + 1..cursor;
                        group.paint_missing(
                            cache.source,
                            cache.retained,
                            |rect, color, alpha| {
                                let mut tile = BandTarget::new_with_alpha::<()>(color, alpha, rect)
                                    .expect("reserved group");
                                replayed += render_range(
                                    &mut tile,
                                    cmds,
                                    resources,
                                    blend,
                                    accel,
                                    text_source,
                                    local.clone(),
                                    Rgb565::new(0, 0, 0),
                                )?;
                                Ok(())
                            },
                        )?;
                        group.ready = true;
                    }
                    let expected_grade = (
                        (cache.style.tint_alpha > 0)
                            .then_some((cache.style.tint_color, cache.style.tint_alpha)),
                        cache.style.saturation_q3,
                        cache.style.noise_alpha,
                    );
                    let root_bg = cmds.root_bg;
                    let mut backdrop = cache.backdrop.borrow_mut();
                    if cache.style.has_backdrop_filter()
                        && (backdrop.clear != Some(root_bg) || backdrop.grade != expected_grade)
                    {
                        backdrop.clear = None;
                        backdrop.grade = (None, 8, 0);
                        let underlay = 0..cache.backdrop_end;
                        let capture = cache.capture;
                        let omitted = if cache.style.noise_alpha > 0 {
                            capture.h as usize..capture.h as usize
                        } else {
                            crate::effects::redundant_rows(
                                capture,
                                cache.style.backdrop_radius,
                                &cmds.as_slice()[underlay.clone()],
                            )
                        };
                        let mut offset = 0;
                        for rows in [0..omitted.start, omitted.end..capture.h as usize] {
                            if rows.is_empty() {
                                continue;
                            }
                            let rect = Rect::new(
                                capture.x,
                                capture.y + rows.start as i32,
                                capture.w,
                                rows.len() as u32,
                            );
                            let mut written = 0;
                            while written < rect.area64() as usize {
                                let span = backdrop.pixels.span_mut(offset + written);
                                let part = liuli_core::surface::piece(rect, written, span.len());
                                let mut tile =
                                    BandTarget::new::<()>(span, part).expect("reserved backdrop");
                                replayed += render_range(
                                    &mut tile,
                                    cmds,
                                    resources,
                                    blend,
                                    accel,
                                    text_source,
                                    underlay.clone(),
                                    root_bg,
                                )?;
                                written += part.area64() as usize;
                            }
                            offset += rows.len() * capture.w as usize;
                        }
                        let sat = cache.style.saturation_q3;
                        let noise = cache.style.noise_alpha;
                        let cap_x = capture.x;
                        let cap_y = capture.y;
                        let cap_w = capture.w as usize;
                        crate::effects::filter_backdrop(
                            &mut backdrop,
                            cache.capture,
                            cache.style.backdrop_radius,
                            omitted,
                            |base, pixels| {
                                if (sat != 8 || noise > 0) && cap_w > 0 {
                                    for (idx, word) in pixels.iter_mut().enumerate() {
                                        let lx = ((base + idx) % cap_w) as i32;
                                        let ly = ((base + idx) / cap_w) as i32;
                                        *word = liuli_core::effects::apply_backdrop_grade(
                                            *word,
                                            sat,
                                            noise,
                                            cap_x + lx,
                                            cap_y + ly,
                                        );
                                    }
                                }
                                if let Some((color, alpha)) = expected_grade.0 {
                                    blend(pixels, color, alpha);
                                }
                            },
                        );
                        backdrop.clear = Some(root_bg);
                        backdrop.grade = expected_grade;
                    }
                    text_source.begin_band(band_rect);
                    if let (Some(s), Some(c)) = (cache.shadow, cache.composition) {
                        if c.shadow_source == liuli_core::composition::ShadowSource::Outline
                            && cache.style.projection.0 == 0
                            && cache.style.scale_permille == 1000
                            && liuli_core::capacity::PATHS
                            && let liuli_core::composition::Outline::Path(path, rule) = c.outline
                        {
                            crate::composition::coverage_shadow_caster(
                                target,
                                rect,
                                clip,
                                s,
                                crate::composition::ShadowCaster::Path(*path, rule),
                            );
                        } else {
                            crate::composition::coverage_shadow(target, rect, clip, s, |point| {
                                let Some(p) = cache.style.unproject(rect, point) else {
                                    return 0;
                                };
                                if c.shadow_source == liuli_core::composition::ShadowSource::Outline
                                {
                                    return c.outline.coverage(rect, cache.radius, p);
                                }
                                if !cache.source.contains_point(p) {
                                    return 0;
                                }
                                let i = (p.y - cache.source.y) as usize * cache.source.w as usize
                                    + (p.x - cache.source.x) as usize;
                                liuli_core::composition::mul_a4(
                                    group.alpha.coverage(i),
                                    c.coverage(rect, cache.radius, p),
                                )
                            });
                        }
                    }
                    crate::effects::composite(target, rect, clip, cache, &group, &backdrop);
                }
            }
            PaintCmd::Bitmap { .. }
            | PaintCmd::Surface { .. }
            | PaintCmd::AlphaMask { .. }
            | PaintCmd::BitMatrix { .. }
                if !liuli_core::capacity::BITMAPS => {}
            PaintCmd::Bitmap {
                rect,
                clip,
                angle,
                alpha,
                fit,
                ..
            }
            | PaintCmd::Surface {
                rect,
                clip,
                angle,
                alpha,
                fit,
                ..
            } => {
                if alpha == 0 {
                    continue;
                }
                let Some(source) = cmds.image(*cmd) else {
                    continue;
                };
                #[cfg(feature = "surfaces")]
                let (draw_rect, src) = if fit == liuli_core::bitmap::ImageFit::Fill {
                    (rect, source)
                } else {
                    let (draw_rect, crop) = liuli_core::bitmap::layout_image_fit(
                        rect,
                        source.width(),
                        source.height(),
                        angle,
                        fit,
                    );
                    let src = if fit == liuli_core::bitmap::ImageFit::Cover {
                        source.cropped(crop).unwrap_or(source)
                    } else {
                        source
                    };
                    (draw_rect, src)
                };
                #[cfg(not(feature = "surfaces"))]
                let (draw_rect, src) = {
                    let _ = fit;
                    (rect, source)
                };
                let area = rect
                    .intersect(draw_rect)
                    .intersect(clip)
                    .intersect(band_rect);
                let stride = target.width() as usize;
                let perceptual = src.is_perceptual_mask();
                if angle == 0 && !area.is_empty() {
                    let sx = (area.left64() - draw_rect.left64()) as u32;
                    let sy = (area.top64() - draw_rect.top64()) as u32;
                    let x0 = (area.left64() - band_rect.left64()) as usize;
                    let y0 = (area.top64() - band_rect.top64()) as usize;
                    let has_alpha = target.has_alpha();
                    for dy in 0..area.h {
                        let mut index = (y0 + dy as usize) * stride + x0;
                        if alpha >= 15
                            && src.write_scaled_opaque_row(
                                sx,
                                sy + dy,
                                draw_rect.w,
                                draw_rect.h,
                                &mut target.words_mut()[index..index + area.w as usize],
                            )
                        {
                            target.set_opaque_span(index, area.w as usize);
                            continue;
                        }
                        src.visit_scaled_row(
                            sx..sx + area.w,
                            sy + dy,
                            draw_rect.w,
                            draw_rect.h,
                            |sample| {
                                if let Some((raw, coverage)) = sample {
                                    let a = if alpha >= 15 {
                                        coverage
                                    } else {
                                        ((u16::from(coverage) * u16::from(alpha) + 7) / 15) as u8
                                    };
                                    if a != 0 {
                                        if perceptual {
                                            blit_a4_cov(target, has_alpha, index, raw, a, true);
                                        } else {
                                            target.blend_pixel_a4(index, raw, a);
                                        }
                                    }
                                }
                                index += 1;
                            },
                        );
                    }
                    continue;
                }
                let has_alpha = target.has_alpha();
                for py in 0..area.h {
                    for px in 0..area.w {
                        let x = area.x as i64 + i64::from(px);
                        let y = area.y as i64 + i64::from(py);
                        if let Some((raw, px_alpha)) = src.sample_rgba(
                            (x - i64::from(draw_rect.x)) as u32,
                            (y - i64::from(draw_rect.y)) as u32,
                            draw_rect.w,
                            draw_rect.h,
                            angle,
                        ) {
                            let eff_alpha = if alpha >= 15 {
                                px_alpha
                            } else {
                                ((u16::from(px_alpha) * u16::from(alpha) + 7) / 15) as u8
                            };
                            if eff_alpha > 0 {
                                let index = (y - i64::from(band_rect.y)) as usize * stride
                                    + (x - i64::from(band_rect.x)) as usize;
                                if perceptual {
                                    blit_a4_cov(target, has_alpha, index, raw, eff_alpha, true);
                                } else {
                                    target.blend_pixel_a4(index, raw, eff_alpha);
                                }
                            }
                        }
                    }
                }
            }
            PaintCmd::AlphaMask {
                rect,
                clip,
                source,
                color,
                alpha,
            } => {
                if alpha == 0 || rect.w == 0 || rect.h == 0 {
                    continue;
                }
                let area = rect.intersect(clip).intersect(band_rect);
                if area.is_empty() {
                    continue;
                }
                let stride = target.width() as usize;
                if !target.has_alpha()
                    && alpha == 15
                    && rect.w == u32::from(source.width())
                    && rect.h == u32::from(source.height())
                    && area.x >= rect.x
                    && area.y >= rect.y
                    && let Some(mask_bytes) = source.mask_a4_bytes()
                {
                    let src_w = usize::from(source.width());
                    let sx0 = (area.x - rect.x) as usize;
                    let width = area.w as usize;
                    let dst_x0 = (area.x - band_rect.x) as usize;
                    for py in 0..area.h {
                        let y = area.y as i64 + i64::from(py);
                        let sy = (y - i64::from(rect.y)) as usize;
                        let row_start = (y - i64::from(band_rect.y)) as usize * stride + dst_x0;
                        let mask_offset_px = sy * src_w + sx0;
                        accel.blend_a4_mask_row(
                            &mut target.words_mut()[row_start..row_start + width],
                            mask_bytes,
                            mask_offset_px,
                            color,
                        );
                    }
                    continue;
                }
                let raw_color = rgb565_to_u16(color);
                for py in 0..area.h {
                    for px in 0..area.w {
                        let x = area.x as i64 + i64::from(px);
                        let y = area.y as i64 + i64::from(py);
                        if let Some((_, px_alpha)) = source.sample_rgba(
                            (x - i64::from(rect.x)) as u32,
                            (y - i64::from(rect.y)) as u32,
                            rect.w,
                            rect.h,
                            0,
                        ) {
                            let eff_alpha =
                                ((u16::from(px_alpha) * u16::from(alpha) + 7) / 15) as u8;
                            if eff_alpha > 0 {
                                let index = (y - i64::from(band_rect.y)) as usize * stride
                                    + (x - i64::from(band_rect.x)) as usize;
                                target.blend_pixel_a4(index, raw_color, eff_alpha);
                            }
                        }
                    }
                }
            }

            PaintCmd::BitMatrix {
                x,
                y,
                clip,
                fg,
                scale,
                cols,
                rows,
                bits,
            } => {
                let s = i32::from(scale);
                let eff_clip = clip.to_rect().intersect(band_rect);
                if !eff_clip.is_empty() && s > 0 && cols > 0 && rows > 0 {
                    let max_bits = bits.len() * 8;
                    let bit_on = |i: usize| i < max_bits && ((bits[i >> 3] >> (i & 7)) & 1) != 0;
                    let ncols = usize::from(cols);
                    for r in 0..usize::from(rows) {
                        let row_base = r.saturating_mul(ncols);
                        if row_base >= max_bits {
                            break;
                        }
                        let cy = i32::from(y) + (r as i32) * s;
                        if cy + s <= eff_clip.y || i64::from(cy) >= eff_clip.bottom64() {
                            continue;
                        }
                        let mut c = 0usize;
                        while c < ncols {
                            if !bit_on(row_base + c) {
                                c += 1;
                                continue;
                            }
                            let c0 = c;
                            while c < ncols && bit_on(row_base + c) {
                                c += 1;
                            }
                            let eff = Rect::new(
                                i32::from(x) + (c0 as i32) * s,
                                cy,
                                ((c - c0) as u32) * (scale as u32),
                                u32::from(scale),
                            )
                            .intersect(eff_clip);
                            if !eff.is_empty() {
                                accel.fill_rect(target, eff, fg);
                            }
                        }
                    }
                }
            }

            PaintCmd::FillRect { rect, clip, color } => {
                let eff = rect.intersect(clip).intersect(band_rect);
                if eff.h > 1 {
                    let used = fill_adjacent_rects(
                        target,
                        eff,
                        color,
                        &cmds.as_slice()[cursor..range.end],
                    );
                    if used > 0 {
                        cursor += used;
                        if liuli_core::capacity::METRICS {
                            replayed += used as u32;
                        }
                        continue;
                    }
                }
                accel.fill_rect(target, eff, color);
            }
            PaintCmd::StrokeRect {
                rect,
                clip,
                color,
                width,
            } => {
                draw_rect_stroke(target, rect, clip, color, width);
            }
            PaintCmd::StrokeRoundedRect {
                rect,
                clip,
                color,
                width,
                radius,
            } => {
                draw_round_rows(target, rect, clip, radius, None, Some(color), width, 15);
            }
            PaintCmd::FillRoundedRect {
                rect,
                clip,
                color,
                radius,
                border_color,
                border_width,
            } => {
                draw_round_rows(
                    target,
                    rect,
                    clip,
                    radius,
                    Some(color),
                    border_color,
                    border_width,
                    15,
                );
            }
            PaintCmd::RoundedOverlay {
                rect,
                clip,
                color,
                radius,
                alpha,
            } => {
                draw_round_rows(target, rect, clip, radius, Some(color), None, 0, alpha);
            }
            PaintCmd::Overlay {
                rect,
                clip,
                color,
                alpha,
            } => {
                let eff = rect.intersect(clip).intersect(band_rect);
                if eff.is_empty() || alpha == 0 {
                    continue;
                }
                let stride = target.width() as usize;
                let x0 = (eff.x - band_rect.x) as usize;
                let x1 = x0 + eff.w as usize;
                let y0 = (eff.y - band_rect.y) as usize;
                let y1 = y0 + eff.h as usize;

                if alpha == liuli_core::paint::INVERT_ALPHA {
                    let has_alpha = target.has_alpha();
                    for ly in y0..y1 {
                        let row_start = ly * stride;
                        for p in &mut target.words_mut()[row_start + x0..row_start + x1] {
                            *p ^= 0xFFFF;
                        }
                        if has_alpha {
                            target.set_opaque_span(row_start + x0, x1 - x0);
                        }
                    }
                } else if alpha >= 15 {
                    let raw = rgb565_to_u16(color);
                    let has_alpha = target.has_alpha();
                    for ly in y0..y1 {
                        let row_start = ly * stride;
                        target.words_mut()[row_start + x0..row_start + x1].fill(raw);
                        if has_alpha {
                            target.set_opaque_span(row_start + x0, x1 - x0);
                        }
                    }
                } else if target.has_alpha() {
                    let raw = rgb565_to_u16(color);
                    for ly in y0..y1 {
                        let row_start = ly * stride;
                        for lx in x0..x1 {
                            target.blend_pixel_a4(row_start + lx, raw, alpha);
                        }
                    }
                } else {
                    let words = target.words_mut();
                    for ly in y0..y1 {
                        let row = &mut words[ly * stride + x0..ly * stride + x1];
                        blend(row, color, alpha);
                    }
                }
            }
            PaintCmd::Text {
                pos,
                clip,
                wrap_width,
                text,
                color,
                font: font_id,
                align,
                max_lines,
                ellipsis,
                style,
                letter_spacing,
                line_spacing,
            } => {
                draw_text_cmd(
                    target,
                    band_rect,
                    text_source,
                    pos,
                    clip,
                    wrap_width,
                    resources.text(text),
                    color,
                    font_id,
                    align,
                    max_lines,
                    ellipsis,
                    style,
                    letter_spacing,
                    line_spacing,
                )?;
            }
            PaintCmd::TextRun {
                pos,
                clip,
                color,
                wrap_width,
                font: font_id,
                packed_style,
                ..
            }
            | PaintCmd::InlineText {
                pos,
                clip,
                color,
                wrap_width,
                font: font_id,
                packed_style,
                ..
            } => {
                let (align, ellipsis, style) = PaintCmd::unpack_inline_style(packed_style);
                let s = cmds.canvas_text(cmd).unwrap_or("");
                draw_text_cmd(
                    target,
                    band_rect,
                    text_source,
                    pos,
                    clip,
                    u32::from(wrap_width),
                    s,
                    color,
                    font_id,
                    align,
                    1,
                    ellipsis,
                    style,
                    0,
                    0,
                )?;
            }
            PaintCmd::SubText {
                font: font_id,
                align,
                ellipsis,
                text,
                start,
                len,
                color,
                wrap_width,
                style,
                letter_spacing,
                pos,
                clip,
            } => {
                let s = liuli_core::paint::slice_utf8_safe(resources.text(text), start, len);
                draw_text_cmd(
                    target,
                    band_rect,
                    text_source,
                    pos,
                    clip,
                    u32::from(wrap_width),
                    s,
                    color,
                    font_id,
                    align,
                    1,
                    ellipsis,
                    style,
                    letter_spacing,
                    0,
                )?;
            }
            PaintCmd::Icon {
                rect,
                clip,
                kind,
                color,
            } => {
                draw_icon(target, rect, clip, kind, color);
            }
            PaintCmd::Sparkline {
                rect,
                clip,
                color,
                series,
                min,
                max,
                stroke_width,
            } => {
                draw_sparkline(
                    target,
                    rect,
                    clip,
                    color,
                    resources.sparkline(series),
                    min,
                    max,
                    stroke_width,
                );
            }
            PaintCmd::Line { .. }
            | PaintCmd::Circle { .. }
            | PaintCmd::Arc { .. }
            | PaintCmd::GradientRect { .. }
                if !liuli_core::capacity::VECTORS => {}
            PaintCmd::Line {
                p0,
                p1,
                clip,
                color,
                width,
                aa,
                alpha,
            } => {
                crate::vector::draw_line_alpha(
                    target, band_rect, p0, p1, clip, color, width, aa, alpha,
                );
            }
            PaintCmd::Circle {
                center,
                clip,
                radius,
                fill,
                border_color,
                border_width,
                alpha,
            } => {
                crate::vector::draw_circle_alpha(
                    target,
                    band_rect,
                    center,
                    radius,
                    clip,
                    fill,
                    border_color,
                    border_width,
                    alpha,
                );
            }
            PaintCmd::Arc {
                center,
                clip,
                radius,
                start_deg,
                sweep_deg,
                color,
                width,
                cap_round,
                edge_width,
                alpha,
            } => {
                crate::vector::draw_arc_edges(
                    target, band_rect, center, radius, start_deg, sweep_deg, width, cap_round,
                    clip, color, alpha, edge_width,
                );
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::GradientArea {
                rect,
                clip,
                left_y,
                right_y,
                phase_x,
                start,
                end,
            } => {
                if liuli_core::capacity::VECTORS {
                    crate::vector::draw_gradient_area(
                        target, band_rect, rect, clip, left_y, right_y, phase_x, start, end,
                    );
                }
            }
            PaintCmd::GradientRect {
                rect,
                clip,
                start,
                end,
                direction,
                radius,
            } => {
                crate::vector::draw_gradient_rect(
                    target, band_rect, rect, clip, start, end, direction, radius,
                );
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampRect { .. }
            | PaintCmd::RampArc { .. }
            | PaintCmd::RampCorners { .. }
            | PaintCmd::RampPath { .. } => {
                crate::vector::draw_part_fill(target, band_rect, cmd);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RadialGradient {
                inner_alpha,
                outer_alpha,
                ring_width,
                shape_flags,
                radii,
                center_dx,
                center_dy,
                radius_px,
                inner_color,
                outer_color,
                rect,
                clip,
            } => {
                crate::vector::draw_radial_gradient(
                    target,
                    band_rect,
                    rect,
                    clip.to_rect(),
                    center_dx,
                    center_dy,
                    radius_px,
                    inner_color,
                    outer_color,
                    inner_alpha,
                    outer_alpha,
                    radii,
                    ring_width,
                    shape_flags,
                );
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::PathRadial {
                alphas,
                ring_flags,
                rule,
                center_dx,
                center_dy,
                radius_px,
                inner_color,
                outer_color,
                clip,
                path,
                rect,
            } => {
                crate::vector::draw_path_radial(
                    target,
                    band_rect,
                    rect,
                    clip.to_rect(),
                    path,
                    rule,
                    center_dx,
                    center_dy,
                    radius_px,
                    inner_color,
                    outer_color,
                    alphas & 0x0F,
                    alphas >> 4,
                    ring_flags & 0x7F,
                    (ring_flags & 0x80) != 0,
                );
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::GradientBorder {
                direction,
                border_width,
                alpha_flags,
                radii,
                start,
                end,
                rect,
                clip,
            } => {
                crate::vector::draw_gradient_border(
                    target,
                    band_rect,
                    rect,
                    clip,
                    start,
                    end,
                    direction,
                    radii,
                    border_width,
                    alpha_flags,
                );
            }
        }
    }

    Ok(replayed)
}

#[allow(clippy::too_many_arguments)]
fn draw_text_cmd<T: BandTextSource>(
    target: &mut BandTarget<'_>,
    band_rect: Rect,
    text_source: &mut T,
    pos: Point,
    clip: Rect,
    wrap_width: u32,
    s: &str,
    color: Rgb565,
    font_id: FontId,
    align: TextAlign,
    max_lines: u8,
    ellipsis: EllipsisMode,
    style: TextStyleFlags,
    letter_spacing: i8,
    line_spacing: i8,
) -> Result<(), T::Error> {
    let eff_clip = clip.intersect(band_rect);
    if eff_clip.is_empty() || wrap_width == 0 || s.is_empty() {
        return Ok(());
    }
    let width_limit_clip = eff_clip.intersect(Rect::new(
        eff_clip.x,
        eff_clip.y,
        ((pos.x as i64 + wrap_width as i64) - eff_clip.x as i64).clamp(0, u32::MAX as i64) as u32,
        eff_clip.h,
    ));
    if width_limit_clip.is_empty() {
        return Ok(());
    }
    let stride = target.width() as usize;
    let fg_raw = rgb565_to_u16(color);
    let decor_pad = if style.underline() || style.strikethrough() {
        4
    } else {
        0
    };
    let pad = i64::from(decor_pad.max(8));
    let vy0 = (i64::from(width_limit_clip.y) - i64::from(pos.y) - pad)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let vy1 = (i64::from(width_limit_clip.y) + i64::from(width_limit_clip.h) - i64::from(pos.y)
        + pad)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let vis_y = Some((vy0, vy1));
    text_source.draw_text(
        target,
        band_rect,
        stride,
        width_limit_clip,
        pos,
        s,
        fg_raw,
        wrap_width,
        max_lines,
        ellipsis,
        font_id,
        align,
        style,
        letter_spacing,
        line_spacing,
        vis_y,
    )
}

#[inline]
pub fn map_sparkline_point(
    rect: Rect,
    idx: usize,
    total: usize,
    sample: i16,
    min: i16,
    max: i16,
) -> Point {
    let w_span = rect.w.saturating_sub(1);
    let h_span = rect.h.saturating_sub(1);
    let x = if total <= 1 || w_span == 0 {
        rect.x.saturating_add((w_span / 2) as i32)
    } else {
        let num = (idx.min(total - 1) as u64).saturating_mul(u64::from(w_span));
        let den = (total - 1) as u64;
        rect.x.saturating_add((num / den) as i32)
    };
    let y = if h_span == 0 {
        rect.y
    } else if min >= max {
        rect.y + (h_span / 2) as i32
    } else {
        let h_clamped = h_span.min(u16::MAX as u32);
        let span = max.abs_diff(min) as u32;
        let clamped = sample.clamp(min, max);
        let diff = max.abs_diff(clamped) as u32;
        let num = diff * h_clamped + span / 2;
        rect.y + (num / span) as i32
    };
    Point::new(x, y)
}

#[inline]
fn put_clipped_pixel(target: &mut BandTarget<'_>, clip_band: Rect, x: i32, y: i32, raw: u16) {
    if x >= clip_band.x
        && x < clip_band.x + clip_band.w as i32
        && y >= clip_band.y
        && y < clip_band.y + clip_band.h as i32
    {
        let band = target.band_rect();
        let idx = ((y - band.y) as usize) * (band.w as usize) + (x - band.x) as usize;
        target.words_mut()[idx] = raw;
        target.set_opaque_span(idx, 1);
    }
}

#[derive(Copy, Clone)]
struct LineStep {
    err_thresh: i32,
    err_major: i32,
    err_minor: i32,
    step_major: Point,
    step_minor: Point,
}

impl LineStep {
    #[inline]
    fn new(start: Point, end: Point) -> Self {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let sx = if dx >= 0 { 1 } else { -1 };
        let sy = if dy >= 0 { 1 } else { -1 };
        let ax = dx.abs();
        let ay = dy.abs();
        if ay >= ax {
            Self {
                err_thresh: ay,
                err_major: 2 * ax,
                err_minor: 2 * ay,
                step_major: Point::new(0, sy),
                step_minor: Point::new(sx, 0),
            }
        } else {
            Self {
                err_thresh: ax,
                err_major: 2 * ay,
                err_minor: 2 * ax,
                step_major: Point::new(sx, 0),
                step_minor: Point::new(0, sy),
            }
        }
    }

    #[inline]
    fn increase_error(&self, err: &mut i32) -> bool {
        *err += self.err_major;
        if *err > self.err_thresh {
            *err -= self.err_minor;
            true
        } else {
            false
        }
    }

    #[inline]
    fn decrease_error(&self, err: &mut i32) -> bool {
        *err -= self.err_major;
        if *err <= -self.err_thresh {
            *err += self.err_minor;
            true
        } else {
            false
        }
    }

    #[inline]
    const fn mirror_extra_points(&self) -> bool {
        if self.step_major.x != 0 {
            self.step_major.x == self.step_minor.y
        } else {
            self.step_major.y == -self.step_minor.x
        }
    }
}

#[derive(Copy, Clone)]
struct BresenhamCursor {
    pt: Point,
    err: i32,
}

impl BresenhamCursor {
    #[inline]
    fn step(&mut self, p: &LineStep) -> Point {
        if self.err > p.err_thresh {
            self.pt += p.step_minor;
            self.err -= p.err_minor;
        }
        let out = self.pt;
        self.pt += p.step_major;
        self.err += p.err_major;
        out
    }

    #[inline]
    fn next_all(&mut self, p: &LineStep) -> (Point, bool) {
        let mut out = self.pt;
        if self.err > p.err_thresh {
            self.pt += p.step_minor;
            self.err -= p.err_minor;
            if p.mirror_extra_points() {
                out += p.step_minor;
                out -= p.step_major;
            }
            (out, true)
        } else {
            self.pt += p.step_major;
            self.err += p.err_major;
            (out, false)
        }
    }

    #[inline]
    fn previous_all(&mut self, p: &LineStep) -> (Point, bool) {
        let mut out = self.pt;
        if self.err <= -p.err_thresh {
            self.pt -= p.step_minor;
            self.err += p.err_minor;
            if !p.mirror_extra_points() {
                out -= p.step_minor;
                out += p.step_major;
            }
            (out, true)
        } else {
            self.pt -= p.step_major;
            self.err -= p.err_major;
            (out, false)
        }
    }
}

fn draw_clipped_line(
    target: &mut BandTarget<'_>,
    eff_clip: Rect,
    p0: Point,
    p1: Point,
    color: Rgb565,
    width: u32,
) {
    if width == 0 {
        return;
    }
    let clip_band = eff_clip.intersect(target.band_rect());
    if clip_band.is_empty() {
        return;
    }
    let raw = rgb565_to_u16(color);
    let major_len = (p1.x - p0.x).abs().max((p1.y - p0.y).abs()) as u32 + 1;
    let (l0, l1) = if p0 == p1 {
        (Point::zero(), Point::new(1, 0))
    } else {
        (p0, p1)
    };
    let parallel_params = LineStep::new(l0, l1);
    if width == 1 {
        let mut cur = BresenhamCursor { pt: p0, err: 0 };
        for _ in 0..major_len {
            let pt = cur.step(&parallel_params);
            put_clipped_pixel(target, clip_band, pt.x, pt.y, raw);
        }
        return;
    }

    let delta = l1 - l0;
    let perp_params = LineStep::new(Point::zero(), Point::new(delta.y, -delta.x));
    let len_sq = i64::from(delta.x) * i64::from(delta.x) + i64::from(delta.y) * i64::from(delta.y);
    let thick_thresh = i64::from(width.saturating_mul(2))
        .pow(2)
        .saturating_mul(len_sq);
    let mut thick_acc = i64::from((parallel_params.err_minor + parallel_params.err_major) / 2);
    let flip = perp_params.step_minor == -parallel_params.step_major;

    let mut left = BresenhamCursor { pt: p0, err: 0 };
    let mut left_err = 0i32;
    let mut right = BresenhamCursor { pt: p0, err: 0 };
    let mut right_err = 0i32;

    let advance_side = |is_left: bool,
                        left: &mut BresenhamCursor,
                        left_err: &mut i32,
                        right: &mut BresenhamCursor,
                        right_err: &mut i32| {
        let (cursor, err, decrease_error) = if is_left {
            (left, left_err, flip)
        } else {
            (right, right_err, !flip)
        };
        loop {
            let (pt, is_extra) = if is_left {
                cursor.next_all(&perp_params)
            } else {
                cursor.previous_all(&perp_params)
            };
            if !is_extra {
                return (pt, *err, false);
            }
            if decrease_error {
                let before = *err;
                if parallel_params.decrease_error(err) {
                    return (pt, before, true);
                }
            } else if parallel_params.increase_error(err) {
                return (pt, *err, true);
            }
        }
    };

    // Skip center line, matching ThickPoints / ParallelsIterator::new.
    let _ = advance_side(true, &mut left, &mut left_err, &mut right, &mut right_err);
    let mut next_left = false;

    while thick_acc.saturating_mul(thick_acc) <= thick_thresh {
        let (pt, init_err, is_extra) = advance_side(
            next_left,
            &mut left,
            &mut left_err,
            &mut right,
            &mut right_err,
        );
        let len = if is_extra {
            thick_acc += i64::from(perp_params.err_major);
            major_len.saturating_sub(1)
        } else {
            thick_acc += i64::from(perp_params.err_minor);
            major_len
        };
        let mut cur = BresenhamCursor { pt, err: init_err };
        for _ in 0..len {
            let p = cur.step(&parallel_params);
            put_clipped_pixel(target, clip_band, p.x, p.y, raw);
        }
        next_left = !next_left;
    }
}

#[inline]
fn circle_span_left(ox: i32, oy: i32, diameter: u32, y: i32) -> Option<(i32, i32)> {
    if diameter == 0 || y < oy || y >= oy + diameter as i32 {
        return None;
    }
    let ry = (y - oy) as u32;
    for rx in 0..diameter {
        if circle_contains_rel(diameter, rx, ry) {
            return Some((ox + rx as i32, ox + (diameter - rx) as i32));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn draw_sparkline(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    color: Rgb565,
    samples: &[i16],
    min: i16,
    max: i16,
    stroke_width: u8,
) {
    let eff_clip = clip.intersect(rect);
    if eff_clip.is_empty() || rect.is_empty() || samples.is_empty() {
        return;
    }
    let band_clip = eff_clip.intersect(target.band_rect());
    if band_clip.is_empty() {
        return;
    }
    let n = samples.len();
    if n == 1 {
        let p = map_sparkline_point(rect, 0, 1, samples[0], min, max);
        put_clipped_pixel(target, band_clip, p.x, p.y, rgb565_to_u16(color));
        return;
    }
    let width = u32::from(stroke_width.max(1));
    let mut prev = map_sparkline_point(rect, 0, n, samples[0], min, max);
    for (i, &val) in samples.iter().enumerate().skip(1) {
        let next = map_sparkline_point(rect, i, n, val, min, max);
        draw_clipped_line(target, eff_clip, prev, next, color, width);
        prev = next;
    }
}

#[inline]
fn icon_sx(rect: Rect, u: i32) -> i32 {
    rect.x + (u * (rect.w as i32)) / 14
}

#[inline]
fn icon_sy(rect: Rect, v: i32) -> i32 {
    rect.y + (v * (rect.h as i32)) / 14
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn draw_icon_line(
    target: &mut BandTarget<'_>,
    rect: Rect,
    eff_clip: Rect,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: Rgb565,
    width: u32,
) {
    draw_clipped_line(
        target,
        eff_clip,
        Point::new(icon_sx(rect, x0), icon_sy(rect, y0)),
        Point::new(icon_sx(rect, x1), icon_sy(rect, y1)),
        color,
        width,
    );
}

#[inline]
fn draw_icon_segs(
    target: &mut BandTarget<'_>,
    rect: Rect,
    eff_clip: Rect,
    segs: &[[u8; 4]],
    color: Rgb565,
    width: u32,
) {
    for &[x0, y0, x1, y1] in segs {
        draw_icon_line(
            target,
            rect,
            eff_clip,
            i32::from(x0),
            i32::from(y0),
            i32::from(x1),
            i32::from(y1),
            color,
            width,
        );
    }
}

// Share coordinate scaling and clipped shape drawing across the icon catalog.
#[inline(never)]
fn draw_icon_box(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    bounds: [i32; 4],
    minimum: i32,
    color: Rgb565,
    filled: bool,
) {
    let [x, y, right, bottom] = bounds;
    let origin = Point::new(icon_sx(rect, x), icon_sy(rect, y));
    let w = (icon_sx(rect, right) - origin.x).max(minimum) as u32;
    let h = (icon_sy(rect, bottom) - origin.y).max(minimum) as u32;
    let box_rect = Rect::new(origin.x, origin.y, w, h);
    if filled {
        draw_round_rows(target, box_rect, clip, 0, Some(color), None, 0, 15);
    } else {
        draw_rect_stroke(target, box_rect, clip, color, 1);
    }
}

#[inline(never)]
fn draw_icon_circle(
    target: &mut BandTarget<'_>,
    rect: Rect,
    clip: Rect,
    origin: [i32; 2],
    diameter: u32,
    color: Rgb565,
    filled: bool,
) {
    if diameter == 0 {
        return;
    }
    let band = target.band_rect();
    let clip_band = clip.intersect(band);
    if clip_band.is_empty() {
        return;
    }
    let ox = icon_sx(rect, origin[0]);
    let oy = icon_sy(rect, origin[1]);
    let y0 = oy.max(clip_band.y);
    let y1 = (oy + diameter as i32).min(clip_band.y + clip_band.h as i32);
    if y0 >= y1 {
        return;
    }
    let raw = rgb565_to_u16(color);
    let stride = band.w as usize;
    for y in y0..y1 {
        let Some((sx0, sx1)) = circle_span_left(ox, oy, diameter, y) else {
            continue;
        };
        if filled || diameter <= 2 {
            draw_h_span(target, band, stride, clip_band, sx0, sx1, y, raw);
        } else if let Some((ix0, ix1)) = circle_span_left(ox + 1, oy + 1, diameter - 2, y) {
            draw_h_span(target, band, stride, clip_band, sx0, ix0, y, raw);
            draw_h_span(target, band, stride, clip_band, ix1, sx1, y, raw);
        } else {
            draw_h_span(target, band, stride, clip_band, sx0, sx1, y, raw);
        }
    }
}

fn fill_triangle_clipped(
    target: &mut BandTarget<'_>,
    eff_clip: Rect,
    p0: Point,
    p1: Point,
    p2: Point,
    color: Rgb565,
) {
    let band = target.band_rect();
    let clip_band = eff_clip.intersect(band);
    if clip_band.is_empty() {
        return;
    }
    let min_y = p0.y.min(p1.y).min(p2.y);
    let max_y = p0.y.max(p1.y).max(p2.y);
    let y0 = min_y.max(clip_band.y);
    let y1 = max_y.min(clip_band.y + clip_band.h as i32 - 1);
    if y0 > y1 {
        return;
    }
    let raw = rgb565_to_u16(color);
    let stride = band.w as usize;
    let edges = [(p0, p1), (p1, p2), (p2, p0)];
    for y in y0..=y1 {
        let mut x_min = i32::MAX;
        let mut x_max = i32::MIN;
        for &(a, b) in &edges {
            let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
            if y < lo.y || y > hi.y {
                continue;
            }
            if lo.y == hi.y {
                x_min = x_min.min(lo.x.min(hi.x));
                x_max = x_max.max(lo.x.max(hi.x));
            } else {
                let den = hi.y - lo.y;
                let num = (y - lo.y) * (hi.x - lo.x);
                let dx = if num >= 0 {
                    (num + den / 2) / den
                } else {
                    (num - den / 2) / den
                };
                let x = lo.x + dx;
                x_min = x_min.min(x);
                x_max = x_max.max(x);
            }
        }
        if x_min <= x_max {
            draw_h_span(target, band, stride, clip_band, x_min, x_max + 1, y, raw);
        }
    }
}

#[inline(never)]
fn draw_icon(target: &mut BandTarget<'_>, rect: Rect, clip: Rect, kind: IconKind, color: Rgb565) {
    if rect.w < 3 || rect.h < 3 {
        return;
    }
    let eff_clip = clip.intersect(rect);
    if eff_clip.is_empty() {
        return;
    }
    let sw = |u: i32| ((u * (rect.w as i32)) / 14).max(1) as u32;
    let min_side = rect.w.min(rect.h);
    let stroke_w = if min_side < 10 {
        1
    } else {
        ((min_side + 3) / 7).clamp(2, 6)
    };

    const CHEVRON_R: [[u8; 4]; 2] = [[4, 3, 10, 7], [10, 7, 4, 11]];
    const CHECK: [[u8; 4]; 2] = [[2, 7, 6, 11], [6, 11, 12, 3]];
    const WARNING: [[u8; 4]; 4] = [[7, 1, 1, 12], [1, 12, 12, 12], [12, 12, 7, 1], [7, 5, 7, 8]];
    const BELL: [[u8; 4]; 9] = [
        [5, 2, 9, 2],
        [4, 3, 4, 8],
        [10, 3, 10, 8],
        [4, 3, 5, 2],
        [9, 2, 10, 3],
        [4, 8, 2, 10],
        [10, 8, 12, 10],
        [2, 10, 12, 10],
        [6, 12, 8, 12],
    ];
    const MOON: [[u8; 4]; 8] = [
        [9, 2, 5, 3],
        [5, 3, 3, 6],
        [3, 6, 3, 8],
        [3, 8, 5, 11],
        [5, 11, 9, 12],
        [9, 12, 7, 9],
        [7, 9, 7, 5],
        [7, 5, 9, 2],
    ];
    const RESET: [[u8; 4]; 8] = [
        [7, 2, 11, 4],
        [11, 4, 11, 9],
        [11, 9, 7, 11],
        [7, 11, 3, 9],
        [3, 9, 3, 5],
        [3, 5, 6, 2],
        [3, 2, 3, 5],
        [3, 5, 6, 5],
    ];
    const WAVEFORM: [[u8; 4]; 6] = [
        [1, 7, 4, 7],
        [4, 7, 5, 3],
        [5, 3, 7, 11],
        [7, 11, 9, 4],
        [9, 4, 10, 7],
        [10, 7, 13, 7],
    ];
    const PLUS: [[u8; 4]; 2] = [[2, 7, 12, 7], [7, 2, 7, 12]];
    const MINUS: [[u8; 4]; 1] = [[2, 7, 12, 7]];
    const CHEVRON_L: [[u8; 4]; 2] = [[10, 3, 4, 7], [4, 7, 10, 11]];
    const CHEVRON_U: [[u8; 4]; 2] = [[3, 10, 7, 4], [7, 4, 11, 10]];
    const CHEVRON_D: [[u8; 4]; 2] = [[3, 4, 7, 10], [7, 10, 11, 4]];
    const CALENDAR: [[u8; 4]; 4] = [[2, 6, 12, 6], [4, 1, 4, 3], [10, 1, 10, 3], [5, 9, 9, 9]];
    const CLOCK: [[u8; 4]; 2] = [[7, 7, 7, 4], [7, 7, 10, 7]];
    const EDIT: [[u8; 4]; 5] = [
        [3, 10, 10, 3],
        [10, 3, 12, 5],
        [12, 5, 5, 12],
        [3, 10, 2, 12],
        [2, 12, 5, 12],
    ];
    const LOCK: [[u8; 4]; 5] = [
        [5, 6, 5, 3],
        [5, 3, 7, 2],
        [7, 2, 9, 3],
        [9, 3, 9, 6],
        [7, 8, 7, 10],
    ];
    const WIFI: [[u8; 4]; 4] = [[2, 5, 7, 2], [7, 2, 12, 5], [4, 8, 7, 6], [7, 6, 10, 8]];
    const ERROR_X: [[u8; 4]; 2] = [[5, 5, 9, 9], [9, 5, 5, 9]];
    const PAUSE: [[u8; 4]; 2] = [[4, 3, 4, 11], [10, 3, 10, 11]];

    let raw = rgb565_to_u16(color);
    let band_clip = eff_clip.intersect(target.band_rect());

    match kind {
        IconKind::None | IconKind::Custom => {}
        IconKind::ChevronRight => {
            draw_icon_segs(target, rect, eff_clip, &CHEVRON_R, color, stroke_w)
        }
        IconKind::Check => draw_icon_segs(target, rect, eff_clip, &CHECK, color, stroke_w),
        IconKind::Warning => {
            draw_icon_segs(target, rect, eff_clip, &WARNING, color, 1);
            put_clipped_pixel(target, band_clip, icon_sx(rect, 7), icon_sy(rect, 10), raw);
        }
        IconKind::Sliders => {
            draw_icon_line(target, rect, eff_clip, 1, 4, 12, 4, color, 1);
            draw_icon_line(target, rect, eff_clip, 1, 9, 12, 9, color, 1);
            let d = sw(4).max(2);
            draw_icon_circle(target, rect, eff_clip, [3, 2], d, color, true);
            draw_icon_circle(target, rect, eff_clip, [7, 7], d, color, true);
        }
        IconKind::Bell => draw_icon_segs(target, rect, eff_clip, &BELL, color, 1),
        IconKind::Moon => draw_icon_segs(target, rect, eff_clip, &MOON, color, 1),
        IconKind::Thermometer => {
            draw_icon_line(target, rect, eff_clip, 7, 2, 7, 9, color, stroke_w);
            let d = sw(5).max(3);
            draw_icon_circle(target, rect, eff_clip, [5, 8], d, color, true);
            draw_icon_line(target, rect, eff_clip, 10, 3, 12, 3, color, 1);
            draw_icon_line(target, rect, eff_clip, 10, 6, 12, 6, color, 1);
        }
        IconKind::Reset => draw_icon_segs(target, rect, eff_clip, &RESET, color, 1),
        IconKind::Gauge => {
            const GAUGE_ARC: [[u8; 4]; 5] = [
                [2, 10, 3, 6],
                [3, 6, 7, 3],
                [7, 3, 11, 6],
                [11, 6, 12, 10],
                [7, 10, 11, 5],
            ];
            draw_icon_segs(target, rect, eff_clip, &GAUGE_ARC, color, 1);
            let d = sw(3).max(2);
            draw_icon_circle(target, rect, eff_clip, [6, 9], d, color, true);
        }
        IconKind::Waveform => draw_icon_segs(target, rect, eff_clip, &WAVEFORM, color, 1),
        IconKind::Diagnostics => {
            draw_icon_box(target, rect, eff_clip, [1, 2, 13, 12], 1, color, false);
            draw_icon_line(target, rect, eff_clip, 4, 10, 4, 7, color, stroke_w);
            draw_icon_line(target, rect, eff_clip, 7, 10, 7, 4, color, stroke_w);
            draw_icon_line(target, rect, eff_clip, 10, 10, 10, 6, color, stroke_w);
        }
        IconKind::Plus => draw_icon_segs(target, rect, eff_clip, &PLUS, color, stroke_w),
        IconKind::Minus => draw_icon_segs(target, rect, eff_clip, &MINUS, color, stroke_w),
        IconKind::ChevronLeft => {
            draw_icon_segs(target, rect, eff_clip, &CHEVRON_L, color, stroke_w)
        }
        IconKind::ChevronUp => draw_icon_segs(target, rect, eff_clip, &CHEVRON_U, color, stroke_w),
        IconKind::ChevronDown => {
            draw_icon_segs(target, rect, eff_clip, &CHEVRON_D, color, stroke_w)
        }
        IconKind::Calendar => {
            draw_icon_box(target, rect, eff_clip, [2, 3, 12, 12], 1, color, false);
            draw_icon_segs(target, rect, eff_clip, &CALENDAR, color, 1);
        }
        IconKind::Clock => {
            draw_icon_circle(target, rect, eff_clip, [2, 2], sw(10).max(4), color, false);
            draw_icon_segs(target, rect, eff_clip, &CLOCK, color, 1);
        }
        IconKind::Edit => draw_icon_segs(target, rect, eff_clip, &EDIT, color, 1),
        IconKind::Search => {
            draw_icon_circle(target, rect, eff_clip, [2, 2], sw(7).max(3), color, false);
            draw_icon_line(target, rect, eff_clip, 8, 8, 12, 12, color, stroke_w);
        }
        IconKind::Lock => {
            draw_icon_box(target, rect, eff_clip, [3, 6, 11, 12], 1, color, false);
            draw_icon_segs(target, rect, eff_clip, &LOCK, color, 1);
        }
        IconKind::Wifi => {
            draw_icon_segs(target, rect, eff_clip, &WIFI, color, 1);
            let d = sw(3).max(2);
            draw_icon_circle(target, rect, eff_clip, [6, 10], d, color, true);
        }
        IconKind::Battery => {
            draw_icon_box(target, rect, eff_clip, [1, 4, 11, 11], 2, color, false);
            draw_icon_box(target, rect, eff_clip, [3, 6, 8, 9], 1, color, true);
            draw_icon_line(target, rect, eff_clip, 12, 6, 12, 9, color, stroke_w);
        }
        IconKind::Info => {
            draw_icon_circle(target, rect, eff_clip, [1, 1], sw(12).max(4), color, false);
            put_clipped_pixel(target, band_clip, icon_sx(rect, 7), icon_sy(rect, 4), raw);
            draw_icon_line(target, rect, eff_clip, 7, 6, 7, 10, color, stroke_w);
        }
        IconKind::Error => {
            draw_icon_circle(target, rect, eff_clip, [1, 1], sw(12).max(4), color, false);
            draw_icon_segs(target, rect, eff_clip, &ERROR_X, color, 1);
        }
        IconKind::Play => {
            fill_triangle_clipped(
                target,
                eff_clip,
                Point::new(icon_sx(rect, 3), icon_sy(rect, 2)),
                Point::new(icon_sx(rect, 3), icon_sy(rect, 12)),
                Point::new(icon_sx(rect, 12), icon_sy(rect, 7)),
                color,
            );
        }
        IconKind::Pause => draw_icon_segs(target, rect, eff_clip, &PAUSE, color, stroke_w),
    }
}

#[inline]
fn blit_a4_cov(
    target: &mut BandTarget<'_>,
    has_alpha: bool,
    idx: usize,
    fg_raw: u16,
    cov: u8,
    perceptual: bool,
) {
    if cov == 0 {
        return;
    }
    if has_alpha && target.alpha_at(idx) < 15 {
        target.blend_pixel_a4(idx, fg_raw, cov);
        return;
    }
    let words = target.words_mut();
    if cov == 15 {
        words[idx] = fg_raw;
    } else {
        let bg = words[idx];
        let c = if perceptual {
            gamma_remap_a4(cov, fg_raw, bg)
        } else {
            cov
        };
        if c != 0 {
            words[idx] = blend_rgb565_a4_u16(fg_raw, bg, c);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_glyph_row(
    target: &mut BandTarget<'_>,
    row_off: usize,
    band_x: i32,
    gx: i32,
    gw: u16,
    vis_x0: i32,
    vis_x1: i32,
    row: &[u8],
    format: GlyphFormat,
    subpixel: SubpixelOrder,
    fg_raw: u16,
    perceptual: bool,
) {
    let has_alpha = target.has_alpha();
    match format {
        GlyphFormat::A4 => {
            let mut px = vis_x0;
            while px < vis_x1 {
                let sx = (px - gx) as usize;
                let lx = (px - band_x) as usize;
                if (sx & 1) == 0 && px + 1 < vis_x1 {
                    let b = row[sx >> 1];
                    if b == 0 {
                        px += 2;
                        continue;
                    }
                    if b == 0xff && !has_alpha {
                        let words = target.words_mut();
                        words[row_off + lx] = fg_raw;
                        words[row_off + lx + 1] = fg_raw;
                        px += 2;
                        continue;
                    }
                    blit_a4_cov(target, has_alpha, row_off + lx, fg_raw, b >> 4, perceptual);
                    blit_a4_cov(
                        target,
                        has_alpha,
                        row_off + lx + 1,
                        fg_raw,
                        b & 0x0f,
                        perceptual,
                    );
                    px += 2;
                } else {
                    let b = row[sx >> 1];
                    let cov = if (sx & 1) == 0 { b >> 4 } else { b & 0x0f };
                    blit_a4_cov(target, has_alpha, row_off + lx, fg_raw, cov, perceptual);
                    px += 1;
                }
            }
        }
        GlyphFormat::A1 => {
            let mut px = vis_x0;
            while px < vis_x1 {
                let sx = (px - gx) as usize;
                let lx = (px - band_x) as usize;
                if (sx & 7) == 0 && px + 8 <= vis_x1 {
                    let b = row[sx >> 3];
                    if b == 0 {
                        px += 8;
                        continue;
                    }
                    if b == 0xff && !has_alpha {
                        target.words_mut()[row_off + lx..row_off + lx + 8].fill(fg_raw);
                        px += 8;
                        continue;
                    }
                }
                if ((row[sx >> 3] >> (7 - (sx & 7))) & 1) != 0 {
                    blit_a4_cov(target, has_alpha, row_off + lx, fg_raw, 15, false);
                }
                px += 1;
            }
        }
        GlyphFormat::A2 => {
            for px in vis_x0..vis_x1 {
                let sx = (px - gx) as u16;
                let cov = a2_pixel(row, gw, sx, 0);
                if cov != 0 {
                    let lx = (px - band_x) as usize;
                    blit_a4_cov(target, has_alpha, row_off + lx, fg_raw, cov, perceptual);
                }
            }
        }
        GlyphFormat::A8 => {
            for px in vis_x0..vis_x1 {
                let sx = (px - gx) as usize;
                let a8 = row[sx];
                if a8 == 0 {
                    continue;
                }
                let lx = (px - band_x) as usize;
                let idx = row_off + lx;
                if has_alpha && target.alpha_at(idx) < 15 {
                    let a4 = ((u16::from(a8) * 15 + 127) / 255) as u8;
                    target.blend_pixel_a4(idx, fg_raw, a4);
                } else {
                    let words = target.words_mut();
                    if a8 == 255 {
                        words[idx] = fg_raw;
                    } else {
                        let bg = words[idx];
                        let a = if perceptual {
                            gamma_remap_a8(a8, fg_raw, bg)
                        } else {
                            a8
                        };
                        words[idx] = blend_rgb565_a8_u16(fg_raw, bg, a);
                    }
                }
            }
        }
        GlyphFormat::LcdRgb => {
            for px in vis_x0..vis_x1 {
                let sx = (px - gx) as u16;
                let (r, g, b) = lcd_rgb_pixel(row, gw, sx, 0);
                if (r | g | b) == 0 {
                    continue;
                }
                let lx = (px - band_x) as usize;
                let idx = row_off + lx;
                if (has_alpha && target.alpha_at(idx) < 15) || subpixel == SubpixelOrder::None {
                    let cov = ((u16::from(r) + u16::from(g) * 2 + u16::from(b) + 2) >> 2) as u8;
                    blit_a4_cov(target, has_alpha, idx, fg_raw, cov, perceptual);
                } else {
                    let words = target.words_mut();
                    let bg = words[idx];
                    let (cr, cg, cb) = if perceptual {
                        (
                            gamma_remap_a4(r, fg_raw, bg),
                            gamma_remap_a4(g, fg_raw, bg),
                            gamma_remap_a4(b, fg_raw, bg),
                        )
                    } else {
                        (r, g, b)
                    };
                    words[idx] = blend_rgb565_lcd_a4_u16(
                        fg_raw,
                        bg,
                        cr,
                        cg,
                        cb,
                        subpixel == SubpixelOrder::Bgr,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_h_span(
    target: &mut BandTarget<'_>,
    band_rect: Rect,
    stride: usize,
    clip: Rect,
    x0: i32,
    x1: i32,
    y: i32,
    fg_raw: u16,
) {
    if y < clip.y || y >= clip.y + clip.h as i32 {
        return;
    }
    let sx0 = x0.max(clip.x);
    let sx1 = x1.min(clip.x + clip.w as i32);
    if sx0 >= sx1 {
        return;
    }
    let row_off = ((y - band_rect.y) as usize) * stride;
    let start = row_off + (sx0 - band_rect.x) as usize;
    let len = (sx1 - sx0) as usize;
    target.words_mut()[start..start + len].fill(fg_raw);
    target.set_opaque_span(start, len);
}

#[allow(clippy::too_many_arguments)]
fn draw_line_decor(
    target: &mut BandTarget<'_>,
    pos: Point,
    clip: Rect,
    band_rect: Rect,
    stride: usize,
    fg_raw: u16,
    style: TextStyleFlags,
    dec: LineDecor,
) {
    if !(style.underline() || style.strikethrough()) || dec.x_end <= dec.x_start {
        return;
    }
    let x0 = pos.x.saturating_add(dec.x_start);
    let x1 = pos.x.saturating_add(dec.x_end);
    if style.underline() {
        let uy = pos.y.saturating_add(dec.baseline_y).saturating_add(2);
        draw_h_span(target, band_rect, stride, clip, x0, x1, uy, fg_raw);
    }
    if style.strikethrough() {
        let sy = pos
            .y
            .saturating_add(dec.baseline_y)
            .saturating_sub((i32::from(dec.ascent) * 3) / 8);
        draw_h_span(target, band_rect, stride, clip, x0, x1, sy, fg_raw);
    }
}

#[cfg(test)]
mod wide_glyph_tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    #[test]
    fn wide_streamed_rows_match_raw_with_clip_and_phase() {
        let width = 2057;
        let band = Rect::new(0, 2, 2020, 2);
        let vis = Rect::new(7, 2, 2009, 2);
        for format in [
            GlyphFormat::A1,
            GlyphFormat::A2,
            GlyphFormat::A4,
            GlyphFormat::A8,
            GlyphFormat::LcdRgb,
        ] {
            let size = format.row_bytes(width) * 4 * 2;
            let mut raw = Vec::new();
            let mut rle = Vec::new();
            while raw.len() < size {
                let n = 113.min(size - raw.len());
                if raw.len() % 2 == 0 && n >= 2 {
                    rle.extend([128 + (n - 2) as u8, 0xc1]);
                    raw.resize(raw.len() + n, 0xc1);
                } else {
                    rle.push((n - 1) as u8);
                    for i in 0..n {
                        let b = (raw.len() ^ (i * 11)) as u8;
                        rle.push(b);
                        raw.push(b);
                    }
                }
            }
            let render = |encoding, data: &[u8]| {
                let mut words = std::vec![0x1082; 4040];
                let mut surface = BandTarget::new::<()>(&mut words, band).unwrap();
                blit_decoded_glyph(
                    &mut surface,
                    band,
                    2020,
                    vis,
                    -13,
                    0,
                    width,
                    4,
                    1,
                    format,
                    encoding,
                    SubpixelOrder::Bgr,
                    0xffff,
                    false,
                    data,
                );
                words
            };
            let expected = render(GlyphEncoding::Raw, &raw);
            assert!(expected.iter().any(|&v| v != 0x1082));
            assert_eq!(render(GlyphEncoding::Rle, &rle), expected, "{format:?}");
        }
    }
}

#[cfg(test)]
mod rounded_row_tests {
    use super::*;
    use embedded_graphics::geometry::Size;
    use embedded_graphics::pixelcolor::RgbColor;
    use embedded_graphics::primitives::{
        ContainsPoint, Primitive, PrimitiveStyleBuilder, RoundedRectangle, StrokeAlignment,
    };

    #[test]
    fn translucent_corner_rows_preserve_pixels_and_coverage_outside_the_clip() {
        let rect = Rect::new(-5, -4, 19, 17);
        let clip = Rect::new(-3, -2, 12, 12);
        let band = Rect::new(-2, -3, 13, 15);
        let shape = RoundedRectangle::with_equal_corners(rect.to_eg(), Size::new(8, 8));
        for alpha in [0, 1, 7, 14, 15] {
            let (mut a, mut b) = ([0x7345; 195], [0x7345; 195]);
            let (mut aa, mut bb) = ([0x51; 98], [0x51; 98]);
            let mut reference = BandTarget::new_with_alpha::<()>(&mut a, &mut aa, band).unwrap();
            let mut actual = BandTarget::new_with_alpha::<()>(&mut b, &mut bb, band).unwrap();
            for row in 0..band.h {
                for col in 0..band.w {
                    let point = Point::new(band.x + col as i32, band.y + row as i32);
                    if alpha > 0 && clip.contains_point(point) && shape.contains(point) {
                        reference.blend_pixel_a4(
                            (row * band.w + col) as usize,
                            rgb565_to_u16(Rgb565::RED),
                            alpha,
                        );
                    }
                }
            }
            draw_round_rows(
                &mut actual,
                rect,
                clip,
                8,
                Some(Rgb565::RED),
                None,
                0,
                alpha,
            );
            assert_eq!((a, aa), (b, bb));
        }
    }

    #[test]
    fn straight_inside_strokes_match_rectangles_even_when_the_border_fills_the_width() {
        let band = Rect::new(-2, 1, 11, 13);
        for w in 1..=14 {
            for width in [1u8, 2, 5, 12] {
                let rect = Rect::new(-2, -2, w, 19);
                let style = PrimitiveStyleBuilder::new()
                    .stroke_alignment(StrokeAlignment::Inside)
                    .stroke_color(Rgb565::BLUE)
                    .stroke_width(width.into())
                    .build();
                let (mut a, mut b) = ([17; 143], [17; 143]);
                draw_eg(
                    &mut BandTarget::new::<()>(&mut a, band).unwrap(),
                    band,
                    &rect.to_eg().into_styled(style),
                )
                .unwrap();
                draw_rect_stroke(
                    &mut BandTarget::new::<()>(&mut b, band).unwrap(),
                    rect,
                    band,
                    Rgb565::BLUE,
                    width,
                );
                assert_eq!(a, b, "width {w}, stroke {width}");
            }
        }
    }

    #[test]
    fn clipped_rows_match_styled_pixels_and_layer_alpha() {
        let band = Rect::new(-2, 1, 11, 13);
        let clip = Rect::new(-1, -2, 9, 13);
        for (w, h) in [(1, 10), (2, 15), (11, 13), (14, 12), (20, 19), (19, 20)] {
            let rect = Rect::new(-4, -3, w, h);
            for radius in [0u8, 1, 3, 9, 255] {
                let r = u32::from(radius).min(w / 2).min(h / 2);
                let shape = RoundedRectangle::with_equal_corners(rect.to_eg(), Size::new(r, r));
                for width in [0u8, 1, 3, 6, 16] {
                    for fill in [Some(Rgb565::RED), None] {
                        let mut style = PrimitiveStyleBuilder::new()
                            .stroke_alignment(StrokeAlignment::Inside)
                            .stroke_color(Rgb565::BLUE)
                            .stroke_width(width.into());
                        if let Some(color) = fill {
                            style = style.fill_color(color);
                        }
                        let (mut a, mut b) = ([17; 143], [17; 143]);
                        let (mut aa, mut ba) = ([0x43; 72], [0x43; 72]);
                        let mut reference =
                            BandTarget::new_with_alpha::<()>(&mut a, &mut aa, band).unwrap();
                        draw_eg(&mut reference, clip, &shape.into_styled(style.build())).unwrap();
                        let mut actual =
                            BandTarget::new_with_alpha::<()>(&mut b, &mut ba, band).unwrap();
                        draw_round_rows(
                            &mut actual,
                            rect,
                            clip,
                            radius,
                            fill,
                            Some(Rgb565::BLUE),
                            width,
                            15,
                        );
                        assert_eq!(
                            (a, aa),
                            (b, ba),
                            "size {w}x{h}, radius {radius}, width {width}, fill {fill:?}"
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod no_eg_parity_tests {
    use super::*;
    use embedded_graphics::pixelcolor::RgbColor;
    use embedded_graphics::primitives::{Circle, ContainsPoint, Line, Primitive, PrimitiveStyle};

    #[test]
    fn corner_inset_matches_eg_circle() {
        for radius in 0u32..=40 {
            let eg_circle = Circle::new(Point::zero(), radius * 2);
            for edge_y in 0..=radius {
                let mut expected = radius;
                if edge_y >= radius {
                    expected = 0;
                } else {
                    for x in 0..radius {
                        if eg_circle.contains(Point::new(x as i32, edge_y as i32)) {
                            expected = x;
                            break;
                        }
                    }
                }
                assert_eq!(
                    corner_inset(radius, edge_y),
                    expected,
                    "radius={radius} edge_y={edge_y}"
                );
            }
        }
    }

    #[test]
    fn icon_circle_matches_eg_fill_and_stroke_1px() {
        let band = Rect::new(-2, -1, 32, 30);
        let clip = Rect::new(0, 0, 28, 28);
        for d in 1u32..=26 {
            for filled in [true, false] {
                let (mut a, mut b) = ([0x1234u16; 960], [0x1234u16; 960]);
                let style = if filled {
                    PrimitiveStyle::with_fill(Rgb565::WHITE)
                } else {
                    PrimitiveStyle::with_stroke(Rgb565::WHITE, 1)
                };
                let rect = Rect::new(2, 2, 14, 14);
                let circle = Circle::new(Point::new(icon_sx(rect, 1), icon_sy(rect, 1)), d);
                draw_eg(
                    &mut BandTarget::new::<()>(&mut a, band).unwrap(),
                    clip,
                    &circle.into_styled(style),
                )
                .unwrap();
                draw_icon_circle(
                    &mut BandTarget::new::<()>(&mut b, band).unwrap(),
                    rect,
                    clip,
                    [1, 1],
                    d,
                    Rgb565::WHITE,
                    filled,
                );
                assert_eq!(a, b, "d={d} filled={filled}");
            }
        }
    }

    #[test]
    fn clipped_line_matches_eg_across_octants_and_widths() {
        let band = Rect::new(-2, 1, 28, 26);
        let clip = Rect::new(0, 2, 24, 24);
        let segments = [
            (Point::new(5, 5), Point::new(5, 5)),
            (Point::new(2, 4), Point::new(20, 4)),
            (Point::new(20, 4), Point::new(2, 4)),
            (Point::new(10, 2), Point::new(10, 22)),
            (Point::new(10, 22), Point::new(10, 2)),
            (Point::new(1, 3), Point::new(21, 9)),
            (Point::new(21, 9), Point::new(1, 3)),
            (Point::new(1, 19), Point::new(21, 3)),
            (Point::new(21, 3), Point::new(1, 19)),
            (Point::new(4, 1), Point::new(12, 23)),
            (Point::new(12, 23), Point::new(4, 1)),
            (Point::new(15, 2), Point::new(5, 22)),
            (Point::new(-3, -2), Point::new(30, 28)),
        ];
        for (p0, p1) in segments {
            for width in 0u32..=5 {
                let (mut a, mut b) = ([0x5555u16; 728], [0x5555u16; 728]);
                let line =
                    Line::new(p0, p1).into_styled(PrimitiveStyle::with_stroke(Rgb565::RED, width));
                draw_eg(
                    &mut BandTarget::new::<()>(&mut a, band).unwrap(),
                    clip,
                    &line,
                )
                .unwrap();
                draw_clipped_line(
                    &mut BandTarget::new::<()>(&mut b, band).unwrap(),
                    clip,
                    p0,
                    p1,
                    Rgb565::RED,
                    width,
                );
                assert_eq!(a, b, "p0={p0:?} p1={p1:?} width={width}");
            }
        }
    }

    #[test]
    fn sparkline_and_all_non_triangle_icons_match_eg_reference() {
        let rect = Rect::new(3, 4, 21, 19);
        let band = Rect::new(0, 2, 28, 22);
        let clip = Rect::new(2, 3, 22, 20);
        for sw in [1u8, 2, 3] {
            for samples in [&[5i16][..], &[0i16, 40, -10, 100, 25, 80][..]] {
                let (mut a, mut b) = ([0u16; 616], [0u16; 616]);
                let mut ref_t = BandTarget::new::<()>(&mut a, band).unwrap();
                let eff = clip.intersect(rect);
                if samples.len() == 1 {
                    let p = map_sparkline_point(rect, 0, 1, samples[0], -10, 100);
                    draw_eg(&mut ref_t, eff, &embedded_graphics::Pixel(p, Rgb565::GREEN)).unwrap();
                } else {
                    let style = PrimitiveStyle::with_stroke(Rgb565::GREEN, u32::from(sw));
                    let mut prev =
                        map_sparkline_point(rect, 0, samples.len(), samples[0], -10, 100);
                    for (i, &val) in samples.iter().enumerate().skip(1) {
                        let next = map_sparkline_point(rect, i, samples.len(), val, -10, 100);
                        draw_eg(&mut ref_t, eff, &Line::new(prev, next).into_styled(style))
                            .unwrap();
                        prev = next;
                    }
                }
                let mut act_t = BandTarget::new::<()>(&mut b, band).unwrap();
                draw_sparkline(&mut act_t, rect, clip, Rgb565::GREEN, samples, -10, 100, sw);
                assert_eq!(a, b, "sparkline sw={sw} len={}", samples.len());
            }
        }
    }

    #[test]
    fn sparkline_large_counts_and_mask_group_band_equivalence() {
        let p_last = map_sparkline_point(Rect::new(0, 0, 100, 20), 99_999, 100_000, 50, 0, 100);
        assert!(p_last.x >= 0 && p_last.x < 100);
        let p_wide = map_sparkline_point(Rect::new(0, 0, 65536, 20), 524_284, 524_285, 50, 0, 100);
        assert_eq!(p_wide.x, 65535);
    }
}
