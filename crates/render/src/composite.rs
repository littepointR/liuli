use embedded_graphics::pixelcolor::Rgb565;
use liuli_core::paint::{CommandList, SceneResources};
use liuli_text::FontProvider;

#[cfg(feature = "page-transitions")]
use liuli_core::geometry::{Point, Rect};
#[cfg(feature = "page-transitions")]
use liuli_core::view::DualTransitionStyle;

use crate::band::BandTarget;
use crate::raster::GlyphReadError;

/// Which side of the overlay's leading edge casts a drop shadow onto the underlay.
#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum EdgeSide {
    /// Shadow falls to the left of `edge_x` (`[edge_x - width_px .. edge_x)`).
    Left,
    /// Shadow falls to the right of `edge_x` (`[edge_x .. edge_x + width_px)`).
    Right,
}

/// Soft vertical drop-shadow strip cast along a sliding overlay's leading edge.
#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct EdgeShadow {
    pub side: EdgeSide,
    pub edge_x: i32,
    pub width_px: u8,
    pub max_alpha: u8,
}

/// One page slice rendered inside a [`DualTransitionFrame`].
#[cfg(feature = "page-transitions")]
pub struct LayerSlice<'a, R: SceneResources + ?Sized> {
    pub cmds: &'a CommandList,
    pub resources: &'a R,
    pub range: (u16, u16),
    pub offset: Point,
    pub clip: Rect,
}

/// Band-level dual-page composition descriptor built from two retained command lists.
#[cfg(feature = "page-transitions")]
pub struct DualTransitionFrame<'a, R: SceneResources + ?Sized> {
    pub chrome_cmds: &'a CommandList,
    pub chrome_resources: &'a R,
    pub stage_rect: Rect,
    pub before_stage: (u16, u16),
    pub after_stage: (u16, u16),
    pub underlay: LayerSlice<'a, R>,
    pub overlay: LayerSlice<'a, R>,
    pub scrim_alpha: u8,
    pub edge_shadow: Option<EdgeShadow>,
    pub crossfade_alpha: Option<u8>,
}

