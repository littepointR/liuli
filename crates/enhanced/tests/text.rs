#![cfg(feature = "text")]

use liuli_enhanced::{Editor, ShapingFont, shape_paragraph};
#[test]
fn rtl_and_indic_clusters_use_fallback_fonts() {
    let fonts = [
        ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap(),
        ShapingFont::from_bytes(include_bytes!("fonts/Devanagari.ttf"), 0).unwrap(),
    ];
    let mut run = Vec::new();
    shape_paragraph("سلام", &fonts, 1024, |f, g| run.push((f, g)));
    assert!(run.len() > 1);
    assert!(run.iter().all(|(f, g)| *f == 0 && g.id != 0));
    assert!(
        run.windows(2)
            .all(|pair| pair[0].1.cluster >= pair[1].1.cluster)
    );
    run.clear();
    shape_paragraph("क्षि", &fonts, 1024, |f, g| run.push((f, g)));
    assert!(!run.is_empty());
    assert!(
        run.iter()
            .all(|(f, g)| *f == 1 && g.id != 0 && g.cluster == 0)
    );
}

#[cfg(feature = "field")]
#[test]
fn field_hit_uses_the_whole_advance_of_a_multi_cluster_grapheme() {
    use liuli_core::geometry::Rgb565;
    use liuli_enhanced::field::{FieldStyle, TextField};

    let text = "क्क";
    let font = ShapingFont::from_bytes(include_bytes!("fonts/Devanagari.ttf"), 0).unwrap();
    let mut glyphs = Vec::new();
    shape_paragraph(text, core::slice::from_ref(&font), 20, |_, g| {
        glyphs.push(g)
    });
    assert!(glyphs.iter().all(|g| g.id != 0));
    assert!(glyphs.iter().any(|g| g.cluster > 0 && g.advance > 0));
    let advance = glyphs.iter().map(|g| g.advance).sum::<i32>();
    let style = FieldStyle {
        width: 120,
        height: 40,
        px: 20,
        foreground: Rgb565::new(31, 63, 31),
    };
    let mut field = TextField::new(text.into(), vec![font], style, 64).unwrap();
    field.place_caret_at_x(advance / 2 - 1);
    assert_eq!(field.editor().cursor(), 0);
    field.place_caret_at_x(advance / 2 + 1);
    assert_eq!(field.editor().cursor(), text.len());
}
#[test]
fn ime_cancel_and_commit_respect_graphemes() {
    let mut e = Editor::new("A中e\u{301}".into());
    e.compose("ni");
    e.compose("nih");
    e.cancel();
    assert_eq!(e.text(), "A中e\u{301}");
    e.backspace();
    assert_eq!(e.text(), "A中");
    e.compose("ni");
    e.commit("你");
    assert_eq!(e.text(), "A中你");
    assert!(e.preedit().is_none());
    e.previous();
    assert_eq!(e.cursor(), 4);
    assert!(!e.set_cursor(2));
    e.next();
    assert_eq!(e.cursor(), 7);
}

#[test]
fn paint_shaped_glyph_ids_at_a_baseline() {
    use liuli_enhanced::glyphs::{GlyphError, raster_glyph};
    let fonts = [ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()];
    let mut ink = 0;
    let mut pen = 0;
    shape_paragraph("سلام", &fonts, 24, |f, g| {
        let mut count = 0;
        raster_glyph(
            &fonts[f],
            g.id,
            24,
            (pen + g.x_offset, 32 - g.y_offset),
            4096,
            |_, _, a| {
                assert!((1..=15).contains(&a));
                count += 1;
            },
        )
        .unwrap();
        if count > 0 {
            assert_eq!(
                raster_glyph(&fonts[f], g.id, 24, (0, 0), 0, |_, _, _| {}),
                Err(GlyphError::PixelBudget)
            );
        }
        ink += count;
        pen += g.advance;
    });
    assert!(ink > 50 && pen > 0);
}

#[test]
fn visual_rtl_caret_moves_as_graphemes_and_preserves_joined_marks() {
    let mut e = Editor::new("سَل".into());
    assert_eq!(liuli_enhanced::visual_carets(e.text()), vec![6, 4, 0]);
    e.move_visual(true);
    assert_eq!(e.cursor(), 4);
    e.move_visual(true);
    assert_eq!(e.cursor(), 0);
    e.move_visual(false);
    assert_eq!(e.cursor(), 4);
    e.backspace();
    assert_eq!(e.text(), "ل");
}

