use liuli::core::layout::TextMeasurer;
use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli::text::{
    ProviderLayoutStyle, TextLayoutOptions, is_cjk_break_after, no_line_end, no_line_start,
    visit_layout_glyphs_provider,
};
use liuli_sim::session::AppSession;
use liuli_widgets::{
    RichText, RichTextOptions, TextSpan, Theme, measure_rich_text, paint_rich_text_with,
};

fn build_lf4(ascent: i16, descent: u16, chars: &[(char, u16)]) -> Vec<u8> {
    let mut entries: Vec<(char, u16)> = chars.to_vec();
    if !entries.iter().any(|(c, _)| *c == '□') {
        entries.push(('□', 16));
    }
    entries.sort_by_key(|(c, _)| *c as u32);
    let count = entries.len() as u16;
    let fallback_idx = entries.iter().position(|(c, _)| *c == '□').unwrap() as u16;
    let table_offset = 24u32;
    let bitmap_offset = 24u32 + u32::from(count) * 20;

    let mut table = Vec::new();
    let mut bitmaps = Vec::new();
    for &(ch, adv) in &entries {
        let off = bitmaps.len() as u32;
        bitmaps.push(0xFF);
        table.extend_from_slice(&(ch as u32).to_le_bytes());
        table.extend_from_slice(&adv.to_le_bytes());
        table.extend_from_slice(&0i16.to_le_bytes());
        table.extend_from_slice(&ascent.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&0u16.to_le_bytes());
        table.extend_from_slice(&off.to_le_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"LLF4");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&ascent.to_le_bytes());
    out.extend_from_slice(&descent.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&fallback_idx.to_le_bytes());
    out.extend_from_slice(&table_offset.to_le_bytes());
    out.extend_from_slice(&bitmap_offset.to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    out
}

fn core_text_lines(fonts: &FontSet<'_>, text: &str, max_width: u32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    visit_layout_glyphs_provider(
        fonts,
        FontId::Body16,
        text,
        TextLayoutOptions {
            max_width,
            max_lines: 0,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            wrap: WrapMode::Word,
            ..ProviderLayoutStyle::default()
        },
        |pg| {
            let idx = usize::from(pg.line);
            while lines.len() <= idx {
                lines.push(String::new());
            }
            if let Some(ch) = char::from_u32(pg.metrics.unicode) {
                lines[idx].push(ch);
            }
        },
        |_| {},
    )
    .unwrap();
    lines
}

struct RichPaintApp;

struct RichPaintModel {
    font: FontId,
    height: u16,
    spans: &'static [TextSpan<'static>],
    opts: RichTextOptions,
}

impl App for RichPaintApp {
    type Model = RichPaintModel;
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let theme = Theme::LIGHT.with_font(m.font);
        let h = m.height;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(theme.background),
            move |ui| {
                RichText::new(Length::Fill(1))
                    .height(h)
                    .show(ui, Key(2), theme)
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(2) {
            paint_rich_text_with(m.spans, m.opts, props, canvas)?;
        }
        Ok(())
    }
}