#[cfg(feature = "page-transitions")]
impl<'a, R: SceneResources + ?Sized> DualTransitionFrame<'a, R> {
    /// Compute band-compositor slices, non-overlapping clips, parallax offsets, scrim, and shadow
    /// for a transition at `progress_permille` (`0` = underlay, `1000` = overlay).
    #[allow(clippy::too_many_arguments)]
    pub fn from_active(
        chrome_cmds: &'a CommandList,
        chrome_resources: &'a R,
        underlay_cmds: &'a CommandList,
        underlay_resources: &'a R,
        overlay_cmds: &'a CommandList,
        overlay_resources: &'a R,
        style: DualTransitionStyle,
        progress_permille: u16,
    ) -> Self {
        let stage = if chrome_cmds.stage_rect.is_empty() {
            chrome_cmds.screen
        } else {
            chrome_cmds.stage_rect
        };
        let p = i32::from(progress_permille.min(1000));
        let w = stage.w as i32;
        let h = stage.h as i32;
        let dx_w = ((i64::from(w) * i64::from(p) + 500) / 1000) as i32;
        let dy_h = ((i64::from(h) * i64::from(p) + 500) / 1000) as i32;

        // Without the `layers` feature, degrade CrossFade cleanly to CoverLeft.
        #[cfg(not(feature = "layers"))]
        let effective_style = match style {
            DualTransitionStyle::CrossFade => DualTransitionStyle::COVER_LEFT,
            other => other,
        };
        #[cfg(feature = "layers")]
        let effective_style = style;

        let mut underlay_offset = Point::zero();
        let mut overlay_offset = Point::zero();
        let underlay_clip;
        let overlay_clip;
        let mut scrim_alpha = 0u8;
        let mut edge_shadow = None;
        let mut crossfade_alpha = None;

        // Smooth edge-shadow fade near endpoints so no abrupt pop occurs at 0% or 100%.
        let edge_fade = (p.min(1000 - p) * 10).min(1000) as u32;

        match effective_style {
            DualTransitionStyle::PushLeft => {
                let split_x = stage.x + (w - dx_w);
                underlay_offset = Point::new(-dx_w, 0);
                overlay_offset = Point::new(w - dx_w, 0);
                underlay_clip = Rect::new(stage.x, stage.y, (w - dx_w).max(0) as u32, stage.h);
                overlay_clip = Rect::new(split_x, stage.y, dx_w.max(0) as u32, stage.h);
            }
            DualTransitionStyle::PushRight => {
                let split_x = stage.x + dx_w;
                underlay_offset = Point::new(dx_w, 0);
                overlay_offset = Point::new(dx_w - w, 0);
                overlay_clip = Rect::new(stage.x, stage.y, dx_w.max(0) as u32, stage.h);
                underlay_clip = Rect::new(split_x, stage.y, (w - dx_w).max(0) as u32, stage.h);
            }
            DualTransitionStyle::PushUp => {
                let split_y = stage.y + (h - dy_h);
                underlay_offset = Point::new(0, -dy_h);
                overlay_offset = Point::new(0, h - dy_h);
                underlay_clip = Rect::new(stage.x, stage.y, stage.w, (h - dy_h).max(0) as u32);
                overlay_clip = Rect::new(stage.x, split_y, stage.w, dy_h.max(0) as u32);
            }
            DualTransitionStyle::PushDown => {
                let split_y = stage.y + dy_h;
                underlay_offset = Point::new(0, dy_h);
                overlay_offset = Point::new(0, dy_h - h);
                overlay_clip = Rect::new(stage.x, stage.y, stage.w, dy_h.max(0) as u32);
                underlay_clip = Rect::new(stage.x, split_y, stage.w, (h - dy_h).max(0) as u32);
            }
            DualTransitionStyle::CoverLeft {
                parallax_permille,
                scrim_alpha: max_scrim,
                shadow_px,
            } => {
                let para = i64::from(parallax_permille.min(1000));
                let para_dx = ((i64::from(w) * para * i64::from(p) + 500_000) / 1_000_000) as i32;
                let split_x = stage.x + (w - dx_w);
                underlay_offset = Point::new(-para_dx, 0);
                overlay_offset = Point::new(w - dx_w, 0);
                underlay_clip = Rect::new(stage.x, stage.y, (w - dx_w).max(0) as u32, stage.h);
                overlay_clip = Rect::new(split_x, stage.y, dx_w.max(0) as u32, stage.h);
                scrim_alpha = ((u32::from(max_scrim) * p as u32 + 500) / 1000) as u8;
                if shadow_px > 0 && dx_w > 0 && dx_w < w {
                    let max_alpha = ((76 * edge_fade + 500) / 1000) as u8;
                    if max_alpha > 0 {
                        edge_shadow = Some(EdgeShadow {
                            side: EdgeSide::Left,
                            edge_x: split_x,
                            width_px: shadow_px.min(64),
                            max_alpha,
                        });
                    }
                }
            }
            DualTransitionStyle::CoverRight {
                parallax_permille,
                scrim_alpha: max_scrim,
                shadow_px,
            } => {
                let para = i64::from(parallax_permille.min(1000));
                let para_dx = ((i64::from(w) * para * i64::from(p) + 500_000) / 1_000_000) as i32;
                let split_x = stage.x + dx_w;
                underlay_offset = Point::new(para_dx, 0);
                overlay_offset = Point::new(dx_w - w, 0);
                overlay_clip = Rect::new(stage.x, stage.y, dx_w.max(0) as u32, stage.h);
                underlay_clip = Rect::new(split_x, stage.y, (w - dx_w).max(0) as u32, stage.h);
                scrim_alpha = ((u32::from(max_scrim) * p as u32 + 500) / 1000) as u8;
                if shadow_px > 0 && dx_w > 0 && dx_w < w {
                    let max_alpha = ((76 * edge_fade + 500) / 1000) as u8;
                    if max_alpha > 0 {
                        edge_shadow = Some(EdgeShadow {
                            side: EdgeSide::Right,
                            edge_x: split_x,
                            width_px: shadow_px.min(64),
                            max_alpha,
                        });
                    }
                }
            }
            DualTransitionStyle::CrossFade => {
                underlay_clip = stage;
                overlay_clip = stage;
                crossfade_alpha = Some(((p as u32 * 255 + 500) / 1000) as u8);
            }
        }

        Self {
            chrome_cmds,
            chrome_resources,
            stage_rect: stage,
            before_stage: (0, chrome_cmds.stage_range.0),
            after_stage: (chrome_cmds.stage_range.1, chrome_cmds.count as u16),
            underlay: LayerSlice {
                cmds: underlay_cmds,
                resources: underlay_resources,
                range: underlay_cmds.stage_range,
                offset: underlay_offset,
                clip: underlay_clip,
            },
            overlay: LayerSlice {
                cmds: overlay_cmds,
                resources: overlay_resources,
                range: overlay_cmds.stage_range,
                offset: overlay_offset,
                clip: overlay_clip,
            },
            scrim_alpha,
            edge_shadow,
            crossfade_alpha,
        }
    }
}

