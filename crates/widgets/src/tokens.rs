use liuli::core::capacity::MAX_THEME_OVERRIDES;
use liuli::core::part_style::{ClassDefault, PartClass, StyledControl};
use liuli::prelude::*;

pub use liuli::core::color::{contrast_ratio_x10, relative_luminance_scaled};

/// Convert 8-bit per-channel sRGB components to `Rgb565`.
#[inline]
pub const fn rgb8(r: u8, g: u8, b: u8) -> Rgb565 {
    liuli::core::color::rgb888_to_rgb565_trunc(r, g, b)
}

/// Panel color capability profile for widget and theme rendering adaptation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ColorMode {
    #[default]
    FullColor = 0,
    Grayscale = 1,
    Monochrome1Bit = 2,
}

/// Responsive display tier classification derived from logical viewport dimensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ViewportClass {
    /// Micro screens such as `128x64`, `128x32`, or `96x96`.
    Micro = 0,
    /// Small screens such as `160x128`, `240x240`, or `240x320`.
    Compact = 1,
    /// Medium HMI panels (`320x240` .. `639x480`).
    #[default]
    Regular = 2,
    /// Wide panels (`>= 640px`, e.g. `800x480`, `1024x600`).
    Wide = 3,
}

const fn const_isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << ((64 - n.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

impl ViewportClass {
    /// Classify a logical viewport size into a responsive UI density/layout tier.
    #[inline]
    pub const fn from_size(size: Size) -> Self {
        let min_dim = if size.width < size.height {
            size.width
        } else {
            size.height
        };
        let area = (size.width as u64) * (size.height as u64);
        if min_dim <= 96 || area <= 16_384 {
            Self::Micro
        } else if size.width < 320 || size.height < 280 {
            Self::Compact
        } else if size.width >= 640 {
            Self::Wide
        } else {
            Self::Regular
        }
    }

    #[inline]
    pub const fn is_micro(self) -> bool {
        matches!(self, Self::Micro)
    }

    /// Compute horizontal safe inset per side for a row `[y, y + row_h)` inside a round display bezel.
    pub const fn polar_safe_inset_x(diameter: u32, y: i32, row_h: u32, margin: u16) -> u16 {
        if diameter == 0 {
            return margin;
        }
        let r = (diameter / 2) as i64;
        let cy = r;
        let y0 = y as i64;
        let y1 = y0 + (if row_h > 0 { row_h as i64 - 1 } else { 0 });
        let d0 = (y0 - cy).abs();
        let d1 = (y1 - cy).abs();
        let worst_dy = if d0 > d1 { d0 } else { d1 };
        if worst_dy >= r {
            let half = diameter / 2;
            return if half > u16::MAX as u32 {
                u16::MAX
            } else {
                half as u16
            };
        }
        let half_chord = const_isqrt_u64((r * r - worst_dy * worst_dy) as u64) as i64;
        let inset = (r - half_chord) + (margin as i64);
        if inset < 0 {
            0
        } else if inset > u16::MAX as i64 {
            u16::MAX
        } else {
            inset as u16
        }
    }
}

/// Semantic color palette with tonal elevation and interactive feedback roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorScheme {
    pub background: Rgb565,
    pub surface: Rgb565,
    pub surface_raised: Rgb565,
    pub surface_floating: Rgb565,
    pub surface_alt: Rgb565,
    pub border: Rgb565,
    pub border_strong: Rgb565,
    pub text: Rgb565,
    pub text_muted: Rgb565,
    pub text_disabled: Rgb565,
    pub accent: Rgb565,
    pub on_accent: Rgb565,
    pub danger: Rgb565,
    pub on_danger: Rgb565,
    pub success: Rgb565,
    pub warning: Rgb565,
    pub focus: Rgb565,
    pub overlay: Rgb565,
    pub knob: Rgb565,
    pub is_dark: bool,
    pub color_mode: ColorMode,
}

impl ColorScheme {
    pub const LIULI_DARK: Self = Self {
        background: rgb8(16, 20, 28),
        surface: rgb8(24, 32, 44),
        surface_raised: rgb8(30, 40, 56),
        surface_floating: rgb8(38, 50, 70),
        surface_alt: rgb8(36, 46, 62),
        border: rgb8(54, 68, 88),
        border_strong: rgb8(84, 104, 134),
        text: rgb8(240, 246, 252),
        text_muted: rgb8(148, 163, 184),
        text_disabled: rgb8(106, 120, 140),
        accent: rgb8(20, 144, 236),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(224, 64, 76),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(48, 208, 136),
        warning: rgb8(245, 178, 52),
        focus: rgb8(255, 196, 64),
        overlay: rgb8(6, 10, 16),
        knob: rgb8(252, 254, 255),
        is_dark: true,
        color_mode: ColorMode::FullColor,
    };

    pub const LIULI_LIGHT: Self = Self {
        background: rgb8(236, 241, 246),
        surface: rgb8(255, 255, 255),
        surface_raised: rgb8(255, 255, 255),
        surface_floating: rgb8(255, 255, 255),
        surface_alt: rgb8(226, 233, 238),
        border: rgb8(200, 212, 222),
        border_strong: rgb8(152, 168, 184),
        text: rgb8(18, 26, 38),
        text_muted: rgb8(96, 110, 130),
        text_disabled: rgb8(136, 150, 168),
        accent: rgb8(16, 118, 214),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(208, 44, 56),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(18, 156, 98),
        warning: rgb8(204, 124, 12),
        focus: rgb8(234, 112, 12),
        overlay: rgb8(16, 24, 36),
        knob: rgb8(252, 254, 255),
        is_dark: false,
        color_mode: ColorMode::FullColor,
    };

    pub const CLASSIC_DARK: Self = Self {
        background: rgb8(14, 16, 20),
        surface: rgb8(24, 28, 34),
        surface_raised: rgb8(32, 36, 44),
        surface_floating: rgb8(40, 46, 56),
        surface_alt: rgb8(38, 44, 54),
        border: rgb8(60, 68, 82),
        border_strong: rgb8(92, 104, 122),
        text: rgb8(244, 246, 248),
        text_muted: rgb8(162, 170, 182),
        text_disabled: rgb8(112, 120, 132),
        accent: rgb8(14, 132, 114),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(216, 62, 72),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(44, 196, 128),
        warning: rgb8(236, 172, 46),
        focus: rgb8(88, 224, 196),
        overlay: rgb8(4, 6, 8),
        knob: rgb8(252, 254, 255),
        is_dark: true,
        color_mode: ColorMode::FullColor,
    };

    pub const CLASSIC_LIGHT: Self = Self {
        background: rgb8(240, 242, 245),
        surface: rgb8(255, 255, 255),
        surface_raised: rgb8(255, 255, 255),
        surface_floating: rgb8(255, 255, 255),
        surface_alt: rgb8(226, 230, 236),
        border: rgb8(194, 202, 212),
        border_strong: rgb8(140, 152, 166),
        text: rgb8(20, 24, 30),
        text_muted: rgb8(92, 102, 116),
        text_disabled: rgb8(138, 146, 158),
        accent: rgb8(12, 122, 106),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(204, 46, 56),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(16, 148, 92),
        warning: rgb8(192, 118, 14),
        focus: rgb8(12, 122, 106),
        overlay: rgb8(16, 20, 26),
        knob: rgb8(252, 254, 255),
        is_dark: false,
        color_mode: ColorMode::FullColor,
    };

    pub const INDUSTRIAL_DARK: Self = Self {
        background: rgb8(12, 14, 16),
        surface: rgb8(22, 24, 28),
        surface_raised: rgb8(30, 34, 40),
        surface_floating: rgb8(40, 44, 52),
        surface_alt: rgb8(34, 38, 44),
        border: rgb8(68, 74, 84),
        border_strong: rgb8(108, 116, 128),
        text: rgb8(248, 248, 246),
        text_muted: rgb8(168, 174, 182),
        text_disabled: rgb8(110, 116, 124),
        accent: rgb8(196, 88, 12),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(216, 56, 56),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(52, 198, 112),
        warning: rgb8(244, 188, 40),
        focus: rgb8(255, 188, 40),
        overlay: rgb8(4, 4, 6),
        knob: rgb8(252, 254, 255),
        is_dark: true,
        color_mode: ColorMode::FullColor,
    };

    pub const INDUSTRIAL_LIGHT: Self = Self {
        background: rgb8(232, 234, 238),
        surface: rgb8(250, 250, 252),
        surface_raised: rgb8(255, 255, 255),
        surface_floating: rgb8(255, 255, 255),
        surface_alt: rgb8(218, 222, 228),
        border: rgb8(174, 180, 190),
        border_strong: rgb8(120, 128, 140),
        text: rgb8(16, 18, 22),
        text_muted: rgb8(84, 90, 100),
        text_disabled: rgb8(132, 138, 148),
        accent: rgb8(184, 76, 8),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(198, 40, 46),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(20, 142, 82),
        warning: rgb8(182, 106, 8),
        focus: rgb8(184, 76, 8),
        overlay: rgb8(12, 14, 18),
        knob: rgb8(252, 254, 255),
        is_dark: false,
        color_mode: ColorMode::FullColor,
    };

    pub const MONO_DARK: Self = Self {
        background: rgb8(0, 0, 0),
        surface: rgb8(0, 0, 0),
        surface_raised: rgb8(0, 0, 0),
        surface_floating: rgb8(0, 0, 0),
        surface_alt: rgb8(0, 0, 0),
        border: rgb8(255, 255, 255),
        border_strong: rgb8(255, 255, 255),
        text: rgb8(255, 255, 255),
        text_muted: rgb8(200, 200, 200),
        text_disabled: rgb8(160, 160, 160),
        accent: rgb8(255, 255, 255),
        on_accent: rgb8(0, 0, 0),
        danger: rgb8(255, 255, 255),
        on_danger: rgb8(0, 0, 0),
        success: rgb8(255, 255, 255),
        warning: rgb8(255, 255, 255),
        focus: rgb8(255, 255, 255),
        overlay: rgb8(0, 0, 0),
        knob: rgb8(255, 255, 255),
        is_dark: true,
        color_mode: ColorMode::Monochrome1Bit,
    };

    pub const MONO_LIGHT: Self = Self {
        background: rgb8(255, 255, 255),
        surface: rgb8(255, 255, 255),
        surface_raised: rgb8(255, 255, 255),
        surface_floating: rgb8(255, 255, 255),
        surface_alt: rgb8(255, 255, 255),
        border: rgb8(0, 0, 0),
        border_strong: rgb8(0, 0, 0),
        text: rgb8(0, 0, 0),
        text_muted: rgb8(48, 48, 48),
        text_disabled: rgb8(96, 96, 96),
        accent: rgb8(0, 0, 0),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(0, 0, 0),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(0, 0, 0),
        warning: rgb8(0, 0, 0),
        focus: rgb8(0, 0, 0),
        overlay: rgb8(255, 255, 255),
        knob: rgb8(0, 0, 0),
        is_dark: false,
        color_mode: ColorMode::Monochrome1Bit,
    };

    pub const GRAYSCALE_DARK: Self = Self {
        background: rgb8(8, 8, 8),
        surface: rgb8(20, 20, 20),
        surface_raised: rgb8(32, 32, 32),
        surface_floating: rgb8(44, 44, 44),
        surface_alt: rgb8(40, 40, 40),
        border: rgb8(92, 92, 92),
        border_strong: rgb8(148, 148, 148),
        text: rgb8(248, 248, 248),
        text_muted: rgb8(176, 176, 176),
        text_disabled: rgb8(116, 116, 116),
        accent: rgb8(220, 220, 220),
        on_accent: rgb8(12, 12, 12),
        danger: rgb8(240, 240, 240),
        on_danger: rgb8(12, 12, 12),
        success: rgb8(200, 200, 200),
        warning: rgb8(216, 216, 216),
        focus: rgb8(255, 255, 255),
        overlay: rgb8(0, 0, 0),
        knob: rgb8(255, 255, 255),
        is_dark: true,
        color_mode: ColorMode::Grayscale,
    };

    pub const GRAYSCALE_LIGHT: Self = Self {
        background: rgb8(244, 244, 244),
        surface: rgb8(255, 255, 255),
        surface_raised: rgb8(255, 255, 255),
        surface_floating: rgb8(255, 255, 255),
        surface_alt: rgb8(224, 224, 224),
        border: rgb8(160, 160, 160),
        border_strong: rgb8(96, 96, 96),
        text: rgb8(12, 12, 12),
        text_muted: rgb8(84, 84, 84),
        text_disabled: rgb8(136, 136, 136),
        accent: rgb8(32, 32, 32),
        on_accent: rgb8(255, 255, 255),
        danger: rgb8(24, 24, 24),
        on_danger: rgb8(255, 255, 255),
        success: rgb8(64, 64, 64),
        warning: rgb8(48, 48, 48),
        focus: rgb8(0, 0, 0),
        overlay: rgb8(16, 16, 16),
        knob: rgb8(24, 24, 24),
        is_dark: false,
        color_mode: ColorMode::Grayscale,
    };

    #[inline]
    pub const fn with_color_mode(mut self, mode: ColorMode) -> Self {
        self.color_mode = mode;
        self
    }

    #[inline]
    pub const fn is_monochrome(self) -> bool {
        matches!(self.color_mode, ColorMode::Monochrome1Bit)
    }

    #[inline]
    pub const fn with_background(mut self, c: Rgb565) -> Self {
        self.background = c;
        self
    }
    #[inline]
    pub const fn with_surface(mut self, c: Rgb565) -> Self {
        self.surface = c;
        self
    }
    #[inline]
    pub const fn with_surface_raised(mut self, c: Rgb565) -> Self {
        self.surface_raised = c;
        self
    }
    #[inline]
    pub const fn with_surface_floating(mut self, c: Rgb565) -> Self {
        self.surface_floating = c;
        self
    }
    #[inline]
    pub const fn with_surface_alt(mut self, c: Rgb565) -> Self {
        self.surface_alt = c;
        self
    }
    #[inline]
    pub const fn with_border(mut self, c: Rgb565) -> Self {
        self.border = c;
        self
    }
    #[inline]
    pub const fn with_border_strong(mut self, c: Rgb565) -> Self {
        self.border_strong = c;
        self
    }
    #[inline]
    pub const fn with_text(mut self, c: Rgb565) -> Self {
        self.text = c;
        self
    }
    #[inline]
    pub const fn with_text_muted(mut self, c: Rgb565) -> Self {
        self.text_muted = c;
        self
    }
    #[inline]
    pub const fn with_text_disabled(mut self, c: Rgb565) -> Self {
        self.text_disabled = c;
        self
    }
    #[inline]
    pub const fn with_accent(mut self, c: Rgb565) -> Self {
        self.accent = c;
        self
    }
    #[inline]
    pub const fn with_on_accent(mut self, c: Rgb565) -> Self {
        self.on_accent = c;
        self
    }
    #[inline]
    pub const fn with_danger(mut self, c: Rgb565) -> Self {
        self.danger = c;
        self
    }
    #[inline]
    pub const fn with_on_danger(mut self, c: Rgb565) -> Self {
        self.on_danger = c;
        self
    }
    #[inline]
    pub const fn with_success(mut self, c: Rgb565) -> Self {
        self.success = c;
        self
    }
    #[inline]
    pub const fn with_warning(mut self, c: Rgb565) -> Self {
        self.warning = c;
        self
    }
    #[inline]
    pub const fn with_focus(mut self, c: Rgb565) -> Self {
        self.focus = c;
        self
    }
    #[inline]
    pub const fn with_overlay(mut self, c: Rgb565) -> Self {
        self.overlay = c;
        self
    }
    #[inline]
    pub const fn with_knob(mut self, c: Rgb565) -> Self {
        self.knob = c;
        self
    }
}

/// Control sizing, rhythm, and inner padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Density {
    pub control_height: u16,
    pub spacing: u16,
    pub pad_x: u16,
    pub pad_y: u16,
    pub card_pad: u16,
    pub title_height: u16,
    pub caption_height: u16,
    pub progress_height: u16,
    pub sparkline_height: u16,
    pub toggle_width: u16,
}

