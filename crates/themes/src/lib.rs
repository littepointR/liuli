#![no_std]
#![forbid(unsafe_code)]

//! Complete optional UI design systems (`MD1`, `MD2`, `MD3`, `iOS`, `Fluent`, `Mono`) built
//! exclusively on the public `liuli` and `liuli-widgets` APIs.
//!
//! Because this crate is a pure downstream consumer, none of these theme tokens,
//! painters, or shape geometries affect the core `liuli` engine unless explicitly enabled.

pub mod fluent;
pub mod ios;
pub mod md1;
pub mod md2;
pub mod md3;
pub mod mono;
#[cfg(feature = "showcase")]
pub mod showcase;

#[cfg(feature = "showcase")]
pub use showcase::{ShowcaseModel, ShowcaseMsg, ShowcasePage, ThemeShowcaseApp};

use liuli::prelude::*;
use liuli_widgets::{Theme, rgb8};

/// Supported UI design languages implemented on top of `liuli`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum DesignSystem {
    #[default]
    Md1 = 0,
    Md2 = 1,
    Md3 = 2,
    Ios = 3,
    Fluent = 4,
    Mono = 5,
}

impl DesignSystem {
    pub const ALL: [Self; 6] = [
        Self::Md1,
        Self::Md2,
        Self::Md3,
        Self::Ios,
        Self::Fluent,
        Self::Mono,
    ];

    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Md1 => "Material 1",
            Self::Md2 => "Material 2",
            Self::Md3 => "Material 3",
            Self::Ios => "iOS",
            Self::Fluent => "Fluent",
            Self::Mono => "Monochrome",
        }
    }

    #[inline]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Md1 => "MD1",
            Self::Md2 => "MD2",
            Self::Md3 => "MD3",
            Self::Ios => "iOS",
            Self::Fluent => "Fluent",
            Self::Mono => "Mono",
        }
    }

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            Self::Md1 => Self::Md2,
            Self::Md2 => Self::Md3,
            Self::Md3 => Self::Ios,
            Self::Ios => Self::Fluent,
            Self::Fluent => Self::Mono,
            Self::Mono => Self::Md1,
        }
    }

    #[inline]
    pub const fn prev(self) -> Self {
        match self {
            Self::Md1 => Self::Mono,
            Self::Md2 => Self::Md1,
            Self::Md3 => Self::Md2,
            Self::Ios => Self::Md3,
            Self::Fluent => Self::Ios,
            Self::Mono => Self::Fluent,
        }
    }
}

/// Light or Dark polarity shared across all five design systems.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum ThemeVariant {
    #[default]
    Light = 0,
    Dark = 1,
}

impl ThemeVariant {
    #[inline]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    #[inline]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Build a full `liuli_widgets::Theme` for the requested design system and polarity.
pub fn build_theme(
    system: DesignSystem,
    variant: ThemeVariant,
    md3_seed: Rgb565,
    font: FontId,
) -> Theme {
    match system {
        DesignSystem::Md1 => md1::theme(variant, font),
        DesignSystem::Md2 => md2::theme(variant, font),
        DesignSystem::Md3 => md3::theme(md3_seed, variant, font),
        DesignSystem::Ios => ios::theme(variant, font),
        DesignSystem::Fluent => fluent::theme(variant, font),
        DesignSystem::Mono => mono::theme(variant, font),
    }
}

/// Extract 8-bit `(r, g, b)` channels from an `Rgb565` color.
#[inline]
pub fn rgb565_to_rgb8(c: Rgb565) -> (u8, u8, u8) {
    let raw = rgb565_to_u16(c);
    let r5 = ((raw >> 11) & 0x1F) as u8;
    let g6 = ((raw >> 5) & 0x3F) as u8;
    let b5 = (raw & 0x1F) as u8;
    (
        (r5 << 3) | (r5 >> 2),
        (g6 << 2) | (g6 >> 4),
        (b5 << 3) | (b5 >> 2),
    )
}

/// Return `true` when `c` has low perceptual RGB brightness (suitable for white text/rims).
#[inline]
pub fn is_dark_color(c: Rgb565) -> bool {
    let (r, g, b) = rgb565_to_rgb8(c);
    (r as u16) + (g as u16) + (b as u16) < 380
}

/// Linearly blend two `Rgb565` colors with `fg_permille` in `0..=1000`.
#[inline]
pub fn mix_rgb565(bg: Rgb565, fg: Rgb565, fg_permille: u16) -> Rgb565 {
    let t = fg_permille.min(1000) as u32;
    let inv = 1000 - t;
    let (br, bgc, bb) = rgb565_to_rgb8(bg);
    let (fr, fgc, fb) = rgb565_to_rgb8(fg);
    let r = ((br as u32 * inv + fr as u32 * t + 500) / 1000) as u8;
    let g = ((bgc as u32 * inv + fgc as u32 * t + 500) / 1000) as u8;
    let b = ((bb as u32 * inv + fb as u32 * t + 500) / 1000) as u8;
    rgb8(r, g, b)
}

/// Attach `font` cleanly to a theme's typography roles.
#[inline]
pub fn with_font_id(theme: Theme, font: FontId) -> Theme {
    let mut t = theme;
    t.typography.title = font;
    t.typography.body = font;
    t.typography.caption = font;
    t.typography.display = font;
    t.font = font;
    t
}