/// Frame input accepted by band rasterizers, synchronous sinks, and the DMA coordinator.
pub enum RenderFrame<'a, R: SceneResources + ?Sized> {
    /// Normal single-page command list.
    Single {
        cmds: &'a CommandList,
        resources: &'a R,
    },
    /// Dual-page transition frame composed band-by-band with zero full-screen pixel buffers.
    #[cfg(feature = "page-transitions")]
    Dual(DualTransitionFrame<'a, R>),
}

impl<'a, R: SceneResources + ?Sized> RenderFrame<'a, R> {
    #[inline]
    pub const fn single(cmds: &'a CommandList, resources: &'a R) -> Self {
        Self::Single { cmds, resources }
    }

    #[inline]
    pub const fn is_dual(&self) -> bool {
        match self {
            Self::Single { .. } => false,
            #[cfg(feature = "page-transitions")]
            Self::Dual(_) => true,
        }
    }

    #[inline]
    pub const fn primary_cmds(&self) -> &'a CommandList {
        match self {
            Self::Single { cmds, .. } => cmds,
            #[cfg(feature = "page-transitions")]
            Self::Dual(d) => d.chrome_cmds,
        }
    }

    #[inline]
    pub const fn primary_resources(&self) -> &'a R {
        match self {
            Self::Single { resources, .. } => resources,
            #[cfg(feature = "page-transitions")]
            Self::Dual(d) => d.chrome_resources,
        }
    }
}

/// Renders one band of either a single command list or a dual-page transition frame.
pub fn render_frame_band_with_provider_accel<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    frame: &RenderFrame<'_, R>,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    match frame {
        RenderFrame::Single { cmds, resources } => crate::raster::render_band_with_provider_accel(
            target, cmds, *resources, fonts, blend, accel,
        ),
        #[cfg(feature = "page-transitions")]
        RenderFrame::Dual(dual) => {
            render_dual_band_with_provider_accel(target, dual, fonts, blend, accel)
        }
    }
}

#[cfg(feature = "page-transitions")]
#[inline]
fn rect_contains(outer: Rect, inner: Rect) -> bool {
    !outer.is_empty()
        && inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right64() <= outer.right64()
        && inner.bottom64() <= outer.bottom64()
}

