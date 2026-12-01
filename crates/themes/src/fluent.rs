//! Microsoft Fluent 1 & 2 design language: Acrylic backdrop grain + `PlusLighter` blend,
//! Reveal proximity cursor border spotlight (`hover_origin`), and Fluent 2 top-lit gradient border.

use crate::{ThemeVariant, with_font_id};
use liuli::prelude::*;
use liuli_widgets::{ColorScheme, GlassStyle, Motion, Shape, Theme, rgb8};

pub const FLUENT_BLUE_LIGHT: Rgb565 = rgb8(0, 103, 192);
pub const FLUENT_BLUE_DARK: Rgb565 = rgb8(96, 205, 255);

pub const LIGHT_COLORS: ColorScheme = ColorScheme {
    background: rgb8(243, 243, 243),
    surface: rgb8(255, 255, 255),
    surface_raised: rgb8(252, 252, 252),
    surface_floating: rgb8(249, 249, 249),
    surface_alt: rgb8(236, 239, 244),
    border: rgb8(226, 226, 228),
    border_strong: rgb8(180, 180, 186),
    text: rgb8(26, 26, 28),
    text_muted: rgb8(96, 96, 102),
    text_disabled: rgb8(160, 160, 166),
    accent: FLUENT_BLUE_LIGHT,
    on_accent: rgb8(255, 255, 255),
    danger: rgb8(196, 43, 28),
    on_danger: rgb8(255, 255, 255),
    success: rgb8(15, 123, 15),
    warning: rgb8(157, 93, 0),
    focus: rgb8(26, 26, 28),
    overlay: rgb8(255, 255, 255),
    knob: rgb8(255, 255, 255),
    is_dark: false,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

pub const DARK_COLORS: ColorScheme = ColorScheme {
    background: rgb8(32, 32, 32),
    surface: rgb8(43, 43, 43),
    surface_raised: rgb8(50, 50, 52),
    surface_floating: rgb8(46, 46, 48),
    surface_alt: rgb8(58, 58, 62),
    border: rgb8(62, 62, 66),
    border_strong: rgb8(96, 96, 102),
    text: rgb8(245, 245, 247),
    text_muted: rgb8(172, 172, 178),
    text_disabled: rgb8(116, 116, 122),
    accent: FLUENT_BLUE_DARK,
    on_accent: rgb8(16, 24, 32),
    danger: rgb8(255, 153, 164),
    on_danger: rgb8(32, 12, 14),
    success: rgb8(108, 203, 95),
    warning: rgb8(252, 225, 0),
    focus: rgb8(245, 245, 247),
    overlay: rgb8(255, 255, 255),
    knob: rgb8(24, 24, 24),
    is_dark: true,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

fn paint_fluent_reveal(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.is_empty() {
        return Ok(PaintOverride::Default);
    }
    #[cfg(feature = "surfaces")]
    {
        // Fluent 2 top-lit elevation stroke (brighter top edge -> softer lower edge).
        let is_dark = props.bg().is_some_and(crate::is_dark_color);
        let top_rim = if is_dark {
            rgb8(118, 122, 130)
        } else {
            rgb8(255, 255, 255)
        };
        let bot_rim = props.border_color().unwrap_or(rgb8(140, 144, 150));
        canvas.body_gradient_border(top_rim, bot_rim, GRADIENT_VERTICAL, 1, 13)?;

        // Fluent Reveal proximity border & subtle spotlight driven by hover_origin.
        if let Some(ho) = canvas.hover_origin() {
            let glow_rim = if is_dark {
                rgb8(255, 255, 255)
            } else {
                props.accent
            };
            let rim_alpha = if canvas.state.hovered { 15 } else { 12 };
            canvas.body_radial_border(ho, 72, glow_rim, rim_alpha, 1)?;
            if canvas.state.hovered {
                canvas.body_radial_gradient(ho, 60, glow_rim, 4, glow_rim, 0)?;
            }
        }
    }
    #[cfg(not(feature = "surfaces"))]
    let _ = part;

    // Selected start-aligned navigation item gets Fluent's 3px x 16px vertical pill accent.
    let left_r = sil
        .effective_corners()
        .top_left
        .max(sil.effective_corners().bottom_left);
    if props.checked()
        && props.text_align() == TextAlign::Start
        && props.bg() != Some(props.accent)
        && sil.bounds.h >= 24
        && left_r <= 8
    {
        let pill_h = 16.min(sil.bounds.h.saturating_sub(8));
        let pill_y = sil.bounds.y + ((sil.bounds.h - pill_h) / 2) as i32;
        canvas.rounded_rect(
            Rect::new(sil.bounds.x + 2, pill_y, 3, pill_h),
            props.accent,
            1,
            None,
            0,
        )?;
    }
    Ok(PaintOverride::Default)
}

fn paint_fluent_control_stroke(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.is_empty() {
        return Ok(PaintOverride::Default);
    }
    #[cfg(feature = "surfaces")]
    {
        let is_dark = props.bg().is_some_and(crate::is_dark_color);
        let top_rim = if canvas.state.focused {
            props.accent
        } else if is_dark {
            rgb8(130, 134, 144)
        } else {
            rgb8(255, 255, 255)
        };
        let bot_rim = props.border_color().unwrap_or(rgb8(152, 152, 160));
        canvas.body_gradient_border(top_rim, bot_rim, GRADIENT_VERTICAL, 1, 14)?;
    }
    #[cfg(not(feature = "surfaces"))]
    let _ = part;
    if canvas.state.focused {
        let (in_l, in_r) = sil.bottom_chord_insets(2);
        let pad_l = in_l.max(2);
        let pad_r = in_r.max(2);
        let w = sil.bounds.w.saturating_sub(pad_l.saturating_add(pad_r));
        if w > 0 {
            canvas.fill(
                Rect::new(
                    sil.bounds.x.saturating_add_unsigned(pad_l),
                    (sil.bounds.bottom64() as i32 - 2).max(sil.bounds.y),
                    w,
                    2,
                ),
                props.accent,
            )?;
        }
    }
    Ok(PaintOverride::Default)
}

pub static FLUENT_REVEAL_PAINTER: PartPainter = PartPainter(paint_fluent_reveal);
pub static FLUENT_CONTROL_PAINTER: PartPainter = PartPainter(paint_fluent_control_stroke);

#[inline]
pub const fn reveal_button_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&FLUENT_REVEAL_PAINTER))
}

