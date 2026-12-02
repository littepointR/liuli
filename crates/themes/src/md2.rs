//! Material Design 2 (Shape Theming, Cut Corners, Notched BottomAppBar & Dark Elevation).

use crate::{ThemeVariant, mix_rgb565, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, ComponentParts, ElevationScale, InteractionStyle, Motion, PartRule, Shape, Theme,
    WidgetClass, rgb8,
};

pub const PURPLE_600: Rgb565 = rgb8(98, 0, 238);
pub const PURPLE_200: Rgb565 = rgb8(187, 134, 252);
pub const TEAL_200: Rgb565 = rgb8(3, 218, 198);
pub const TEAL_700: Rgb565 = rgb8(1, 135, 134);
pub const DARK_BASE: Rgb565 = rgb8(18, 18, 18);

pub const LIGHT_COLORS: ColorScheme = ColorScheme {
    background: rgb8(245, 245, 247),
    surface: rgb8(255, 255, 255),
    surface_raised: rgb8(255, 255, 255),
    surface_floating: rgb8(255, 255, 255),
    surface_alt: rgb8(237, 231, 246),
    border: rgb8(210, 206, 218),
    border_strong: PURPLE_600,
    text: rgb8(24, 24, 28),
    text_muted: rgb8(102, 102, 110),
    text_disabled: rgb8(158, 158, 166),
    accent: PURPLE_600,
    on_accent: rgb8(255, 255, 255),
    danger: rgb8(176, 0, 32),
    on_danger: rgb8(255, 255, 255),
    success: rgb8(0, 137, 123),
    warning: rgb8(245, 124, 0),
    focus: TEAL_700,
    overlay: rgb8(0, 0, 0),
    knob: rgb8(255, 255, 255),
    is_dark: false,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

pub const DARK_COLORS: ColorScheme = ColorScheme {
    background: DARK_BASE,
    surface: rgb8(35, 35, 35),
    surface_raised: rgb8(39, 39, 39),
    surface_floating: rgb8(46, 46, 46),
    surface_alt: rgb8(44, 44, 44),
    border: rgb8(64, 60, 72),
    border_strong: PURPLE_200,
    text: rgb8(242, 242, 246),
    text_muted: rgb8(176, 174, 184),
    text_disabled: rgb8(116, 116, 124),
    accent: PURPLE_200,
    on_accent: rgb8(18, 12, 28),
    danger: rgb8(207, 102, 121),
    on_danger: rgb8(18, 12, 14),
    success: TEAL_200,
    warning: rgb8(255, 183, 77),
    focus: TEAL_200,
    overlay: rgb8(0, 0, 0),
    knob: rgb8(245, 245, 248),
    is_dark: true,
    color_mode: liuli_widgets::ColorMode::FullColor,
};

/// Compute MD2 dark-theme elevation surface overlay (`#121212` + semi-transparent white).
#[inline]
pub fn dark_elevation_surface(dp: u8) -> Rgb565 {
    let pct = match dp {
        0 => 0,
        1 => 50,
        2 => 70,
        3 => 80,
        4 => 90,
        6 => 110,
        8 => 120,
        12 => 140,
        _ => 150,
    };
    mix_rgb565(DARK_BASE, rgb8(255, 255, 255), pct)
}

/// 45° chamfered octagon button path in normalized `0..=1024` view-box units.
/// With `hit_outline: true`, pointer taps outside the beveled corner miss accurately.
static CUT_BUTTON_PREPARED: PreparedPath<8> = match PreparedPath::prepare(
    &[
        PathVerb::Move(120, 0),
        PathVerb::Line(904, 0),
        PathVerb::Line(1024, 240),
        PathVerb::Line(1024, 784),
        PathVerb::Line(904, 1024),
        PathVerb::Line(120, 1024),
        PathVerb::Line(0, 784),
        PathVerb::Line(0, 240),
        PathVerb::Close,
    ],
    1,
) {
    Ok(p) => p,
    Err(_) => panic!("valid cut-button path"),
};

static CUT_CARD_PREPARED: PreparedPath<8> = match PreparedPath::prepare(
    &[
        PathVerb::Move(80, 0),
        PathVerb::Line(944, 0),
        PathVerb::Line(1024, 80),
        PathVerb::Line(1024, 944),
        PathVerb::Line(944, 1024),
        PathVerb::Line(80, 1024),
        PathVerb::Line(0, 944),
        PathVerb::Line(0, 80),
        PathVerb::Close,
    ],
    1,
) {
    Ok(p) => p,
    Err(_) => panic!("valid cut-card path"),
};

/// Notched BottomAppBar path featuring a top-center cradle cutout around a docked FAB.
static NOTCHED_BAR_PREPARED: PreparedPath<24> = match PreparedPath::prepare(
    &[
        PathVerb::Move(0, 0),
        PathVerb::Line(368, 0),
        PathVerb::Quad((412, 0), (432, 220)),
        PathVerb::Quad((512, 620), (592, 220)),
        PathVerb::Quad((612, 0), (656, 0)),
        PathVerb::Line(1024, 0),
        PathVerb::Line(1024, 1024),
        PathVerb::Line(0, 1024),
        PathVerb::Close,
    ],
    4,
) {
    Ok(p) => p,
    Err(_) => panic!("valid notched bar path"),
};

pub static CUT_BUTTON_PATH: Path<'static> = CUT_BUTTON_PREPARED.path();
pub static CUT_CARD_PATH: Path<'static> = CUT_CARD_PREPARED.path();
pub static NOTCHED_BAR_PATH: Path<'static> = NOTCHED_BAR_PREPARED.path();

pub static CUT_BUTTON_COMPOSITION: SurfaceComposition = SurfaceComposition {
    outline: Outline::Path(&CUT_BUTTON_PATH, FillRule::NonZero),
    clip_content: true,
    hit_outline: true,
    mask: Mask::Opaque,
    shadow_source: ShadowSource::Outline,
};

pub static CUT_CARD_COMPOSITION: SurfaceComposition = SurfaceComposition {
    outline: Outline::Path(&CUT_CARD_PATH, FillRule::NonZero),
    clip_content: true,
    hit_outline: false,
    mask: Mask::Opaque,
    shadow_source: ShadowSource::Outline,
};

pub static NOTCHED_BAR_COMPOSITION: SurfaceComposition = SurfaceComposition {
    outline: Outline::Path(&NOTCHED_BAR_PATH, FillRule::NonZero),
    clip_content: true,
    hit_outline: true,
    mask: Mask::Opaque,
    shadow_source: ShadowSource::Outline,
};

fn paint_md2_outlined_input(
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
    let bw = if active { 2 } else { 1 };
    let r = sil.radius.min(255) as u8;
    canvas.stroke_rounded_rect(sil.bounds, stroke, bw, r)?;
    Ok(PaintOverride::Default)
}

fn paint_md2_ripple(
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
        600
    } else {
        progress.clamp(140, 1000)
    };
    let sz = sil.bounds.size();
    let max_r = (sz.width.max(sz.height) as i32 * 85 / 100).max(14);
    let r = ((max_r * t) / 1000).clamp(10, u16::MAX as i32) as u16;
    let origin = canvas.state.ink_origin(canvas.size());
    let alpha = if canvas.state.pressed {
        8
    } else {
        ((8 * t) / 1000).clamp(1, 8) as u8
    };
    #[cfg(feature = "surfaces")]
    canvas.body_radial_gradient(origin, r, ink, alpha, ink, 0)?;
    #[cfg(not(feature = "surfaces"))]
    let _ = (origin, r, alpha);
    Ok(PaintOverride::Default)
}

