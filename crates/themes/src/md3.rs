//! Material Design 3 (Material You): algorithmic seed tonal palette generation,
//! zero-shadow tonal surface hierarchy, pill corner morphing, and soft radial ripple.

use crate::{ThemeVariant, mix_rgb565, rgb565_to_rgb8, with_font_id};
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;
use liuli_widgets::{
    ColorScheme, InteractionStyle, Motion, PartRule, Shape, Theme, WidgetClass, rgb8,
};

/// Generated Material You color roles derived deterministically from an arbitrary RGB565 seed.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Md3Scheme {
    pub primary: Rgb565,
    pub on_primary: Rgb565,
    pub primary_container: Rgb565,
    pub on_primary_container: Rgb565,
    pub secondary_container: Rgb565,
    pub tertiary_container: Rgb565,
    pub surface: Rgb565,
    pub surface_container_low: Rgb565,
    pub surface_container: Rgb565,
    pub surface_container_high: Rgb565,
    pub surface_container_highest: Rgb565,
    pub outline: Rgb565,
    pub text: Rgb565,
    pub text_muted: Rgb565,
    pub danger: Rgb565,
}

/// Convert HSV (`hue` 0..360, `sat` 0..=255, `val` 0..=255) to `Rgb565` in integer arithmetic.
fn hsv_to_rgb565(hue: u16, sat: u8, val: u8) -> Rgb565 {
    let h = hue % 360;
    let region = (h / 60) as u8;
    let rem = ((h % 60) as u32 * 255) / 60;
    let v = val as u32;
    let s = sat as u32;
    let p = (v * (255 - s) + 127) / 255;
    let q = (v * (255 - ((s * rem + 127) / 255)) + 127) / 255;
    let t = (v * (255 - ((s * (255 - rem) + 127) / 255)) + 127) / 255;
    let (r, g, b) = match region {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    rgb8(r as u8, g as u8, b as u8)
}

/// Extract integer `(hue 0..360, sat 0..255)` from a seed `Rgb565`.
fn rgb565_hue_sat(seed: Rgb565) -> (u16, u8) {
    let (r, g, b) = rgb565_to_rgb8(seed);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta == 0 || max == 0 {
        return (260, 120);
    }
    let sat = ((delta as u32 * 255) / max as u32) as u8;
    let d = delta as i32;
    let mut h_deg = if max == r {
        ((g as i32 - b as i32) * 60) / d
    } else if max == g {
        120 + ((b as i32 - r as i32) * 60) / d
    } else {
        240 + ((r as i32 - g as i32) * 60) / d
    };
    if h_deg < 0 {
        h_deg += 360;
    }
    (h_deg as u16, sat)
}

#[inline]
fn tonal_color(hue: u16, sat: u8, tone: u8) -> Rgb565 {
    // Mid-tones preserve peak chroma; highlights mix short of pure white so RGB565 containers
    // retain visible seed tint and tonal hierarchy without clipping to 0xFFFF.
    let base = hsv_to_rgb565(hue, sat, 240);
    if tone >= 50 {
        let light_mix = ((tone - 50) as u16) * 16;
        mix_rgb565(base, rgb8(240, 240, 242), light_mix)
    } else {
        let dark_mix = ((50 - tone) as u16) * 18;
        mix_rgb565(base, rgb8(10, 10, 14), dark_mix)
    }
}

// Check the quantized colors actually sent to the display. A nominal tone has
// different luminance for a yellow seed and a blue one.
fn with_contrast(color: Rgb565, toward: Rgb565, readable: impl Fn(Rgb565) -> bool) -> Rgb565 {
    for mix in (0..1000).step_by(50) {
        let candidate = mix_rgb565(color, toward, mix);
        if readable(candidate) {
            return candidate;
        }
    }
    toward
}

impl Md3Scheme {
    /// Generate a complete Material 3 dynamic scheme from `seed` for `variant`.
    pub fn from_seed(seed: Rgb565, variant: ThemeVariant) -> Self {
        let (hue, raw_sat) = rgb565_hue_sat(seed);
        let pri_sat = if raw_sat < 96 { 128 } else { raw_sat };
        let sec_sat = pri_sat / 3;
        let ter_hue = (hue + 60) % 360;
        let neu_sat = 44u8;

        use liuli_widgets::contrast_ratio_x10;
        let black = rgb8(0, 0, 0);
        let white = rgb8(255, 255, 255);
        let tone = |sat, level| tonal_color(hue, sat, level);
        match variant {
            ThemeVariant::Light => {
                let surface = tone(neu_sat, 97);
                // The lightest nominal neutral tones can quantize to the same RGB565 value.
                let surface_level = |shade| mix_rgb565(surface, black, shade);
                let primary_container = tone(pri_sat / 2 + 40, 88);
                let primary = with_contrast(tone(pri_sat, 40), black, |c| {
                    contrast_ratio_x10(c, white) >= 46
                        && contrast_ratio_x10(c, surface) >= 30
                        && contrast_ratio_x10(c, primary_container) >= 30
                });
                let darkest_surface = surface_level(140);
                Self {
                    primary,
                    on_primary: white,
                    primary_container,
                    on_primary_container: with_contrast(tone(pri_sat, 16), black, |c| {
                        contrast_ratio_x10(c, primary_container) >= 46
                    }),
                    secondary_container: tone(sec_sat + 24, 88),
                    tertiary_container: tonal_color(ter_hue, pri_sat / 2 + 30, 88),
                    surface,
                    surface_container_low: surface_level(35),
                    surface_container: surface_level(70),
                    surface_container_high: surface_level(105),
                    surface_container_highest: darkest_surface,
                    outline: tone(neu_sat + 10, 48),
                    text: tone(neu_sat, 12),
                    text_muted: with_contrast(tone(neu_sat, 34), black, |c| {
                        contrast_ratio_x10(c, darkest_surface) >= 46
                    }),
                    danger: rgb8(179, 38, 30),
                }
            }
            ThemeVariant::Dark => {
                let surface = tone(neu_sat, 8);
                let surface_level = |lift| mix_rgb565(surface, white, lift);
                let surface_container_low = surface_level(40);
                let surface_container_highest = surface_level(160);
                let on_primary = tone(pri_sat, 18);
                let primary = with_contrast(tone(pri_sat, 78), white, |c| {
                    contrast_ratio_x10(c, on_primary) >= 46
                        && contrast_ratio_x10(c, surface_container_low) >= 46
                });
                let text = tone(neu_sat, 92);
                let on_primary_container = tone(pri_sat / 2 + 36, 90);
                let primary_container = with_contrast(tone(pri_sat / 2 + 36, 30), black, |c| {
                    contrast_ratio_x10(text, c) >= 46
                        && contrast_ratio_x10(primary, c) >= 31
                        && contrast_ratio_x10(on_primary_container, c) >= 46
                });
                Self {
                    primary,
                    on_primary,
                    primary_container,
                    on_primary_container,
                    secondary_container: tone(sec_sat + 20, 28),
                    tertiary_container: tonal_color(ter_hue, pri_sat / 2 + 30, 30),
                    surface,
                    surface_container_low,
                    surface_container: surface_level(80),
                    surface_container_high: surface_level(120),
                    surface_container_highest,
                    outline: tone(neu_sat + 10, 56),
                    text,
                    text_muted: with_contrast(tone(neu_sat, 72), white, |c| {
                        contrast_ratio_x10(c, surface_container_highest) >= 46
                    }),
                    danger: rgb8(242, 184, 181),
                }
            }
        }
    }

    pub const fn to_color_scheme(self, variant: ThemeVariant) -> ColorScheme {
        ColorScheme {
            background: self.surface,
            surface: self.surface_container_low,
            surface_raised: self.surface_container,
            surface_floating: self.surface_container_high,
            surface_alt: self.primary_container,
            border: self.outline,
            border_strong: self.primary,
            text: self.text,
            text_muted: self.text_muted,
            text_disabled: self.outline,
            accent: self.primary,
            on_accent: self.on_primary,
            danger: self.danger,
            on_danger: if variant.is_dark() {
                rgb8(40, 12, 12)
            } else {
                rgb8(255, 255, 255)
            },
            success: rgb8(46, 125, 50),
            warning: rgb8(230, 126, 34),
            focus: self.primary,
            overlay: rgb8(8, 8, 12),
            knob: if variant.is_dark() {
                self.primary
            } else {
                self.on_primary
            },
            is_dark: variant.is_dark(),
            color_mode: liuli_widgets::ColorMode::FullColor,
        }
    }
}

fn paint_md3_soft_ripple(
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
        if canvas.state.hovered {
            canvas.body_overlay(ink, 2)?;
        }
        return Ok(PaintOverride::Default);
    }
    let t = if canvas.state.pressed && progress == 0 {
        500
    } else {
        progress.clamp(120, 1000)
    };
    let sz = sil.bounds.size();
    let r =
        (((sz.width.max(sz.height) as i32 * 4 / 5) * t) / 1000).clamp(12, u16::MAX as i32) as u16;
    let origin = canvas.state.ink_origin(canvas.size());
    let alpha = ((6 * t) / 1000).clamp(1, 6) as u8;
    #[cfg(feature = "surfaces")]
    canvas.body_radial_gradient(origin, r, ink, alpha, ink, 0)?;
    #[cfg(not(feature = "surfaces"))]
    let _ = (part, origin, r, ink, alpha);
    Ok(PaintOverride::Default)
}

