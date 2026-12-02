//! Microsoft Fluent 1 & 2 design language: Acrylic backdrop grain + `PlusLighter` blend,
//! Reveal proximity cursor border spotlight (`hover_origin`), and Fluent 2 top-lit gradient border.

use crate::{ThemeVariant, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, GlassStyle, InteractionStyle, Motion, PartRule, Shape, Theme, WidgetClass, rgb8,
};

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
    overlay: rgb8(0, 0, 0),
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
    overlay: rgb8(0, 0, 0),
    knob: rgb8(245, 245, 245),
    is_dark: true,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

fn paint_fluent_reveal_impl(
    is_dark: bool,
    is_nav_item: bool,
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
        // Fluent 2 top-lit elevation stroke applies to filled controls (`bg.is_some()`), never Ghost/Outline.
        if props.bg().is_some() {
            let top_rim = if is_dark {
                rgb8(118, 122, 130)
            } else {
                rgb8(255, 255, 255)
            };
            let bot_rim = props.border_color().unwrap_or(rgb8(140, 144, 150));
            canvas.body_gradient_border(top_rim, bot_rim, GRADIENT_VERTICAL, 1, 13)?;
        }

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
    let _ = (is_dark, part);

    if is_nav_item && props.checked() && sil.bounds.h >= 16 {
        let pill_h = 16.min(sil.bounds.h.saturating_sub(8).max(4));
        let pill_y = sil.bounds.y + ((sil.bounds.h - pill_h) / 2) as i32;
        let pill_col = if props.bg() == Some(props.accent) {
            props.fg
        } else {
            props.accent
        };
        let pill_x = if props.is_rtl() {
            sil.bounds.right64() as i32 - 5
        } else {
            sil.bounds.x + 2
        };
        canvas.rounded_rect(Rect::new(pill_x, pill_y, 3, pill_h), pill_col, 1, None, 0)?;
    }
    Ok(PaintOverride::Default)
}

fn paint_fluent_reveal_light(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_reveal_impl(false, false, part, props, canvas)
}

fn paint_fluent_reveal_dark(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_reveal_impl(true, false, part, props, canvas)
}

fn paint_fluent_nav_item_light(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_reveal_impl(false, true, part, props, canvas)
}

fn paint_fluent_nav_item_dark(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_reveal_impl(true, true, part, props, canvas)
}