pub static MD2_OUTLINE_INPUT_PAINTER: PartPainter = PartPainter(paint_md2_outlined_input);
pub static MD2_RIPPLE_PAINTER: PartPainter = PartPainter(paint_md2_ripple);

#[inline]
pub const fn ripple_button_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MD2_RIPPLE_PAINTER))
}

#[inline]
pub const fn outlined_input_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MD2_OUTLINE_INPUT_PAINTER))
}

/// High-contrast MD2 toggle part style across Light & Dark themes.
#[inline]
pub const fn toggle_parts(variant: ThemeVariant) -> WidgetPartStyle {
    if variant.is_dark() {
        WidgetPartStyle::new()
            .with_track_color(rgb8(54, 52, 62))
            .with_track_border(rgb8(136, 132, 148), 1)
            .with_knob_color(rgb8(245, 245, 248))
            .with_knob_border(rgb8(180, 176, 192), 1)
            .with_indicator_color(rgb8(118, 66, 196))
    } else {
        WidgetPartStyle::new()
            .with_track_color(rgb8(130, 126, 138))
            .with_track_border(rgb8(102, 98, 110), 1)
            .with_knob_color(rgb8(255, 255, 255))
            .with_knob_border(rgb8(116, 112, 124), 1)
    }
}

const MD2_LIGHT_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Light),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: ripple_button_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: ripple_button_parts(),
    },
];