#[test]
fn glyph_cache_lru_matches_uncached_and_bounds_memory() {
    use liuli_enhanced::glyphs::{GlyphCache, raster_glyph};
    let font = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let mut glyphs = Vec::new();
    shape_paragraph("سلام", core::slice::from_ref(&font), 20, |_, g| {
        glyphs.push(g);
    });
    assert!(glyphs.len() >= 2);
    let mut cache = GlyphCache::new(160);
    for pass in 0..2 {
        for g in &glyphs {
            let mut uncached = std::collections::BTreeMap::new();
            raster_glyph(&font, g.id, 20, (0, 0), 4096, |x, y, a| {
                uncached.insert((x, y), a);
            })
            .unwrap();
            if let Some(cg) = cache.raster_glyph_cached(0, &font, g.id, 20, 4096).unwrap() {
                let mut cached_map = std::collections::BTreeMap::new();
                for sy in 0..cg.height {
                    for sx in 0..cg.width {
                        let a = liuli_text::a4_pixel(&cg.data, cg.width, sx, sy);
                        if a > 0 {
                            cached_map.insert(
                                (
                                    i32::from(cg.left) + i32::from(sx),
                                    i32::from(sy) - i32::from(cg.top),
                                ),
                                a,
                            );
                        }
                    }
                }
                assert_eq!(cached_map, uncached);
            }
            assert!(cache.bytes_used() <= 160);
        }
        if pass == 0 {
            assert!(cache.misses() > 0);
        }
    }
    // Larger cache retains everything for pure cache hits on second pass.
    let mut big = GlyphCache::new(4096);
    for g in &glyphs {
        let _ = big.raster_glyph_cached(0, &font, g.id, 20, 4096).unwrap();
    }
    let hits_before = big.hits();
    let misses_before = big.misses();
    for g in &glyphs {
        let _ = big.raster_glyph_cached(0, &font, g.id, 20, 4096).unwrap();
    }
    assert!(big.hits() > hits_before);
    assert_eq!(big.misses(), misses_before);
}

#[cfg(feature = "field")]
#[test]
fn text_field_preedit_underline_gamma_and_cache_reuse() {
    use liuli_core::geometry::{Rgb565, rgb565_to_u16};
    use liuli_core::input::TextInput;
    use liuli_core::time::{InstantMs, NextWakeup};
    use liuli_core::view::TextGamma;
    use liuli_enhanced::field::{FieldStyle, TextField};

    let font = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let fg_white = Rgb565::new(31, 63, 31);
    let style = FieldStyle {
        width: 120,
        height: 30,
        px: 16,
        foreground: fg_white,
    };
    let mut field = TextField::new("س".into(), vec![font], style, 64).unwrap();
    let snap_rgba = |f: &TextField<'_>| -> Vec<(u16, u8)> {
        let view = f.image().view();
        let mut out = Vec::with_capacity(120 * 30);
        for y in 0..30 {
            for x in 0..120 {
                out.push(view.pixel_rgba(x, y).unwrap());
            }
        }
        out
    };
    let base_px = snap_rgba(&field);
    // Transparent background around top-left corner must have zero alpha coverage.
    assert_eq!(base_px[0].1, 0);
    field.apply(TextInput::Compose("لا")).unwrap();
    let comp_px = snap_rgba(&field);
    assert_ne!(base_px, comp_px);
    // Preedit draws an opaque underline beneath the composed glyphs below the baseline.
    let baseline = (30 + 16) / 2 - 2;
    let uy = (baseline + 2) as usize;
    let underline_fg = comp_px[uy * 120..(uy + 1) * 120]
        .iter()
        .filter(|&&(rgb, a)| rgb == 0xFFFF && a == 15)
        .count();
    assert!(
        underline_fg >= 3,
        "expected preedit underline pixels, found {underline_fg}"
    );

    field.apply(TextInput::Cancel).unwrap();
    assert_eq!(snap_rgba(&field), base_px);

    let hits0 = field.cache_hits();
    field.apply(TextInput::Left).unwrap();
    assert!(field.cache_hits() > hits0);

    // O(1) foreground tint updates color without triggering glyph re-rasterization or misses.
    let hits_before_tint = field.cache_hits();
    let red = Rgb565::new(31, 0, 0);
    field.set_foreground(red);
    assert_eq!(field.cache_hits(), hits_before_tint);
    let red_px = snap_rgba(&field);
    assert!(
        red_px
            .iter()
            .any(|&(rgb, a)| rgb == rgb565_to_u16(red) && a > 0)
    );
    field.set_foreground(fg_white);

    assert!(!field.image().view().is_perceptual_mask());
    field.set_gamma(TextGamma::Perceptual).unwrap();
    assert_eq!(field.gamma(), TextGamma::Perceptual);
    assert!(field.image().view().is_perceptual_mask());

    // Caret blinking state machine.
    assert!(field.cursor_visible());
    assert!(!field.tick_blink(InstantMs(100)));
    assert!(field.tick_blink(InstantMs(530)));
    assert!(!field.cursor_visible());
    assert_eq!(
        field.next_blink_wakeup(InstantMs(600)),
        NextWakeup::At(InstantMs(1060))
    );
    assert!(field.set_focused(false, InstantMs(600)) == false); // already hidden
    assert_eq!(field.next_blink_wakeup(InstantMs(700)), NextWakeup::OnEvent);
    assert!(field.set_focused(true, InstantMs(700)));
    assert!(field.cursor_visible());

    // Pointer hit-testing moves caret to nearest grapheme cluster edge.
    let mut latin = TextField::new(
        "Hello".into(),
        vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()],
        style,
        64,
    )
    .unwrap();
    assert!(latin.place_caret_at_x(0));
    assert_eq!(latin.editor().cursor(), 0);
}