#[test]
fn rich_text_kinsoku_break_after_matches_crates_text() {
    assert!(is_cjk_break_after('。'));
    assert!(is_cjk_break_after('，'));
    assert!(no_line_start('。'));
    assert!(no_line_end('（'));

    let glyph_bytes: &'static [u8] = Box::leak(
        build_lf4(
            13,
            3,
            &[
                (' ', 8),
                ('a', 8),
                ('b', 8),
                ('c', 8),
                ('E', 8),
                ('n', 8),
                ('g', 8),
                ('中', 16),
                ('文', 16),
                ('你', 16),
                ('好', 16),
                ('世', 16),
                ('界', 16),
                ('测', 16),
                ('试', 16),
                ('，', 16),
                ('。', 16),
                ('（', 16),
                ('）', 16),
            ],
        )
        .into_boxed_slice(),
    );

    let cases: &[(&'static str, u32)] = &[
        // Break cleanly after full-width comma before ASCII word ("中文，" = 48px, "Eng" = 24px).
        ("中文，Eng", 64),
        // Break after CJK period; '。' must not start line 1.
        ("你好。世界", 64),
        // Never break directly after opening CJK parenthesis '（'.
        ("（中文）测试", 48),
        // Break before CJK following ASCII when ASCII fits and CJK overflows.
        ("abc中文", 36),
    ];

    for &(sample, width) in cases {
        let fonts = FontSet::single(Lf4Font::from_bytes(glyph_bytes).unwrap());
        let expected = core_text_lines(&fonts, sample, width);
        assert!(expected.len() >= 2, "expected wrap for {sample:?}");

        let spans: &'static [TextSpan<'static>] = Box::leak(Box::new([TextSpan::new(sample)]));
        let opts = RichTextOptions::DEFAULT.with_line_gap(0);
        let rich_size = measure_rich_text(Some(&fonts), spans, FontId::Body16, width, opts);
        let expected_h = expected.len() as u32 * TextMeasurer::line_height(&fonts, FontId::Body16);
        assert_eq!(
            rich_size.height, expected_h,
            "rich_text line count for {sample:?} at width {width} must match crates/text ({expected:?})"
        );

        let mut storage = Box::new(Storage::new());
        let mut app = AppSession::<RichPaintApp>::new(
            &mut storage,
            RichPaintModel {
                font: FontId::Body16,
                height: rich_size.height as u16,
                spans,
                opts,
            },
            fonts,
            Size::new(width, 160),
            InstantMs(0),
            true,
        )
        .unwrap();
        app.step(InstantMs(16), None, true).unwrap();
        let mut painted: Vec<(i32, String)> = Vec::new();
        for cmd in app.engine().active_commands().as_slice() {
            if let PaintCmd::InlineText {
                pos, bytes, len, ..
            } = cmd
            {
                let s = core::str::from_utf8(&bytes[..usize::from(*len)])
                    .unwrap()
                    .to_owned();
                painted.push((pos.y, s));
            }
        }
        assert_eq!(
            painted.len(),
            expected.len(),
            "painted line count for {sample:?}: got {painted:?}, expected {expected:?}"
        );
        for ((_, got), exp) in painted.iter().zip(expected.iter()) {
            assert_eq!(
                got, exp,
                "painted line must match crates/text for {sample:?}"
            );
            if let Some(first) = got.chars().next() {
                assert!(
                    !no_line_start(first),
                    "line {got:?} starts with kinsoku char"
                );
            }
            if let Some(last) = got.chars().last() {
                assert!(!no_line_end(last), "line {got:?} ends with kinsoku char");
            }
        }
    }
}

#[test]
fn rich_text_respects_explicit_height_and_measures_content_with_widget_behaviors() {
    let small_bytes: &'static [u8] = Box::leak(build_lf4(10, 2, &[('S', 6)]).into_boxed_slice());
    let body_bytes: &'static [u8] = Box::leak(build_lf4(13, 3, &[('S', 8)]).into_boxed_slice());
    let display_bytes: &'static [u8] = Box::leak(build_lf4(22, 6, &[('S', 14)]).into_boxed_slice());

    const SPANS: &[TextSpan<'static>] = &[TextSpan::new("Sample")];
    let spans: &'static [TextSpan<'static>] = SPANS;
    let measure_for_font = |font: FontId, height: u16| -> (u32, u32) {
        let fonts = FontSet::single(Lf4Font::from_bytes(body_bytes).unwrap())
            .with_slot(FontId::Small12, Lf4Font::from_bytes(small_bytes).unwrap())
            .with_slot(
                FontId::Display28,
                Lf4Font::from_bytes(display_bytes).unwrap(),
            );
        let expected_lh = TextMeasurer::line_height(&fonts, font);
        let mut storage = Box::new(Storage::new());
        let mut app = AppSession::<RichPaintApp>::new(
            &mut storage,
            RichPaintModel {
                font,
                height,
                spans,
                opts: RichTextOptions::DEFAULT,
            },
            fonts,
            Size::new(200, 120),
            InstantMs(0),
            true,
        )
        .unwrap();
        app.step(InstantMs(16), None, true).unwrap();
        let h = app
            .engine()
            .active_tree()
            .node_by_key(Key(2))
            .expect("rich_text node")
            .layout_rect
            .h;
        (h, expected_lh)
    };

    assert_eq!(measure_for_font(FontId::Small12, 36).0, 36);
    #[cfg(feature = "widget-behaviors")]
    {
        let (h_small, lh_small) = measure_for_font(FontId::Small12, 0);
        let (h_display, lh_display) = measure_for_font(FontId::Display28, 0);
        assert_eq!(h_small, lh_small);
        assert_eq!(h_display, lh_display);
        assert!(h_display > h_small);
    }
}