#[cfg(feature = "page-transitions")]
fn render_dual_band_with_provider_accel<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    dual: &DualTransitionFrame<'_, R>,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    let band = target.band_rect();
    let mut replayed = 0u32;

    // 1. Stationary chrome before the page stage (e.g. root background, header, rail).
    if dual.before_stage.0 < dual.before_stage.1 || !rect_contains(dual.stage_rect, band) {
        replayed += crate::raster::render_slice_with_provider_accel(
            target,
            dual.chrome_cmds,
            dual.chrome_resources,
            fonts,
            blend,
            accel,
            usize::from(dual.before_stage.0)..usize::from(dual.before_stage.1),
            Point::zero(),
            band,
            Some(dual.chrome_cmds.root_bg),
        )?;
    }

    // 2. Page transition stage (underlay + overlay).
    let stage_vis = dual.stage_rect.intersect(band);
    if !stage_vis.is_empty() {
        #[cfg(feature = "layers")]
        if let Some(a8) = dual.crossfade_alpha {
            if a8 == 0 {
                replayed += crate::raster::render_slice_with_provider_accel(
                    target,
                    dual.underlay.cmds,
                    dual.underlay.resources,
                    fonts,
                    blend,
                    accel,
                    usize::from(dual.underlay.range.0)..usize::from(dual.underlay.range.1),
                    Point::zero(),
                    stage_vis,
                    Some(dual.underlay.cmds.root_bg),
                )?;
            } else if a8 == 255 {
                replayed += crate::raster::render_slice_with_provider_accel(
                    target,
                    dual.overlay.cmds,
                    dual.overlay.resources,
                    fonts,
                    blend,
                    accel,
                    usize::from(dual.overlay.range.0)..usize::from(dual.overlay.range.1),
                    Point::zero(),
                    stage_vis,
                    Some(dual.overlay.cmds.root_bg),
                )?;
            } else {
                replayed += crate::raster::render_slice_with_provider_accel(
                    target,
                    dual.underlay.cmds,
                    dual.underlay.resources,
                    fonts,
                    blend,
                    accel,
                    usize::from(dual.underlay.range.0)..usize::from(dual.underlay.range.1),
                    Point::zero(),
                    stage_vis,
                    Some(dual.underlay.cmds.root_bg),
                )?;
                replayed += blend_crossfade_tiles(
                    target,
                    &dual.overlay,
                    stage_vis,
                    a8,
                    fonts,
                    blend,
                    accel,
                )?;
            }
        } else {
            replayed += render_dual_opaque_stage(target, dual, band, fonts, blend, accel)?;
        }

        #[cfg(not(feature = "layers"))]
        {
            replayed += render_dual_opaque_stage(target, dual, band, fonts, blend, accel)?;
        }
    }

    // 3. Stationary chrome and portal overlays after the page stage (e.g. bottom tab bar, modals, toasts).
    if dual.after_stage.0 < dual.after_stage.1 {
        replayed += crate::raster::render_slice_with_provider_accel(
            target,
            dual.chrome_cmds,
            dual.chrome_resources,
            fonts,
            blend,
            accel,
            usize::from(dual.after_stage.0)..usize::from(dual.after_stage.1),
            Point::zero(),
            band,
            None,
        )?;
    }

    Ok(replayed)
}

#[cfg(feature = "page-transitions")]
fn render_dual_opaque_stage<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    dual: &DualTransitionFrame<'_, R>,
    band: Rect,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    let mut replayed = 0u32;

    let u_vis = dual.underlay.clip.intersect(band);
    if !u_vis.is_empty() {
        replayed += crate::raster::render_slice_with_provider_accel(
            target,
            dual.underlay.cmds,
            dual.underlay.resources,
            fonts,
            blend,
            accel,
            usize::from(dual.underlay.range.0)..usize::from(dual.underlay.range.1),
            dual.underlay.offset,
            u_vis,
            Some(dual.underlay.cmds.root_bg),
        )?;
        if dual.scrim_alpha > 0 {
            target.blend_black_scrim(u_vis, dual.scrim_alpha);
        }
        if let Some(shadow) = dual.edge_shadow {
            draw_edge_shadow(target, u_vis, shadow);
        }
    }

    let o_vis = dual.overlay.clip.intersect(band);
    if !o_vis.is_empty() {
        replayed += crate::raster::render_slice_with_provider_accel(
            target,
            dual.overlay.cmds,
            dual.overlay.resources,
            fonts,
            blend,
            accel,
            usize::from(dual.overlay.range.0)..usize::from(dual.overlay.range.1),
            dual.overlay.offset,
            o_vis,
            Some(dual.overlay.cmds.root_bg),
        )?;
    }

    Ok(replayed)
}