#[test]
fn wrapped_bidi_rtl_visual_left_ellipsis_and_indic_clusters() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_enhanced::{ParagraphOptions, ShapingFont, shape_paragraph_wrapped};

    let ar = [ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()];
    let sample_ar = "السلام عليكم ورحمة الله وبركاته هذا نص عربي طويل";

    // Measure full single-line width to choose a narrower wrap width.
    let mut full = Vec::new();
    shape_paragraph_wrapped(
        sample_ar,
        &ar,
        16,
        ParagraphOptions {
            max_width: 10_000,
            max_lines: 0,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: liuli_enhanced::ParagraphAlign::Left,
        },
        |g| full.push(g),
    );
    let full_w = full
        .iter()
        .map(|g| g.x + g.glyph.advance)
        .max()
        .unwrap_or(0);
    assert!(full_w > 120);

    // Multi-line wrapping splits into >= 2 lines cleanly.
    let mut wrapped = Vec::new();
    let lines = shape_paragraph_wrapped(
        sample_ar,
        &ar,
        16,
        ParagraphOptions {
            max_width: full_w / 2,
            max_lines: 4,
            ellipsis: EllipsisMode::End,
            wrap: WrapMode::Word,
            ..ParagraphOptions::default()
        },
        |g| wrapped.push(g),
    );
    assert!(
        lines >= 2,
        "expected Arabic wrapping across >=2 lines, got {lines}"
    );
    assert!(wrapped.iter().all(|g| g.rtl_line));

    // Single-line End ellipsis on RTL: fits within max_width and places trailing ellipsis at visual left (min x).
    let mut rtl_ell = Vec::new();
    let lines_ell = shape_paragraph_wrapped(
        sample_ar,
        &ar,
        16,
        ParagraphOptions {
            max_width: full_w / 2,
            max_lines: 1,
            ellipsis: EllipsisMode::End,
            wrap: WrapMode::Word,
            ..ParagraphOptions::default()
        },
        |g| rtl_ell.push(g),
    );
    assert_eq!(lines_ell, 1);
    assert!(!rtl_ell.is_empty());
    let ell_w = rtl_ell
        .iter()
        .map(|g| g.x + g.glyph.advance)
        .max()
        .unwrap_or(0);
    assert!(
        ell_w <= full_w / 2,
        "truncated RTL line exceeded max_width: {ell_w}"
    );
    // In RTL visual order, the trailing ellipsis (highest logical cluster) is emitted at the visual left (min x).
    let max_cluster = rtl_ell.iter().map(|g| g.glyph.cluster).max().unwrap_or(0);
    let min_x = rtl_ell.iter().map(|g| g.x).min().unwrap_or(0);
    assert!(
        rtl_ell
            .iter()
            .any(|g| g.glyph.cluster == max_cluster && g.x == min_x),
        "expected highest-cluster ellipsis at visual left x={min_x}"
    );

    // Devanagari cluster preservation ("क्षि" must not split mid-cluster when wrapping).
    let dv = [ShapingFont::from_bytes(include_bytes!("fonts/Devanagari.ttf"), 0).unwrap()];
    let sample_dv = "क्षि क्षि क्षि";
    let mut dv_full = Vec::new();
    shape_paragraph_wrapped(
        sample_dv,
        &dv,
        16,
        ParagraphOptions {
            max_width: 10_000,
            max_lines: 1,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: liuli_enhanced::ParagraphAlign::Left,
        },
        |g| dv_full.push(g),
    );
    let dv_w = dv_full
        .iter()
        .map(|g| g.x + g.glyph.advance)
        .max()
        .unwrap_or(0);
    let mut dv_wrapped = Vec::new();
    let dv_lines = shape_paragraph_wrapped(
        sample_dv,
        &dv,
        16,
        ParagraphOptions {
            max_width: (dv_w * 2) / 3,
            max_lines: 3,
            ellipsis: EllipsisMode::Middle,
            wrap: WrapMode::Word,
            ..ParagraphOptions::default()
        },
        |g| dv_wrapped.push(g),
    );
    assert!(dv_lines >= 2, "expected Devanagari wrap into >= 2 lines");
    // Every glyph cluster matches a valid grapheme start in sample_dv (bytes 0, 13, 26).
    assert!(
        dv_wrapped
            .iter()
            .all(|g| sample_dv.is_char_boundary(g.glyph.cluster))
    );
}