const MD2_DARK_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::TOGGLE,
        parts: toggle_parts(ThemeVariant::Dark),
    },
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: ripple_button_parts(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: ripple_button_parts(),
    },
];

/// MD2 3px content-width pill-top tab indicator with bounded radial ink ripple.
#[inline]
pub const fn tab_parts(variant: ThemeVariant) -> WidgetPartStyle {
    let color = if variant.is_dark() {
        PURPLE_200
    } else {
        PURPLE_600
    };
    WidgetPartStyle::new()
        .with_indicator_layout(IndicatorLayout {
            shape: IndicatorShape::Bottom,
            span: IndicatorSpan::Content,
            thickness: 3,
            edge_offset: 0,
        })
        .with_indicator_radius(2)
        .with_indicator_motion(IndicatorMotion::Slide)
        .with_indicator_color(color)
        .with_painter(Some(&MD2_RIPPLE_PAINTER))
}

#[inline]
pub const fn cut_button_surface(variant: ThemeVariant) -> SurfaceStyle {
    let alpha = if variant.is_dark() { 8 } else { 4 };
    SurfaceStyle::FLAT
        .with_composition(&CUT_BUTTON_COMPOSITION)
        .with_shadow(Shadow {
            x: 0,
            y: 2,
            blur: 4,
            opacity: alpha,
            color: Rgb565::new(0, 0, 0),
        })
}

#[inline]
pub const fn cut_card_surface(variant: ThemeVariant) -> SurfaceStyle {
    let alpha = if variant.is_dark() { 8 } else { 4 };
    SurfaceStyle::FLAT
        .with_composition(&CUT_CARD_COMPOSITION)
        .with_shadow(Shadow {
            x: 0,
            y: 2,
            blur: 5,
            opacity: alpha,
            color: Rgb565::new(0, 0, 0),
        })
}

#[inline]
pub const fn notched_bar_surface(variant: ThemeVariant) -> SurfaceStyle {
    let alpha = if variant.is_dark() { 10 } else { 5 };
    SurfaceStyle::FLAT
        .with_composition(&NOTCHED_BAR_COMPOSITION)
        .with_shadow(Shadow {
            x: 0,
            y: -2,
            blur: 6,
            opacity: alpha,
            color: Rgb565::new(0, 0, 0),
        })
}

const MD2_SHAPE: Shape = Shape {
    radius_sm: 4,
    radius_md: 6,
    radius_lg: 8,
    border_width: 1,
    elevated_border_width: 0,
    smooth_corners: false,
};

pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(DARK_COLORS)
    } else {
        Theme::LIGHT.with_colors(LIGHT_COLORS)
    };
    let ink = if variant.is_dark() {
        PURPLE_200
    } else {
        PURPLE_600
    };
    let parts = ComponentParts {
        rules: if variant.is_dark() {
            MD2_DARK_RULES
        } else {
            MD2_LIGHT_RULES
        },
        button: ripple_button_parts(),
        tab: tab_parts(variant),
        text_input: outlined_input_parts(),
        ..ComponentParts::DEFAULT
    };
    let mut t = base
        .with_shape(MD2_SHAPE)
        .with_elevations(ElevationScale::SUBTLE)
        .with_shadows(!variant.is_dark())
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
            state_ms: 160,
            ..Motion::STANDARD
        })
        .with_parts(parts);
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("md2::theme", &Theme::TOKENS);
    t
}
