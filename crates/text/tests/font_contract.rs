use liuli_core::geometry::Rgb565;
use liuli_core::layout::TextMeasurer;
use liuli_core::view::{FontId, TextAlign};
use liuli_text::{
    FontError, Lf4Font, TextLayoutOptions, a4_pixel, blend_rgb565_a4, visit_layout_glyphs,
};

type SyntheticGlyph<'a> = (char, u16, i16, i16, u16, u16, &'a [u8]);

fn build_synthetic_lf4(glyphs: &[SyntheticGlyph<'_>]) -> Vec<u8> {
    let count = glyphs.len() as u16;
    let fallback_idx = glyphs
        .iter()
        .position(|g| g.0 == '□')
        .expect("synthetic test font needs U+25A1") as u16;
    let table_offset = 24u32;
    let bitmap_offset = 24u32 + (count as u32) * 20;

    let mut table = Vec::new();
    let mut bitmaps = Vec::new();
    for &(ch, adv, bx, by, w, h, data) in glyphs {
        let off = bitmaps.len() as u32;
        bitmaps.extend_from_slice(data);
        table.extend_from_slice(&(ch as u32).to_le_bytes());
        table.extend_from_slice(&adv.to_le_bytes());
        table.extend_from_slice(&bx.to_le_bytes());
        table.extend_from_slice(&by.to_le_bytes());
        table.extend_from_slice(&w.to_le_bytes());
        table.extend_from_slice(&h.to_le_bytes());
        table.extend_from_slice(&0u16.to_le_bytes());
        table.extend_from_slice(&off.to_le_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"LLF4");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&14i16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&fallback_idx.to_le_bytes());
    out.extend_from_slice(&table_offset.to_le_bytes());
    out.extend_from_slice(&bitmap_offset.to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    out
}

#[test]
fn lf4_validation_rejects_corrupt_inputs() {
    let g_a: &[u8] = &[0x01, 0x7F];
    let g_fb: &[u8] = &[0xFF];
    let mut valid =
        build_synthetic_lf4(&[('A', 8, 0, 10, 3, 1, g_a), ('□', 12, 0, 10, 2, 1, g_fb)]);
    assert!(Lf4Font::from_bytes(&valid).is_ok());

    // Bad magic
    let mut bad = valid.clone();
    bad[0] = b'X';
    assert_eq!(Lf4Font::from_bytes(&bad), Err(FontError::InvalidMagic));

    // Unsorted index (swap entries)
    let mut unsorted = valid.clone();
    let e0 = unsorted[24..44].to_vec();
    let e1 = unsorted[44..64].to_vec();
    unsorted[24..44].copy_from_slice(&e1);
    unsorted[44..64].copy_from_slice(&e0);
    assert_eq!(
        Lf4Font::from_bytes(&unsorted),
        Err(FontError::UnsortedIndex)
    );

    // Truncated bitmap
    valid.pop();
    assert_eq!(Lf4Font::from_bytes(&valid), Err(FontError::TruncatedBitmap));
}

#[test]
fn odd_width_nibbles_and_a4_blend_exact() {
    // 3x2 glyph: row0 nibbles (1, 7, 15, [0 pad]), row1 nibbles (0, 15, 7, [0 pad])
    let bmp: &[u8] = &[0x17, 0xF0, 0x0F, 0x70];
    assert_eq!(a4_pixel(bmp, 3, 0, 0), 1);
    assert_eq!(a4_pixel(bmp, 3, 1, 0), 7);
    assert_eq!(a4_pixel(bmp, 3, 2, 0), 15);
    assert_eq!(a4_pixel(bmp, 3, 0, 1), 0);
    assert_eq!(a4_pixel(bmp, 3, 1, 1), 15);
    assert_eq!(a4_pixel(bmp, 3, 2, 1), 7);

    let bg = Rgb565::new(0, 0, 0);
    let fg = Rgb565::new(31, 63, 31);
    assert_eq!(blend_rgb565_a4(fg, bg, 0), bg);
    assert_eq!(blend_rgb565_a4(fg, bg, 15), fg);
    // a=1: r=(31*1+7)/15=2, g=(63*1+7)/15=4, b=2
    assert_eq!(blend_rgb565_a4(fg, bg, 1), Rgb565::new(2, 4, 2));
    // a=7: r=(31*7+7)/15=14, g=(63*7+7)/15=29, b=14
    assert_eq!(blend_rgb565_a4(fg, bg, 7), Rgb565::new(14, 29, 14));
}

#[test]
fn layout_wrap_newlines_negative_bearing_ellipsis_and_fallback() {
    let bmp1: &[u8] = &[0xF0];
    let bmp2: &[u8] = &[0xFF, 0xFF];
    let bytes = build_synthetic_lf4(&[
        ('A', 8, 0, 10, 1, 1, bmp1),
        ('B', 8, -2, 10, 2, 1, bmp2), // negative bearing_x = -2
        ('…', 8, 0, 10, 1, 1, bmp1),
        ('□', 12, 0, 10, 1, 1, bmp1),
    ]);
    let font = Lf4Font::from_bytes(&bytes).unwrap();

    // Empty text => 0 lines
    let empty = font.measure_text(FontId::Body16, "", 100, 0, true, TextAlign::Start);
    assert_eq!(empty.lines, 0);
    assert_eq!(empty.size.height, 0);

    // Zero max_width => 0 lines, no drawing
    let zero_w = font.measure_text(FontId::Body16, "AB", 0, 0, true, TextAlign::Start);
    assert_eq!(zero_w.lines, 0);

    // Negative bearing extends ink left of 0
    let neg_b = font.measure_text(FontId::Body16, "BA", 100, 1, false, TextAlign::Start);
    assert_eq!(neg_b.ink.x, -2);

    // Explicit \r\n + trailing \n
    let nl = font.measure_text(FontId::Body16, "A\r\nB\n", 100, 0, false, TextAlign::Start);
    assert_eq!(nl.lines, 3);

    // Over-wide single glyph (fallback '□' adv=12 > max_width=6): still advances 1 scalar
    let mut seen = 0usize;
    let wide = visit_layout_glyphs(
        &font,
        "中中",
        TextLayoutOptions {
            max_width: 6,
            max_lines: 0,
            ellipsis: false,
            align: TextAlign::Start,
        },
        |g| {
            assert_eq!(g.glyph.metrics.unicode, '□' as u32);
            seen += 1;
        },
    );
    assert_eq!(seen, 2);
    assert_eq!(wide.lines, 2);

    // Ellipsis rollback with max_lines = 1, max_width = 16 -> "A…" (8 + 8 = 16)
    let mut chars = Vec::new();
    let ell = visit_layout_glyphs(
        &font,
        "AAA",
        TextLayoutOptions {
            max_width: 16,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Start,
        },
        |g| chars.push(char::from_u32(g.glyph.metrics.unicode).unwrap()),
    );
    assert_eq!(chars, vec!['A', '…']);
    assert_eq!(ell.lines, 1);

    // Ellipsis does not fit at all (max_width=4 < ell_adv=8) -> empty ink on last line
    let mut chars2 = Vec::new();
    let ell2 = visit_layout_glyphs(
        &font,
        "AAA",
        TextLayoutOptions {
            max_width: 4,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Start,
        },
        |g| chars2.push(char::from_u32(g.glyph.metrics.unicode).unwrap()),
    );
    assert!(chars2.is_empty());
    assert!(ell2.ink.is_empty());
}

#[test]
fn text_align_center_end_crlf_negative_bearing_ellipsis_overwide_and_font_set() {
    use liuli_core::geometry::Rect;
    use liuli_text::FontSet;

    let bmp1 = &[0xFF]; // 1x1
    let bmp2 = &[0xFF]; // 2x1 packed A4 = 1 row byte
    let bytes16 = build_synthetic_lf4(&[
        ('A', 8, 0, 10, 1, 1, bmp1),
        ('B', 8, -2, 10, 2, 1, bmp2), // negative bearing_x = -2
        ('…', 8, 0, 10, 1, 1, bmp1),
        ('□', 12, 0, 10, 1, 1, bmp1),
    ]);
    // Distinct small header (ascent=10, descent=2, line_gap=2 -> line_height=14)
    let mut bytes12 = bytes16.clone();
    bytes12[8..10].copy_from_slice(&10i16.to_le_bytes());

    let f16 = Lf4Font::from_bytes(&bytes16).unwrap();
    let f12 = Lf4Font::from_bytes(&bytes12).unwrap();
    let font_set = FontSet::new(f16, f12);
    assert_eq!(font_set.line_height(FontId::Body16), 18);
    assert_eq!(font_set.line_height(FontId::Small12), 14);
    assert_eq!(
        font_set
            .measure_text(FontId::Small12, "AA", 100, 1, false, TextAlign::Center)
            .size
            .height,
        14
    );

    // 1. Multi-line different widths "AAAA\nBB" under Start, Center, End in max_width=40
    let collect = |align| {
        let mut pts = Vec::new();
        let out = visit_layout_glyphs(
            &f16,
            "AAAA\nBB",
            TextLayoutOptions {
                max_width: 40,
                max_lines: 0,
                ellipsis: false,
                align,
            },
            |pg| {
                pts.push((
                    char::from_u32(pg.glyph.metrics.unicode).unwrap(),
                    pg.x,
                    pg.y,
                    pg.line,
                ));
            },
        );
        (pts, out)
    };

    let (pts_start, out_start) = collect(TextAlign::Start);
    assert_eq!(out_start.size.width, 32);
    assert_eq!(pts_start[0], ('A', 0, 4, 0));
    assert_eq!(pts_start[4], ('B', -2, 22, 1));
    assert_eq!(out_start.ink, Rect::new(-2, 4, 27, 19));

    let (pts_center, out_center) = collect(TextAlign::Center);
    // Line 0 adv=32 -> slack=8 -> align_x=4; Line 1 adv=16 -> slack=24 -> align_x=12 (with bearing_x=-2 => 10)
    assert_eq!(
        pts_center,
        vec![
            ('A', 4, 4, 0),
            ('A', 12, 4, 0),
            ('A', 20, 4, 0),
            ('A', 28, 4, 0),
            ('B', 10, 22, 1),
            ('B', 18, 22, 1),
        ]
    );
    assert_eq!(out_center.ink, Rect::new(4, 4, 25, 19));

    let (pts_end, out_end) = collect(TextAlign::End);
    // Line 0 slack=8 -> align_x=8; Line 1 slack=24 -> align_x=24 (with bearing_x=-2 => 22)
    assert_eq!(
        pts_end,
        vec![
            ('A', 8, 4, 0),
            ('A', 16, 4, 0),
            ('A', 24, 4, 0),
            ('A', 32, 4, 0),
            ('B', 22, 22, 1),
            ('B', 30, 22, 1),
        ]
    );
    assert_eq!(out_end.ink, Rect::new(8, 4, 25, 19));

    // 2. CRLF + trailing empty line under End
    let mut crlf_pts = Vec::new();
    let crlf_out = visit_layout_glyphs(
        &f16,
        "AA\r\nB\n",
        TextLayoutOptions {
            max_width: 40,
            max_lines: 0,
            ellipsis: false,
            align: TextAlign::End,
        },
        |pg| crlf_pts.push((pg.x, pg.y, pg.line)),
    );
    assert_eq!(crlf_out.lines, 3);
    assert_eq!(crlf_out.size.height, 54);
    assert_eq!(crlf_pts, vec![(24, 4, 0), (32, 4, 0), (30, 22, 1)]);

    // 3. Ellipsis rollback under Center/End: "AAA" in max_width=20 => "A…" (adv=16, slack=4)
    let mut ell_center = Vec::new();
    let _ = visit_layout_glyphs(
        &f16,
        "AAA",
        TextLayoutOptions {
            max_width: 20,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Center,
        },
        |pg| ell_center.push((char::from_u32(pg.glyph.metrics.unicode).unwrap(), pg.x)),
    );
    assert_eq!(ell_center, vec![('A', 2), ('…', 10)]);

    let mut ell_end = Vec::new();
    let _ = visit_layout_glyphs(
        &f16,
        "AAA",
        TextLayoutOptions {
            max_width: 20,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::End,
        },
        |pg| ell_end.push((char::from_u32(pg.glyph.metrics.unicode).unwrap(), pg.x)),
    );
    assert_eq!(ell_end, vec![('A', 4), ('…', 12)]);

    // 4. Over-wide first glyph '□' (adv=12 > max_width=6): align_x clamps cleanly to 0
    let mut wide_end = Vec::new();
    let _ = visit_layout_glyphs(
        &f16,
        "□",
        TextLayoutOptions {
            max_width: 6,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::End,
        },
        |pg| wide_end.push(pg.x),
    );
    assert_eq!(wide_end, vec![0]);
}

#[allow(clippy::too_many_arguments)]
fn build_synthetic_lf4_v2(
    format: liuli_text::GlyphFormat,
    encoding: liuli_text::GlyphEncoding,
    compact: bool,
    phases: u8,
    advance_q2: bool,
    kern_pairs: &[(char, char, i16)],
    glyphs: &[SyntheticGlyph<'_>],
) -> Vec<u8> {
    let count = glyphs.len() as u16;
    let fallback_idx = glyphs
        .iter()
        .position(|g| g.0 == '□')
        .expect("needs U+25A1") as u16;
    let kern_offset = if kern_pairs.is_empty() { 0u32 } else { 32u32 };
    let table_offset = 32u32
        + if kern_pairs.is_empty() {
            0
        } else {
            4 + (kern_pairs.len() as u32) * 12
        };
    let entry_size = if compact { 12u32 } else { 20u32 };
    let bitmap_offset = table_offset + (count as u32) * entry_size;

    let mut kern_bytes = Vec::new();
    if !kern_pairs.is_empty() {
        kern_bytes.extend_from_slice(&(kern_pairs.len() as u32).to_le_bytes());
        for &(l, r, dx) in kern_pairs {
            kern_bytes.extend_from_slice(&(l as u32).to_le_bytes());
            kern_bytes.extend_from_slice(&(r as u32).to_le_bytes());
            kern_bytes.extend_from_slice(&dx.to_le_bytes());
            kern_bytes.extend_from_slice(&0u16.to_le_bytes());
        }
    }

    let mut table = Vec::new();
    let mut bitmaps = Vec::new();
    for &(ch, adv, bx, by, w, h, data) in glyphs {
        let off = bitmaps.len() as u32;
        if encoding == liuli_text::GlyphEncoding::Rle && w > 0 && h > 0 {
            bitmaps.extend_from_slice(&(data.len() as u16).to_le_bytes());
        }
        bitmaps.extend_from_slice(data);
        if compact {
            table.extend_from_slice(&(ch as u32).to_le_bytes());
            table.push(adv as u8);
            table.push((bx as i8) as u8);
            table.push((by as i8) as u8);
            table.push(w as u8);
            table.push(h as u8);
            table.push((off & 0xFF) as u8);
            table.push(((off >> 8) & 0xFF) as u8);
            table.push(((off >> 16) & 0xFF) as u8);
        } else {
            table.extend_from_slice(&(ch as u32).to_le_bytes());
            table.extend_from_slice(&adv.to_le_bytes());
            table.extend_from_slice(&bx.to_le_bytes());
            table.extend_from_slice(&by.to_le_bytes());
            table.extend_from_slice(&w.to_le_bytes());
            table.extend_from_slice(&h.to_le_bytes());
            table.extend_from_slice(&0u16.to_le_bytes());
            table.extend_from_slice(&off.to_le_bytes());
        }
    }

    let phase_bits = match phases {
        2 => 1u8 << 1,
        4 => 2u8 << 1,
        _ => 0,
    };
    let flags = u8::from(compact) | phase_bits | (u8::from(advance_q2) << 3);
    let mut out = Vec::new();
    out.extend_from_slice(b"LLF4");
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&14i16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&fallback_idx.to_le_bytes());
    out.extend_from_slice(&table_offset.to_le_bytes());
    out.extend_from_slice(&bitmap_offset.to_le_bytes());
    out.push(format as u8);
    out.push(encoding as u8);
    out.push(flags);
    out.push(0);
    out.extend_from_slice(&kern_offset.to_le_bytes());
    out.extend_from_slice(&kern_bytes);
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    out
}

#[test]
fn lf4_v2_multibpp_rle_kerning_subpixel_word_wrap_and_storage() {
    use liuli_core::view::WrapMode;
    use liuli_text::storage::{Cached, StoredFont};
    use liuli_text::{
        FontSet, GlyphEncoding, GlyphFormat, TextLayoutStyle, visit_layout_glyphs_styled,
    };

    // Compact 12-byte index, RLE, 2 subpixel phases, Q2 advance, kerning A+V -> -4 q2 (-1 px).
    // 2x1 A2 => 1 row byte * 2 phases = 2 raw bytes; RLE [1, 0xF0, 0x50] -> literal 2 bytes.
    let rle2 = &[1u8, 0xF0, 0x50];
    let bytes = build_synthetic_lf4_v2(
        GlyphFormat::A2,
        GlyphEncoding::Rle,
        true,
        2,
        true,
        &[('A', 'V', -4)],
        &[
            (' ', 16, 0, 10, 0, 0, &[]),
            ('A', 22, 0, 10, 2, 1, rle2), // 5.5 px advance in Q2
            ('V', 20, 0, 10, 2, 1, rle2),
            ('…', 32, 0, 10, 2, 1, rle2),
            ('□', 32, 0, 10, 2, 1, rle2),
        ],
    );
    let font = Lf4Font::from_bytes(&bytes).unwrap();
    assert_eq!(font.version(), 2);
    assert!(font.compact_index());
    assert_eq!(font.format(), GlyphFormat::A2);
    assert_eq!(font.encoding(), GlyphEncoding::Rle);
    assert_eq!(font.subpixel_phases(), 2);
    assert!(font.advance_is_q2());
    assert_eq!(font.kerning('A', 'V'), -4);
    assert_eq!(font.kerning('V', 'A'), 0);

    // StoredFont opens LF4 v2 cleanly and decodes RLE length prefix.
    let mut cache_buf = [0u8; 256];
    let mut stored = StoredFont::open(Cached::new(bytes.as_slice(), &mut cache_buf)).unwrap();
    let m_a = stored.lookup('A').unwrap().unwrap();
    let mut scratch = [0u8; 32];
    let bmp_a = stored.read_bitmap(m_a, &mut scratch).unwrap();
    assert_eq!(bmp_a.data, rle2);
    let mut row_buf = [0u8; 4];
    let mut decoded = Vec::new();
    liuli_text::decode_rle_rows(bmp_a.data, 1, 2, 0, 2, &mut row_buf, |row, bytes| {
        decoded.push((row, bytes.to_vec()));
    })
    .unwrap();
    assert_eq!(decoded, vec![(0, vec![0xF0]), (1, vec![0x50])]);

    // Check Q2 phase stepping + kerning: 'A' at x=0 (phase 0), pen becomes 22 - 4 = 18 q2 (x=4, phase=1)
    let mut out = Vec::new();
    visit_layout_glyphs_styled(
        &font,
        "AV",
        TextLayoutOptions {
            max_width: 80,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        TextLayoutStyle::default(),
        |pg| out.push((pg.glyph.metrics.unicode, pg.x, pg.phase)),
        |_| {},
    );
    assert_eq!(out, vec![('A' as u32, 0, 0), ('V' as u32, 4, 1)]);

    // Word wrap & CJK kinsoku test with v1 font.
    let raw1 = &[0xFF];
    let word_bytes = build_synthetic_lf4(&[
        (' ', 6, 0, 10, 0, 0, &[]),
        ('A', 6, 0, 10, 1, 1, raw1),
        ('B', 6, 0, 10, 1, 1, raw1),
        ('□', 12, 0, 10, 1, 1, raw1),
    ]);
    let wf = Lf4Font::from_bytes(&word_bytes).unwrap();
    let mut lines = Vec::new();
    visit_layout_glyphs_styled(
        &wf,
        "AA BBB",
        TextLayoutOptions {
            max_width: 24,
            max_lines: 4,
            ellipsis: false,
            align: TextAlign::Start,
        },
        TextLayoutStyle {
            wrap: WrapMode::Word,
            ..TextLayoutStyle::default()
        },
        |pg| lines.push((pg.line, char::from_u32(pg.glyph.metrics.unicode).unwrap())),
        |_| {},
    );
    // "AA BBB" in width 24 = 4 chars -> breaks cleanly before "BBB" instead of breaking mid-word.
    assert_eq!(
        lines,
        vec![(0, 'A'), (0, 'A'), (1, 'B'), (1, 'B'), (1, 'B')]
    );

    // 4-slot FontSet + fallback chain test.
    let fb_bytes = build_synthetic_lf4(&[('Z', 9, 0, 10, 1, 1, raw1), ('□', 9, 0, 10, 1, 1, raw1)]);
    let fb = Lf4Font::from_bytes(&fb_bytes).unwrap();
    let set = FontSet::single(wf).with_title(font).with_fallback(fb);
    assert_eq!(set.get(FontId::Title20).version(), 2);
    let mut seen_chars = Vec::new();
    visit_layout_glyphs_styled(
        set.get(FontId::Body16),
        "AZ",
        TextLayoutOptions {
            max_width: 80,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        TextLayoutStyle {
            fallback: set.fallback(),
            ..TextLayoutStyle::default()
        },
        |pg| {
            seen_chars.push((
                char::from_u32(pg.glyph.metrics.unicode).unwrap(),
                pg.from_fallback,
            ))
        },
        |_| {},
    );
    assert_eq!(seen_chars, vec![('A', false), ('Z', true)]);
}

#[test]
fn ellipsis_modes_wrap_none_trimming_and_ascii_dot_fallback() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_text::{TextLayoutStyle, visit_layout_glyphs_styled};

    let raw1 = &[0xFF];
    // 1. Font with U+2026 ('…') and CJK punctuation: test Start, Middle, End + trimming + WrapMode::None.
    let mut g_with_ell: Vec<SyntheticGlyph<'_>> = vec![
        (' ', 8, 0, 10, 0, 0, &[]),
        ('A', 8, 0, 10, 1, 1, raw1),
        ('B', 8, 0, 10, 1, 1, raw1),
        ('C', 8, 0, 10, 1, 1, raw1),
        ('D', 8, 0, 10, 1, 1, raw1),
        ('E', 8, 0, 10, 1, 1, raw1),
        ('X', 8, 0, 10, 1, 1, raw1),
        ('Y', 8, 0, 10, 1, 1, raw1),
        ('Z', 8, 0, 10, 1, 1, raw1),
        ('(', 8, 0, 10, 1, 1, raw1),
        ('…', 8, 0, 10, 1, 1, raw1),
        ('□', 12, 0, 10, 1, 1, raw1),
    ];
    g_with_ell.sort_by_key(|g| g.0 as u32);
    let b_ell = build_synthetic_lf4(&g_with_ell);
    let f_ell = Lf4Font::from_bytes(&b_ell).unwrap();

    let collect = |f: &Lf4Font<'_>,
                   text: &str,
                   max_w: u32,
                   max_lines: u8,
                   ell: EllipsisMode,
                   wrap: WrapMode| {
        let mut items = Vec::new();
        visit_layout_glyphs_styled(
            f,
            text,
            TextLayoutOptions {
                max_width: max_w,
                max_lines,
                ellipsis: ell.is_enabled(),
                align: TextAlign::Start,
            },
            TextLayoutStyle {
                wrap,
                ellipsis_mode: Some(ell),
                ..TextLayoutStyle::default()
            },
            |pg| items.push((pg.line, char::from_u32(pg.glyph.metrics.unicode).unwrap())),
            |_| {},
        );
        items
    };

    // Start ellipsis in max_width=40 (5 glyphs): "ABCDE" -> "…BCDE"
    assert_eq!(
        collect(&f_ell, "ABCDE", 32, 1, EllipsisMode::Start, WrapMode::None),
        vec![(0, '…'), (0, 'C'), (0, 'D'), (0, 'E')]
    );

    // Middle ellipsis in max_width=40 (5 glyphs): "ABCDEXYZ" -> "AB…YZ"
    assert_eq!(
        collect(
            &f_ell,
            "ABCDEXYZ",
            40,
            1,
            EllipsisMode::Middle,
            WrapMode::None
        ),
        vec![(0, 'A'), (0, 'B'), (0, '…'), (0, 'Y'), (0, 'Z')]
    );

    // End ellipsis trims trailing space & opening paren '(' under WrapMode::Word
    assert_eq!(
        collect(&f_ell, "AB (XYZ)", 40, 1, EllipsisMode::End, WrapMode::Word),
        vec![(0, 'A'), (0, 'B'), (0, '…')]
    );

    // WrapMode::None keeps paragraphs separate and truncates overflowing line 1 while still rendering line 2.
    assert_eq!(
        collect(
            &f_ell,
            "ABCDE\nXY",
            24,
            0,
            EllipsisMode::End,
            WrapMode::None
        ),
        vec![(0, 'A'), (0, 'B'), (0, '…'), (1, 'X'), (1, 'Y')]
    );

    // 2. Subsetted font missing '…' (U+2026) but having '.' falls back to "..." instead of '□'.
    let mut g_no_ell: Vec<SyntheticGlyph<'_>> = vec![
        ('.', 4, 0, 10, 1, 1, raw1),
        ('A', 8, 0, 10, 1, 1, raw1),
        ('B', 8, 0, 10, 1, 1, raw1),
        ('C', 8, 0, 10, 1, 1, raw1),
        ('□', 12, 0, 10, 1, 1, raw1),
    ];
    g_no_ell.sort_by_key(|g| g.0 as u32);
    let b_no_ell = build_synthetic_lf4(&g_no_ell);
    let f_no_ell = Lf4Font::from_bytes(&b_no_ell).unwrap();
    // Width = 20 -> 1 'A' (8) + "..." (12) = 20
    assert_eq!(
        collect(&f_no_ell, "ABCDE", 20, 1, EllipsisMode::End, WrapMode::Char),
        vec![(0, 'A'), (0, '.'), (0, '.'), (0, '.')]
    );

    // 3. WrapMode::Word allows CJK->Latin break, suppresses phantom blank line on "hello \nworld",
    //    and degrades oversized '…' to ".." when max_width fits '.' twice.
    let mut g_cjk: Vec<SyntheticGlyph<'_>> = vec![
        ('.', 4, 0, 10, 1, 1, raw1),
        (' ', 4, 0, 10, 1, 1, raw1),
        ('A', 8, 0, 10, 1, 1, raw1),
        ('h', 6, 0, 10, 1, 1, raw1),
        ('e', 6, 0, 10, 1, 1, raw1),
        ('l', 4, 0, 10, 1, 1, raw1),
        ('o', 6, 0, 10, 1, 1, raw1),
        ('w', 6, 0, 10, 1, 1, raw1),
        ('r', 4, 0, 10, 1, 1, raw1),
        ('d', 6, 0, 10, 1, 1, raw1),
        ('…', 14, 0, 10, 1, 1, raw1),
        ('□', 12, 0, 10, 1, 1, raw1),
        ('中', 12, 0, 10, 1, 1, raw1),
    ];
    g_cjk.sort_by_key(|g| g.0 as u32);
    let b_cjk = build_synthetic_lf4(&g_cjk);
    let f_cjk = Lf4Font::from_bytes(&b_cjk).unwrap();
    assert_eq!(
        collect(&f_cjk, "中A中", 20, 4, EllipsisMode::None, WrapMode::Word),
        vec![(0, '中'), (0, 'A'), (1, '中')]
    );
    assert_eq!(
        collect(
            &f_cjk,
            "hello \nworld",
            28,
            4,
            EllipsisMode::None,
            WrapMode::Word
        ),
        vec![
            (0, 'h'),
            (0, 'e'),
            (0, 'l'),
            (0, 'l'),
            (0, 'o'),
            (1, 'w'),
            (1, 'o'),
            (1, 'r'),
            (1, 'l'),
            (1, 'd'),
        ]
    );
    assert_eq!(
        collect(&f_cjk, "hello", 8, 1, EllipsisMode::End, WrapMode::Char),
        vec![(0, '.'), (0, '.')]
    );
}