#[test]
fn paragraph_mixed_script_continuity_rtl_align_and_ellipsis_clusters() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_enhanced::{
        ParagraphAlign, ParagraphOptions, ShapingFont, shape_paragraph, shape_paragraph_wrapped,
    };

    // Script-neutral digits/spaces stay on the active font (showcase.ttf, index 1) when covered by it
    // rather than ping-ponging back to fallback font 0 (example.ttf).
    let showcase = ShapingFont::from_bytes(include_bytes!("fonts/showcase.ttf"), 0).unwrap();
    let example = ShapingFont::from_bytes(include_bytes!("fonts/example.ttf"), 0).unwrap();
    let fonts = [example, showcase];
    let mixed = "上 123 中";
    let mut shaped = Vec::new();
    shape_paragraph(mixed, &fonts, 16, |fi, g| shaped.push((fi, g)));
    assert!(!shaped.is_empty());
    assert!(
        shaped.iter().all(|(fi, _)| *fi == 1),
        "expected spaces and digits between CJK glyphs to stay on active showcase font 1, got {:?}",
        shaped.iter().map(|(fi, _)| *fi).collect::<Vec<_>>()
    );

    // Wrapped RTL paragraph with Auto alignment right-aligns lines within max_width.
    let ar = [ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()];
    let ar_text = "السلام عليكم ورحمة الله وبركاته";
    let mut rtl_lines = Vec::new();
    shape_paragraph_wrapped(
        ar_text,
        &ar,
        16,
        ParagraphOptions {
            max_width: 140,
            max_lines: 4,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Auto,
        },
        |g| rtl_lines.push(g),
    );
    let line0_max_x = rtl_lines
        .iter()
        .filter(|g| g.line == 0)
        .map(|g| g.x + g.glyph.advance)
        .max()
        .unwrap_or(0);
    assert!(
        (140 - line0_max_x).abs() <= 2,
        "expected RTL line 0 to flush near right edge 140, got {line0_max_x}"
    );

    // Start and Middle ellipsis preserve valid byte offsets into original `text`.
    let sc = [&fonts[1]];
    let sc_slice = [ShapingFont::from_bytes(include_bytes!("fonts/showcase.ttf"), 0).unwrap()];
    let _ = sc;
    for mode in [EllipsisMode::Start, EllipsisMode::Middle] {
        let mut ell = Vec::new();
        let src = "Alpha Beta Gamma Delta";
        shape_paragraph_wrapped(
            src,
            &sc_slice,
            16,
            ParagraphOptions {
                max_width: 90,
                max_lines: 1,
                ellipsis: mode,
                wrap: WrapMode::Word,
                align: ParagraphAlign::Left,
            },
            |g| ell.push(g),
        );
        assert!(!ell.is_empty());
        assert!(
            ell.iter()
                .all(|g| src.is_char_boundary(g.glyph.cluster) && g.glyph.cluster <= src.len())
        );
    }

    // CJK kinsoku forbids '.' from starting a wrapped line: "上中亮" width fits, then "." cannot start line 1.
    let mut tri_w = 0i32;
    shape_paragraph("上中亮", &sc_slice, 16, |_, g| tri_w += g.advance);
    let mut k_glyphs = Vec::new();
    let k_src = "上中亮.仪件";
    let lines = shape_paragraph_wrapped(
        k_src,
        &sc_slice,
        16,
        ParagraphOptions {
            max_width: tri_w,
            max_lines: 4,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Left,
        },
        |g| k_glyphs.push(g),
    );
    assert!(lines >= 2);
    let dot_off = k_src.find('.').unwrap();
    let line1_first = k_glyphs
        .iter()
        .find(|g| g.line == 1)
        .expect("expected second line");
    assert_ne!(
        line1_first.glyph.cluster, dot_off,
        "kinsoku punctuation '.' must not start line 1"
    );
}

#[test]
fn glyph_cache_accounts_for_entry_metadata_overhead() {
    use liuli_enhanced::glyphs::GlyphCache;

    let ar = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let mut glyphs = Vec::new();
    shape_paragraph("سلام", core::slice::from_ref(&ar), 18, |_, g| {
        glyphs.push(g)
    });
    // A tiny budget (24 bytes) is smaller than CacheEntry metadata overhead, so nothing caches.
    let mut tiny = GlyphCache::new(24);
    for g in &glyphs {
        let res = tiny.raster_glyph_cached(0, &ar, g.id, 18, 4096).unwrap();
        assert!(res.is_none());
    }
    assert_eq!(tiny.bytes_used(), 0);
}

