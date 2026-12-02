//! Touch ink ripple and hover overlay helpers backed by [`PartPainter`] (`design-system` feature).

use liuli::prelude::*;

/// Integer square root rounded down (zero floating-point operations).
#[cfg(feature = "surfaces")]
#[inline]
const fn isqrt_u32(n: u32) -> u32 {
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

/// Paint an origin-anchored expanding ripple while pressed / settling, or a subtle hover tint.
pub fn paint_ink_ripple(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground || !canvas.state.enabled {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.is_empty() {
        return Ok(PaintOverride::Default);
    }
    let color = props.overlay_color;
    let progress = canvas.state_progress(MotionState::Pressed);
    if progress > 0 || canvas.state.pressed {
        let eff_p = if canvas.state.pressed && progress == 0 {
            1000
        } else {
            progress.clamp(0, 1000) as u32
        };
        let alpha = if canvas.state.pressed {
            ((eff_p * 5 + 500) / 1000).clamp(1, 5) as u8
        } else {
            ((eff_p * 4 + 500) / 1000).min(4) as u8
        };
        if alpha > 0 {
            #[cfg(feature = "surfaces")]
            {
                let origin = canvas.state.ink_origin(canvas.size());
                let dx = (origin.x - sil.bounds.x)
                    .max(sil.bounds.right64() as i32 - origin.x)
                    .max(0) as u32;
                let dy = (origin.y - sil.bounds.y)
                    .max(sil.bounds.bottom64() as i32 - origin.y)
                    .max(0) as u32;
                let max_r =
                    isqrt_u32(dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))).max(4);
                let radius = ((max_r * eff_p) / 1000).clamp(2, u16::MAX as u32) as u16;
                canvas.body_ink_disc(origin, radius, color, alpha)?;
            }
            #[cfg(not(feature = "surfaces"))]
            {
                canvas.body_overlay(color, alpha)?;
            }
        }
    } else if canvas.state.hovered {
        canvas.body_overlay(color, 2)?;
    }
    Ok(PaintOverride::Default)
}

/// Static foreground ripple painter suitable for [`WidgetPartStyle::with_painter`].
pub static RIPPLE_PAINTER: PartPainter = PartPainter(paint_ink_ripple);

/// [`WidgetPartStyle`] preconfigured with [`RIPPLE_PAINTER`].
#[inline]
pub const fn ink_part_style() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&RIPPLE_PAINTER))
}

/// Attach MD1-style radial ink ripple and hover overlay feedback to `props` while preserving
/// existing [`WidgetPartStyle`] settings and other independent state-motion channels.
#[inline]
pub const fn with_ink_ripple(
    mut props: NodeProps,
    ripple_color: Rgb565,
    duration_ms: u16,
) -> NodeProps {
    props.overlay_color = ripple_color;
    props.parts = props.parts.with_painter(Some(&RIPPLE_PAINTER));
    if duration_ms == 0 {
        return props;
    }
    let mask = props.state_motion_mask.union(StateMotionMask::PRESSED);
    props.state_motion_channels(mask, duration_ms, Easing::EaseOutCubic)
}
