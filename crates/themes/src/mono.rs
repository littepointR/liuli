//! Embedded 1-bit Monochrome Design System (NUCLEO-U545RE-Q spring & XOR aesthetics):
//! crisp 0-2px radii, 1px structural borders & 1px cleared moats, post-children XOR
//! highlight bars, dual-edge asymmetric spring cursors, and inward press squeeze.

use crate::{ThemeVariant, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, ComponentParts, Density, EffectsConfig, ElevationLevel, ElevationScale,
    InteractionStyle, Motion, Shape, Theme, ThemePreset, rgb8,
};

pub const LIGHT_COLORS: ColorScheme = ColorScheme::MONO_LIGHT;
pub const DARK_COLORS: ColorScheme = ColorScheme::MONO_DARK;

pub const MONO_SHAPE: Shape = Shape::MONO;
pub const MONO_DENSITY: Density = Density::MONO_COMPACT;

pub const MONO_ELEVATIONS_DARK: ElevationScale = ElevationScale::MONO_DARK;
pub const MONO_ELEVATIONS_LIGHT: ElevationScale = ElevationScale::MONO_LIGHT;

pub use liuli_widgets::tokens::MONO_INPUT_PAINTER;

/// Technical reticle frame part style for 1-bit monochrome text/numeric inputs.
#[inline]
pub const fn input_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MONO_INPUT_PAINTER))
}

/// Crisp 1-bit pixel drop-ledge surface (`blur = 0, opacity = 15`).
#[inline]
pub const fn card_surface(variant: ThemeVariant) -> SurfaceStyle {
    let col = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    SurfaceStyle::FLAT.with_shadow(Shadow {
        x: 2,
        y: 2,
        blur: 0,
        opacity: 15,
        color: col,
    })
}

/// Elevated 1-bit floating drop-ledge surface (`blur = 0, opacity = 15`, 3px offset).
#[inline]
pub const fn raised_surface(variant: ThemeVariant) -> SurfaceStyle {
    let col = if variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        rgb8(0, 0, 0)
    };
    SurfaceStyle::FLAT
        .with_shadow(Shadow {
            x: 3,
            y: 3,
            blur: 0,
            opacity: 15,
            color: col,
        })
        .with_press_depth(PressDepth::custom(110, 30, Easing::EaseOutCubic))
}

const fn build_compact_mono_theme(dark: bool) -> Theme {
    let base = if dark {
        Theme::MONO_COMPACT_DARK
    } else {
        Theme::MONO_COMPACT_LIGHT
    };
    let elevations = if dark {
        MONO_ELEVATIONS_DARK
    } else {
        MONO_ELEVATIONS_LIGHT
    };
    Theme::from_parts_and_components(
        StyleSource::with_schema("mono::theme", &Theme::TOKENS),
        ThemePreset::Industrial,
        base.colors,
        MONO_DENSITY,
        MONO_SHAPE,
        base.typography,
        elevations,
        base.glass,
        InteractionStyle::MONO,
        Motion::MONO,
        EffectsConfig::MONO,
        ComponentParts::mono_const(dark),
    )
}

/// Static `.rodata` dark monochrome theme for micro/compact displays (zero stack copy via [`theme_ref`]).
pub static MONO_DARK_THEME: Theme = Theme::MONO_DARK;
/// Static `.rodata` light monochrome theme for micro/compact displays.
pub static MONO_LIGHT_THEME: Theme = Theme::MONO_LIGHT;
/// Static `.rodata` dark monochrome compact theme (wider screens >= 160px).
pub static MONO_COMPACT_DARK_THEME: Theme = build_compact_mono_theme(true);
/// Static `.rodata` light monochrome compact theme (wider screens >= 160px).
pub static MONO_COMPACT_LIGHT_THEME: Theme = build_compact_mono_theme(false);

/// Borrow a static monochrome theme reference without copying `Theme` onto the stack.
#[inline]
pub const fn theme_ref(dark: bool, compact: bool) -> &'static Theme {
    match (dark, compact) {
        (true, false) => &MONO_DARK_THEME,
        (false, false) => &MONO_LIGHT_THEME,
        (true, true) => &MONO_COMPACT_DARK_THEME,
        (false, true) => &MONO_COMPACT_LIGHT_THEME,
    }
}

/// Build the complete Monochrome `Theme` using compact metrics, U545 spring curves,
/// post-children XOR indicators, and 1-bit hardware painters.
pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let dark = variant.is_dark();
    let base = if dark {
        Theme::MONO_COMPACT_DARK
    } else {
        Theme::MONO_COMPACT_LIGHT
    };
    let mut t = base
        .with_density(MONO_DENSITY)
        .with_shape(MONO_SHAPE)
        .with_elevations(if dark {
            MONO_ELEVATIONS_DARK
        } else {
            MONO_ELEVATIONS_LIGHT
        })
        .with_interaction(InteractionStyle::MONO)
        .with_effects(EffectsConfig::MONO)
        .with_motion(Motion::MONO)
        .with_parts(ComponentParts::mono_const(dark));
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("mono::theme", &Theme::TOKENS);
    t
}

/// Helper constructor exposing `ElevationLevel` table reference for monochrome panels.
pub const MONO_RAISED_LEVEL: ElevationLevel = ElevationLevel::new(2, 2, 0, 15);