#[test]
fn round2_letter_spacing_combining_marks_vertical_ellipsis_and_overhang() {
    use liuli_core::view::{EllipsisMode, WrapMode};
    use liuli_text::{ProviderLayoutEvent, ProviderLayoutStyle, visit_layout_events_provider};

    let mut glyphs = vec![
        (' ', 8, 0, 10, 1, 1, &[0x00u8][..]),
        ('.', 2, 0, 10, 1, 1, &[0xFF]),
        ('A', 8, 0, 20, 1, 22, &[0xFF; 22]),
        ('H', 8, 0, 10, 1, 1, &[0xFF]),
        ('W', 10, 0, 10, 1, 1, &[0xFF]),
        ('e', 8, 0, 10, 1, 1, &[0xFF]),
        ('f', 8, 0, 10, 1, 1, &[0xFF]),
        ('h', 8, 0, 10, 1, 1, &[0xFF]),
        ('l', 8, 0, 10, 1, 1, &[0xFF]),
        ('o', 8, 0, 10, 1, 1, &[0xFF]),
        ('r', 8, 0, 10, 1, 1, &[0xFF]),
        ('t', 8, 0, 10, 1, 1, &[0xFF]),
        ('u', 8, 0, 10, 1, 1, &[0xFF]),
        ('\u{0301}', 0, 0, 10, 1, 1, &[0xFF]),
        ('…', 12, 0, 10, 1, 1, &[0xFF]),
        ('\u{3099}', 0, 0, 10, 1, 1, &[0xFF]),
        ('か', 10, 0, 10, 1, 1, &[0xFF]),
        ('□', 8, 0, 10, 1, 1, &[0xFF]),
    ];
    glyphs.sort_by_key(|g| g.0 as u32);
    let b = build_synthetic_lf4(&glyphs);
    let f = Lf4Font::from_bytes(&b).unwrap();

    // 1. Negative letter_spacing never pushes wider next glyph to x < 0
    let mut xs = Vec::new();
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        ".W",
        TextLayoutOptions {
            max_width: 100,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            letter_spacing: -6,
            ..Default::default()
        },
        |ev| {
            if let ProviderLayoutEvent::Glyph(g) = ev {
                xs.push(g.x);
            }
        },
    )
    .unwrap();
    assert!(xs.iter().all(|&x| x >= 0), "got xs = {xs:?}");

    // 2. Combining marks stay glued to CJK / narrow bases
    let mut lines_cjk = Vec::new();
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        "か\u{3099}か",
        TextLayoutOptions {
            max_width: 12,
            max_lines: 4,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            wrap: WrapMode::Word,
            ..Default::default()
        },
        |ev| {
            if let ProviderLayoutEvent::Glyph(g) = ev {
                lines_cjk.push((g.line, char::from_u32(g.metrics.unicode).unwrap()));
            }
        },
    )
    .unwrap();
    assert_eq!(lines_cjk[0].0, lines_cjk[1].0);

    let mut lines_narrow = Vec::new();
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        "e\u{0301}",
        TextLayoutOptions {
            max_width: 4,
            max_lines: 4,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle::default(),
        |ev| {
            if let ProviderLayoutEvent::Glyph(g) = ev {
                lines_narrow.push(g.line);
            }
        },
    )
    .unwrap();
    assert_eq!(lines_narrow, vec![0, 0]);

    // 3. Vertical-only overflow falls back to End ellipsis even under Start mode
    let mut vchars = Vec::new();
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        "three\nfour",
        TextLayoutOptions {
            max_width: 44,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            ellipsis_mode: Some(EllipsisMode::Start),
            ..Default::default()
        },
        |ev| {
            if let ProviderLayoutEvent::Glyph(g) = ev {
                vchars.push(char::from_u32(g.metrics.unicode).unwrap());
            }
        },
    )
    .unwrap();
    assert_eq!(vchars.last(), Some(&'…'));

    // 4. Trailing spaces on single-line WrapMode::Word do not trigger false ellipsis
    let mut wchars = Vec::new();
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        "Hello ",
        TextLayoutOptions {
            max_width: 40,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            wrap: WrapMode::Word,
            ellipsis_mode: Some(EllipsisMode::End),
            ..Default::default()
        },
        |ev| {
            if let ProviderLayoutEvent::Glyph(g) = ev {
                wchars.push(char::from_u32(g.metrics.unicode).unwrap());
            }
        },
    )
    .unwrap();
    assert!(!wchars.contains(&'…'));

    // 5. Tall overhanging glyph is not clipped out when vis_y scans band y=-10..-8
    let mut drawn = 0usize;
    let _ = visit_layout_events_provider(
        &f,
        FontId::Body16,
        "A",
        TextLayoutOptions {
            max_width: 64,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            vis_y: Some((-10, -8)),
            ..Default::default()
        },
        |ev| {
            if matches!(ev, ProviderLayoutEvent::Glyph(_)) {
                drawn += 1;
            }
        },
    )
    .unwrap();
    assert_eq!(drawn, 1);
}

