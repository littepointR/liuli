use liuli::core::part_style::PartClass;
use liuli::core::style_source::StyleSource;
use liuli::prelude::*;

use crate::style::{ButtonVariant, Elevation, Material, ResolvedSurface, SurfaceSpec};
use crate::tokens::{
    ColorMode, ColorScheme, ComponentParts, Density, EffectTier, EffectsConfig, ElevationLevel,
    ElevationScale, GlassStyle, InteractionStyle, Motion, Shape, Typography,
};

/// Built-in aesthetic presets combining color palette, shape language, and glass defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemePreset {
    #[default]
    Liuli,
    Classic,
    Industrial,
}

impl ThemePreset {
    pub const ALL: [Self; 3] = [Self::Liuli, Self::Classic, Self::Industrial];

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            Self::Liuli => Self::Classic,
            Self::Classic => Self::Industrial,
            Self::Industrial => Self::Liuli,
        }
    }
}

const fn preset_colors(preset: ThemePreset, dark: bool) -> ColorScheme {
    match (preset, dark) {
        (ThemePreset::Liuli, true) => ColorScheme::LIULI_DARK,
        (ThemePreset::Liuli, false) => ColorScheme::LIULI_LIGHT,
        (ThemePreset::Classic, true) => ColorScheme::CLASSIC_DARK,
        (ThemePreset::Classic, false) => ColorScheme::CLASSIC_LIGHT,
        (ThemePreset::Industrial, true) => ColorScheme::INDUSTRIAL_DARK,
        (ThemePreset::Industrial, false) => ColorScheme::INDUSTRIAL_LIGHT,
    }
}

const fn preset_shape(preset: ThemePreset) -> Shape {
    match preset {
        ThemePreset::Liuli => Shape::SOFT,
        ThemePreset::Classic => Shape::ROUNDED,
        ThemePreset::Industrial => Shape::INDUSTRIAL,
    }
}

const fn preset_glass(preset: ThemePreset, colors: ColorScheme) -> GlassStyle {
    let tint_alpha = match (preset, colors.is_dark) {
        (ThemePreset::Industrial, true) => 9,
        (ThemePreset::Industrial, false) => 10,
        (_, true) => 7,
        (_, false) => 9,
    };
    let blur_radius = match preset {
        ThemePreset::Industrial => 3,
        _ => 5,
    };
    let border_color = Some(if colors.is_dark {
        colors.border_strong
    } else {
        colors.surface
    });
    GlassStyle {
        blur_radius,
        tint_color: Some(colors.surface),
        tint_alpha,
        border_color,
        border_width: 1,
    }
}

const fn preset_name(preset: ThemePreset, dark: bool) -> &'static str {
    match (preset, dark) {
        (ThemePreset::Liuli, true) => "Theme::DARK",
        (ThemePreset::Liuli, false) => "Theme::LIGHT",
        (ThemePreset::Classic, true) => "Theme::CLASSIC_DARK",
        (ThemePreset::Classic, false) => "Theme::CLASSIC_LIGHT",
        (ThemePreset::Industrial, true) => "Theme::INDUSTRIAL_DARK",
        (ThemePreset::Industrial, false) => "Theme::INDUSTRIAL_LIGHT",
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub source: StyleSource,
    pub preset: ThemePreset,
    pub colors: ColorScheme,
    pub density: Density,
    pub shape: Shape,
    pub typography: Typography,
    pub elevations: ElevationScale,
    pub glass: GlassStyle,
    pub interaction: InteractionStyle,
    pub motion: Motion,
    pub effects: EffectsConfig,
    pub parts: ComponentParts,
}

impl core::ops::Deref for Theme {
    type Target = ColorScheme;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.colors
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::DARK
    }
}

impl PageTheme for Theme {
    fn label_defaults(&self, variant: LabelVariant) -> Option<NodeProps> {
        Some(match variant {
            LabelVariant::Paragraph => self.paragraph(),
            LabelVariant::Title => self.title(),
            LabelVariant::Caption => self.caption(),
        })
    }
    fn transition_defaults(&self) -> Option<liuli::core::view::TransitionDefaults> {
        Some(liuli::core::view::TransitionDefaults {
            normal: (self.motion.state_ms, self.motion.toggle_easing),
            pressed: (self.motion.press_depth_ms, self.motion.press_depth_easing),
            curve: self.motion.state_curve,
            reduced: self.motion.reduced,
        })
    }
    fn native_defaults(&self, kind: NodeKind) -> Option<NodeProps> {
        Some(match kind {
            NodeKind::Row => {
                let parts = self.parts.native(PartClass::Row);
                if parts.is_empty() {
                    return None;
                }
                NodeProps {
                    parts,
                    ..NodeProps::new()
                }
            }
            NodeKind::Tab => NodeProps {
                parts: self.parts.resolve(crate::WidgetClass::TAB),
                ..NodeProps::new()
            },
            NodeKind::Toggle if liuli::core::capacity::has_kind(NodeKind::Toggle) => {
                self.toggle(false)
            }
            NodeKind::ProgressBar if liuli::core::capacity::has_kind(NodeKind::ProgressBar) => {
                self.progress_bar(0)
            }
            NodeKind::Sparkline if liuli::core::capacity::has_kind(NodeKind::Sparkline) => {
                self.sparkline()
            }
            _ => return None,
        })
    }
    fn defaults(&self, control: PageControl) -> Option<NodeProps> {
        Some(match control {
            PageControl::Root => NodeProps {
                parts: self.parts.native(PartClass::Root),
                bg: Some(self.background),
                monochrome: Some(self.is_monochrome()),
                style_source: self.source.declared(),
                ..NodeProps::new()
            },
            PageControl::Column => {
                let parts = self.parts.native(PartClass::Column);
                if parts.is_empty() {
                    return None;
                }
                NodeProps {
                    parts,
                    ..NodeProps::new()
                }
            }
            PageControl::Button { variant, enabled } => self.button_appearance(variant, enabled),
            PageControl::Label => self.paragraph(),
            PageControl::Slider => self.slider(0),
        })
    }
}

pub(crate) const SLIDER_GEOMETRY: WidgetGeometry = WidgetGeometry {
    focus: FocusTarget::Part(&FocusPart {
        part: WidgetPart::Track,
        bounds: PartBounds::SliderTravel,
        outline: Outline::Surface,
    }),
    ..WidgetGeometry::SURFACE
};

