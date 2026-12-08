//! Native 1-bit X11 Misc Fixed faces for printable ASCII, with a U+FFFD fallback.
use crate::Lf4Font;

// Each source file remains a standard LF4 asset. Keep a single copy of the
// common metrics in the linked image alongside all original bitmap rows.
macro_rules! strike {
    ($path:literal, $height:literal) => {{
        const SOURCE: Lf4Font<'static> = match Lf4Font::from_bytes(include_bytes!($path)) {
            Ok(font) => font,
            Err(_) => panic!("invalid built-in font"),
        };
        const LEN: usize = crate::font::LF4_V2_HEADER_SIZE + crate::font::LF4_COMPACT_ENTRY_SIZE
            + SOURCE.glyph_count() as usize * $height;
        SOURCE.with_cell_index(&const { SOURCE.pack_cells::<LEN>() })
    }};
}

/// Pre-validated compile-time 6 by 10 medium-weight face.
pub const MEDIUM_6X10: Lf4Font<'static> = strike!("../fonts/misc-fixed/6x10.lf4", 10);

/// Pre-validated compile-time 8 by 13 bold face.
pub const BOLD_8X13: Lf4Font<'static> = strike!("../fonts/misc-fixed/8x13B.lf4", 13);

/// The original 6 by 10 medium-weight cell, including its spacing.
pub const fn medium_6x10() -> Lf4Font<'static> {
    MEDIUM_6X10
}

/// The original 8 by 13 bold cell, including its spacing.
pub const fn bold_8x13() -> Lf4Font<'static> {
    BOLD_8X13
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_strikes_match_every_lf4_glyph_and_fallback() {
        for (strike, bytes) in [
            (MEDIUM_6X10, include_bytes!("../fonts/misc-fixed/6x10.lf4").as_slice()),
            (BOLD_8X13, include_bytes!("../fonts/misc-fixed/8x13B.lf4").as_slice()),
        ] {
            let original = Lf4Font::from_bytes(bytes).unwrap();
            for ch in (' '..='~').chain(['\u{fffd}', '\0', '亮']) {
                assert_eq!(strike.lookup_or_fallback(ch), original.lookup_or_fallback(ch));
            }
        }
    }
}
