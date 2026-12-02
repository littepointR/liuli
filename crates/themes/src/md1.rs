//! Material Design 1 (Quantum Paper & Ink): crisp 2dp corners, dual key+ambient
//! elevation lift on press, hard-edge ink ripple, floating underline input, and
//! snackbar-dodging circular FAB.

use crate::{ThemeVariant, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, ComponentParts, ElevationLevel, ElevationScale, InteractionStyle, Motion,
    PartRule, Shape, Theme, WidgetClass, rgb8,
};

pub const INDIGO_500: Rgb565 = rgb8(63, 81, 181);
pub const INDIGO_700: Rgb565 = rgb8(48, 63, 159);
pub const INDIGO_300: Rgb565 = rgb8(121, 134, 203);
pub const PINK_A200: Rgb565 = rgb8(255, 64, 129);
pub const PINK_A100: Rgb565 = rgb8(255, 128, 171);

pub const LIGHT_COLORS: ColorScheme = ColorScheme {
    background: rgb8(250, 250, 250),
    surface: rgb8(255, 255, 255),
    surface_raised: rgb8(255, 255, 255),
    surface_floating: rgb8(255, 255, 255),
    surface_alt: rgb8(238, 240, 245),
    border: rgb8(224, 224, 224),
    border_strong: rgb8(189, 189, 189),
    text: rgb8(33, 33, 33),
    text_muted: rgb8(117, 117, 117),
    text_disabled: rgb8(158, 158, 158),
    accent: INDIGO_500,
    on_accent: rgb8(255, 255, 255),
    danger: rgb8(211, 47, 47),
    on_danger: rgb8(255, 255, 255),
    success: rgb8(56, 142, 60),
    warning: rgb8(245, 124, 0),
    focus: INDIGO_700,
    overlay: rgb8(0, 0, 0),
    knob: rgb8(255, 255, 255),
    is_dark: false,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

pub const DARK_COLORS: ColorScheme = ColorScheme {
    background: rgb8(33, 33, 33),
    surface: rgb8(48, 48, 48),
    surface_raised: rgb8(66, 66, 66),
    surface_floating: rgb8(66, 66, 66),
    surface_alt: rgb8(56, 56, 62),
    border: rgb8(82, 82, 82),
    border_strong: rgb8(117, 117, 117),
    text: rgb8(250, 250, 250),
    text_muted: rgb8(189, 189, 189),
    text_disabled: rgb8(117, 117, 117),
    accent: INDIGO_300,
    on_accent: rgb8(18, 18, 18),
    danger: rgb8(239, 83, 80),
    on_danger: rgb8(18, 18, 18),
    success: rgb8(102, 187, 106),
    warning: rgb8(255, 167, 38),
    focus: PINK_A100,
    overlay: rgb8(0, 0, 0),
    knob: rgb8(245, 245, 245),
    is_dark: true,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

const MD1_SHAPE: Shape = Shape {
    radius_sm: 2,
    radius_md: 2,
    radius_lg: 2,
    border_width: 0,
    elevated_border_width: 0,
    smooth_corners: false,
};

pub const MD1_ELEVATIONS: ElevationScale = elevations(ThemeVariant::Light);

/// MD1 dual key+ambient elevation table tuned for Light/Dark polarity.
#[inline]
pub const fn elevations(variant: ThemeVariant) -> ElevationScale {
    if variant.is_dark() {
        ElevationScale {
            raised: ElevationLevel::new(0, 2, 3, 9).with_ambient(1, 2, 5),
            floating: ElevationLevel::new(0, 6, 8, 11).with_ambient(2, 4, 6),
        }
    } else {
        ElevationScale {
            raised: ElevationLevel::new(0, 2, 3, 6).with_ambient(1, 2, 3),
            floating: ElevationLevel::new(0, 6, 8, 9).with_ambient(2, 4, 4),
        }
    }
}

fn paint_md1_ink(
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
    let ink = props.overlay_color;
    let progress = canvas.state_progress(MotionState::Pressed);
    let active = canvas.state.pressed || progress > 0;
    if !active {
        if canvas.state.hovered && props.bg().is_none() {
            canvas.body_overlay(ink, 2)?;
        }
        return Ok(PaintOverride::Default);
    }
    let t = if canvas.state.pressed && progress == 0 {
        650
    } else {
        progress.clamp(150, 1000)
    };
    let sz = sil.bounds.size();
    let max_r = (sz.width.max(sz.height) as i32 * 9 / 10).max(16);
    let r = ((max_r * t) / 1000).clamp(10, u16::MAX as i32) as u16;
    let origin = canvas.state.ink_origin(canvas.size());
    let alpha = if canvas.state.pressed {
        9
    } else {
        ((9 * t) / 1000).clamp(1, 9) as u8
    };
    #[cfg(feature = "surfaces")]
    canvas.body_radial_gradient(origin, r, ink, alpha, ink, 0)?;
    #[cfg(not(feature = "surfaces"))]
    let _ = (part, origin, r, ink, alpha);
    Ok(PaintOverride::Default)
}

fn paint_md1_underline_input(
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
    let bar_h = if active { 2u32 } else { 1u32 };
    let color = if active {
        props.accent
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    let (in_l, in_r) = sil.bottom_chord_insets(bar_h);
    let w = sil.bounds.w.saturating_sub(in_l.saturating_add(in_r));
    if w > 0 {
        canvas.fill(
            Rect::new(
                sil.bounds.x.saturating_add_unsigned(in_l),
                (sil.bounds.bottom64() as i32 - bar_h as i32).max(sil.bounds.y),
                w,
                bar_h,
            ),
            color,
        )?;
    }
    Ok(PaintOverride::Default)
}

pub static MD1_INK_PAINTER: PartPainter = PartPainter(paint_md1_ink);
pub static MD1_INPUT_PAINTER: PartPainter = PartPainter(paint_md1_underline_input);

/// Raised Material 1 button part style (quantum ink ripple + 2dp resting / 8dp press lift).
#[inline]
pub const fn raised_button_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MD1_INK_PAINTER))
}