const TOGGLE_GEOMETRY: WidgetGeometry = WidgetGeometry {
    focus: FocusTarget::Part(&FocusPart {
        part: WidgetPart::Track,
        bounds: PartBounds::ToggleTrack,
        outline: Outline::Capsule,
    }),
    ..WidgetGeometry::SURFACE
};

/// Static fallback minimum single-line vertical box height (px) for `font` when no
/// [`TextMeasurer`](liuli::core::layout::TextMeasurer) is in scope.
/// Prefer [`Theme::min_control_height_measured`] or [`Theme::row_height_measured`] whenever
/// font metrics are available.
#[inline]
pub const fn font_min_line_height(font: FontId) -> u16 {
    match font {
        FontId::Small12 => 12,
        FontId::Body16 => 16,
        FontId::Title20 => 22,
        FontId::Display28 => 30,
        _ => 30,
    }
}

impl Theme {
    /// Resolve local scroll behavior against the theme's reduced-motion preference.
    pub const fn scroll_policy(&self, mut local: ScrollPolicy) -> ScrollPolicy {
        local.inertia &= !self.motion.reduced;
        local
    }

    /// Derive a [`SpringConfig`] matching this theme's motion profile and reduced-motion preference.
    #[inline]
    pub const fn spring_config(&self) -> SpringConfig {
        self.motion.spring_config()
    }
    pub const TOKENS: [&'static str; 14] = [
        "background",
        "surface",
        "border",
        "text",
        "accent",
        "semantic",
        "focus",
        "press",
        "font",
        "density",
        "shape",
        "elevation",
        "glass",
        "effects",
    ];

    pub const DARK: Self = Self::from_parts(
        StyleSource::with_schema("Theme::DARK", &Self::TOKENS),
        ThemePreset::Liuli,
        ColorScheme::LIULI_DARK,
        Density::REGULAR,
        Shape::SOFT,
        Typography::STANDARD,
        ElevationScale::DARK,
        GlassStyle::DARK_FROST,
        InteractionStyle::DARK,
        Motion::STANDARD,
        EffectsConfig::GLASS,
    );

    pub const LIGHT: Self = Self::from_parts(
        StyleSource::with_schema("Theme::LIGHT", &Self::TOKENS),
        ThemePreset::Liuli,
        ColorScheme::LIULI_LIGHT,
        Density::REGULAR,
        Shape::SOFT,
        Typography::STANDARD,
        ElevationScale::LIGHT,
        GlassStyle::LIGHT_FROST,
        InteractionStyle::LIGHT,
        Motion::STANDARD,
        EffectsConfig::GLASS,
    );

    pub const MONO_DARK: Self = Self::from_parts_and_components(
        StyleSource::with_schema("Theme::MONO_DARK", &Self::TOKENS),
        ThemePreset::Industrial,
        ColorScheme::MONO_DARK,
        Density::MICRO,
        Shape::SHARP,
        Typography::COMPACT_CAPTIONS,
        ElevationScale::MONO_DARK,
        GlassStyle::TINT_ONLY,
        InteractionStyle::MONO,
        Motion::MONO,
        EffectsConfig::MONO,
        ComponentParts::MONO_DARK,
    );

    pub const MONO_LIGHT: Self = Self::from_parts_and_components(
        StyleSource::with_schema("Theme::MONO_LIGHT", &Self::TOKENS),
        ThemePreset::Industrial,
        ColorScheme::MONO_LIGHT,
        Density::MICRO,
        Shape::SHARP,
        Typography::COMPACT_CAPTIONS,
        ElevationScale::MONO_LIGHT,
        GlassStyle::TINT_ONLY,
        InteractionStyle::MONO,
        Motion::MONO,
        EffectsConfig::MONO,
        ComponentParts::MONO_LIGHT,
    );

    pub const MONO_COMPACT_DARK: Self = Self::from_parts_and_components(
        StyleSource::with_schema("Theme::MONO_COMPACT_DARK", &Self::TOKENS),
        ThemePreset::Industrial,
        ColorScheme::MONO_DARK,
        Density::MONO_COMPACT,
        Shape::MONO,
        Typography::COMPACT_CAPTIONS,
        ElevationScale::MONO_DARK,
        GlassStyle::TINT_ONLY,
        InteractionStyle::MONO,
        Motion::MONO,
        EffectsConfig::MONO,
        ComponentParts::MONO_DARK,
    );

    pub const MONO_COMPACT_LIGHT: Self = Self::from_parts_and_components(
        StyleSource::with_schema("Theme::MONO_COMPACT_LIGHT", &Self::TOKENS),
        ThemePreset::Industrial,
        ColorScheme::MONO_LIGHT,
        Density::MONO_COMPACT,
        Shape::MONO,
        Typography::COMPACT_CAPTIONS,
        ElevationScale::MONO_LIGHT,
        GlassStyle::TINT_ONLY,
        InteractionStyle::MONO,
        Motion::MONO,
        EffectsConfig::MONO,
        ComponentParts::MONO_LIGHT,
    );

    #[inline]
    pub const fn mono_for_viewport(size: Size, dark: bool) -> Self {
        if crate::ViewportClass::from_size(size).is_micro() {
            if dark {
                Self::MONO_DARK
            } else {
                Self::MONO_LIGHT
            }
        } else if dark {
            Self::MONO_COMPACT_DARK
        } else {
            Self::MONO_COMPACT_LIGHT
        }
    }

    pub const EINK_LIGHT: Self = Self::from_parts_and_components(
        StyleSource::with_schema("Theme::EINK_LIGHT", &Self::TOKENS),
        ThemePreset::Industrial,
        ColorScheme::MONO_LIGHT,
        Density::COMPACT,
        Shape::SHARP,
        Typography::COMPACT_CAPTIONS,
        ElevationScale::MONO_LIGHT,
        GlassStyle::TINT_ONLY,
        InteractionStyle::MONO,
        Motion::REDUCED,
        EffectsConfig::FLAT,
        ComponentParts::MONO_LIGHT,
    );

    #[inline]
    pub const fn color_mode(&self) -> ColorMode {
        self.colors.color_mode
    }

    #[inline]
    pub const fn is_monochrome(&self) -> bool {
        self.colors.is_monochrome()
    }