pub const MONO_DEFAULT_POINTS: [i16; 17] = [
    0, 88, 248, 413, 558, 675, 765, 832, 881, 916, 942, 959, 972, 981, 987, 991, 1000,
];
pub const MONO_BOUNCY_POINTS: [i16; 17] = [
    0, 84, 260, 466, 661, 823, 944, 1023, 1067, 1083, 1082, 1070, 1053, 1036, 1021, 1009, 1000,
];
pub static MONO_DEFAULT_CURVE: StyleCurve = StyleCurve::Samples(&MONO_DEFAULT_POINTS);
pub static MONO_BOUNCY_CURVE: StyleCurve = StyleCurve::Samples(&MONO_BOUNCY_POINTS);
pub const MONO_SPRING_CURVE: StyleCurve = StyleCurve::Samples(&MONO_BOUNCY_POINTS);

impl Density {
    pub const MICRO: Self = Self {
        control_height: 16,
        spacing: 2,
        pad_x: 4,
        pad_y: 1,
        card_pad: 3,
        title_height: 14,
        caption_height: 12,
        progress_height: 8,
        sparkline_height: 28,
        toggle_width: 28,
    };

    pub const MONO_COMPACT: Self = Self {
        control_height: 24,
        spacing: 3,
        pad_x: 6,
        pad_y: 2,
        card_pad: 5,
        title_height: 18,
        caption_height: 14,
        progress_height: 7,
        sparkline_height: 52,
        toggle_width: 36,
    };