#[inline]
pub const fn top_lit_control_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&FLUENT_CONTROL_PAINTER))
}

/// Acrylic translucent panel surface (`backdrop_radius: 16`, `saturation_q3: 10`, `noise_alpha: 3`).
#[inline]
pub const fn acrylic_surface(variant: ThemeVariant) -> SurfaceStyle {
    let tint = if variant.is_dark() {
        rgb8(40, 44, 52)
    } else {
        rgb8(232, 236, 242)
    };
    SurfaceStyle::FLAT.with_layer(
        Layer::OPAQUE
            .with_backdrop_radius(16)
            .with_tint(tint, 8)
            .with_saturation_q3(10)
            .with_noise(3),
    )
}

const FLUENT_SHAPE: Shape = Shape {
    radius_sm: 4,
    radius_md: 4,
    radius_lg: 8,
    border_width: 1,
    elevated_border_width: 1,
};

pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(DARK_COLORS).with_glass(GlassStyle {
            blur_radius: 16,
            tint_color: Some(rgb8(40, 44, 52)),
            tint_alpha: 8,
            border_color: Some(rgb8(76, 78, 84)),
            border_width: 1,
        })
    } else {
        Theme::LIGHT
            .with_colors(LIGHT_COLORS)
            .with_glass(GlassStyle {
                blur_radius: 16,
                tint_color: Some(rgb8(244, 246, 250)),
                tint_alpha: 8,
                border_color: Some(rgb8(216, 218, 224)),
                border_width: 1,
            })
    };
    let parts = liuli_widgets::ComponentParts {
        button: reveal_button_parts(),
        ..liuli_widgets::ComponentParts::DEFAULT
    };
    let t = base
        .with_shape(FLUENT_SHAPE)
        .with_shadows(false)
        .with_press_depth(false)
        .with_blur_radius(16)
        .with_motion(Motion {
            state_ms: 150,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    with_font_id(t, font)
}
