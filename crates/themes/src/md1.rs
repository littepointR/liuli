//! Material Design 1 (Quantum Paper & Ink): crisp 2dp corners, dual key+ambient
//! elevation lift on press, hard-edge ink ripple, floating underline input, and
//! snackbar-dodging circular FAB.

use crate::{ThemeVariant, with_font_id};
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, ComponentParts, ElevationLevel, ElevationScale, Motion, Shape, Theme, rgb8,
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
    overlay: rgb8(255, 255, 255),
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
};

const MD1_ELEVATIONS: ElevationScale = ElevationScale {
    raised: ElevationLevel::new(0, 2, 3, 6),
    floating: ElevationLevel::new(0, 6, 8, 9),
};

fn paint_md1_ink(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground {
        return Ok(PaintOverride::Default);
    }
    let progress = canvas.state_progress(MotionState::Pressed);
    let active = canvas.state.pressed || progress > 0;
    if !active {
        return Ok(PaintOverride::Default);
    }
    let t = if canvas.state.pressed && progress == 0 {
        650
    } else {
        progress.clamp(150, 1000)
    };
    let sz = canvas.size();
    let max_r = (sz.width.max(sz.height) as i32 * 9 / 10).max(16);
    let r = ((max_r * t) / 1000).clamp(10, u16::MAX as i32) as u16;
    let origin = canvas.state.ink_origin(sz);
    let ink = props.overlay_color;
    let alpha = if canvas.state.pressed {
        9
    } else {
        ((9 * t) / 1000).clamp(1, 9) as u8
    };
    #[cfg(feature = "surfaces")]
    canvas.radial_gradient(part.bounds, origin, r, ink, alpha, ink, 0, props.radius)?;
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
    let sz = canvas.size();
    let w = sz.width;
    let h = sz.height as i32;
    let active = canvas.state.focused || canvas.state.editing;
    let bar_h = if active { 2 } else { 1 };
    let color = if active {
        props.accent
    } else {
        props.border_color().unwrap_or(props.overlay_color)
    };
    canvas.fill(Rect::new(0, (h - bar_h).max(0), w, bar_h as u32), color)?;
    if active {
        // Floating label accent marker on the top-left baseline.
        canvas.fill(Rect::new(6, 2, 18, 2), props.accent)?;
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
    NodeProps {
        width: Length::Px(56),
        height: Length::Px(56),
        radius: 28,
        bg: Some(bg),
        fg,
        accent: bg,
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
    let parts = ComponentParts {
        button: raised_button_parts(),
        ..ComponentParts::DEFAULT
    };
    let t = base
        .with_shape(MD1_SHAPE)
        .with_elevations(MD1_ELEVATIONS)
        .with_shadows(true)
        .with_press_depth(true)
        .with_motion(Motion {
            state_ms: 150,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    with_font_id(t, font)
}