#[cfg(feature = "field")]
#[test]
fn shaped_font_set_uncacheable_fallback_trailing_nl_spacing_rtl_start_and_field_scroll() {
    use liuli_core::geometry::Rgb565;
    use liuli_core::input::TextInput;
    use liuli_core::layout::{TextMeasureSpec, TextMeasurer};
    use liuli_core::time::InstantMs;
    use liuli_core::view::{EllipsisMode, FontId, TextAlign, WrapMode};
    use liuli_enhanced::field::{FieldStyle, TextField};
    use liuli_enhanced::{
        ParagraphAlign, ParagraphOptions, ShapedFontSet, shape_paragraph_wrapped,
    };
    use liuli_text::{
        FontProvider, ProviderLayoutStyle, TextLayoutOptions, visit_layout_events_provider,
    };

    let ar = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let sc = ShapingFont::from_bytes(include_bytes!("fonts/showcase.ttf"), 0).unwrap();

    // 1. Tiny cache_bytes=24 must still draw uncacheable glyphs via direct fallback in ShapedFontSet.
    let fs_tiny = ShapedFontSet::new(
        vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()],
        24,
    );
    let mut drawn = 0usize;
    let out = visit_layout_events_provider(
        &fs_tiny,
        FontId::Body16,
        "س\n",
        TextLayoutOptions {
            max_width: 200,
            max_lines: 0,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle::default(),
        |ev| {
            if let liuli_text::ProviderLayoutEvent::Glyph(g) = ev
                && g.metrics.width > 0
            {
                let mut non_zero = false;
                fs_tiny
                    .with_glyph_bytes(FontId::Body16, g.from_fallback, g.metrics, |bytes, _| {
                        non_zero = bytes.iter().any(|&b| b != 0);
                    })
                    .unwrap();
                assert!(
                    non_zero,
                    "uncacheable glyph must still rasterize non-empty bytes"
                );
                drawn += 1;
            }
        },
    )
    .unwrap();
    assert!(drawn >= 1);
    // Trailing '\n' preserves trailing empty paragraph => 2 lines.
    assert_eq!(out.lines, 2);

    // 2. RTL paragraph with TextAlign::Start aligns near max_width edge, and letter_spacing expands advance.
    let fs_ar = ShapedFontSet::new(
        vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()],
        4096,
    );
    let mut xs_start = Vec::new();
    let _ = visit_layout_events_provider(
        &fs_ar,
        FontId::Body16,
        "سلام",
        TextLayoutOptions {
            max_width: 120,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle::default(),
        |ev| {
            if let liuli_text::ProviderLayoutEvent::Glyph(g) = ev {
                xs_start.push(g.x);
            }
        },
    )
    .unwrap();
    assert!(
        xs_start.iter().all(|&x| x > 60),
        "RTL TextAlign::Start should right-align inside max_width=120: {:?}",
        xs_start
    );

    let m0 = fs_ar.measure(
        "ABC",
        TextMeasureSpec {
            font: FontId::Body16,
            max_width: 200,
            max_lines: 1,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::None,
            align: TextAlign::Start,
            letter_spacing: 0,
            line_spacing: 0,
        },
    );
    let m_spaced = fs_ar.measure(
        "ABC",
        TextMeasureSpec {
            font: FontId::Body16,
            max_width: 200,
            max_lines: 1,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::None,
            align: TextAlign::Start,
            letter_spacing: 4,
            line_spacing: 0,
        },
    );
    assert!(m_spaced.size.width > m0.size.width);

    // 3. Latin->CJK break in WrapMode::Word
    let mut cjk_lines = Vec::new();
    let sc_slice = [sc];
    shape_paragraph_wrapped(
        "ab测试",
        &sc_slice,
        14,
        ParagraphOptions {
            max_width: 28,
            max_lines: 4,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Left,
        },
        |g| cjk_lines.push((g.line, g.glyph.cluster)),
    );
    assert!(cjk_lines.iter().any(|&(ln, _)| ln == 1));

    // 4. TextField blink live clock anchoring & place_caret_at_x cancels preedit + re-scrolls
    let style = FieldStyle {
        width: 36,
        height: 24,
        px: 14,
        foreground: Rgb565::new(31, 63, 31),
    };
    let mut tf = TextField::new("0123456789ABCDEF".into(), vec![ar], style, 64).unwrap();
    let snap_rgba = |f: &TextField<'_>| -> Vec<(u16, u8)> {
        let view = f.image().view();
        let mut out = Vec::with_capacity(36 * 24);
        for y in 0..24 {
            for x in 0..36 {
                out.push(view.pixel_rgba(x, y).unwrap());
            }
        }
        out
    };
    // Live clock starting at 10_000ms must NOT flip immediately on first tick.
    assert!(!tf.tick_blink(InstantMs(10_000)));
    assert!(tf.cursor_visible());
    assert!(tf.tick_blink(InstantMs(10_530)));
    assert!(!tf.cursor_visible());

    tf.apply(TextInput::Compose("z")).unwrap();
    let before = snap_rgba(&tf);
    assert!(tf.place_caret_at_x(0));
    assert!(tf.editor().preedit().is_none());
    assert_ne!(snap_rgba(&tf), before);
}

#[test]
fn round2_enhanced_bidi_wrap_single_line_word_and_descender_min_safe() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_enhanced::{ParagraphAlign, ParagraphOptions, shape_paragraph_wrapped};

    let ar = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let sc = ShapingFont::from_bytes(include_bytes!("fonts/showcase.ttf"), 0).unwrap();
    let fonts = [ar, sc];

    // 1. Continuation line starting with Latin inside RTL paragraph keeps RTL base level
    let mut line1_rtl = false;
    let mut line1 = Vec::new();
    let s = "مرحبا foo مرحبا!";
    shape_paragraph_wrapped(
        s,
        &fonts,
        16,
        ParagraphOptions {
            max_width: 90,
            max_lines: 4,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Auto,
        },
        |g| {
            if g.line == 1 {
                line1_rtl = g.rtl_line;
                line1.push((g.glyph.cluster, g.x));
            }
        },
    );
    assert!(line1_rtl && !line1.is_empty());
    // In RTL base direction, earlier logical Latin word ("foo") sits to the RIGHT of later Arabic word ("مرحبا").
    let foo_x = line1.iter().min_by_key(|c| c.0).unwrap().1;
    let bang_x = line1.iter().max_by_key(|c| c.0).unwrap().1;
    assert!(
        foo_x > bang_x,
        "expected foo_x ({foo_x}) > bang_x ({bang_x}), line1={line1:?}"
    );

    // 2. Single-line WrapMode::Word with EllipsisMode::None breaks at word boundary
    let mut out = Vec::new();
    shape_paragraph_wrapped(
        "hello world",
        &fonts,
        16,
        ParagraphOptions {
            max_width: 60,
            max_lines: 1,
            ellipsis: EllipsisMode::None,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Left,
        },
        |g| out.push(g.glyph.cluster),
    );
    assert!(out.iter().all(|&c| c < 5));
}