/// Floating-label underline input part style.
#[inline]
pub const fn input_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MD1_INPUT_PAINTER))
}

/// High-contrast MD1 toggle part style across Light & Dark themes.
#[inline]
pub const fn toggle_parts(variant: ThemeVariant) -> WidgetPartStyle {
    if variant.is_dark() {
        WidgetPartStyle::new()
            .with_track_color(rgb8(56, 56, 62))
            .with_track_border(rgb8(136, 136, 144), 1)
            .with_knob_color(rgb8(245, 245, 245))
            .with_knob_border(rgb8(180, 180, 188), 1)
            .with_indicator_color(rgb8(88, 102, 180))
    } else {
        WidgetPartStyle::new()
            .with_track_color(rgb8(130, 134, 142))
            .with_track_border(rgb8(105, 108, 118), 1)
            .with_knob_color(rgb8(255, 255, 255))
            .with_knob_border(rgb8(120, 124, 132), 1)
    }
}

const MD1_LIGHT_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Light),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: raised_button_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: raised_button_parts(),
    },
];

const MD1_DARK_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Dark),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: raised_button_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: raised_button_parts(),
    },
];

/// Crisp 2dp MD1 tab indicator with quantum ink ripple.
#[inline]
pub const fn tab_parts(variant: ThemeVariant) -> WidgetPartStyle {
    let color = if variant.is_dark() {
        PINK_A100
    } else {
        PINK_A200
    };
    WidgetPartStyle::new()
        .with_indicator_layout(IndicatorLayout {
            shape: IndicatorShape::Bottom,
            span: IndicatorSpan::Control,
            thickness: 2,
            edge_offset: 0,
        })
        .with_indicator_radius(0)
        .with_indicator_motion(IndicatorMotion::Slide)
        .with_indicator_color(color)
        .with_painter(Some(&MD1_INK_PAINTER))
}