    #[track_caller]
    pub fn with_color_mode(mut self, mode: ColorMode) -> Self {
        match mode {
            ColorMode::FullColor => {
                self.colors.color_mode = ColorMode::FullColor;
                self
            }
            ColorMode::Grayscale => {
                let to_gray = |c: Rgb565| {
                    liuli::core::color::gray8_to_rgb565(liuli::core::color::rgb565_to_gray8(c))
                };
                let mut c = self.colors;
                c.background = to_gray(c.background);
                c.surface = to_gray(c.surface);
                c.surface_raised = to_gray(c.surface_raised);
                c.surface_floating = to_gray(c.surface_floating);
                c.surface_alt = to_gray(c.surface_alt);
                c.border = to_gray(c.border);
                c.border_strong = to_gray(c.border_strong);
                c.text = to_gray(c.text);
                c.text_muted = to_gray(c.text_muted);
                c.text_disabled = to_gray(c.text_disabled);
                c.accent = to_gray(c.accent);
                c.on_accent = to_gray(c.on_accent);
                c.danger = to_gray(c.danger);
                c.on_danger = to_gray(c.on_danger);
                c.success = to_gray(c.success);
                c.warning = to_gray(c.warning);
                c.focus = to_gray(c.focus);
                c.overlay = to_gray(c.overlay);
                c.knob = to_gray(c.knob);
                c.color_mode = ColorMode::Grayscale;
                self.with_colors(c)
            }
            ColorMode::Monochrome1Bit => {
                let dark = self.is_dark;
                let target_colors = if dark {
                    ColorScheme::MONO_DARK
                } else {
                    ColorScheme::MONO_LIGHT
                };
                let mut motion = Motion::MONO;
                motion.reduced = self.motion.reduced;
                if self.motion.reduced {
                    motion.state_ms = 0;
                    motion.press_depth_ms = 0;
                    motion.flip_ms = 0;
                } else if self.motion.state_ms != Motion::STANDARD.state_ms
                    && self.motion.state_ms != 0
                {
                    motion.state_ms = self.motion.state_ms;
                    motion.toast_ms = self.motion.toast_ms;
                }
                Self {
                    parts: ComponentParts::mono_const(dark),
                    ..self
                }
                .with_colors(target_colors)
                .with_effects(EffectsConfig::MONO)
                .with_elevations(if dark {
                    ElevationScale::MONO_DARK
                } else {
                    ElevationScale::MONO_LIGHT
                })
                .with_motion(motion)
                .with_interaction(InteractionStyle::MONO)
            }
        }
    }