#[test]
fn capped_empty_paragraph_renders_the_ellipsis_at_its_source_boundary() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_enhanced::{ParagraphOptions, shape_paragraph_wrapped};

    let fonts = [ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()];
    for wrap in [WrapMode::None, WrapMode::Word, WrapMode::Char] {
        let opts = ParagraphOptions {
            max_width: 120,
            max_lines: 2,
            ellipsis: EllipsisMode::End,
            wrap,
            ..Default::default()
        };
        let shape = |s: &str| {
            let mut glyphs = Vec::new();
            let lines = shape_paragraph_wrapped(s, &fonts, 20, opts, |g| glyphs.push(g));
            (lines, glyphs)
        };
        for newline in ["\n", "\r\n"] {
            let prefix = format!("A{newline}");
            let expected = shape(&format!("{prefix}…"));
            let got = shape(&format!("{prefix}{newline}B"));
            assert_eq!(got, expected);
            assert!(
                got.1
                    .iter()
                    .any(|g| g.line == 1 && g.glyph.cluster == prefix.len())
            );
            assert!(shape(&prefix).1.iter().all(|g| g.line == 0));
        }
    }
}

#[test]
fn shaped_provider_aligns_start_and_end_to_each_paragraph() {
    use liuli_core::view::{FontId, TextAlign};
    use liuli_enhanced::ShapedFontSet;
    use liuli_text::{
        ProviderLayoutEvent, ProviderLayoutStyle, TextLayoutOptions, visit_layout_events_provider,
    };

    let font = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let set = ShapedFontSet::new(vec![font], 4096);
    for align in [TextAlign::Start, TextAlign::End] {
        let mut lines = Vec::new();
        visit_layout_events_provider(
            &set,
            FontId::Body16,
            "ABC\nمرحبا",
            TextLayoutOptions {
                max_width: 120,
                max_lines: 0,
                ellipsis: false,
                align,
            },
            ProviderLayoutStyle::default(),
            |ev| {
                if let ProviderLayoutEvent::Line(l) = ev {
                    lines.push(l)
                }
            },
        )
        .unwrap();
        assert_eq!(lines.len(), 2);
        let (left, right) = if align == TextAlign::Start {
            (lines[0], lines[1])
        } else {
            (lines[1], lines[0])
        };
        assert_eq!(left.x_start, 0);
        assert_eq!(right.x_end, 120);
    }
}

#[cfg(feature = "field")]
#[test]
fn visual_hit_keeps_affinity_and_preedit_marks_underline_the_joined_cluster() {
    use liuli_core::{geometry::Rgb565, input::TextInput};
    use liuli_enhanced::field::{FieldStyle, TextField};
    let fonts = || vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()];
    let style = FieldStyle {
        width: 180,
        height: 40,
        px: 20,
        foreground: Rgb565::new(31, 63, 31),
    };
    let mut field = TextField::new("AسلامB".into(), fonts(), style, 64).unwrap();
    let mut pen = 0;
    let mut rtl_start = 0;
    shape_paragraph(field.editor().text(), &fonts(), 20, |_, g| {
        pen += g.advance;
        if g.cluster == 1 {
            rtl_start = pen;
        }
    });
    field.place_caret_at_x(rtl_start);
    assert_eq!(field.editor().cursor(), 1);
    field.apply(TextInput::Left).unwrap();
    assert_eq!(field.editor().cursor(), "Aس".len());

    // A composition before this mixed-direction boundary shifts its painted X, while
    // cancellation must retain the same RTL edge for the following Left command.
    field.place_caret_at_x(0);
    field.apply(TextInput::Compose("X")).unwrap();
    let mut prefix_width = 0;
    shape_paragraph("XAسلامB", &fonts(), 20, |_, g| {
        prefix_width += g.advance;
        if g.cluster == 2 {
            rtl_start = prefix_width;
        }
    });
    field.place_caret_at_x(rtl_start);
    assert_eq!(field.editor().cursor(), 1);
    field.apply(TextInput::Left).unwrap();
    assert_eq!(field.editor().cursor(), "Aس".len());

    let mut field = TextField::new("س".into(), fonts(), style, 64).unwrap();
    let underline = |f: &TextField<'_>| {
        let view = f.image().view();
        (0..180)
            .map(|x| view.pixel_rgba(x, 30).unwrap().1)
            .collect::<Vec<_>>()
    };
    field.apply(TextInput::Compose("َ")).unwrap();
    let preedit = underline(&field);
    field.apply(TextInput::Commit("َ")).unwrap();
    let committed = underline(&field);
    assert!(
        preedit
            .iter()
            .zip(committed)
            .any(|(&pre, ink)| pre == 15 && ink == 0)
    );
}

