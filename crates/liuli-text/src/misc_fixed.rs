//! Native 1-bit X11 Misc Fixed faces for printable ASCII, with a U+FFFD fallback.
use crate::Lf4Font;

/// The original 6 by 10 medium-weight cell, including its spacing.
pub fn medium_6x10() -> Lf4Font<'static> {
    Lf4Font::from_bytes(include_bytes!("../fonts/misc-fixed/6x10.lf4")).expect("valid 6x10 asset")
}

/// The original 8 by 13 bold cell, including its spacing.
pub fn bold_8x13() -> Lf4Font<'static> {
    Lf4Font::from_bytes(include_bytes!("../fonts/misc-fixed/8x13B.lf4")).expect("valid 8x13B asset")
}
