//! Material Design 2 (Shape Theming, Cut Corners, Notched BottomAppBar & Dark Elevation).

use crate::{ThemeVariant, mix_rgb565, with_font_id};
use liuli::prelude::*;
use liuli_widgets::{ColorScheme, ElevationScale, Shape, Theme, rgb8};

pub const PURPLE_600: Rgb565 = rgb8(98, 0, 238);
pub const PURPLE_200: Rgb565 = rgb8(187, 134, 252);
pub const TEAL_200: Rgb565 = rgb8(3, 218, 198);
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
    focus: TEAL_200,
    overlay: PURPLE_600,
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
    overlay: PURPLE_200,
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
        PathVerb::Move(100, 0),
        PathVerb::Line(924, 0),
        PathVerb::Line(1024, 240),
        PathVerb::Line(1024, 784),
        PathVerb::Line(924, 1024),
        PathVerb::Line(100, 1024),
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
    let active = canvas.state.focused || canvas.state.editing;
    let stroke = if active {
        props.accent
    } else {
        props.border_color().unwrap_or(props.overlay_color)
    };
    let bw = if active { 2 } else { 1 };
    let r = (sil.radius.min(255) as u8).max(4);
    canvas.stroke_rounded_rect(sil.bounds, stroke, bw, r)?;
    // Carve top-border gap for floating outline label notch scaled to field/text width.
    if sil.bounds.w >= 48 {
        let txt = canvas.node_text_str();
        let measured = if !txt.is_empty() {
            canvas
                .measure_text_full(
                    FontId::Small12,
                    txt,
                    sil.bounds.w / 2,
                    1,
                    EllipsisMode::End,
                    TextAlign::Start,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width
                .saturating_add(12)
        } else {
            0
        };
        let max_notch = sil.bounds.w.saturating_sub(24).max(16);
        let notch_w = if measured > 0 {
            measured.clamp(28, 72).min(max_notch)
        } else {
            (sil.bounds.w / 4).clamp(28, 56).min(max_notch)
        };
        let inner_bar = notch_w.saturating_sub(8).max(8);
        let gap_bg = props.bg().unwrap_or(rgb8(255, 255, 255));
        canvas.fill(
            Rect::new(sil.bounds.x + 10, sil.bounds.y, notch_w, u32::from(bw) + 1),
            gap_bg,
        )?;
        canvas.fill(
            Rect::new(sil.bounds.x + 14, sil.bounds.y, inner_bar, u32::from(bw)),
            stroke,
        )?;
    }
    Ok(PaintOverride::Default)
}

pub static MD2_OUTLINE_INPUT_PAINTER: PartPainter = PartPainter(paint_md2_outlined_input);

#[inline]
pub const fn outlined_input_parts() -> WidgetPartStyle {
    WidgetPartStyle::new().with_painter(Some(&MD2_OUTLINE_INPUT_PAINTER))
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
};

pub fn theme(variant: ThemeVariant, font: FontId) -> Theme {
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(DARK_COLORS)
    } else {
        Theme::LIGHT.with_colors(LIGHT_COLORS)
    };
    let t = base
        .with_shape(MD2_SHAPE)
        .with_elevations(ElevationScale::SUBTLE)
        .with_shadows(!variant.is_dark())
        .with_press_depth(true);
    with_font_id(t, font)
}