#[test]
fn band_culling_keeps_streamed_and_fallback_ink_on_the_primary_baseline() {
    use liuli_text::cache::StreamingFont;
    use liuli_text::font::{FontProvider, FontSet, HybridFontSet};
    use liuli_text::{
        LayoutEvent, ProviderLayoutEvent, ProviderLayoutStyle, TextLayoutStyle,
        visit_layout_events_provider, visit_layout_events_styled,
    };

    let replacement: SyntheticGlyph = ('□', 8, 0, 10, 1, 1, &[0xFF]);
    let primary_bytes = build_synthetic_lf4(&[replacement]);
    let primary = Lf4Font::from_bytes(&primary_bytes).unwrap();
    let mut fallback_bytes =
        build_synthetic_lf4(&[('A', 8, 0, 90, 1, 170, &[0xFF; 170]), replacement]);
    fallback_bytes[8..10].copy_from_slice(&40i16.to_le_bytes());
    fallback_bytes[10..12].copy_from_slice(&32u16.to_le_bytes());
    let fallback = Lf4Font::from_bytes(&fallback_bytes).unwrap();

    let mut blocks = [0u8; 256];
    let mut glyphs = [0u8; 512];
    let mut scratch = [0u8; 256];
    let stream = StreamingFont::<_, 8, 16, 16, 2>::open(
        fallback_bytes.as_slice(),
        &mut blocks,
        &mut glyphs,
        &mut scratch,
    )
    .unwrap();
    let opts = TextLayoutOptions {
        max_width: 64,
        max_lines: 1,
        ellipsis: false,
        align: TextAlign::Start,
    };
    fn glyph_y<P: FontProvider>(
        provider: &P,
        opts: TextLayoutOptions,
        band: (i32, i32),
    ) -> Option<(i32, bool)>
    where
        P::Error: core::fmt::Debug,
    {
        let mut actual = None;
        visit_layout_events_provider(
            provider,
            FontId::Body16,
            "A",
            opts,
            ProviderLayoutStyle {
                vis_y: Some(band),
                ..Default::default()
            },
            |event| {
                if let ProviderLayoutEvent::Glyph(g) = event {
                    actual = Some((g.y, g.from_fallback));
                }
            },
        )
        .unwrap();
        actual
    }

    // On the primary baseline A covers [-76, 94). These bands are beyond
    // the overhang measured against the fallback face's own 40px ascent.
    let set = FontSet::single(primary).with_fallback(fallback);
    let hybrid = HybridFontSet::from_xip(FontSet::single(primary)).with_stream_fallback(&stream);
    for band in [(-75, -74), (92, 93)] {
        let expected = Some((-76, true));
        assert_eq!(glyph_y(&set, opts, band), expected);
        assert_eq!(glyph_y(&hybrid, opts, band), expected);
        let mut actual = None;
        visit_layout_events_styled(
            &primary,
            "A",
            opts,
            TextLayoutStyle {
                fallback: Some(&fallback),
                vis_y: Some(band),
                ..Default::default()
            },
            |event| {
                if let LayoutEvent::Glyph(g) = event {
                    actual = Some((g.y, g.from_fallback));
                }
            },
        );
        assert_eq!(actual, expected);
    }

    // Direct streaming uses the taller face's own baseline.
    assert_eq!(glyph_y(&stream, opts, (-49, -48)), Some((-50, false)));
}