    pub const COMPACT: Self = Self {
        control_height: 28,
        spacing: 4,
        pad_x: 8,
        pad_y: 3,
        card_pad: 8,
        title_height: 22,
        caption_height: 18,
        progress_height: 12,
        sparkline_height: 76,
        toggle_width: 48,
    };

    pub const REGULAR: Self = Self {
        control_height: 32,
        spacing: 6,
        pad_x: 10,
        pad_y: 4,
        card_pad: 10,
        title_height: 26,
        caption_height: 22,
        progress_height: 14,
        sparkline_height: 96,
        toggle_width: 52,
    };

    pub const TOUCH: Self = Self {
        control_height: 38,
        spacing: 6,
        pad_x: 10,
        pad_y: 4,
        card_pad: 10,
        title_height: 26,
        caption_height: 22,
        progress_height: 14,
        sparkline_height: 96,
        toggle_width: 52,
    };

    pub const LARGE: Self = Self {
        control_height: 44,
        spacing: 10,
        pad_x: 14,
        pad_y: 6,
        card_pad: 14,
        title_height: 30,
        caption_height: 24,
        progress_height: 16,
        sparkline_height: 112,
        toggle_width: 56,
    };

    #[inline]
    pub const fn with_control_height(mut self, v: u16) -> Self {
        self.control_height = v;
        self
    }
    #[inline]
    pub const fn with_spacing(mut self, v: u16) -> Self {
        self.spacing = v;
        self
    }
    #[inline]
    pub const fn with_pad(mut self, pad_x: u16, pad_y: u16) -> Self {
        self.pad_x = pad_x;
        self.pad_y = pad_y;
        self
    }
    #[inline]
    pub const fn with_card_pad(mut self, v: u16) -> Self {
        self.card_pad = v;
        self
    }
    #[inline]
    pub const fn with_progress_height(mut self, v: u16) -> Self {
        self.progress_height = v;
        self
    }
    #[inline]
    pub const fn with_sparkline_height(mut self, v: u16) -> Self {
        self.sparkline_height = v;
        self
    }
}

impl Default for Density {
    fn default() -> Self {
        Self::REGULAR
    }
}

/// Corner geometry and border thickness scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub radius_sm: u8,
    pub radius_md: u8,
    pub radius_lg: u8,
    pub border_width: u8,
    pub elevated_border_width: u8,
    pub smooth_corners: bool,
}

impl Shape {
    pub const SHARP: Self = Self {
        radius_sm: 0,
        radius_md: 0,
        radius_lg: 2,
        border_width: 1,
        elevated_border_width: 1,
        smooth_corners: false,
    };

    pub const MONO: Self = Self {
        radius_sm: 0,
        radius_md: 1,
        radius_lg: 2,
        border_width: 1,
        elevated_border_width: 1,
        smooth_corners: false,
    };

    pub const INDUSTRIAL: Self = Self {
        radius_sm: 2,
        radius_md: 4,
        radius_lg: 6,
        border_width: 1,
        elevated_border_width: 1,
        smooth_corners: false,
    };

    pub const SOFT: Self = Self {
        radius_sm: 6,
        radius_md: 8,
        radius_lg: 10,
        border_width: 1,
        elevated_border_width: 1,
        smooth_corners: false,
    };

    pub const ROUNDED: Self = Self {
        radius_sm: 8,
        radius_md: 12,
        radius_lg: 16,
        border_width: 1,
        elevated_border_width: 1,
        smooth_corners: false,
    };

    #[inline]
    pub const fn with_radius_sm(mut self, r: u8) -> Self {
        self.radius_sm = r;
        self
    }
    #[inline]
    pub const fn with_radius_md(mut self, r: u8) -> Self {
        self.radius_md = r;
        self
    }
    #[inline]
    pub const fn with_radius_lg(mut self, r: u8) -> Self {
        self.radius_lg = r;
        self
    }
    #[inline]
    pub const fn with_all_radii(mut self, r: u8) -> Self {
        self.radius_sm = r.saturating_sub(2);
        self.radius_md = r;
        self.radius_lg = r.saturating_add(2);
        self
    }
    #[inline]
    pub const fn with_border_width(mut self, w: u8) -> Self {
        self.border_width = w;
        self
    }
    #[inline]
    pub const fn with_elevated_border_width(mut self, w: u8) -> Self {
        self.elevated_border_width = w;
        self
    }
    #[inline]
    pub const fn with_smooth_corners(mut self, smooth: bool) -> Self {
        self.smooth_corners = smooth;
        self
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self::SOFT
    }
}

/// Logical font slots and default text shaping/rendering attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typography {
    pub title: FontId,
    pub body: FontId,
    pub caption: FontId,
    pub display: FontId,
    pub wrap: WrapMode,
    pub gamma: TextGamma,
    pub subpixel: SubpixelOrder,
    pub letter_spacing: i8,
    pub line_spacing: i8,
}

impl Typography {
    pub const STANDARD: Self = Self {
        title: FontId::Body16,
        body: FontId::Body16,
        caption: FontId::Body16,
        display: FontId::Body16,
        wrap: WrapMode::Char,
        gamma: TextGamma::Linear,
        subpixel: SubpixelOrder::None,
        letter_spacing: 0,
        line_spacing: 0,
    };

    pub const COMPACT_CAPTIONS: Self = Self {
        title: FontId::Body16,
        body: FontId::Body16,
        caption: FontId::Small12,
        display: FontId::Body16,
        wrap: WrapMode::Char,
        gamma: TextGamma::Linear,
        subpixel: SubpixelOrder::None,
        letter_spacing: 0,
        line_spacing: 0,
    };