#[cfg(feature = "page-transitions")]
fn draw_edge_shadow(target: &mut BandTarget<'_>, clip: Rect, shadow: EdgeShadow) {
    if shadow.width_px == 0 || shadow.max_alpha == 0 {
        return;
    }
    let band = target.band_rect();
    let w = u32::from(shadow.width_px.min(64));
    let strip = match shadow.side {
        EdgeSide::Left => Rect::new(shadow.edge_x.saturating_sub_unsigned(w), clip.y, w, clip.h),
        EdgeSide::Right => Rect::new(shadow.edge_x, clip.y, w, clip.h),
    };
    let vis = strip.intersect(clip).intersect(band);
    if vis.is_empty() {
        return;
    }
    let stride = band.w as usize;
    let y0 = (vis.y - band.y) as usize;
    let y1 = y0 + vis.h as usize;
    let x0 = (vis.x - band.x) as usize;
    let x1 = x0 + vis.w as usize;
    let max_a = u32::from(shadow.max_alpha);
    let w2 = w * w;
    let mut alphas = [0u8; 64];
    let col_count = (x1 - x0).min(alphas.len());
    for (i, slot) in alphas[..col_count].iter_mut().enumerate() {
        let sx = vis.x + i as i32;
        let dist = match shadow.side {
            EdgeSide::Left => (shadow.edge_x - 1 - sx).max(0) as u32,
            EdgeSide::Right => (sx - shadow.edge_x).max(0) as u32,
        };
        if dist < w {
            let rem = w - dist;
            let a = (max_a * rem * rem + w2 / 2) / w2;
            *slot = a.min(255) as u8;
        }
    }
    let words = target.words_mut();
    for y in y0..y1 {
        let row = y * stride;
        for (i, &a8) in alphas[..col_count].iter().enumerate() {
            if a8 != 0 {
                let idx = row + x0 + i;
                words[idx] = liuli_text::blend_rgb565_a8_u16(0, words[idx], a8);
            }
        }
    }
}