fn paint_fluent_control_impl(
    is_dark: bool,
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
    #[cfg(feature = "surfaces")]
    if props.bg().is_some() {
        let top_rim = if active {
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
    let _ = (is_dark, part);
    if active {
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

fn paint_fluent_control_light(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_control_impl(false, part, props, canvas)
}

fn paint_fluent_control_dark(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_fluent_control_impl(true, part, props, canvas)
}

pub static FLUENT_REVEAL_LIGHT_PAINTER: PartPainter = PartPainter(paint_fluent_reveal_light);
pub static FLUENT_REVEAL_DARK_PAINTER: PartPainter = PartPainter(paint_fluent_reveal_dark);
pub static FLUENT_NAV_ITEM_LIGHT_PAINTER: PartPainter = PartPainter(paint_fluent_nav_item_light);
pub static FLUENT_NAV_ITEM_DARK_PAINTER: PartPainter = PartPainter(paint_fluent_nav_item_dark);
pub static FLUENT_CONTROL_LIGHT_PAINTER: PartPainter = PartPainter(paint_fluent_control_light);
pub static FLUENT_CONTROL_DARK_PAINTER: PartPainter = PartPainter(paint_fluent_control_dark);

#[inline]
pub const fn reveal_button_parts_for(variant: ThemeVariant) -> WidgetPartStyle {
    let painter = if variant.is_dark() {
        &FLUENT_REVEAL_DARK_PAINTER
    } else {
        &FLUENT_REVEAL_LIGHT_PAINTER
    };
    WidgetPartStyle::new().with_painter(Some(painter))
}

#[inline]
pub const fn reveal_button_parts() -> WidgetPartStyle {
    reveal_button_parts_for(ThemeVariant::Light)
}

/// Fluent 2 navigation/list row part style (`3px x 16px` vertical accent pill when selected + Reveal hover).
#[inline]
pub const fn nav_item_parts(variant: ThemeVariant) -> WidgetPartStyle {
    let painter = if variant.is_dark() {
        &FLUENT_NAV_ITEM_DARK_PAINTER
    } else {
        &FLUENT_NAV_ITEM_LIGHT_PAINTER
    };
    WidgetPartStyle::new().with_painter(Some(painter))
}

#[inline]
pub const fn top_lit_control_parts_for(variant: ThemeVariant) -> WidgetPartStyle {
    let painter = if variant.is_dark() {
        &FLUENT_CONTROL_DARK_PAINTER
    } else {
        &FLUENT_CONTROL_LIGHT_PAINTER
    };
    WidgetPartStyle::new().with_painter(Some(painter))
}

#[inline]
pub const fn top_lit_control_parts() -> WidgetPartStyle {
    top_lit_control_parts_for(ThemeVariant::Light)
}

/// Fluent 2 3px inset rounded pill tab indicator.
#[inline]
pub const fn tab_parts(variant: ThemeVariant) -> WidgetPartStyle {
    let color = if variant.is_dark() {
        FLUENT_BLUE_DARK
    } else {
        FLUENT_BLUE_LIGHT
    };
    WidgetPartStyle::new()
        .with_indicator_layout(IndicatorLayout {
            shape: IndicatorShape::Bottom,
            span: IndicatorSpan::Content,
            thickness: 3,
            edge_offset: 0,
        })
        .with_indicator_inset(4)
        .with_indicator_radius(2)
        .with_indicator_motion(IndicatorMotion::Slide)
        .with_indicator_color(color)
}

/// High-contrast Fluent 2 toggle part style across Light & Dark themes.
#[inline]
pub const fn toggle_parts(variant: ThemeVariant) -> WidgetPartStyle {
    if variant.is_dark() {
        WidgetPartStyle::new()
            .with_track_color(rgb8(54, 54, 60))
            .with_track_border(rgb8(150, 152, 160), 1)
            .with_knob_color(rgb8(245, 245, 245))
            .with_knob_border(rgb8(184, 186, 192), 1)
            .with_indicator_color(rgb8(0, 120, 212))
    } else {
        WidgetPartStyle::new()
            .with_track_color(rgb8(130, 132, 138))
            .with_track_border(rgb8(98, 100, 108), 1)
            .with_knob_color(rgb8(255, 255, 255))
            .with_knob_border(rgb8(116, 118, 124), 1)
    }
}

const FLUENT_LIGHT_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Light),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: nav_item_parts(ThemeVariant::Light),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: nav_item_parts(ThemeVariant::Light),
    },
];

const FLUENT_DARK_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Dark),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: nav_item_parts(ThemeVariant::Dark),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: nav_item_parts(ThemeVariant::Dark),
    },
];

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
    smooth_corners: false,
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
        rules: if variant.is_dark() {
            FLUENT_DARK_RULES
        } else {
            FLUENT_LIGHT_RULES
        },
        button: reveal_button_parts_for(variant),
        tab: tab_parts(variant),
        text_input: top_lit_control_parts_for(variant),
        ..liuli_widgets::ComponentParts::DEFAULT
    };
    let ink = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    let mut t = base
        .with_shape(FLUENT_SHAPE)
        .with_shadows(false)
        .with_press_depth(false)
        .with_blur_radius(16)
        .with_glass_blur(true)
        .with_proximity_radius(72)
        .with_interaction(
            if variant.is_dark() {
                InteractionStyle::DARK
            } else {
                InteractionStyle::LIGHT
            }
            .with_proximity_radius(72)
            .with_ink_color(Some(ink)),
        )
        .with_motion(Motion {
            state_ms: 150,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("fluent::theme", &Theme::TOKENS);
    t
}