    #[inline]
    pub const fn all(font: FontId) -> Self {
        Self {
            title: font,
            body: font,
            caption: font,
            display: font,
            wrap: WrapMode::Char,
            gamma: TextGamma::Linear,
            subpixel: SubpixelOrder::None,
            letter_spacing: 0,
            line_spacing: 0,
        }
    }
    #[inline]
    pub const fn with_title(mut self, font: FontId) -> Self {
        self.title = font;
        self
    }
    #[inline]
    pub const fn with_body(mut self, font: FontId) -> Self {
        self.body = font;
        self
    }
    #[inline]
    pub const fn with_caption(mut self, font: FontId) -> Self {
        self.caption = font;
        self
    }
    #[inline]
    pub const fn with_display(mut self, font: FontId) -> Self {
        self.display = font;
        self
    }
    #[inline]
    pub const fn with_wrap(mut self, wrap: WrapMode) -> Self {
        self.wrap = wrap;
        self
    }
    #[inline]
    pub const fn with_gamma(mut self, gamma: TextGamma) -> Self {
        self.gamma = gamma;
        self
    }
    #[inline]
    pub const fn with_subpixel(mut self, subpixel: SubpixelOrder) -> Self {
        self.subpixel = subpixel;
        self
    }
    #[inline]
    pub const fn with_letter_spacing(mut self, letter_spacing: i8) -> Self {
        self.letter_spacing = letter_spacing;
        self
    }
    #[inline]
    pub const fn with_line_spacing(mut self, line_spacing: i8) -> Self {
        self.line_spacing = line_spacing;
        self
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Shadow geometry and optional tonal surface/border overrides for an elevated layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevationLevel {
    pub shadow_x: i8,
    pub shadow_y: i8,
    pub shadow_blur: u8,
    pub shadow_opacity: u8,
    pub ambient_y: i8,
    pub ambient_blur: u8,
    pub ambient_opacity: u8,
    pub shadow_color: Option<Rgb565>,
    pub surface_override: Option<Rgb565>,
    pub border_override: Option<Rgb565>,
}

impl ElevationLevel {
    pub const fn new(shadow_x: i8, shadow_y: i8, shadow_blur: u8, shadow_opacity: u8) -> Self {
        Self {
            shadow_x,
            shadow_y,
            shadow_blur,
            shadow_opacity: if shadow_opacity > 15 {
                15
            } else {
                shadow_opacity
            },
            ambient_y: 0,
            ambient_blur: 0,
            ambient_opacity: 0,
            shadow_color: None,
            surface_override: None,
            border_override: None,
        }
    }

    #[inline]
    pub const fn with_ambient(mut self, y: i8, blur: u8, opacity: u8) -> Self {
        self.ambient_y = y;
        self.ambient_blur = blur;
        self.ambient_opacity = if opacity > 15 { 15 } else { opacity };
        self
    }

    #[inline]
    pub const fn with_offset(mut self, x: i8, y: i8) -> Self {
        self.shadow_x = x;
        self.shadow_y = y;
        self
    }
    #[inline]
    pub const fn with_blur(mut self, blur: u8) -> Self {
        self.shadow_blur = blur;
        self
    }
    #[inline]
    pub const fn with_opacity(mut self, opacity: u8) -> Self {
        self.shadow_opacity = if opacity > 15 { 15 } else { opacity };
        self
    }
    #[inline]
    pub const fn with_shadow_color(mut self, color: Option<Rgb565>) -> Self {
        self.shadow_color = color;
        self
    }
    #[inline]
    pub const fn with_surface_override(mut self, color: Option<Rgb565>) -> Self {
        self.surface_override = color;
        self
    }
    #[inline]
    pub const fn with_border_override(mut self, color: Option<Rgb565>) -> Self {
        self.border_override = color;
        self
    }
}

/// Two-step elevation parameters above `Elevation::Flat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevationScale {
    pub raised: ElevationLevel,
    pub floating: ElevationLevel,
}

impl ElevationScale {
    pub const DARK: Self = Self {
        raised: ElevationLevel::new(0, 3, 4, 9),
        floating: ElevationLevel::new(0, 6, 10, 13),
    };

    pub const LIGHT: Self = Self {
        raised: ElevationLevel::new(0, 2, 4, 4),
        floating: ElevationLevel::new(0, 5, 10, 6),
    };

    pub const SUBTLE: Self = Self {
        raised: ElevationLevel::new(0, 2, 3, 5),
        floating: ElevationLevel::new(0, 4, 6, 8),
    };

    pub const DRAMATIC: Self = Self {
        raised: ElevationLevel::new(0, 4, 6, 10),
        floating: ElevationLevel::new(0, 8, 12, 14),
    };

    pub const MONO_DARK: Self = Self {
        raised: ElevationLevel::new(2, 2, 0, 15).with_shadow_color(Some(rgb8(255, 255, 255))),
        floating: ElevationLevel::new(3, 3, 0, 15).with_shadow_color(Some(rgb8(255, 255, 255))),
    };

    pub const MONO_LIGHT: Self = Self {
        raised: ElevationLevel::new(2, 2, 0, 15).with_shadow_color(Some(rgb8(0, 0, 0))),
        floating: ElevationLevel::new(3, 3, 0, 15).with_shadow_color(Some(rgb8(0, 0, 0))),
    };

    #[inline]
    pub const fn with_raised(mut self, level: ElevationLevel) -> Self {
        self.raised = level;
        self
    }
    #[inline]
    pub const fn with_floating(mut self, level: ElevationLevel) -> Self {
        self.floating = level;
        self
    }
}

impl Default for ElevationScale {
    fn default() -> Self {
        Self::DARK
    }
}

/// Frosted backdrop blur and tint scrim configuration for `Material::Glass`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassStyle {
    pub blur_radius: u8,
    pub tint_color: Option<Rgb565>,
    pub tint_alpha: u8,
    pub border_color: Option<Rgb565>,
    pub border_width: u8,
}

impl GlassStyle {
    pub const DARK_FROST: Self = Self {
        blur_radius: 5,
        tint_color: Some(rgb8(16, 24, 38)),
        tint_alpha: 7,
        border_color: Some(rgb8(116, 148, 184)),
        border_width: 1,
    };

    pub const LIGHT_FROST: Self = Self {
        blur_radius: 5,
        tint_color: Some(rgb8(244, 248, 254)),
        tint_alpha: 9,
        border_color: Some(rgb8(255, 255, 255)),
        border_width: 1,
    };

    pub const SUBTLE: Self = Self {
        blur_radius: 3,
        tint_color: None,
        tint_alpha: 5,
        border_color: None,
        border_width: 1,
    };

    pub const CRYSTAL: Self = Self {
        blur_radius: 7,
        tint_color: None,
        tint_alpha: 6,
        border_color: None,
        border_width: 1,
    };

    pub const TINT_ONLY: Self = Self {
        blur_radius: 0,
        tint_color: None,
        tint_alpha: 8,
        border_color: None,
        border_width: 1,
    };

    #[inline]
    pub const fn with_blur_radius(mut self, radius: u8) -> Self {
        self.blur_radius = if radius > 24 { 24 } else { radius };
        self
    }
    #[inline]
    pub const fn with_tint_color(mut self, color: Option<Rgb565>) -> Self {
        self.tint_color = color;
        self
    }
    #[inline]
    pub const fn with_tint_alpha(mut self, alpha: u8) -> Self {
        self.tint_alpha = if alpha > 15 { 15 } else { alpha };
        self
    }
    #[inline]
    pub const fn with_border_color(mut self, color: Option<Rgb565>) -> Self {
        self.border_color = color;
        self
    }
    #[inline]
    pub const fn with_border_width(mut self, width: u8) -> Self {
        self.border_width = width;
        self
    }
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self::DARK_FROST
    }
}

/// Interactive focus ring geometry, press feedback, and modal scrim tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteractionStyle {
    pub focus: FocusRingStyle,
    pub press_surface: PressFeedback,
    pub press_accent: PressFeedback,
    pub modal_scrim_alpha: u8,
    pub proximity_radius: u8,
    pub ink_color: Option<Rgb565>,
}

impl InteractionStyle {
    pub const DARK: Self = Self {
        focus: FocusRingStyle::DEFAULT,
        press_surface: PressFeedback::Lighten(2),
        press_accent: PressFeedback::Darken(3),
        modal_scrim_alpha: 10,
        proximity_radius: 0,
        ink_color: None,
    };

    pub const LIGHT: Self = Self {
        focus: FocusRingStyle::DEFAULT,
        press_surface: PressFeedback::Darken(2),
        press_accent: PressFeedback::Darken(3),
        modal_scrim_alpha: 10,
        proximity_radius: 0,
        ink_color: None,
    };

    pub const MONO: Self = Self {
        focus: FocusRingStyle {
            enabled: true,
            width: 1,
            offset: 1,
            rounded: false,
        },
        #[cfg(feature = "interactive-overlays")]
        press_surface: PressFeedback::None,
        #[cfg(feature = "interactive-overlays")]
        press_accent: PressFeedback::None,
        #[cfg(not(feature = "interactive-overlays"))]
        press_surface: PressFeedback::AccentTint(15),
        #[cfg(not(feature = "interactive-overlays"))]
        press_accent: PressFeedback::Darken(15),
        modal_scrim_alpha: 0,
        proximity_radius: 0,
        ink_color: None,
    };