#[cfg(feature = "field")]
#[test]
fn preedit_taps_follow_the_displayed_graphemes_through_cancellation() {
    use liuli_core::{geometry::Rgb565, input::TextInput};
    use liuli_enhanced::field::{FieldStyle, TextField};

    let make = |text: &str, width| {
        let fonts = [
            &include_bytes!("fonts/showcase.ttf")[..],
            &include_bytes!("fonts/Arabic.ttf")[..],
            &include_bytes!("fonts/Devanagari.ttf")[..],
        ]
        .map(|bytes| ShapingFont::from_bytes(bytes, 0).unwrap())
        .into();
        TextField::new(
            text.into(),
            fonts,
            FieldStyle {
                width,
                height: 32,
                px: 18,
                foreground: Rgb565::new(31, 63, 31),
            },
            256,
        )
        .unwrap()
    };
    let position = |f: &mut TextField<'_>, offset| {
        // Visit both directions so the logical insertion point is also reachable in mixed text.
        for movement in [TextInput::Left, TextInput::Right] {
            for _ in 0..=f.editor().text().len() * 2 {
                if f.editor().cursor() == offset {
                    return;
                }
                f.apply(movement).unwrap();
            }
        }
        panic!("missing caret at {offset}");
    };
    for (base, start, composition) in [
        ("ABCD", 1, "12345"),
        ("AسلامB", 1, "12"),
        ("Aक्कB", 1, "न"),
        ("ab", 1, "\u{301}"),
        ("🇦🇧🇨🇩", 0, "🇪"),
    ] {
        let mut shown = base.to_owned();
        shown.insert_str(start, composition);
        for width in [23, 164] {
            let prepare = || {
                let mut field = make(base, width);
                position(&mut field, start);
                field.apply(TextInput::Compose(composition)).unwrap();
                field
            };
            // The short viewport exercises scrolling with an unambiguous LTR caret.
            if width == 23 && base != "ABCD" {
                continue;
            }
            let mut reference = make(&shown, width);
            for x in (0..i32::from(width)).step_by(3) {
                let mut composed = prepare();
                if width == 23 {
                    position(&mut reference, start + composition.len());
                }
                reference.place_caret_at_x(x);
                let visible = reference.editor().cursor();
                let mapped = if visible <= start {
                    visible
                } else if visible < start + composition.len() {
                    start
                } else {
                    visible - composition.len()
                };
                let mut committed = Editor::new(base.into());
                let expected = (mapped..=base.len())
                    .find(|&i| committed.set_cursor(i))
                    .unwrap();
                assert!(composed.place_caret_at_x(x));
                assert_eq!(composed.editor().preedit(), None);
                assert_eq!(
                    composed.editor().cursor(),
                    expected,
                    "{base:?} {composition:?} width={width} x={x}"
                );
                composed.apply(TextInput::Commit("|")).unwrap();
                committed.commit("|");
                assert_eq!(composed.editor().text(), committed.text());
            }
        }
    }
}

#[cfg(feature = "field")]
#[test]
fn delayed_blink_keeps_phase_visibility_and_the_next_deadline() {
    use liuli_core::{
        geometry::Rgb565,
        time::{InstantMs, NextWakeup},
    };
    use liuli_enhanced::field::{FieldStyle, TextField};
    let make = || {
        TextField::new(
            "A".into(),
            vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()],
            FieldStyle {
                width: 60,
                height: 24,
                px: 16,
                foreground: Rgb565::new(31, 63, 31),
            },
            8,
        )
        .unwrap()
    };
    for periods in 1..=6 {
        for late in [0, 17, 529] {
            let mut paced = make();
            let mut delayed = make();
            for field in [&mut paced, &mut delayed] {
                field.set_focused(true, InstantMs(1000));
            }
            for n in 1..=periods {
                assert!(paced.tick_blink(InstantMs(1000 + n * 530)));
            }
            let now = InstantMs(1000 + periods * 530 + late);
            assert_eq!(delayed.tick_blink(now), periods % 2 == 1);
            assert_eq!(delayed.cursor_visible(), paced.cursor_visible());
            assert_eq!(
                delayed.next_blink_wakeup(now),
                NextWakeup::At(InstantMs(1000 + (periods + 1) * 530))
            );
            assert!(!delayed.tick_blink(now));
        }
    }
}

#[cfg(feature = "field")]
#[test]
fn right_start_edge_shares_glyph_preedit_and_pointer_coordinates() {
    use liuli_core::{geometry::Rgb565, input::TextInput, view::LayoutDir};
    use liuli_enhanced::field::{FieldStyle, TextField};
    let make = |direction, width| {
        let mut f = TextField::new(
            "سلام".into(),
            vec![ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap()],
            FieldStyle {
                width,
                height: 32,
                px: 16,
                foreground: Rgb565::new(31, 63, 31),
            },
            256,
        )
        .unwrap();
        f.set_start_edge(direction).unwrap();
        f
    };
    let coverage = |f: &TextField<'_>| {
        let image = f.image().view();
        let mut pixels = Vec::new();
        for y in 0..f.style().height {
            for x in 0..f.style().width {
                let (_, a) = image.pixel_rgba(usize::from(x), usize::from(y)).unwrap();
                if a > 0 {
                    pixels.push((i32::from(x), y, a));
                }
            }
        }
        pixels
    };
    for compose in [false, true] {
        for x in [0, 5, 12, 22] {
            let mut left = make(LayoutDir::Ltr, 160);
            let mut right = make(LayoutDir::Rtl, 160);
            if compose {
                left.apply(TextInput::Compose("لا")).unwrap();
                right.apply(TextInput::Compose("لا")).unwrap();
            }
            let left_ink = coverage(&left);
            let right_ink = coverage(&right);
            let shift = right_ink[0].0 - left_ink[0].0;
            assert!(
                shift > 80,
                "short RTL text should use the physical right edge"
            );
            assert!(
                left_ink
                    .into_iter()
                    .map(|(x, y, a)| (x + shift, y, a))
                    .eq(right_ink)
            );
            left.place_caret_at_x(x);
            right.place_caret_at_x(x + shift);
            assert_eq!(left.editor().cursor(), right.editor().cursor());
            assert_eq!(right.editor().preedit(), None);
            for ev in [TextInput::Right, TextInput::Left, TextInput::Commit("A")] {
                left.apply(ev).unwrap();
                right.apply(ev).unwrap();
                assert_eq!(left.editor().cursor(), right.editor().cursor());
                assert_eq!(left.editor().text(), right.editor().text());
            }
        }
    }
    let mut left = make(LayoutDir::Ltr, 30);
    let mut right = make(LayoutDir::Rtl, 30);
    for f in [&mut left, &mut right] {
        f.apply(TextInput::Commit(" A12 سلام سلام سلام")).unwrap();
    }
    let initial_window = coverage(&right);
    let mut scrolled = false;
    for _ in 0..18 {
        scrolled |= coverage(&right) != initial_window;
        assert_eq!(
            coverage(&left),
            coverage(&right),
            "overflow should follow the visual caret"
        );
        assert_eq!(left.editor().cursor(), right.editor().cursor());
        left.apply(TextInput::Right).unwrap();
        right.apply(TextInput::Right).unwrap();
    }
    assert!(
        scrolled,
        "moving across the long mixed name must reveal different glyphs"
    );
    assert!(right.set_size(300, 32).unwrap());
    assert!(coverage(&right).iter().all(|&(x, _, _)| x > 80));
}

