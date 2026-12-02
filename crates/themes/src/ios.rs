//! Apple iOS / Cupertino design language: continuous squircle corners, translucent
//! vibrant bars (`backdrop_radius: 14`, `saturation_q3: 13`), sheet detent root scaling
//! (`scale_permille: 920`), and left-edge interactive swipe-back preemption.

use crate::{ThemeVariant, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, ComponentParts, GlassStyle, InteractionStyle, Motion, PartRule, Shape, Theme,
    WidgetClass, rgb8,
};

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
    overlay: rgb8(0, 0, 0),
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
                let line = props.border_color().unwrap_or(props.fg);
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

fn paint_ios_search_input(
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
    let active = canvas.state.focused || canvas.state.editing || canvas.state.checked;
    let stroke = if active {
        props.accent
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    canvas.body_surface(None, Some(stroke), 1)?;
    Ok(PaintOverride::Default)
}

pub static IOS_BAR_PAINTER: PartPainter = PartPainter(paint_ios_hairline_bottom);
pub static IOS_INPUT_PAINTER: PartPainter = PartPainter(paint_ios_search_input);

/// Bordered Cupertino squircle input with subtle hairline resting border and `1px` accent ring when active.
#[inline]
pub const fn input_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&IOS_INPUT_PAINTER))
}

/// High-contrast Cupertino toggle part style across Light & Dark themes.
#[inline]
pub const fn toggle_parts(variant: ThemeVariant) -> WidgetPartStyle {
    if variant.is_dark() {
        WidgetPartStyle::new()
            .with_track_color(rgb8(56, 56, 60))
            .with_track_border(rgb8(136, 136, 144), 1)
            .with_knob_color(rgb8(255, 255, 255))
            .with_knob_border(rgb8(180, 180, 188), 1)
            .with_indicator_color(rgb8(28, 144, 60))
    } else {
        WidgetPartStyle::new()
            .with_track_color(rgb8(132, 132, 138))
            .with_track_border(rgb8(108, 108, 114), 1)
            .with_knob_color(rgb8(255, 255, 255))
            .with_knob_border(rgb8(120, 120, 126), 1)
            .with_indicator_color(rgb8(30, 146, 62))
    }
}

const IOS_LIGHT_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Light),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: vibrant_bar_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: vibrant_bar_parts(),
    },
];

const IOS_DARK_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Dark),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: vibrant_bar_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: vibrant_bar_parts(),
    },
];

/// Cupertino sliding segmented capsule tab style.
#[inline]
pub const fn tab_parts(variant: ThemeVariant) -> WidgetPartStyle {
    let (ind_col, track_col) = if variant.is_dark() {
        (rgb8(99, 99, 102), DARK_COLORS.surface_alt)
    } else {
        (rgb8(255, 255, 255), LIGHT_COLORS.surface_alt)
    };
    WidgetPartStyle::new()
        .with_indicator_layout(IndicatorLayout {
            shape: IndicatorShape::Fill,
            span: IndicatorSpan::Control,
            thickness: 0,
            edge_offset: 2,
        })
        .with_indicator_inset(2)
        .with_indicator_radius(7)
        .with_indicator_motion(IndicatorMotion::Slide)
        .with_indicator_color(ind_col)
        .with_track_color(track_col)
}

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

const IOS_SHAPE: Shape = Shape {
    radius_sm: 8,
    radius_md: 12,
    radius_lg: 16,
    border_width: 0,
    elevated_border_width: 0,
    smooth_corners: true,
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
    let ink = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    let parts = ComponentParts {
        rules: if variant.is_dark() {
            IOS_DARK_RULES
        } else {
            IOS_LIGHT_RULES
        },
        tab: tab_parts(variant),
        text_input: input_parts(),
        ..ComponentParts::DEFAULT
    };
    let mut t = base
        .with_shape(IOS_SHAPE)
        .with_shadows(false)
        .with_press_depth(false)
        .with_blur_radius(14)
        .with_interaction(
            if variant.is_dark() {
                InteractionStyle::DARK
            } else {
                InteractionStyle::LIGHT
            }
            .with_ink_color(Some(ink)),
        )
        .with_motion(Motion {
            state_ms: 170,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("ios::theme", &Theme::TOKENS);
    t
}