    #[inline]
    pub const fn with_focus(mut self, focus: FocusRingStyle) -> Self {
        self.focus = focus;
        self
    }
    #[inline]
    pub const fn with_rounded_focus(mut self, rounded: bool) -> Self {
        self.focus.rounded = rounded;
        self
    }
    #[inline]
    pub const fn with_focus_width(mut self, width: u8) -> Self {
        self.focus.width = width;
        self
    }
    #[inline]
    pub const fn with_focus_offset(mut self, offset: u8) -> Self {
        self.focus.offset = offset;
        self
    }
    #[inline]
    pub const fn with_press_surface(mut self, feedback: PressFeedback) -> Self {
        self.press_surface = feedback;
        self
    }
    #[inline]
    pub const fn with_press_accent(mut self, feedback: PressFeedback) -> Self {
        self.press_accent = feedback;
        self
    }
    #[inline]
    pub const fn with_modal_scrim_alpha(mut self, alpha: u8) -> Self {
        self.modal_scrim_alpha = if alpha > 15 { 15 } else { alpha };
        self
    }
    #[inline]
    pub const fn with_proximity_radius(mut self, radius: u8) -> Self {
        self.proximity_radius = radius;
        self
    }
    #[inline]
    pub const fn with_ink_color(mut self, color: Option<Rgb565>) -> Self {
        self.ink_color = color;
        self
    }
}

impl Default for InteractionStyle {
    fn default() -> Self {
        Self::DARK
    }
}

/// Durations and easing curves used by themed controls and depth animations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// Applies to child scopes and local transitions as an accessibility preference.
    pub reduced: bool,
    pub state_ms: u16,
    pub state_curve: Option<&'static StyleCurve>,
    pub page: crate::transition::TransitionStyle,
    pub entrance: crate::transition::TransitionStyle,
    pub exit: crate::transition::TransitionStyle,
    pub toggle_easing: Easing,
    pub press_depth_ms: u16,
    pub press_depth_scale: u8,
    pub press_depth_easing: Easing,
    pub toast_ms: u64,
    pub flip_ms: u32,
}

impl Motion {
    pub const STANDARD: Self = Self {
        reduced: false,
        state_ms: 160,
        state_curve: None,
        page: crate::transition::TransitionStyle::new(
            crate::TransitionKind::SlideLeft,
            260,
            Easing::EaseOutCubic,
        ),
        entrance: crate::transition::TransitionStyle::new(
            crate::TransitionKind::FloatUp,
            720,
            Easing::Linear,
        ),
        exit: crate::transition::TransitionStyle::new(
            crate::TransitionKind::Fade,
            180,
            Easing::EaseInQuad,
        ),
        toggle_easing: Easing::EaseOutCubic,
        press_depth_ms: 120,
        press_depth_scale: 15,
        press_depth_easing: Easing::EaseOutCubic,
        toast_ms: 2000,
        flip_ms: 640,
    };

    pub const SNAPPY: Self = Self {
        reduced: false,
        state_ms: 85,
        state_curve: None,
        page: crate::transition::TransitionStyle::new(
            crate::TransitionKind::SlideLeft,
            160,
            Easing::EaseOutCubic,
        ),
        entrance: crate::transition::TransitionStyle::new(
            crate::TransitionKind::FloatUp,
            350,
            Easing::Linear,
        ),
        exit: crate::transition::TransitionStyle::new(
            crate::TransitionKind::Fade,
            100,
            Easing::EaseInQuad,
        ),
        toggle_easing: Easing::EaseOutCubic,
        press_depth_ms: 70,
        press_depth_scale: 12,
        press_depth_easing: Easing::EaseOutCubic,
        toast_ms: 1500,
        flip_ms: 420,
    };

    pub const REDUCED: Self = Self {
        reduced: true,
        state_ms: 0,
        state_curve: None,
        page: crate::transition::TransitionStyle::new(
            crate::TransitionKind::SlideLeft,
            0,
            Easing::EaseOutCubic,
        ),
        entrance: crate::transition::TransitionStyle::new(
            crate::TransitionKind::FloatUp,
            0,
            Easing::Linear,
        ),
        exit: crate::transition::TransitionStyle::new(
            crate::TransitionKind::Fade,
            0,
            Easing::EaseInQuad,
        ),
        toggle_easing: Easing::Linear,
        press_depth_ms: 0,
        press_depth_scale: 10,
        press_depth_easing: Easing::Linear,
        toast_ms: 2500,
        flip_ms: 0,
    };

    pub const MONO: Self = Self {
        reduced: false,
        state_ms: 220,
        state_curve: Some(&MONO_BOUNCY_CURVE),
        page: crate::transition::TransitionStyle {
            kind: crate::TransitionKind::SlideLeft,
            duration_ms: 210,
            curve: Curve::Samples(&MONO_BOUNCY_POINTS),
        },
        entrance: crate::transition::TransitionStyle {
            kind: crate::TransitionKind::FloatUp,
            duration_ms: 190,
            curve: Curve::Samples(&MONO_BOUNCY_POINTS),
        },
        exit: crate::transition::TransitionStyle::new(
            crate::TransitionKind::SlideDown,
            130,
            Easing::EaseInCubic,
        ),
        toggle_easing: Easing::EaseOutBack,
        press_depth_ms: 110,
        press_depth_scale: 30,
        press_depth_easing: Easing::EaseOutCubic,
        toast_ms: 1800,
        flip_ms: 360,
    };

    #[inline]
    pub const fn with_reduced(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }
    pub const fn with_state_curve(mut self, curve: &'static StyleCurve) -> Self {
        self.state_curve = Some(curve);
        self
    }
    pub const fn with_state_ms(mut self, ms: u16) -> Self {
        self.state_ms = ms;
        self
    }

    /// Resolve a timing override after inheriting the motion preference.
    pub const fn state(self, state: MotionState, local: Option<StateMotion>) -> StateMotion {
        let mut spec = match local {
            Some(s) => s,
            None if matches!(state, MotionState::Pressed) => {
                StateMotion::new(state, self.press_depth_ms, self.press_depth_easing)
            }
            None => StateMotion::new(state, self.state_ms, self.toggle_easing),
        };
        if local.is_none() {
            spec.curve = self.state_curve;
        }
        spec.state = state;
        if self.reduced {
            spec.duration_ms = 0;
        }
        spec
    }

    /// Scale a nominal millisecond duration by this motion profile (`0` when `reduced`).
    #[inline]
    pub const fn duration_ms(self, base_ms: u32) -> u32 {
        if self.reduced || self.state_ms == 0 || base_ms == 0 {
            return 0;
        }
        let scaled = (base_ms as u64 * self.state_ms as u64 + 80) / 160;
        if scaled == 0 {
            1
        } else if scaled > u32::MAX as u64 {
            u32::MAX
        } else {
            scaled as u32
        }
    }

    /// Derive a critically-damped (or theme-curved) [`SpringConfig`] matching this motion profile.
    #[inline]
    pub const fn spring_config(self) -> SpringConfig {
        if self.reduced || self.state_ms == 0 {
            return SpringConfig {
                stiffness: 1000,
                damping: 80,
                settle_pos_q8: i32::MAX / 2,
                settle_vel_q8: i32::MAX / 2,
            };
        }
        if self.state_curve.is_some()
            || matches!(
                self.toggle_easing,
                Easing::EaseOutBack | Easing::EaseOutBounce
            )
        {
            SpringConfig {
                stiffness: 230,
                damping: 19,
                settle_pos_q8: 128,
                settle_vel_q8: 512,
            }
        } else if self.state_ms <= 100 {
            SpringConfig {
                stiffness: 340,
                damping: 36,
                settle_pos_q8: 128,
                settle_vel_q8: 512,
            }
        } else if self.state_ms >= 240 {
            SpringConfig::GENTLE
        } else {
            SpringConfig::DEFAULT
        }
    }

    /// Derive an underdamped bouncy [`SpringConfig`] matching this motion profile.
    #[inline]
    pub const fn bouncy_spring_config(self) -> SpringConfig {
        if self.reduced || self.state_ms == 0 {
            return self.spring_config();
        }
        if self.state_ms <= 100 {
            SpringConfig {
                stiffness: 360,
                damping: 24,
                settle_pos_q8: 128,
                settle_vel_q8: 512,
            }
        } else if self.state_ms >= 240 {
            SpringConfig {
                stiffness: 140,
                damping: 13,
                settle_pos_q8: 128,
                settle_vel_q8: 512,
            }
        } else {
            SpringConfig::BOUNCY
        }
    }