#[test]
fn band_culling_preserves_the_full_lf4_metric_range() {
    use liuli_text::FontProvider;
    let pixels = vec![0xff; u16::MAX as usize];
    let bytes = build_synthetic_lf4(&[
        ('A', 8, 0, i16::MIN, 1, u16::MAX, &pixels),
        ('□', 8, 0, 10, 1, 1, &[0xff]),
    ]);
    let font = Lf4Font::from_bytes(&bytes).unwrap();
    let ink_bottom = 14 + 32768 + u32::from(u16::MAX);
    assert!(font.line_height() + font.overhang_pad(FontId::Body16) >= ink_bottom);
}

#[test]
fn no_wrap_omits_only_the_line_whose_ellipsis_does_not_fit() {
    use liuli_core::view::WrapMode;
    use liuli_text::{LayoutEvent, TextLayoutStyle, visit_layout_events_styled};

    let bytes = build_synthetic_lf4(&[
        ('I', 3, 0, 10, 1, 1, &[0xff]),
        ('W', 10, 0, 10, 1, 1, &[0xff]),
        ('…', 8, 0, 10, 1, 1, &[0xff]),
        ('□', 8, 0, 10, 1, 1, &[0xff]),
    ]);
    let font = Lf4Font::from_bytes(&bytes).unwrap();
    let opts = TextLayoutOptions {
        max_width: 5,
        max_lines: 0,
        ellipsis: true,
        align: TextAlign::Start,
    };
    for newline in ["\n", "\r\n"] {
        let mut seen = Vec::new();
        let out = visit_layout_events_styled(
            &font,
            &format!("WW{newline}I{newline}WW{newline}"),
            opts,
            TextLayoutStyle {
                wrap: WrapMode::None,
                ..Default::default()
            },
            |ev| {
                if let LayoutEvent::Glyph(g) = ev {
                    seen.push((g.line, g.glyph.metrics.unicode));
                }
            },
        );
        assert_eq!(seen, [(1, u32::from('I'))]);
        assert_eq!(out.lines, 4);
    }
}
