//! Native 1-bit X11 Misc Fixed faces for printable ASCII, with a U+FFFD fallback.
use crate::Lf4Font;

/// Pre-validated compile-time 6 by 10 medium-weight face.
pub const MEDIUM_6X10: Lf4Font<'static> =
    match Lf4Font::from_bytes(include_bytes!("../fonts/misc-fixed/6x10.lf4")) {
        Ok(font) => font,
        Err(_) => panic!("valid 6x10 asset"),
    };

/// Pre-validated compile-time 8 by 13 bold face.
pub const BOLD_8X13: Lf4Font<'static> =
    match Lf4Font::from_bytes(include_bytes!("../fonts/misc-fixed/8x13B.lf4")) {
        Ok(font) => font,
        Err(_) => panic!("valid 8x13B asset"),
    };

/// The original 6 by 10 medium-weight cell, including its spacing.
pub const fn medium_6x10() -> Lf4Font<'static> {
    MEDIUM_6X10
}

/// The original 8 by 13 bold cell, including its spacing.
pub const fn bold_8x13() -> Lf4Font<'static> {
    BOLD_8X13
}