    pub const fn with_toggle_easing(self, easing: Easing) -> Self {
        self.with_state_easing(easing)
    }
    pub const fn with_state_easing(mut self, easing: Easing) -> Self {
        self.state_curve = None;
        self.toggle_easing = easing;
        self
    }
    #[inline]
    pub const fn with_press_depth_ms(mut self, ms: u16) -> Self {
        self.press_depth_ms = ms;
        self
    }
    #[inline]
    pub const fn with_press_depth_scale(mut self, scale: u8) -> Self {
        self.press_depth_scale = if scale > 30 { 30 } else { scale };
        self
    }
    #[inline]
    pub const fn with_press_depth_easing(mut self, easing: Easing) -> Self {
        self.press_depth_easing = easing;
        self
    }
    #[inline]
    pub const fn with_toast_ms(mut self, ms: u64) -> Self {
        self.toast_ms = ms;
        self
    }
    #[inline]
    pub const fn with_flip_ms(mut self, ms: u32) -> Self {
        self.flip_ms = ms;
        self
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Convenience preset tiers that construct an `EffectsConfig`. Every capability remains
/// individually overridable on `EffectsConfig` afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectTier {
    Flat,
    Depth,
    Tinted,
    Glass,
}

/// Fine-grained visual capability gates and hardware budget limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectsConfig {
    pub shadows: bool,
    pub max_shadow_blur: u8,
    pub shadow_opacity_scale: u8,
    pub press_depth: bool,
    pub elevation_tone: bool,
    pub glass_blur: bool,
    pub max_blur_radius: u8,
    pub glass_tint: bool,
    pub group_opacity: bool,
    pub projection_3d: bool,
}

impl EffectsConfig {
    pub const FLAT: Self = Self {
        shadows: false,
        max_shadow_blur: 0,
        shadow_opacity_scale: 0,
        press_depth: false,
        elevation_tone: true,
        glass_blur: false,
        max_blur_radius: 0,
        glass_tint: false,
        group_opacity: false,
        projection_3d: false,
    };

    pub const DEPTH: Self = Self {
        shadows: true,
        max_shadow_blur: 12,
        shadow_opacity_scale: 15,
        press_depth: true,
        elevation_tone: true,
        glass_blur: false,
        max_blur_radius: 0,
        glass_tint: false,
        group_opacity: false,
        projection_3d: false,
    };

    pub const TINTED: Self = Self {
        shadows: true,
        max_shadow_blur: 12,
        shadow_opacity_scale: 15,
        press_depth: true,
        elevation_tone: true,
        glass_blur: false,
        max_blur_radius: 0,
        glass_tint: true,
        group_opacity: true,
        projection_3d: true,
    };

    pub const GLASS: Self = Self {
        shadows: true,
        max_shadow_blur: 12,
        shadow_opacity_scale: 15,
        press_depth: true,
        elevation_tone: true,
        glass_blur: true,
        max_blur_radius: 8,
        glass_tint: true,
        group_opacity: true,
        projection_3d: true,
    };

    pub const MONO: Self = Self {
        shadows: true,
        max_shadow_blur: 0,
        shadow_opacity_scale: 15,
        press_depth: true,
        elevation_tone: false,
        glass_blur: false,
        max_blur_radius: 0,
        glass_tint: false,
        group_opacity: false,
        projection_3d: false,
    };

    #[inline]
    pub const fn from_tier(tier: EffectTier) -> Self {
        match tier {
            EffectTier::Flat => Self::FLAT,
            EffectTier::Depth => Self::DEPTH,
            EffectTier::Tinted => Self::TINTED,
            EffectTier::Glass => Self::GLASS,
        }
    }

    #[inline]
    pub const fn with_shadows(mut self, enabled: bool) -> Self {
        self.shadows = enabled;
        self
    }
    #[inline]
    pub const fn with_max_shadow_blur(mut self, blur: u8) -> Self {
        self.max_shadow_blur = blur;
        self
    }
    #[inline]
    pub const fn with_shadow_opacity_scale(mut self, scale: u8) -> Self {
        self.shadow_opacity_scale = if scale > 15 { 15 } else { scale };
        self
    }
    #[inline]
    pub const fn with_press_depth(mut self, enabled: bool) -> Self {
        self.press_depth = enabled;
        self
    }
    #[inline]
    pub const fn with_elevation_tone(mut self, enabled: bool) -> Self {
        self.elevation_tone = enabled;
        self
    }
    #[inline]
    pub const fn with_glass_blur(mut self, enabled: bool) -> Self {
        self.glass_blur = enabled;
        self
    }
    #[inline]
    pub const fn with_max_blur_radius(mut self, radius: u8) -> Self {
        self.max_blur_radius = if radius > 24 { 24 } else { radius };
        self
    }
    #[inline]
    pub const fn with_glass_tint(mut self, enabled: bool) -> Self {
        self.glass_tint = enabled;
        self
    }
    #[inline]
    pub const fn with_group_opacity(mut self, enabled: bool) -> Self {
        self.group_opacity = enabled;
        self
    }
    #[inline]
    pub const fn with_projection_3d(mut self, enabled: bool) -> Self {
        self.projection_3d = enabled;
        self
    }
}

impl Default for EffectsConfig {
    fn default() -> Self {
        Self::GLASS
    }
}