    #[inline]
    pub const fn preset(preset: ThemePreset, dark: bool) -> Self {
        let colors = preset_colors(preset, dark);
        let shape = preset_shape(preset);
        let glass = preset_glass(preset, colors);
        let elevations = if dark {
            ElevationScale::DARK
        } else {
            ElevationScale::LIGHT
        };
        let interaction = if dark {
            InteractionStyle::DARK
        } else {
            InteractionStyle::LIGHT
        };
        Self::from_parts(
            StyleSource::with_schema(preset_name(preset, dark), &Self::TOKENS),
            preset,
            colors,
            Density::REGULAR,
            shape,
            Typography::STANDARD,
            elevations,
            glass,
            interaction,
            Motion::STANDARD,
            EffectsConfig::GLASS,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn from_parts(
        source: StyleSource,
        preset: ThemePreset,
        colors: ColorScheme,
        density: Density,
        shape: Shape,
        typography: Typography,
        elevations: ElevationScale,
        glass: GlassStyle,
        interaction: InteractionStyle,
        motion: Motion,
        effects: EffectsConfig,
    ) -> Self {
        Self::from_parts_and_components(
            source,
            preset,
            colors,
            density,
            shape,
            typography,
            elevations,
            glass,
            interaction,
            motion,
            effects,
            ComponentParts::DEFAULT,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn from_parts_and_components(
        source: StyleSource,
        preset: ThemePreset,
        colors: ColorScheme,
        density: Density,
        shape: Shape,
        typography: Typography,
        elevations: ElevationScale,
        glass: GlassStyle,
        interaction: InteractionStyle,
        motion: Motion,
        effects: EffectsConfig,
        parts: ComponentParts,
    ) -> Self {
        Self {
            source,
            preset,
            colors,
            density,
            shape,
            typography,
            elevations,
            glass,
            interaction,
            motion,
            effects,
            parts,
        }
    }

    #[inline]
    pub const fn spacing(&self) -> u16 {
        self.density.spacing
    }

    #[inline]
    pub const fn control_height(&self) -> u16 {
        self.density.control_height
    }

    /// Minimum control height (px) guaranteed to fit one line of `font` plus vertical density
    /// padding, measured from the active [`TextMeasurer`](liuli::core::layout::TextMeasurer).
    #[inline]
    pub fn min_control_height_measured(
        &self,
        measurer: &dyn liuli::core::layout::TextMeasurer,
        font: FontId,
    ) -> u16 {
        let line_h = measurer.line_height(font).min(u32::from(u16::MAX)) as u16;
        self.density
            .control_height
            .max(line_h.saturating_add(self.density.pad_y.saturating_mul(2)))
    }

    #[inline]
    pub(crate) fn row_height_for_line(&self, font_line_h: u16) -> u16 {
        let min_h = if self.is_monochrome() { 15 } else { 32 };
        let py = if self.is_monochrome() { 1 } else { 4 };
        self.density
            .control_height
            .max(min_h)
            .max(font_line_h.saturating_add(py * 2))
    }

    /// Minimum list/menu/drawer row height (px) for `font`, measured from the active
    /// [`TextMeasurer`](liuli::core::layout::TextMeasurer) and honoring monochrome vs color density.
    #[inline]
    pub fn row_height_measured(
        &self,
        measurer: &dyn liuli::core::layout::TextMeasurer,
        font: FontId,
    ) -> u16 {
        let line_h = measurer.line_height(font).min(u32::from(u16::MAX)) as u16;
        self.row_height_for_line(line_h)
    }

    #[inline]
    pub const fn radius(&self) -> u8 {
        self.shape.radius_md
    }

    #[inline]
    pub const fn font(&self) -> FontId {
        self.typography.body
    }

    #[track_caller]
    pub fn with_colors(mut self, colors: ColorScheme) -> Self {
        self.source = self.source.scoped_tokens([
            colors.background != self.colors.background,
            colors.surface != self.colors.surface
                || colors.surface_raised != self.colors.surface_raised
                || colors.surface_floating != self.colors.surface_floating
                || colors.surface_alt != self.colors.surface_alt,
            colors.border != self.colors.border
                || colors.border_strong != self.colors.border_strong,
            colors.text != self.colors.text
                || colors.text_muted != self.colors.text_muted
                || colors.text_disabled != self.colors.text_disabled,
            colors.accent != self.colors.accent || colors.on_accent != self.colors.on_accent,
            colors.danger != self.colors.danger
                || colors.on_danger != self.colors.on_danger
                || colors.success != self.colors.success
                || colors.warning != self.colors.warning,
            colors.focus != self.colors.focus,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
        ]);
        self.colors = colors;
        self
    }

    #[track_caller]
    pub fn with_density(mut self, density: Density) -> Self {
        if density != self.density {
            self.source = self.source.scoped_index(9);
        }
        self.density = density;
        self
    }

    #[track_caller]
    pub fn with_shape(mut self, shape: Shape) -> Self {
        if shape != self.shape {
            self.source = self.source.scoped_index(10);
        }
        self.shape = shape;
        self
    }

    #[track_caller]
    pub fn with_typography(mut self, typography: Typography) -> Self {
        if typography != self.typography {
            self.source = self.source.scoped_index(8);
        }
        self.typography = typography;
        self
    }

    #[track_caller]
    pub fn with_font(self, font: FontId) -> Self {
        self.with_typography(Typography {
            body: font,
            title: font,
            caption: font,
            display: font,
            ..self.typography
        })
    }

    #[track_caller]
    pub fn with_text_gamma(self, gamma: TextGamma) -> Self {
        self.with_typography(self.typography.with_gamma(gamma))
    }

    #[track_caller]
    pub fn with_word_wrap(self, wrap: WrapMode) -> Self {
        self.with_typography(self.typography.with_wrap(wrap))
    }

    #[track_caller]
    pub fn with_subpixel_order(self, subpixel: SubpixelOrder) -> Self {
        self.with_typography(self.typography.with_subpixel(subpixel))
    }

    #[track_caller]
    pub fn with_letter_spacing(self, letter_spacing: i8) -> Self {
        self.with_typography(self.typography.with_letter_spacing(letter_spacing))
    }

    #[track_caller]
    pub fn with_line_spacing(self, line_spacing: i8) -> Self {
        self.with_typography(self.typography.with_line_spacing(line_spacing))
    }

    #[track_caller]
    pub fn with_elevations(mut self, elevations: ElevationScale) -> Self {
        if elevations != self.elevations {
            self.source = self.source.scoped_index(11);
        }
        self.elevations = elevations;
        self
    }

    #[track_caller]
    pub fn with_glass(mut self, glass: GlassStyle) -> Self {
        if glass != self.glass {
            self.source = self.source.scoped_index(12);
        }
        self.glass = glass;
        self
    }

    #[track_caller]
    pub fn with_interaction(mut self, interaction: InteractionStyle) -> Self {
        self.source = self.source.scoped_tokens([
            false,
            false,
            false,
            false,
            false,
            false,
            interaction.focus != self.interaction.focus,
            interaction.press_surface != self.interaction.press_surface
                || interaction.press_accent != self.interaction.press_accent,
            false,
            false,
            false,
            false,
            false,
            false,
        ]);
        self.interaction = interaction;
        self
    }

    #[track_caller]
    pub fn with_motion(mut self, mut motion: Motion) -> Self {
        motion.reduced |= self.motion.reduced;
        if motion != self.motion {
            self.source = self.source.scoped_index(13);
        }
        self.motion = motion;
        self
    }

    /// Explicitly set the accessibility reduced-motion override without merging prior polarity.
    #[track_caller]
    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        if self.motion.reduced != reduced {
            self.source = self.source.scoped_index(13);
            self.motion.reduced = reduced;
        }
        self
    }

    #[track_caller]
    pub fn with_effects(mut self, effects: EffectsConfig) -> Self {
        if effects != self.effects {
            self.source = self.source.scoped_index(13);
        }
        self.effects = effects;
        self
    }

    #[track_caller]
    pub fn with_effect_tier(self, tier: EffectTier) -> Self {
        self.with_effects(EffectsConfig::from_tier(tier))
    }

    #[track_caller]
    pub fn map_colors(self, f: impl FnOnce(ColorScheme) -> ColorScheme) -> Self {
        let next = f(self.colors);
        self.with_colors(next)
    }
    #[track_caller]
    pub fn map_density(self, f: impl FnOnce(Density) -> Density) -> Self {
        let next = f(self.density);
        self.with_density(next)
    }
    #[track_caller]
    pub fn map_shape(self, f: impl FnOnce(Shape) -> Shape) -> Self {
        let next = f(self.shape);
        self.with_shape(next)
    }
    #[track_caller]
    pub fn map_elevations(self, f: impl FnOnce(ElevationScale) -> ElevationScale) -> Self {
        let next = f(self.elevations);
        self.with_elevations(next)
    }
    #[track_caller]
    pub fn map_glass(self, f: impl FnOnce(GlassStyle) -> GlassStyle) -> Self {
        let next = f(self.glass);
        self.with_glass(next)
    }
    #[track_caller]
    pub fn map_interaction(self, f: impl FnOnce(InteractionStyle) -> InteractionStyle) -> Self {
        let next = f(self.interaction);
        self.with_interaction(next)
    }
    #[track_caller]
    pub fn map_motion(self, f: impl FnOnce(Motion) -> Motion) -> Self {
        let next = f(self.motion);
        self.with_motion(next)
    }
    #[track_caller]
    pub fn map_effects(self, f: impl FnOnce(EffectsConfig) -> EffectsConfig) -> Self {
        let next = f(self.effects);
        self.with_effects(next)
    }

    // Single-capability convenience helpers.
    #[track_caller]
    pub fn with_shadows(self, enabled: bool) -> Self {
        self.map_effects(|e| e.with_shadows(enabled))
    }
    #[track_caller]
    pub fn with_press_depth(self, enabled: bool) -> Self {
        self.map_effects(|e| e.with_press_depth(enabled))
    }
    #[track_caller]
    pub fn with_glass_blur(self, enabled: bool) -> Self {
        self.map_effects(|e| e.with_glass_blur(enabled))
    }
    #[track_caller]
    pub fn with_blur_radius(self, radius: u8) -> Self {
        let radius = radius.min(24);
        self.map_glass(|g| g.with_blur_radius(radius))
            .map_effects(|e| e.with_max_blur_radius(radius.max(e.max_blur_radius)))
    }
    #[track_caller]
    pub fn with_glass_tint(self, color: Option<Rgb565>, alpha: u8) -> Self {
        self.map_glass(|g| g.with_tint_color(color).with_tint_alpha(alpha))
    }
    #[track_caller]
    pub fn with_rounded_focus(self, rounded: bool) -> Self {
        self.map_interaction(|i| i.with_rounded_focus(rounded))
    }
    #[track_caller]
    pub fn with_control_height(self, height: u16) -> Self {
        self.map_density(|d| d.with_control_height(height))
    }
    #[track_caller]
    pub fn with_spacing(self, spacing: u16) -> Self {
        self.map_density(|d| d.with_spacing(spacing))
    }
    #[track_caller]
    pub fn with_radius(self, radius: u8) -> Self {
        self.map_shape(|s| s.with_all_radii(radius))
    }
    #[track_caller]
    pub fn with_accent(self, accent: Rgb565) -> Self {
        self.map_colors(|c| c.with_accent(accent))
    }
    #[track_caller]
    pub fn with_smooth_corners(self, smooth: bool) -> Self {
        self.map_shape(|s| s.with_smooth_corners(smooth))
    }
    #[track_caller]
    pub fn with_proximity_radius(self, radius: u8) -> Self {
        self.map_interaction(|i| i.with_proximity_radius(radius))
    }

    fn press_depth_style(&self) -> PressDepth {
        if self.effects.press_depth && !self.motion.reduced {
            PressDepth::custom(
                self.motion.press_depth_ms,
                self.motion.press_depth_scale,
                self.motion.press_depth_easing,
            )
        } else {
            PressDepth::OFF
        }
    }

    fn elevation_level(&self, height: Elevation) -> Option<ElevationLevel> {
        match height {
            Elevation::Flat => None,
            Elevation::Raised => Some(self.elevations.raised),
            Elevation::Floating => Some(self.elevations.floating),
        }
    }

    fn resolved_shadow(&self, height: Elevation) -> Option<Shadow> {
        if !liuli::core::capacity::SHADOWS
            || !self.effects.shadows
            || self.effects.shadow_opacity_scale == 0
        {
            return None;
        }
        let level = self.elevation_level(height)?;
        let opacity = ((u16::from(level.shadow_opacity.min(15))
            * u16::from(self.effects.shadow_opacity_scale.min(15))
            + 7)
            / 15) as u8;
        if opacity == 0 {
            return None;
        }
        Some(Shadow {
            color: level.shadow_color.unwrap_or(self.overlay),
            x: level.shadow_x,
            y: level.shadow_y,
            blur: level.shadow_blur.min(self.effects.max_shadow_blur),
            opacity,
        })
    }

    fn resolved_ambient_shadow(&self, height: Elevation) -> Option<Shadow> {
        if !liuli::core::capacity::SHADOWS
            || !self.effects.shadows
            || self.effects.shadow_opacity_scale == 0
        {
            return None;
        }
        let level = self.elevation_level(height)?;
        if level.ambient_opacity == 0 {
            return None;
        }
        let opacity = ((u16::from(level.ambient_opacity.min(15))
            * u16::from(self.effects.shadow_opacity_scale.min(15))
            + 7)
            / 15) as u8;
        if opacity == 0 {
            return None;
        }
        Some(Shadow {
            color: level.shadow_color.unwrap_or(self.overlay),
            x: 0,
            y: level.ambient_y,
            blur: level.ambient_blur.min(self.effects.max_shadow_blur),
            opacity,
        })
    }

    /// Surface shadow and press-depth compression for a named elevation height.
    pub fn elevation(&self, height: Elevation) -> SurfaceStyle {
        let Some(shadow) = self.resolved_shadow(height) else {
            return SurfaceStyle::FLAT;
        };
        let style = match self.resolved_ambient_shadow(height) {
            Some(amb) => SurfaceStyle::FLAT.with_dual_shadow(shadow, amb),
            None => SurfaceStyle::FLAT.with_shadow(shadow),
        };
        style.with_press_depth(self.press_depth_style())
    }

    /// Resolve a declarative `SurfaceSpec` into `NodeProps` + `SurfaceStyle` honoring all capability gates.
    #[track_caller]
    pub fn resolve_surface(&self, spec: SurfaceSpec, mut base: NodeProps) -> ResolvedSurface {
        if base.monochrome.is_none() {
            base.monochrome = Some(self.is_monochrome());
        }
        let level = self.elevation_level(spec.elevation);
        let default_surface = match spec.elevation {
            Elevation::Flat => self.surface,
            Elevation::Raised => {
                if self.effects.elevation_tone {
                    level
                        .and_then(|l| l.surface_override)
                        .unwrap_or(self.colors.surface_raised)
                } else {
                    self.surface
                }
            }
            Elevation::Floating => {
                if self.effects.elevation_tone {
                    level
                        .and_then(|l| l.surface_override)
                        .unwrap_or(self.colors.surface_floating)
                } else {
                    self.surface
                }
            }
        };
        let default_border =
            level
                .and_then(|l| l.border_override)
                .unwrap_or(match spec.elevation {
                    Elevation::Floating if self.effects.elevation_tone => self.colors.border_strong,
                    _ => self.border,
                });
        let default_radius = spec.radius.unwrap_or(match spec.elevation {
            Elevation::Floating => self.shape.radius_lg,
            Elevation::Flat | Elevation::Raised => self.shape.radius_md,
        });

        let mut effect = SurfaceStyle::FLAT;
        if let Some(shadow) = spec.shadow_override {
            if self.effects.shadows && liuli::core::capacity::SHADOWS {
                effect = effect.with_shadow(Shadow {
                    blur: shadow.blur.min(self.effects.max_shadow_blur),
                    opacity: ((u16::from(shadow.opacity.min(15))
                        * u16::from(self.effects.shadow_opacity_scale.min(15))
                        + 7)
                        / 15) as u8,
                    ..shadow
                });
            }
        } else if let Some(shadow) = self.resolved_shadow(spec.elevation) {
            effect = match self.resolved_ambient_shadow(spec.elevation) {
                Some(amb) => effect.with_dual_shadow(shadow, amb),
                None => effect.with_shadow(shadow),
            };
        }
        effect = effect.with_press_depth(if self.motion.reduced {
            PressDepth::OFF
        } else {
            spec.press_depth_override
                .unwrap_or_else(|| self.press_depth_style())
        });

        let mut material_label = "solid";
        let mut active_glass_layer: Option<Layer> = None;
        match spec.material {
            Material::Solid => {
                base.bg = Some(spec.bg_override.unwrap_or(default_surface));
                base.border_color = spec.border_color.or(Some(default_border));
                base.border_width = spec.border_width.unwrap_or(match spec.elevation {
                    Elevation::Flat => self.shape.border_width,
                    Elevation::Raised | Elevation::Floating => self.shape.elevated_border_width,
                });
            }
            Material::Transparent => {
                base.bg = spec.bg_override;
                base.border_color = spec.border_color;
                base.border_width = spec.border_width.unwrap_or(0);
                material_label = "transparent";
            }
            Material::Glass {
                blur_radius,
                tint_color,
                tint_alpha,
            } => {
                let want_blur = self.effects.glass_blur;
                let want_tint = self.effects.glass_tint;
                let blur = if want_blur {
                    blur_radius
                        .unwrap_or(self.glass.blur_radius)
                        .min(self.effects.max_blur_radius)
                        .min(24)
                } else {
                    0
                };
                let t_alpha = if want_tint {
                    tint_alpha.unwrap_or(self.glass.tint_alpha).min(15)
                } else {
                    0
                };
                if SurfaceStyle::has_layers_support() && (blur > 0 || t_alpha > 0) {
                    let t_color = tint_color.or(self.glass.tint_color).unwrap_or(self.surface);
                    base.bg = spec.bg_override;
                    base.border_color = spec
                        .border_color
                        .or(self.glass.border_color)
                        .or(Some(self.colors.border_strong));
                    base.border_width = spec.border_width.unwrap_or(self.glass.border_width);
                    active_glass_layer = Some(Layer {
                        backdrop_radius: blur,
                        tint_color: t_color,
                        tint_alpha: t_alpha,
                        ..Layer::OPAQUE
                    });
                    material_label = match (blur > 0, t_alpha > 0) {
                        (true, true) => "glass+tint",
                        (true, false) => "glass",
                        (false, true) => "tint",
                        (false, false) => "solid",
                    };
                } else {
                    base.bg = Some(spec.bg_override.unwrap_or(default_surface));
                    base.border_color = spec.border_color.or(Some(default_border));
                    base.border_width = spec
                        .border_width
                        .unwrap_or(self.shape.elevated_border_width);
                    material_label = "solid(fallback)";
                }
            }
        }

        base.radius = default_radius;
        if !base.smooth_corners {
            base.smooth_corners = self.shape.smooth_corners;
        }
        base.style_source = self.source.declared().with_material(material_label);

        let opacity = if self.effects.group_opacity {
            spec.compositor.opacity.min(15)
        } else {
            15
        };
        let projection = if self.effects.projection_3d {
            spec.compositor.projection
        } else {
            Projection(0)
        };
        let need_layer = active_glass_layer.is_some()
            || spec.compositor.isolate
            || opacity < 15
            || projection.0 != 0;
        if SurfaceStyle::has_layers_support() && need_layer {
            let layer = active_glass_layer.unwrap_or(Layer::OPAQUE);
            effect = effect.with_layer(Layer {
                opacity,
                projection,
                ..layer
            });
        }

        effect.composition = spec.composition;
        ResolvedSurface {
            props: base,
            effect,
        }
    }

    #[track_caller]
    pub fn control(&self) -> NodeProps {
        let min_h = if self.typography.body == FontId::Display28 {
            font_min_line_height(FontId::Display28).saturating_add(6)
        } else {
            0
        };
        NodeProps {
            style_source: self.source.declared().with_variant("control"),
            bg: Some(self.surface),
            border_color: Some(self.border),
            border_width: self.shape.border_width,
            radius: self.shape.radius_md,
            smooth_corners: self.shape.smooth_corners,
            padding: EdgeInsets::symmetric(self.density.pad_x, self.density.pad_y),
            fg: self.text,
            accent: self.accent,
            focus_color: self.focus,
            overlay_color: self.overlay,
            focus_ring: self.interaction.focus,
            press_feedback: self.interaction.press_surface,
            font: self.typography.body,
            wrap: self.typography.wrap,
            text_gamma: self.typography.gamma,
            subpixel: self.typography.subpixel,
            letter_spacing: self.typography.letter_spacing,
            line_spacing: self.typography.line_spacing,
            width: Length::Fill(1),
            height: Length::Px(u32::from(self.density.control_height.max(min_h))),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new().input(InputSpec::TRIGGER)
        }
    }

    #[track_caller]
    pub fn button(&self, variant: ButtonVariant) -> Props<Button> {
        self.button_state(variant, true)
    }

    #[track_caller]
    pub fn button_state(&self, variant: ButtonVariant, enabled: bool) -> Props<Button> {
        Props::<Button>::new()
            .variant(variant)
            .enabled(enabled)
            .with_theme(self)
    }

    /// Attach the theme's optional pointer proximity effect to a mounted button.
    pub fn apply_button_hover(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
    ) -> Result<(), BuildError> {
        #[cfg(feature = "interactive-overlays")]
        if self.interaction.proximity_radius > 0 {
            ui.try_set_proximity_hover(key, self.interaction.proximity_radius);
        }
        #[cfg(not(feature = "interactive-overlays"))]
        let _ = (ui, key);
        Ok(())
    }

    #[track_caller]
    fn button_appearance(&self, variant: ButtonVariant, enabled: bool) -> NodeProps {
        let mut preset = self.control();
        preset.parts = self.parts.resolve(crate::WidgetClass::BUTTON);
        if enabled {
            preset.style_source = self.source.declared().with_variant(variant.name());
            preset.overlay_color = self.interaction.ink_color.unwrap_or(self.accent);
            preset = preset.state_motion(self.motion.state(MotionState::Pressed, None));
            match variant {
                ButtonVariant::Surface => {}
                ButtonVariant::Primary => {
                    preset.bg = Some(self.accent);
                    preset.fg = self.on_accent;
                    preset.border_color = Some(self.accent);
                    preset.overlay_color = self.on_accent;
                    preset.press_feedback = self.interaction.press_accent;
                }
                ButtonVariant::Secondary => {
                    preset.bg = Some(self.surface_alt);
                }
                ButtonVariant::Outline => {
                    preset.bg = None;
                    preset.fg = self.accent;
                    preset.border_color = Some(self.accent);
                    preset.border_width = self.shape.border_width.max(1);
                    preset.overlay_color = self.accent;
                    if !self.is_monochrome() {
                        preset.press_feedback = PressFeedback::AccentTint(4);
                    }
                }
                ButtonVariant::Ghost => {
                    preset.bg = None;
                    preset.border_color = None;
                    preset.border_width = 0;
                    preset.overlay_color = self.accent;
                    if !self.is_monochrome() {
                        preset.press_feedback = PressFeedback::AccentTint(3);
                    }
                }
                ButtonVariant::Danger => {
                    preset.bg = Some(self.danger);
                    preset.fg = self.colors.on_danger;
                    preset.border_color = Some(self.danger);
                    preset.overlay_color = self.colors.on_danger;
                    preset.press_feedback = self.interaction.press_accent;
                }
            }
        } else {
            preset.style_source = self.source.declared().with_variant("disabled");
            preset.bg = Some(self.surface_alt);
            preset.fg = self.text_muted;
            preset.press_feedback = PressFeedback::None;
        }
        preset
    }

    #[track_caller]
    pub fn primary_button(&self) -> Props<Button> {
        self.button(ButtonVariant::Primary)
    }

    #[track_caller]
    pub fn secondary_button(&self) -> Props<Button> {
        self.button(ButtonVariant::Secondary)
    }

    #[track_caller]
    pub fn outline_button(&self) -> Props<Button> {
        self.button(ButtonVariant::Outline)
    }

    #[track_caller]
    pub fn ghost_button(&self) -> Props<Button> {
        self.button(ButtonVariant::Ghost)
    }

    #[track_caller]
    pub fn danger_button(&self) -> Props<Button> {
        self.button(ButtonVariant::Danger)
    }

    #[track_caller]
    pub fn disabled_button(&self) -> Props<Button> {
        self.button_state(ButtonVariant::Surface, false)
    }

    #[track_caller]
    pub fn card(&self) -> NodeProps {
        NodeProps {
            style_source: self.source.declared(),
            bg: Some(self.surface),
            border_color: Some(self.border),
            border_width: self.shape.border_width,
            radius: self.shape.radius_md,
            smooth_corners: self.shape.smooth_corners,
            padding: EdgeInsets::all(self.density.card_pad),
            gap: self.density.spacing,
            align_cross: Align::Stretch,
            width: Length::Fill(1),
            height: Length::Content,
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }

    #[track_caller]
    pub fn toggle(&self, checked: bool) -> NodeProps {
        let mut parts = self.parts.resolve(crate::WidgetClass::TOGGLE);
        if !self.is_monochrome()
            && parts.track_thickness().is_none()
            && self.density.control_height >= 28
        {
            let track_h = ((u32::from(self.density.control_height) * 13) / 16).clamp(16, 255) as u8;
            parts = parts.merge(
                Toggle::parts()
                    .track(PartStyle::new().thickness(track_h))
                    .resolved(),
            );
        }
        NodeProps {
            geometry: if self.is_monochrome() {
                None
            } else {
                Some(&TOGGLE_GEOMETRY)
            },
            parts,
            style_source: self.source.declared(),
            bg: Some(self.surface_alt),
            border_color: Some(self.border),
            border_width: self.shape.border_width,
            radius: self.shape.radius_md,
            accent: self.accent,
            fg: self.colors.knob,
            focus_color: self.focus,
            focus_ring: self.interaction.focus,
            checked,
            width: Length::Px(self.density.toggle_width.into()),
            height: Length::Px(self.density.control_height.into()),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new().input(InputSpec::TOGGLE)
        }
        .state_motion(self.motion.state(MotionState::Checked, None))
    }

    #[track_caller]
    pub fn slider(&self, value: i16) -> NodeProps {
        NodeProps {
            geometry: Some(&SLIDER_GEOMETRY),
            parts: self.parts.resolve(crate::WidgetClass::SLIDER),
            style_source: self.source.declared(),
            bg: Some(self.surface_alt),
            radius: self.shape.radius_md,
            accent: self.accent,
            fg: self.colors.knob,
            focus_color: self.focus,
            focus_ring: self.interaction.focus,
            value,
            width: Length::Fill(1),
            height: Length::Px(self.density.control_height.into()),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new().input(InputSpec::LINEAR_X.with_clickable(true))
        }
        .state_motion(self.motion.state(MotionState::Value, None))
    }

    #[track_caller]
    pub fn progress_bar(&self, value: i16) -> NodeProps {
        NodeProps {
            parts: self.parts.resolve(crate::WidgetClass::PROGRESS),
            style_source: self.source.declared(),
            bg: Some(self.surface_alt),
            border_color: Some(self.border),
            border_width: self.shape.border_width,
            radius: (self.density.progress_height / 2).min(255) as u8,
            accent: self.accent,
            fg: self.text,
            value,
            width: Length::Fill(1),
            height: Length::Px(self.density.progress_height.into()),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
        .state_motion(self.motion.state(MotionState::Value, None))
    }

    #[track_caller]
    pub fn sparkline(&self) -> NodeProps {
        NodeProps {
            parts: self.parts.resolve(crate::WidgetClass::SPARKLINE),
            style_source: self.source.declared(),
            bg: Some(self.surface),
            border_color: Some(self.border),
            border_width: self.shape.border_width,
            radius: self.shape.radius_md,
            padding: EdgeInsets::all(self.density.card_pad),
            accent: self.accent,
            fg: self.text,
            width: Length::Fill(1),
            height: Length::Px(self.density.sparkline_height.into()),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }

    #[track_caller]
    pub fn title(&self) -> NodeProps {
        let min_h = if self.typography.title == FontId::Display28 {
            font_min_line_height(FontId::Display28)
        } else {
            0
        };
        NodeProps {
            style_source: self.source.declared(),
            fg: self.text,
            font: self.typography.title,
            wrap: self.typography.wrap,
            text_gamma: self.typography.gamma,
            subpixel: self.typography.subpixel,
            letter_spacing: self.typography.letter_spacing,
            line_spacing: self.typography.line_spacing,
            max_lines: 1,
            ellipsis: EllipsisMode::End,
            align_cross: Align::Center,
            width: Length::Fill(1),
            height: Length::Px(u32::from(self.density.title_height.max(min_h))),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }

    #[track_caller]
    pub fn display(&self) -> NodeProps {
        NodeProps {
            style_source: self.source.declared(),
            fg: self.text,
            font: self.typography.display,
            wrap: self.typography.wrap,
            text_gamma: self.typography.gamma,
            subpixel: self.typography.subpixel,
            letter_spacing: self.typography.letter_spacing,
            line_spacing: self.typography.line_spacing,
            align_cross: Align::Center,
            width: Length::Fill(1),
            height: Length::Content,
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }

    #[track_caller]
    pub fn paragraph(&self) -> NodeProps {
        NodeProps {
            parts: self.parts.native(PartClass::Label),
            style_source: self.source.declared(),
            fg: self.text,
            font: self.typography.body,
            wrap: WrapMode::Word,
            text_gamma: self.typography.gamma,
            subpixel: self.typography.subpixel,
            letter_spacing: self.typography.letter_spacing,
            line_spacing: self.typography.line_spacing,
            max_lines: 0,
            ellipsis: EllipsisMode::None,
            width: Length::Fill(1),
            height: Length::Content,
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }

    #[track_caller]
    pub fn caption(&self) -> NodeProps {
        let min_h = if self.typography.caption == FontId::Display28 {
            font_min_line_height(FontId::Display28)
        } else {
            0
        };
        NodeProps {
            style_source: self.source.declared(),
            fg: self.text_muted,
            font: self.typography.caption,
            wrap: self.typography.wrap,
            text_gamma: self.typography.gamma,
            subpixel: self.typography.subpixel,
            letter_spacing: self.typography.letter_spacing,
            line_spacing: self.typography.line_spacing,
            align_cross: Align::Center,
            width: Length::Fill(1),
            height: Length::Px(u32::from(self.density.caption_height.max(min_h))),
            monochrome: Some(self.is_monochrome()),
            ..NodeProps::new()
        }
    }
}

/// Per-component overrides. An unassigned token inherits its parent theme.
#[derive(Default, Copy, Clone)]
pub struct Style {
    pub background: Option<Rgb565>,
    pub surface: Option<Rgb565>,
    pub surface_alt: Option<Rgb565>,
    pub border: Option<Rgb565>,
    pub text: Option<Rgb565>,
    pub text_muted: Option<Rgb565>,
    pub accent: Option<Rgb565>,
    pub on_accent: Option<Rgb565>,
    pub focus: Option<Rgb565>,
    pub danger: Option<Rgb565>,
    pub success: Option<Rgb565>,
    pub overlay: Option<Rgb565>,
    pub font: Option<FontId>,
    pub spacing: Option<u16>,
    pub control_height: Option<u16>,
    pub radius: Option<u8>,
    pub colors: Option<ColorScheme>,
    pub density: Option<Density>,
    pub shape: Option<Shape>,
    pub typography: Option<Typography>,
    pub elevations: Option<ElevationScale>,
    pub glass: Option<GlassStyle>,
    pub interaction: Option<InteractionStyle>,
    pub motion: Option<Motion>,
    pub effects: Option<EffectsConfig>,
}

impl Theme {
    #[track_caller]
    pub fn with(self, style: Style) -> Self {
        let base_colors = style.colors.unwrap_or(self.colors);
        let colors = ColorScheme {
            background: style.background.unwrap_or(base_colors.background),
            surface: style.surface.unwrap_or(base_colors.surface),
            surface_alt: style.surface_alt.unwrap_or(base_colors.surface_alt),
            border: style.border.unwrap_or(base_colors.border),
            text: style.text.unwrap_or(base_colors.text),
            text_muted: style.text_muted.unwrap_or(base_colors.text_muted),
            accent: style.accent.unwrap_or(base_colors.accent),
            on_accent: style.on_accent.unwrap_or(base_colors.on_accent),
            focus: style.focus.unwrap_or(base_colors.focus),
            danger: style.danger.unwrap_or(base_colors.danger),
            success: style.success.unwrap_or(base_colors.success),
            overlay: style.overlay.unwrap_or(base_colors.overlay),
            ..base_colors
        };
        let base_density = style.density.unwrap_or(self.density);
        let density = Density {
            spacing: style.spacing.unwrap_or(base_density.spacing),
            control_height: style.control_height.unwrap_or(base_density.control_height),
            ..base_density
        };
        let base_shape = style.shape.unwrap_or(self.shape);
        let shape = if let Some(r) = style.radius {
            Shape {
                radius_md: r,
                ..base_shape
            }
        } else {
            base_shape
        };
        let base_typo = style.typography.unwrap_or(self.typography);
        let typography = if let Some(f) = style.font {
            Typography {
                body: f,
                ..base_typo
            }
        } else {
            base_typo
        };
        let elevations = style.elevations.unwrap_or(self.elevations);
        let glass = style.glass.unwrap_or(self.glass);
        let interaction = style.interaction.unwrap_or(self.interaction);
        let mut motion = style.motion.unwrap_or(self.motion);
        motion.reduced |= self.motion.reduced;
        let effects = style.effects.unwrap_or(self.effects);

        let mut next = self;
        next.source = next.source.scoped_tokens([
            style.background.is_some()
                || style
                    .colors
                    .is_some_and(|c| c.background != self.background),
            style.surface.is_some()
                || style.surface_alt.is_some()
                || style.colors.is_some_and(|c| c.surface != self.surface),
            style.border.is_some() || style.colors.is_some_and(|c| c.border != self.border),
            style.text.is_some() || style.text_muted.is_some() || style.colors.is_some(),
            style.accent.is_some() || style.on_accent.is_some(),
            style.danger.is_some() || style.success.is_some(),
            style.focus.is_some() || style.interaction.is_some(),
            style.interaction.is_some(),
            style.font.is_some() || style.typography.is_some(),
            style.spacing.is_some() || style.control_height.is_some() || style.density.is_some(),
            style.radius.is_some() || style.shape.is_some(),
            style.elevations.is_some(),
            style.glass.is_some(),
            style.motion.is_some() || style.effects.is_some(),
        ]);
        next.colors = colors;
        next.density = density;
        next.shape = shape;
        next.typography = typography;
        next.elevations = elevations;
        next.glass = glass;
        next.interaction = interaction;
        next.motion = motion;
        next.effects = effects;
        next
    }
}