fn paint_md3_filled_input(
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

pub static MD3_SOFT_RIPPLE_PAINTER: PartPainter = PartPainter(paint_md3_soft_ripple);
pub static MD3_INPUT_PAINTER: PartPainter = PartPainter(paint_md3_filled_input);

/// MD3 expressive pill button part style: morphs `radius: 20 -> 8` on press + soft radial ripple.
#[inline]
pub const fn pill_button_parts() -> Parts<Button> {
    let s = Button::parts().paint_with(&MD3_SOFT_RIPPLE_PAINTER);
    #[cfg(feature = "surfaces")]
    let s = s.background(PartStyle::new().on(VisualState::PRESSED, PartStyle::new().radius(8)));
    s
}

/// MD3 expressive filter/toggle chip part style: morphs `12 -> 20` on check, `12 -> 6` on press.
#[inline]
pub const fn morph_chip_parts() -> Parts<Button> {
    let s = Button::parts().paint_with(&MD3_SOFT_RIPPLE_PAINTER);
    #[cfg(feature = "surfaces")]
    let s = s.background(
        PartStyle::new()
            .on(VisualState::PRESSED, PartStyle::new().radius(6))
            .on(VisualState::CHECKED, PartStyle::new().radius(20)),
    );
    s
}

/// MD3 filled text input part style (`1px` resting / `2px` active primary indicator line).
#[inline]
pub const fn filled_input_parts() -> Parts<TextField> {
    TextField::parts().paint_with(&MD3_INPUT_PAINTER)
}

/// High-contrast MD3 slider part style (primary active track & thumb with contrasting border).
#[inline]
pub const fn slider_parts(scheme: Md3Scheme, variant: ThemeVariant) -> Parts<Slider> {
    if variant.is_dark() {
        Slider::parts()
            .track(PartStyle::new().solid(scheme.surface_container_highest))
            .knob(
                PartStyle::new()
                    .solid(scheme.primary)
                    .border(scheme.on_primary, 2),
            )
            .focus_ring(PartStyle::new().solid(scheme.surface))
    } else {
        Slider::parts()
            .track(PartStyle::new().solid(scheme.surface_container_highest))
            .knob(
                PartStyle::new()
                    .solid(scheme.on_primary)
                    .border(scheme.primary, 2),
            )
            .focus_ring(PartStyle::new().solid(scheme.on_primary_container))
    }
}

/// High-contrast MD3 toggle part style across Light & Dark tonal themes.
#[inline]
pub const fn toggle_parts(variant: ThemeVariant) -> Parts<Toggle> {
    if variant.is_dark() {
        Toggle::parts()
            .track(
                PartStyle::new()
                    .solid(rgb8(136, 134, 144))
                    .border(rgb8(168, 166, 176), 1),
            )
            .knob(
                PartStyle::new()
                    .solid(rgb8(24, 20, 32))
                    .border(rgb8(80, 76, 92), 1),
            )
    } else {
        Toggle::parts()
            .track(
                PartStyle::new()
                    .solid(rgb8(128, 128, 136))
                    .border(rgb8(102, 102, 110), 1),
            )
            .knob(
                PartStyle::new()
                    .solid(rgb8(255, 255, 255))
                    .border(rgb8(116, 116, 124), 1),
            )
    }
}

#[inline]
pub const fn nav_item_parts() -> Parts<Button> {
    Button::parts().paint_with(&MD3_SOFT_RIPPLE_PAINTER)
}

const MD3_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: nav_item_parts().resolved(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: nav_item_parts().resolved(),
    },
];

