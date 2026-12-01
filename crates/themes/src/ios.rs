//! Apple iOS / Cupertino design language: continuous squircle corners, translucent
//! vibrant bars (`backdrop_radius: 14`, `saturation_q3: 13`), sheet detent root scaling
//! (`scale_permille: 920`), and left-edge interactive swipe-back preemption.

use crate::{ThemeVariant, with_font_id};
use liuli::prelude::*;
use liuli_widgets::{ColorScheme, GlassStyle, Motion, Shape, Theme, rgb8};

pub const IOS_BLUE_LIGHT: Rgb565 = rgb8(0, 122, 255);
pub const IOS_BLUE_DARK: Rgb565 = rgb8(10, 132, 255);
pub const IOS_GREEN_LIGHT: Rgb565 = rgb8(52, 199, 89);
pub const IOS_GREEN_DARK: Rgb565 = rgb8(48, 209, 88);

pub const LIGHT_COLORS: ColorScheme = ColorScheme {
    background: rgb8(242, 242, 247),
    surface: rgb8(255, 255, 255),
    surface_raised: rgb8(255, 255, 255),
    surface_floating: rgb8(249, 249, 251),
    surface_alt: rgb8(229, 229, 234),
    border: rgb8(198, 198, 200),
    border_strong: rgb8(174, 174, 178),
    text: rgb8(0, 0, 0),
    text_muted: rgb8(110, 110, 115),
    text_disabled: rgb8(174, 174, 178),
    accent: IOS_BLUE_LIGHT,
    on_accent: rgb8(255, 255, 255),
    danger: rgb8(255, 59, 48),
    on_danger: rgb8(255, 255, 255),
    success: IOS_GREEN_LIGHT,
    warning: rgb8(255, 149, 0),
    focus: IOS_BLUE_LIGHT,
    overlay: rgb8(0, 0, 0),
    knob: rgb8(255, 255, 255),
    is_dark: false,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

pub const DARK_COLORS: ColorScheme = ColorScheme {
    background: rgb8(0, 0, 0),
    surface: rgb8(28, 28, 30),
    surface_raised: rgb8(44, 44, 46),
    surface_floating: rgb8(36, 36, 38),
    surface_alt: rgb8(44, 44, 46),
    border: rgb8(56, 56, 58),
    border_strong: rgb8(72, 72, 74),
    text: rgb8(255, 255, 255),
    text_muted: rgb8(152, 152, 159),
    text_disabled: rgb8(99, 99, 102),
    accent: IOS_BLUE_DARK,
    on_accent: rgb8(255, 255, 255),
    danger: rgb8(255, 69, 58),
    on_danger: rgb8(255, 255, 255),
    success: IOS_GREEN_DARK,
    warning: rgb8(255, 159, 10),
    focus: IOS_BLUE_DARK,
    overlay: rgb8(255, 255, 255),
    knob: rgb8(255, 255, 255),
    is_dark: true,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

pub static SQUIRCLE_CARD_COMPOSITION: SurfaceComposition = SurfaceComposition {
    outline: Outline::SmoothSurface,
    clip_content: true,
    hit_outline: false,
    mask: Mask::Opaque,
    shadow_source: ShadowSource::Outline,
};

fn paint_ios_hairline_bottom(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role == WidgetPart::Foreground {
        let sil = canvas.body_silhouette();
        if !sil.bounds.is_empty() {
            let (in_l, in_r) = sil.bottom_chord_insets(1);
            let w = sil.bounds.w.saturating_sub(in_l.saturating_add(in_r));
            if w > 0 {
                let line = props.border_color().unwrap_or(props.overlay_color);
                canvas.fill(
                    Rect::new(
                        sil.bounds.x.saturating_add_unsigned(in_l),
                        (sil.bounds.bottom64() as i32 - 1).max(sil.bounds.y),
                        w,
                        1,
                    ),
                    line,
                )?;
            }
        }
    }
    Ok(PaintOverride::Default)
}

pub static IOS_BAR_PAINTER: PartPainter = PartPainter(paint_ios_hairline_bottom);

/// Continuous squircle card surface with smooth corners (`smooth_corners: true`).
#[inline]
pub const fn squircle_surface(variant: ThemeVariant) -> SurfaceStyle {
    let alpha = if variant.is_dark() { 6 } else { 2 };
    SurfaceStyle::FLAT
        .with_composition(&SQUIRCLE_CARD_COMPOSITION)
        .with_shadow(Shadow {
            x: 0,
            y: 2,
            blur: 6,
            opacity: alpha,
            color: Rgb565::new(0, 0, 0),
        })
}

/// Translucent iOS vibrancy bar (`backdrop_radius: 14`, `saturation_q3: 13`, hairline separator).
#[inline]
pub const fn vibrant_bar_surface(variant: ThemeVariant) -> SurfaceStyle {
    let tint = if variant.is_dark() {
        rgb8(30, 30, 34)
    } else {
        rgb8(248, 248, 252)
    };
    SurfaceStyle::FLAT.with_layer(
        Layer::OPAQUE
            .with_backdrop_radius(14)
            .with_tint(tint, 10)
            .with_saturation_q3(13),
    )
}

#[inline]
pub const fn vibrant_bar_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&IOS_BAR_PAINTER))
}

