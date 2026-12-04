#![no_std]
#![forbid(unsafe_code)]

pub mod cache;
pub mod coverage;
pub mod font;
pub mod layout;
#[cfg(feature = "misc-fixed")]
pub mod misc_fixed;
pub mod storage;

pub use cache::{FontCacheStats, GlyphPoolCache, MetricsCache, StreamingFont};
pub use coverage::{
    a1_pixel, a2_pixel, a4_pixel, a8_pixel, blend_over_rgb565_a4, blend_rgb565_a4,
    blend_rgb565_a4_u16, blend_rgb565_a8_u16, blend_rgb565_lcd_a4_u16, decode_rle_into,
    decode_rle_rows, gamma_remap_a4, gamma_remap_a8, lcd_rgb_pixel, validate_rle,
};
pub use font::{
    FaceInfo, FontError, FontFace, FontProvider, FontSet, FontSlot, GlyphBitmap, GlyphEncoding,
    GlyphFormat, GlyphMetrics, HybridFontSet, Lf4Font, ResolvedGlyph,
};
pub use layout::{
    LayoutEvent, LineDecor, PositionedGlyph, PositionedGlyphEx, PositionedGlyphMetrics,
    ProviderLayoutEvent, ProviderLayoutStyle, TextLayoutOptions, TextLayoutStyle,
    is_cjk_break_after, is_cjk_char, line_align_offset, measure_text_provider, no_line_end,
    no_line_start, visit_layout_events_provider, visit_layout_events_styled, visit_layout_glyphs,
    visit_layout_glyphs_provider, visit_layout_glyphs_styled,
};
pub use storage::{BlockCache, Cached, ReadAt, ReadError, SparseIndex, StoredFont};