/// MD3 3px content-width pill tab indicator with soft radial ripple.
#[inline]
pub const fn tab_parts(scheme: Md3Scheme) -> Parts<Tab> {
    Tab::parts()
        .indicator(
            PartStyle::new()
                .layout(IndicatorLayout {
                    shape: IndicatorShape::Bottom,
                    span: IndicatorSpan::Content,
                    thickness: 3,
                    edge_offset: 0,
                })
                .radius(3)
                .motion(IndicatorMotion::Slide)
                .solid(scheme.primary),
        )
        .paint_with(&MD3_SOFT_RIPPLE_PAINTER)
}

const MD3_SHAPE: Shape = Shape {
    radius_sm: 8,
    radius_md: 12,
    radius_lg: 20,
    border_width: 0,
    elevated_border_width: 0,
    smooth_corners: false,
};

/// Build a dynamic Material Design 3 `Theme` derived from `seed_rgb`.
pub fn theme(seed_rgb: Rgb565, variant: ThemeVariant, font: FontId) -> Theme {
    let scheme = Md3Scheme::from_seed(seed_rgb, variant);
    let base = if variant.is_dark() {
        Theme::DARK.with_colors(scheme.to_color_scheme(variant))
    } else {
        Theme::LIGHT.with_colors(scheme.to_color_scheme(variant))
    };
    let parts = variant_defaults!(
        variant,
        |variant| pill_button_parts(),
        toggle_parts(variant),
        filled_input_parts(),
    )
    .with_rules(MD3_RULES)
    .merge(slider_parts(scheme, variant))
    .merge(tab_parts(scheme));
    let mut t = Theme { parts, ..base }
        .with_shape(MD3_SHAPE)
        .with_shadows(false)
        .with_press_depth(false)
        .with_glass_blur(false)
        .with_interaction(
            if variant.is_dark() {
                InteractionStyle::DARK
            } else {
                InteractionStyle::LIGHT
            }
            .with_press_surface(PressFeedback::None)
            .with_press_accent(PressFeedback::None)
            .with_ink_color(Some(scheme.on_primary_container)),
        )
        .with_motion(Motion {
            state_ms: 180,
            ..Motion::STANDARD
        });
    t = with_font_id(t, font);
    t.source = StyleSource::with_schema("md3::theme", &Theme::TOKENS);
    t
}