/// Scale the background scene container down to `920` permille when a modal sheet is open.
#[inline]
pub fn apply_sheet_backdrop_scale(
    children: &mut Children<'_, '_>,
    root_content_key: Key,
    sheet_open: bool,
) -> Result<(), BuildError> {
    let scale = if sheet_open { 920 } else { 1000 };
    children.decorate(
        root_content_key,
        SurfaceStyle::FLAT.with_layer(Layer::OPAQUE),
    )?;
    children.animate_layer_transform(root_content_key, 15, 0, scale)
}

/// Attach iOS left-edge swipe-back preemption on a pushed detail view using pixel offset.
#[inline]
pub fn attach_left_edge_swipe_back(
    children: &mut Children<'_, '_>,
    detail_key: Key,
    offset_x: i16,
) -> Result<(), BuildError> {
    let vw = children.viewport_size().width;
    let bezel = if vw > 0 {
        (vw / 14).clamp(10, 24) as u8
    } else {
        24
    };
    children.set_edge_pan(detail_key, EdgeMask::LEFT, bezel)?;
    if offset_x != 0 {
        children.set_offset(detail_key, offset_x, 0)?;
    }
    Ok(())
}

/// Attach viewport-relative iOS left-edge swipe-back preemption (`0..=1050` permille of container width).
#[inline]
pub fn attach_left_edge_swipe_back_permille(
    children: &mut Children<'_, '_>,
    detail_key: Key,
    offset_permille: i16,
    interactive: bool,
) -> Result<(), BuildError> {
    if interactive {
        let vw = children.viewport_size().width;
        let bezel = if vw > 0 {
            (vw / 14).clamp(10, 24) as u8
        } else {
            24
        };
        children.set_edge_pan(detail_key, EdgeMask::LEFT, bezel)?;
    }
    if offset_permille != 0 {
        children.set_layout_motion(
            detail_key,
            LayoutMotion::IDENTITY.with_offset(offset_permille, 0),
        )?;
    }
    Ok(())
}

const IOS_SHAPE: Shape = Shape {
    radius_sm: 8,
    radius_md: 12,
    radius_lg: 16,
    border_width: 0,
    elevated_border_width: 0,
};

pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(DARK_COLORS).with_glass(GlassStyle {
            blur_radius: 14,
            tint_color: Some(rgb8(30, 30, 34)),
            tint_alpha: 10,
            border_color: Some(rgb8(56, 56, 58)),
            border_width: 1,
        })
    } else {
        Theme::LIGHT
            .with_colors(LIGHT_COLORS)
            .with_glass(GlassStyle {
                blur_radius: 14,
                tint_color: Some(rgb8(248, 248, 252)),
                tint_alpha: 10,
                border_color: Some(rgb8(198, 198, 200)),
                border_width: 1,
            })
    };
    let t = base
        .with_shape(IOS_SHAPE)
        .with_shadows(false)
        .with_press_depth(false)
        .with_blur_radius(14)
        .with_motion(Motion {
            state_ms: 170,
            ..Motion::STANDARD
        });
    with_font_id(t, font)
}