#[cfg(feature = "field")]
#[test]
fn field_sync_layout_and_on_pointer_adapters() {
    use liuli_core::geometry::{Point, Rect, Rgb565, Size};
    use liuli_core::input::{PointerEvent, PointerPhase};
    use liuli_core::layout::{TextMeasureOut, TextMeasureSpec, TextMeasurer};
    use liuli_core::node::RetainedTree;
    use liuli_core::time::InstantMs;
    use liuli_core::view::{FontId, Key, LayoutContext};
    use liuli_enhanced::field::{FieldStyle, TextField};

    struct DummyMeasurer;
    impl TextMeasurer for DummyMeasurer {
        fn line_height(&self, _: FontId) -> u32 {
            16
        }
        fn measure(&self, _: &str, _: TextMeasureSpec) -> TextMeasureOut {
            TextMeasureOut {
                size: Size::zero(),
                ink: Rect::ZERO,
                lines: 0,
                cacheable: true,
            }
        }
    }

    let font = ShapingFont::from_bytes(include_bytes!("fonts/Arabic.ttf"), 0).unwrap();
    let text = "ABCDEF";
    let mut adv = 0i32;
    shape_paragraph(text, core::slice::from_ref(&font), 16, |_, g| {
        adv += g.advance;
    });
    let style = FieldStyle {
        width: 80,
        height: 24,
        px: 16,
        foreground: Rgb565::new(31, 63, 31),
    };
    let mut field = TextField::new(text.into(), vec![font], style, 64).unwrap();
    assert_eq!(field.style().width, 80);

    let prev_tree = RetainedTree::new();
    let mut tree = RetainedTree::new();
    tree.occupied_mask.set(0);
    tree.nodes[0].key = Key(42);
    tree.nodes[0].layout_rect = Rect::new(10, 20, 196, 36);
    let measurer = DummyMeasurer;
    let layout = LayoutContext {
        now: InstantMs(0),
        previous_tree: &prev_tree,
        tree: &tree,
        fonts: &measurer,
        focus: None,
        requested_focus: None,
    };

    // Missing key is a no-op; matching key resizes the shaped bitmap.
    assert!(!field.sync_layout(&layout, Key(99)).unwrap());
    assert!(field.sync_layout(&layout, Key(42)).unwrap());
    assert_eq!(field.style().width, 196);
    assert_eq!(field.style().height, 36);
    assert_eq!(field.image().width(), 196);
    assert_eq!(field.image().height(), 36);
    // Repeated sync with same rect is idempotent.
    assert!(!field.sync_layout(&layout, Key(42)).unwrap());
    assert_eq!(TextField::DEFAULT_PAD_X, 8);
    // Tap inside left padding (x=4 -> local_x-8 = -4) clamps to start (cursor 0).
    let down_start = PointerEvent::new(
        PointerPhase::Down,
        Point::new(4, 18),
        Point::zero(),
        Size::new(196, 36),
    );
    assert!(field.on_pointer(down_start));
    assert_eq!(field.editor().cursor(), 0);

    // Move/Up phases do not move caret via on_pointer.
    let up_end = PointerEvent::new(
        PointerPhase::Up,
        Point::new(TextField::DEFAULT_PAD_X + adv + 10, 18),
        Point::zero(),
        Size::new(196, 36),
    );
    assert!(!field.on_pointer(up_end));
    assert_eq!(field.editor().cursor(), 0);

    // Tap past end of text places caret at end; custom pad_x=16 shifts hit origin.
    let down_end = PointerEvent::new(
        PointerPhase::Down,
        Point::new(TextField::DEFAULT_PAD_X + adv + 4, 18),
        Point::zero(),
        Size::new(196, 36),
    );
    assert!(field.on_pointer(down_end));
    assert_eq!(field.editor().cursor(), text.len());

    let down_custom_pad = PointerEvent::new(
        PointerPhase::Down,
        Point::new(16, 18),
        Point::zero(),
        Size::new(196, 36),
    );
    assert!(field.place_caret_from_pointer(down_custom_pad, 16));
    assert_eq!(field.editor().cursor(), 0);
}