/// Zero-heap stack-tiled cross-fade blending (`512 B` temporary tile, only allocated on stack
/// when `CrossFade` is active with `feature = "layers"`).
#[cfg(all(feature = "page-transitions", feature = "layers"))]
#[inline(never)]
fn blend_crossfade_tiles<R, F: FontProvider>(
    target: &mut BandTarget<'_>,
    overlay: &LayerSlice<'_, R>,
    stage_vis: Rect,
    alpha8: u8,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<u32, GlyphReadError<F::Error>>
where
    R: SceneResources + ?Sized,
{
    const TILE_W: u32 = 64;
    const TILE_H: u32 = 4;
    let mut tile_words = [0u16; (TILE_W * TILE_H) as usize];

    let band = target.band_rect();
    let stride = band.w as usize;
    let vis_x1 = stage_vis.x.saturating_add_unsigned(stage_vis.w);
    let vis_y1 = stage_vis.y.saturating_add_unsigned(stage_vis.h);
    let mut replayed = 0u32;

    let mut ty = stage_vis.y;
    while ty < vis_y1 {
        let th = ((vis_y1 - ty) as u32).min(TILE_H);
        let mut tx = stage_vis.x;
        while tx < vis_x1 {
            let tw = ((vis_x1 - tx) as u32).min(TILE_W);
            let tile_rect = Rect::new(tx, ty, tw, th);
            let mut tile_target =
                BandTarget::new::<()>(&mut tile_words, tile_rect).expect("fixed crossfade tile");
            replayed += crate::raster::render_slice_with_provider_accel(
                &mut tile_target,
                overlay.cmds,
                overlay.resources,
                fonts,
                blend,
                accel,
                usize::from(overlay.range.0)..usize::from(overlay.range.1),
                Point::zero(),
                tile_rect,
                Some(overlay.cmds.root_bg),
            )?;
            let src = tile_target.words();
            let dst = target.words_mut();
            let tw_usize = tw as usize;
            let dst_x0 = (tx - band.x) as usize;
            let dst_y0 = (ty - band.y) as usize;
            for row in 0..th as usize {
                let s_off = row * tw_usize;
                let d_off = (dst_y0 + row) * stride + dst_x0;
                for col in 0..tw_usize {
                    dst[d_off + col] =
                        liuli_text::blend_rgb565_a8_u16(src[s_off + col], dst[d_off + col], alpha8);
                }
            }
            tx += tw as i32;
        }
        ty += th as i32;
    }

    Ok(replayed)
}

#[cfg(all(test, feature = "page-transitions"))]
mod tests {
    extern crate alloc;
    use alloc::vec;
    use alloc::vec::Vec;

    use embedded_graphics::pixelcolor::Rgb565;
    use liuli_core::geometry::{Rect, rgb565_to_u16};
    use liuli_core::paint::{CommandList, PaintCmd, SliceSceneResources};
    use liuli_core::view::DualTransitionStyle;
    use liuli_text::{FontSet, Lf4Font};

    use super::{DualTransitionFrame, RenderFrame, render_frame_band_with_provider_accel};
    use crate::SoftAccel;
    use crate::band::BandTarget;
    use crate::raster::blend_solid;

    const TEST_LF4: &[u8] = include_bytes!("../tests/assets/alarm-body.lf4");

    fn test_fonts() -> FontSet<'static> {
        FontSet::single(Lf4Font::from_bytes(TEST_LF4).unwrap())
    }

    fn solid_page(
        screen: Rect,
        stage: Rect,
        chrome_color: Rgb565,
        stage_color: Rgb565,
        marker_rect: Rect,
        marker_color: Rgb565,
    ) -> CommandList {
        let mut cmds = CommandList::new();
        cmds.screen = screen;
        cmds.root_bg = stage_color;
        // before_stage: top header bar (0..stage.y)
        if stage.y > 0 {
            cmds.push(PaintCmd::FillRect {
                rect: Rect::new(0, 0, screen.w, stage.y as u32),
                clip: screen,
                color: chrome_color,
            })
            .unwrap();
        }
        let stage_start = cmds.count as u16;
        // inside stage: marker rect
        cmds.push(PaintCmd::FillRect {
            rect: marker_rect,
            clip: stage,
            color: marker_color,
        })
        .unwrap();
        let stage_end = cmds.count as u16;
        // after_stage: bottom chrome strip if stage ends above screen bottom
        let stage_bottom = stage.y + stage.h as i32;
        if stage_bottom < screen.h as i32 {
            cmds.push(PaintCmd::FillRect {
                rect: Rect::new(
                    0,
                    stage_bottom,
                    screen.w,
                    (screen.h as i32 - stage_bottom) as u32,
                ),
                clip: screen,
                color: chrome_color,
            })
            .unwrap();
        }
        cmds.stage_rect = stage;
        cmds.stage_range = (stage_start, stage_end);
        cmds
    }

    fn render_full(
        frame: &RenderFrame<'_, SliceSceneResources<'static>>,
        screen: Rect,
        band_h: u32,
    ) -> Vec<u16> {
        let fonts = test_fonts();
        let mut fb = vec![0u16; (screen.w * screen.h) as usize];
        let mut y = 0i32;
        while y < screen.h as i32 {
            let bh = ((screen.h as i32 - y) as u32).min(band_h);
            let band_rect = Rect::new(0, y, screen.w, bh);
            let mut scratch = vec![0u16; (screen.w * bh) as usize];
            let mut target = BandTarget::new::<()>(&mut scratch, band_rect).unwrap();
            render_frame_band_with_provider_accel(
                &mut target,
                frame,
                &fonts,
                blend_solid,
                &mut SoftAccel,
            )
            .unwrap();
            let dst_off = (y as usize) * (screen.w as usize);
            fb[dst_off..dst_off + scratch.len()].copy_from_slice(&scratch);
            y += bh as i32;
        }
        fb
    }

    #[test]
    fn push_left_preserves_stationary_chrome_and_slides_both_pages() {
        let screen = Rect::new(0, 0, 40, 30);
        let stage = Rect::new(0, 6, 40, 18); // y=0..6 top chrome, y=6..24 stage, y=24..30 bottom chrome
        let chrome_c = Rgb565::new(0, 63, 0); // green
        let u_bg = Rgb565::new(31, 0, 0); // red
        let u_mark = Rgb565::new(31, 63, 0); // yellow
        let o_bg = Rgb565::new(0, 0, 31); // blue
        let o_mark = Rgb565::new(31, 63, 31); // white

        // Underlay marker at x=24..32 (at 50% push-left, dx=-20 -> moves to x=4..12)
        let u = solid_page(
            screen,
            stage,
            chrome_c,
            u_bg,
            Rect::new(24, 10, 8, 6),
            u_mark,
        );
        // Overlay marker at x=4..12 (at 50% push-left, dx=+20 -> moves to x=24..32)
        let o = solid_page(
            screen,
            stage,
            chrome_c,
            o_bg,
            Rect::new(4, 10, 8, 6),
            o_mark,
        );
        let res = &SliceSceneResources::EMPTY;

        let dual = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::PushLeft,
            500,
        );
        // Render with band_h=5 so bands straddle top chrome, stage, and bottom chrome!
        let fb = render_full(&RenderFrame::Dual(dual), screen, 5);
        let px = |x: usize, y: usize| fb[y * 40 + x];

        // Top and bottom chrome stay untouched green.
        assert_eq!(px(0, 0), rgb565_to_u16(chrome_c));
        assert_eq!(px(25, 5), rgb565_to_u16(chrome_c));
        assert_eq!(px(10, 24), rgb565_to_u16(chrome_c));
        assert_eq!(px(39, 29), rgb565_to_u16(chrome_c));

        // Left half of stage [0..20) is underlay (red + shifted yellow marker at x=4..12).
        assert_eq!(px(0, 10), rgb565_to_u16(u_bg));
        assert_eq!(px(6, 12), rgb565_to_u16(u_mark));
        assert_eq!(px(19, 12), rgb565_to_u16(u_bg));

        // Right half of stage [20..40) is overlay (blue + shifted white marker at x=24..32).
        assert_eq!(px(20, 10), rgb565_to_u16(o_bg));
        assert_eq!(px(26, 12), rgb565_to_u16(o_mark));
        assert_eq!(px(39, 12), rgb565_to_u16(o_bg));
    }

    #[test]
    fn push_up_and_push_down_clip_cleanly_across_bands() {
        let screen = Rect::new(0, 0, 20, 20);
        let u_bg = Rgb565::new(31, 0, 0);
        let o_bg = Rgb565::new(0, 0, 31);
        let u = solid_page(screen, screen, u_bg, u_bg, Rect::new(0, 0, 0, 0), u_bg);
        let o = solid_page(screen, screen, o_bg, o_bg, Rect::new(0, 0, 0, 0), o_bg);
        let res = &SliceSceneResources::EMPTY;

        let dual_up = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::PushUp,
            500,
        );
        let fb_up = render_full(&RenderFrame::Dual(dual_up), screen, 6);
        assert_eq!(fb_up[0], rgb565_to_u16(u_bg));
        assert_eq!(fb_up[9 * 20], rgb565_to_u16(u_bg));
        assert_eq!(fb_up[10 * 20], rgb565_to_u16(o_bg));
        assert_eq!(fb_up[19 * 20], rgb565_to_u16(o_bg));

        let dual_down = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::PushDown,
            500,
        );
        let fb_down = render_full(&RenderFrame::Dual(dual_down), screen, 6);
        assert_eq!(fb_down[0], rgb565_to_u16(o_bg));
        assert_eq!(fb_down[9 * 20], rgb565_to_u16(o_bg));
        assert_eq!(fb_down[10 * 20], rgb565_to_u16(u_bg));
        assert_eq!(fb_down[19 * 20], rgb565_to_u16(u_bg));
    }

    #[test]
    fn cover_left_applies_parallax_scrim_and_edge_shadow() {
        let screen = Rect::new(0, 0, 40, 20);
        let white = Rgb565::new(31, 63, 31);
        let blue = Rgb565::new(0, 0, 31);
        let u = solid_page(screen, screen, white, white, Rect::new(0, 0, 0, 0), white);
        let o = solid_page(screen, screen, blue, blue, Rect::new(0, 0, 0, 0), blue);
        let res = &SliceSceneResources::EMPTY;

        let dual = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::COVER_LEFT,
            500,
        );
        assert_eq!(dual.underlay.offset.x, -6); // 40 * 300 * 500 / 1_000_000 = 6
        assert_eq!(dual.overlay.offset.x, 20);
        let fb = render_full(&RenderFrame::Dual(dual), screen, 8);
        // Far left of underlay is dimmed by scrim (< white).
        let far_left = fb[10 * 40 + 1];
        assert!(far_left < rgb565_to_u16(white));
        // Just left of the overlay edge (x=19) is even darker due to edge drop shadow!
        let near_edge = fb[10 * 40 + 19];
        assert!(near_edge < far_left);
        // Right half [20..40) is crisp overlay blue without scrim/shadow.
        assert_eq!(fb[10 * 40 + 20], rgb565_to_u16(blue));
        assert_eq!(fb[10 * 40 + 39], rgb565_to_u16(blue));
    }

    #[test]
    fn crossfade_blends_with_layers_or_degrades_cleanly_without_layers() {
        let screen = Rect::new(0, 0, 32, 12);
        let red = Rgb565::new(31, 0, 0);
        let blue = Rgb565::new(0, 0, 31);
        let u = solid_page(screen, screen, red, red, Rect::new(0, 0, 0, 0), red);
        let o = solid_page(screen, screen, blue, blue, Rect::new(0, 0, 0, 0), blue);
        let res = &SliceSceneResources::EMPTY;

        let dual = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::CrossFade,
            500,
        );
        let fb = render_full(&RenderFrame::Dual(dual), screen, 5);
        #[cfg(feature = "layers")]
        {
            // Every pixel should be a purple blend (both red and blue channels non-zero).
            let mid = fb[6 * 32 + 16];
            let r = (mid >> 11) & 31;
            let b = mid & 31;
            assert!((13..=18).contains(&r), "expected ~50% red, got {r}");
            assert!((13..=18).contains(&b), "expected ~50% blue, got {b}");
        }
        #[cfg(not(feature = "layers"))]
        {
            // Without layers, CrossFade degrades cleanly to CoverLeft (overlay on right half).
            assert_eq!(fb[6 * 32 + 20], rgb565_to_u16(blue));
        }
    }

    #[test]
    fn dma_coordinator_steps_dual_transition_frame() {
        use liuli_core::capacity::PresentStatus;
        use liuli_core::damage::DamageSet;

        use crate::dma::{DmaCoordinator, DmaSink, PollOutcome, ReadyBand, StartOutcome};

        struct CaptureDma<'a> {
            width: usize,
            fb: Vec<u16>,
            held: Option<ReadyBand<'a>>,
        }
        impl<'a> DmaSink<'a> for CaptureDma<'a> {
            type Error = ();
            fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, Self::Error> {
                let r = band.meta().rect;
                let px = band.pixels();
                for row in 0..r.h as usize {
                    let dst = (r.y as usize + row) * self.width + r.x as usize;
                    let src = row * r.w as usize;
                    self.fb[dst..dst + r.w as usize].copy_from_slice(&px[src..src + r.w as usize]);
                }
                self.held = Some(band);
                StartOutcome::Started
            }
            fn poll_complete(&mut self) -> PollOutcome<'a, Self::Error> {
                if let Some(band) = self.held.take() {
                    let meta = band.meta();
                    PollOutcome::Completed {
                        slot: meta.slot,
                        frame: meta.frame,
                        seq: meta.seq,
                        band: band.reclaim_unstarted(),
                    }
                } else {
                    PollOutcome::Pending
                }
            }
        }

        let screen = Rect::new(0, 0, 24, 12);
        let red = Rgb565::new(31, 0, 0);
        let blue = Rgb565::new(0, 0, 31);
        let u = solid_page(screen, screen, red, red, Rect::new(0, 0, 0, 0), red);
        let o = solid_page(screen, screen, blue, blue, Rect::new(0, 0, 0, 0), blue);
        let res = &SliceSceneResources::EMPTY;
        let dual = DualTransitionFrame::from_active(
            &o,
            res,
            &u,
            res,
            &o,
            res,
            DualTransitionStyle::PushLeft,
            500,
        );
        let frame = RenderFrame::Dual(dual);
        let mut buf_a = [0u16; 24 * 4];
        let mut buf_b = [0u16; 24 * 4];
        let mut coord = DmaCoordinator::new(&mut buf_a, &mut buf_b);
        let mut dmg = DamageSet::new();
        dmg.mark_full_screen(screen);
        coord.begin_frame::<()>(&dmg, screen, 4).unwrap();
        let mut sink = CaptureDma {
            width: 24,
            fb: vec![0u16; 24 * 12],
            held: None,
        };
        let fonts = test_fonts();
        let mut steps = 0;
        loop {
            steps += 1;
            let (status, _) = coord
                .step_frame_with_accel(&mut sink, &frame, &mut dmg, &fonts, &mut SoftAccel)
                .unwrap();
            if status == PresentStatus::Presented {
                break;
            }
            assert!(steps < 32);
        }
        assert_eq!(sink.fb[6 * 24 + 2], rgb565_to_u16(red));
        assert_eq!(sink.fb[6 * 24 + 20], rgb565_to_u16(blue));
    }
}