/// Dual-shadow MD1 surface with z-lift on press (`2dp -> 8dp`).
#[inline]
pub const fn raised_surface(variant: ThemeVariant) -> SurfaceStyle {
    let key_alpha = if variant.is_dark() { 9 } else { 6 };
    let amb_alpha = if variant.is_dark() { 5 } else { 3 };
    SurfaceStyle::FLAT
        .with_dual_shadow(
            Shadow {
                x: 0,
                y: 2,
                blur: 3,
                opacity: key_alpha,
                color: Rgb565::new(0, 0, 0),
            },
            Shadow {
                x: 0,
                y: 1,
                blur: 2,
                opacity: amb_alpha,
                color: Rgb565::new(0, 0, 0),
            },
        )
        .with_press_depth(PressDepth::lift(140, 4, Easing::EaseOutCubic))
}

/// Circular 56x56 FAB dual-shadow surface with extra lift (`6dp -> 12dp`).
#[inline]
pub const fn fab_surface(variant: ThemeVariant) -> SurfaceStyle {
    let key_alpha = if variant.is_dark() { 11 } else { 8 };
    let amb_alpha = if variant.is_dark() { 6 } else { 4 };
    SurfaceStyle::FLAT
        .with_dual_shadow(
            Shadow {
                x: 0,
                y: 5,
                blur: 8,
                opacity: key_alpha,
                color: Rgb565::new(0, 0, 0),
            },
            Shadow {
                x: 0,
                y: 2,
                blur: 4,
                opacity: amb_alpha,
                color: Rgb565::new(0, 0, 0),
            },
        )
        .with_press_depth(PressDepth::lift(140, 5, Easing::EaseOutCubic))
}

/// Quantum paper card surface (2dp flat sheet + crisp shadow).
#[inline]
pub const fn card_surface(variant: ThemeVariant) -> SurfaceStyle {
    let key_alpha = if variant.is_dark() { 8 } else { 4 };
    let amb_alpha = if variant.is_dark() { 4 } else { 2 };
    SurfaceStyle::FLAT.with_dual_shadow(
        Shadow {
            x: 0,
            y: 2,
            blur: 4,
            opacity: key_alpha,
            color: Rgb565::new(0, 0, 0),
        },
        Shadow {
            x: 0,
            y: 1,
            blur: 2,
            opacity: amb_alpha,
            color: Rgb565::new(0, 0, 0),
        },
    )
}

/// FAB `NodeProps` (Pink A200 light / Pink A100 dark, 56x56 circular).
#[inline]
pub fn fab_props(variant: ThemeVariant, font: FontId) -> NodeProps {
    let bg = if variant.is_dark() {
        PINK_A100
    } else {
        PINK_A200
    };
    let fg = if variant.is_dark() {
        rgb8(18, 18, 18)
    } else {
        rgb8(255, 255, 255)
    };
    let overlay_color = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    NodeProps {
        geometry: Some(&WidgetGeometry::DIAL),
        width: Length::Px(56),
        height: Length::Px(56),
        radius: 28,
        bg: Some(bg),
        fg,
        accent: bg,
        overlay_color,
        font,
        text: TextRef::Static("+"),
        focusable: true,
        clickable: true,
        ..NodeProps::new()
    }
    .state_motion_channels(StateMotionMask::PRESSED, 160, Easing::EaseOutCubic)
}

/// Build the complete Material Design 1 `Theme`.
pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(DARK_COLORS)
    } else {
        Theme::LIGHT.with_colors(LIGHT_COLORS)
    };
    let ink = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    let parts = ComponentParts {
        rules: if variant.is_dark() {
            MD1_DARK_RULES
        } else {
            MD1_LIGHT_RULES
        },
        button: raised_button_parts(),
        tab: tab_parts(variant),
        text_input: input_parts(),
        ..ComponentParts::DEFAULT
    };
    let mut t = base
        .with_shape(MD1_SHAPE)
        .with_elevations(elevations(variant))
        .with_shadows(true)
        .with_press_depth(true)
        .with_glass_blur(false)
        .with_interaction(
            if variant.is_dark() {
                InteractionStyle::DARK
            } else {
                InteractionStyle::LIGHT
            }
            .with_press_surface(PressFeedback::None)
            .with_press_accent(PressFeedback::None)
            .with_ink_color(Some(ink)),
        )
        .with_motion(Motion {
            state_ms: 150,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("md1::theme", &Theme::TOKENS);
    t
}