/// Stable, namespaced style identity published by the widget's author.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetClass(pub &'static str);
impl WidgetClass {
    pub const BUTTON: Self = Self("liuli.button");
    pub const TOGGLE: Self = Self("liuli.toggle");
    pub const GAUGE: Self = Self("liuli.gauge");
    pub const SLIDER: Self = Self("liuli.slider");
    pub const SCROLLBAR: Self = Self("liuli.scrollbar");
    pub const PROGRESS: Self = Self("liuli.progress");
    pub const SPARKLINE: Self = Self("liuli.sparkline");
    pub const TAB: Self = Self("liuli.tab");
    pub const MENU_ITEM: Self = Self("liuli.menu.item");
    pub const MENU_BACK: Self = Self("liuli.menu.back");
    pub const CHECKBOX: Self = Self("liuli.checkbox");
    pub const RADIO: Self = Self("liuli.radio");
    pub const TEXT_INPUT: Self = Self("liuli.text_input");
    pub const NAV_ITEM: Self = Self("liuli.nav.item");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartRule {
    pub class: WidgetClass,
    pub parts: ResolvedParts,
}

/// Default part-level and state-aware style overrides applied per widget kind by `ThemedUi`.
#[derive(Clone, Copy, Debug)]
pub struct ComponentParts {
    pub(crate) rules: &'static [PartRule],
    defaults: &'static [ClassDefault],
    // Zero is absent; the high bit selects flash instead of a one-based override.
    indices: [u8; PartClass::ALL.len()],
    overrides: [ResolvedParts; MAX_THEME_OVERRIDES],
    count: u8,
}

#[cfg(feature = "interactive-overlays")]
#[inline]
fn mono_fg_bg(accent: Rgb565) -> (Rgb565, Rgb565) {
    if relative_luminance_scaled(accent) >= 500 {
        (rgb8(255, 255, 255), rgb8(0, 0, 0))
    } else {
        (rgb8(0, 0, 0), rgb8(255, 255, 255))
    }
}

#[cfg(feature = "interactive-overlays")]
fn paint_mono_button(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground || !props.enabled() {
        return Ok(PaintOverride::Default);
    }
    let raw_p = canvas.state_progress_unclamped(MotionState::Pressed);
    let active_p = if canvas.state.pressed && raw_p <= 0 {
        1000
    } else {
        raw_p
    };
    if active_p <= 0 {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.w < 6 || sil.bounds.h < 4 {
        return Ok(PaintOverride::Default);
    }
    let max_ix = ((sil.bounds.w.saturating_sub(4)) / 2).min(4) as i32;
    let inset_x = ((active_p.clamp(0, 2000) * max_ix + 500) / 1000).clamp(1, max_ix.max(1)) as u32;
    let inset_y = if sil.bounds.h > 8 { 1 } else { 0 };
    canvas.body_invert(inset_x, inset_y)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "interactive-overlays")]
fn paint_mono_toggle(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Main {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.w < 10 || sil.bounds.h < 8 {
        return Ok(PaintOverride::Default);
    }
    let (fg, bg) = mono_fg_bg(props.accent);
    let rtl = props.is_rtl();
    let r = canvas.parts().track_radius().unwrap_or_else(|| {
        (sil.radius.min(255) as u8)
            .min((sil.bounds.h / 2) as u8)
            .min(3)
    });
    canvas.rounded_rect(sil.bounds, bg, r, Some(fg), 1)?;
    let moat = sil.bounds.inset(2, 2, 2, 2);
    let thumb_w = (moat.w / 2).clamp(4, moat.w) as i32;
    let left_l = moat.x;
    let left_r = left_l + thumb_w;
    let right_r = moat.x.saturating_add_unsigned(moat.w);
    let right_l = right_r - thumb_w;
    let (off_l, off_r, on_l, on_r) = if rtl {
        (right_l, right_r, left_l, left_r)
    } else {
        (left_l, left_r, right_l, right_r)
    };
    let raw_p = if props.has_state_motion() {
        canvas.state_progress_unclamped(MotionState::Checked)
    } else if canvas.state.checked {
        1000
    } else {
        0
    };
    let clamped = raw_p.clamp(0, 1000);
    let (u_l, u_r) = if canvas.state.checked {
        ((clamped * clamped) / 1000, raw_p)
    } else {
        let rem = 1000 - clamped;
        (raw_p, 1000 - (rem * rem) / 1000)
    };
    let lerp = |a: i32, b: i32, u: i32| -> i32 {
        a + ((b - a).clamp(-32767, 32767) * u.clamp(-2000, 2000) + 500) / 1000
    };
    let max_x = (sil.bounds.right64() as i32 - 1).max(sil.bounds.x + 2);
    let x0 = lerp(off_l, on_l, if rtl { u_r } else { u_l }).clamp(sil.bounds.x + 1, max_x - 3);
    let x1 = lerp(off_r, on_r, if rtl { u_l } else { u_r }).clamp(x0 + 3, max_x);
    let press_y = u32::from(canvas.state.pressed && moat.h > 6);
    let thumb = Rect::new(
        x0,
        moat.y + press_y as i32,
        (x1 - x0) as u32,
        moat.h.saturating_sub(press_y * 2),
    );
    let thumb_r = if thumb.h >= 6 { 1 } else { 0 };
    if raw_p >= 500 {
        canvas.rounded_rect(thumb, fg, thumb_r, None, 0)?;
        if thumb.w >= 7 && thumb.h >= 6 {
            let grip = Rect::new(thumb.x + (thumb.w as i32) / 2, thumb.y + 2, 1, thumb.h - 4);
            canvas.fill(grip, bg)?;
        }
    } else {
        canvas.rounded_rect(thumb, bg, thumb_r, Some(fg), 1)?;
    }
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "interactive-overlays")]
fn paint_mono_slider(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Main {
        return Ok(PaintOverride::Default);
    }
    // A dial supplies its own one-bit circle and thumb, including editing contrast.
    if props
        .geometry
        .is_some_and(|g| g.outline == liuli::core::composition::Outline::Circle)
        && props.paint_mode() == PaintMode::Override
    {
        return Ok(PaintOverride::Default);
    }
    let sz = canvas.size();
    if sz.width < 12 || sz.height < 6 {
        return Ok(PaintOverride::Default);
    }
    let (fg, bg) = mono_fg_bg(props.accent);
    let rtl = props.is_rtl();
    let kw = (sz.width / 3).min(7).max(4);
    let kh = sz.height.saturating_sub(2).clamp(4, 16).min(sz.height);
    let track_h = sz.height.saturating_sub(2).min(7).max(5).min(sz.height);
    let track_y = (sz.height.saturating_sub(track_h) / 2) as i32;
    let pad_x = (kw / 2 + 1) as i32;
    let usable_w = sz.width.saturating_sub(kw + 2);
    let min = props.min;
    let max = props.max.max(min);
    let span = u32::from(max.abs_diff(min)).max(1);
    let rel = u32::from(props.value.clamp(min, max).abs_diff(min));
    let exact_pm = crate::controls::scale_permille_u32(rel, span);
    let raw_p = if props.has_state_motion() {
        canvas.state_progress_unclamped(MotionState::Value)
    } else {
        exact_pm
    };
    if usable_w > 0 {
        let outer = Rect::new(pad_x, track_y, usable_w, track_h);
        canvas.rounded_rect(outer, bg, 1, Some(fg), 1)?;
        let inner = outer.inset(2, 2, 2, 2);
        if !inner.is_empty() {
            let iw = inner.w.min(u16::MAX as u32) as i32;
            let fill_w = ((iw * raw_p.clamp(0, 1000) + 500) / 1000).clamp(0, iw) as u32;
            if fill_w > 0 {
                let fill_x = if rtl {
                    inner.x + (iw - fill_w as i32)
                } else {
                    inner.x
                };
                canvas.fill(Rect::new(fill_x, inner.y, fill_w, inner.h), fg)?;
            }
        }
    }
    let uw = usable_w.min(u16::MAX as u32) as i32;
    let travel = (uw * raw_p.clamp(-1000, 2000) + 500) / 1000;
    let raw_cx = if rtl {
        pad_x + uw - travel
    } else {
        pad_x + travel
    };
    let cx = raw_cx.clamp((kw / 2) as i32, sz.width as i32 - ((kw + 1) / 2) as i32);
    let knob = Rect::new(
        cx - (kw / 2) as i32,
        (sz.height.saturating_sub(kh) / 2) as i32,
        kw,
        kh,
    );
    let bw = if canvas.state.editing { 2 } else { 1 };
    canvas.rounded_rect(knob, bg, 1, Some(fg), bw)?;
    if knob.w >= 5 && knob.h >= 6 {
        canvas.fill(Rect::new(cx, knob.y + 2, 1, knob.h - 4), fg)?;
    }
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "interactive-overlays")]
fn paint_mono_progress(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Main {
        return Ok(PaintOverride::Default);
    }
    let sz = canvas.size();
    if sz.width < 6 || sz.height < 4 {
        return Ok(PaintOverride::Default);
    }
    let (fg, bg) = mono_fg_bg(props.accent);
    let outer = Rect::new(0, 0, sz.width, sz.height);
    let r = if sz.height >= 6 {
        props.radius.min(1)
    } else {
        0
    };
    canvas.rounded_rect(outer, bg, r, Some(fg), 1)?;
    let moat = if sz.width > 6 && sz.height > 4 { 2 } else { 1 };
    let inner = outer.inset(moat, moat, moat, moat);
    if !inner.is_empty() {
        let min = props.min;
        let max = props.max;
        let raw_p = if min >= max {
            1000
        } else if props.has_state_motion() {
            canvas.state_progress_unclamped(MotionState::Value)
        } else {
            let span = u32::from(max.abs_diff(min));
            let rel = u32::from(props.value.clamp(min, max).abs_diff(min));
            crate::controls::scale_permille_u32(rel, span)
        };
        let iw = inner.w.min(u16::MAX as u32) as i32;
        let fill_w = ((iw * raw_p.clamp(0, 1000) + 500) / 1000).clamp(0, iw) as u32;
        if fill_w > 0 {
            let fill_x = if props.is_rtl() {
                inner.x + (iw - fill_w as i32)
            } else {
                inner.x
            };
            canvas.fill(Rect::new(fill_x, inner.y, fill_w, inner.h), fg)?;
        }
    }
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "interactive-overlays")]
fn paint_mono_reticle_input(
    part: PaintPart,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role != WidgetPart::Foreground {
        return Ok(PaintOverride::Default);
    }
    let sil = canvas.body_silhouette();
    if sil.bounds.w < 10 || sil.bounds.h < 10 {
        return Ok(PaintOverride::Default);
    }
    let fg = props.accent;
    let active = canvas.state.focused || canvas.state.editing || canvas.state.checked;
    let bw = if canvas.state.editing { 2 } else { 1 };
    canvas.stroke_rounded_rect(sil.bounds, fg, bw, (sil.radius.min(255) as u8).min(2))?;
    if active {
        let tick = sil.bounds.w.min(sil.bounds.h).min(12) / 3;
        if tick >= 2 {
            let x0 = sil.bounds.x + 2;
            let y0 = sil.bounds.y + 2;
            let x1 = sil.bounds.right64() as i32 - 3;
            let y1 = sil.bounds.bottom64() as i32 - 3;
            canvas.fill(Rect::new(x0, y0, tick, 1), fg)?;
            canvas.fill(Rect::new(x0, y0, 1, tick), fg)?;
            canvas.fill(Rect::new(x1 - tick as i32 + 1, y1, tick, 1), fg)?;
            canvas.fill(Rect::new(x1, y1 - tick as i32 + 1, 1, tick), fg)?;
        }
    }
    Ok(PaintOverride::Default)
}

#[cfg(feature = "interactive-overlays")]
static MONO_BUTTON_PAINTER: PartPainter = PartPainter(paint_mono_button);
#[cfg(feature = "interactive-overlays")]
static MONO_TOGGLE_PAINTER: PartPainter = PartPainter(paint_mono_toggle);
#[cfg(feature = "interactive-overlays")]
static MONO_SLIDER_PAINTER: PartPainter = PartPainter(paint_mono_slider);
#[cfg(feature = "interactive-overlays")]
static MONO_PROGRESS_PAINTER: PartPainter = PartPainter(paint_mono_progress);
#[cfg(feature = "interactive-overlays")]
pub static MONO_INPUT_PAINTER: PartPainter = PartPainter(paint_mono_reticle_input);

#[cfg(feature = "interactive-overlays")]
const MONO_NAV_RULES: &[PartRule] = &[
    PartRule {
        class: WidgetClass::NAV_ITEM,
        parts: Button::parts()
            .animated_overlay(&MONO_BUTTON_PAINTER)
            .resolved(),
    },
    PartRule {
        class: WidgetClass::MENU_ITEM,
        parts: Button::parts()
            .animated_overlay(&MONO_BUTTON_PAINTER)
            .resolved(),
    },
];

impl ComponentParts {
    const STATIC: u8 = 0x80;
    const OVERFLOW: u8 = u8::MAX;

    pub const DEFAULT: Self = Self {
        rules: &[],
        defaults: &[],
        indices: [0; PartClass::ALL.len()],
        overrides: [ResolvedParts::ZERO; MAX_THEME_OVERRIDES],
        count: 0,
    };

    /// Compact 1-bit monochrome part stylesheet and spring/XOR painters.
    pub const fn mono_const(dark: bool) -> Self {
        let parts = if dark {
            const { Self::from_defaults(&const { Self::mono_defaults(true) }) }
        } else {
            const { Self::from_defaults(&const { Self::mono_defaults(false) }) }
        };
        #[cfg(feature = "interactive-overlays")]
        let parts = parts.with_rules(MONO_NAV_RULES);
        parts
    }

    const fn mono_defaults(dark: bool) -> [ClassDefault; 8] {
        let fg = if dark {
            rgb8(255, 255, 255)
        } else {
            rgb8(0, 0, 0)
        };
        let bg = if dark {
            rgb8(0, 0, 0)
        } else {
            rgb8(255, 255, 255)
        };
        let tab = Tab::parts()
            .indicator(
                PartStyle::new()
                    .layout(IndicatorLayout {
                        shape: IndicatorShape::Invert,
                        span: IndicatorSpan::Control,
                        thickness: 0,
                        edge_offset: 1,
                    })
                    .inset(1)
                    .radius(1),
            )
            .track(PartStyle::new().thickness(1))
            .indicator(PartStyle::new().solid(fg))
            .track(PartStyle::new().solid(fg))
            .indicator(PartStyle::new().motion(IndicatorMotion::Slide));
        let button = Button::parts();
        let toggle = Toggle::parts()
            .track(PartStyle::new().radius(2).border(fg, 1))
            .knob(PartStyle::new().solid(bg).border(fg, 1).radius(1));
        let slider = Slider::parts()
            .track(PartStyle::new().thickness(6).radius(1).border(fg, 1))
            .knob(
                PartStyle::new()
                    .size(7, 14)
                    .radius(1)
                    .solid(bg)
                    .border(fg, 1),
            );
        let progress = ProgressBar::parts()
            .track(PartStyle::new().radius(1).border(fg, 1))
            .indicator(PartStyle::new().inset(2).solid(fg));
        let text_input = TextField::parts();
        #[cfg(feature = "interactive-overlays")]
        let (button, toggle, slider, progress, text_input) = (
            button.animated_overlay(&MONO_BUTTON_PAINTER),
            toggle.paint_with(&MONO_TOGGLE_PAINTER),
            slider.paint_with(&MONO_SLIDER_PAINTER),
            progress.paint_with(&MONO_PROGRESS_PAINTER),
            text_input.paint_with(&MONO_INPUT_PAINTER),
        );
        [
            button.declaration(),
            toggle.declaration(),
            slider.declaration(),
            progress.declaration(),
            tab.declaration(),
            text_input.declaration(),
            Scrollbar::parts()
                .knob(PartStyle::new().size(2, 12).radius(0).solid(fg))
                .declaration(),
            Sparkline::parts()
                .line(PartStyle::new().thickness(1))
                .declaration(),
        ]
    }

    pub const MONO_DARK: Self = Self::mono_const(true);
    pub const MONO_LIGHT: Self = Self::mono_const(false);

    /// Install a theme stylesheet. Matching rules are merged in declaration order.
    pub const fn with_rules(mut self, rules: &'static [PartRule]) -> Self {
        self.rules = rules;
        self
    }

    /// A borrowed table of distinct native defaults; `.merge()` overlays remain local to the theme.
    pub const fn from_defaults(defaults: &'static [ClassDefault]) -> Self {
        let mut parts = Self {
            defaults,
            ..Self::DEFAULT
        };
        let mut i = 0;
        while i < defaults.len() {
            let index = &mut parts.indices[defaults[i].class() as usize];
            assert!(
                *index == 0,
                "merge declarations for the same control before installing defaults"
            );
            *index = Self::STATIC | i as u8;
            i += 1;
        }
        parts
    }

    pub(crate) fn native(&self, class: PartClass) -> ResolvedParts {
        liuli::scene::observe_theme_overrides(self.count as usize);
        *self.lookup(class)
    }

    fn lookup(&self, class: PartClass) -> &ResolvedParts {
        match self.indices[class as usize] {
            0 => &ResolvedParts::ZERO,
            Self::OVERFLOW => &ResolvedParts::OVER_CAPACITY,
            index if index & Self::STATIC != 0 => {
                self.defaults[usize::from(index & !Self::STATIC)].parts()
            }
            index => &self.overrides[usize::from(index - 1)],
        }
    }

    pub fn resolve(&self, class: WidgetClass) -> ResolvedParts {
        let mut parts = match class {
            WidgetClass::BUTTON => self.native(PartClass::Button),
            WidgetClass::TOGGLE => self.native(PartClass::Toggle),
            WidgetClass::SLIDER => self.native(PartClass::Slider),
            WidgetClass::GAUGE => self.native(PartClass::Gauge),
            WidgetClass::SCROLLBAR => self.native(PartClass::Scrollbar),
            WidgetClass::PROGRESS => self.native(PartClass::ProgressBar),
            WidgetClass::SPARKLINE => self.native(PartClass::Sparkline),
            WidgetClass::TAB => self.native(PartClass::Tab),
            WidgetClass::TEXT_INPUT => self.native(PartClass::TextField),
            _ => ResolvedParts::ZERO,
        };
        for rule in self.rules {
            if rule.class == class {
                parts.merge_from(&rule.parts);
            }
        }
        parts
    }

    /// Add only declared properties to this class's existing defaults.
    pub const fn merge<W: StyledControl>(mut self, style: Parts<W>) -> Self {
        self.overlay(W::CLASS, &style.resolved());
        self
    }

    const fn overlay(&mut self, class: PartClass, style: &ResolvedParts) {
        if style.is_empty() {
            return;
        }
        let id = self.indices[class as usize];
        if id == Self::OVERFLOW {
            return;
        }
        let slot = if id == 0 || id & Self::STATIC != 0 {
            let slot = self.count as usize;
            self.count += 1;
            if slot >= self.overrides.len() {
                self.indices[class as usize] = Self::OVERFLOW;
                return;
            }
            self.indices[class as usize] = self.count;
            if id == 0 {
                self.overrides[slot] = *style;
                return;
            }
            self.overrides[slot] = *self.defaults[(id & !Self::STATIC) as usize].parts();
            slot
        } else {
            (id - 1) as usize
        };
        self.overrides[slot].merge_from(style);
    }
}

impl PartialEq for ComponentParts {
    fn eq(&self, other: &Self) -> bool {
        liuli::scene::observe_theme_overrides(self.count.max(other.count) as usize);
        self.rules == other.rules
            && PartClass::ALL
                .into_iter()
                .all(|class| self.lookup(class) == other.lookup(class))
    }
}
impl Eq for ComponentParts {}

impl Default for ComponentParts {
    fn default() -> Self {
        Self::DEFAULT
    }
}
