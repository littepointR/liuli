#![cfg(feature = "desktop")]

use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::{
    SHOWCASE_BODY_LF4, SHOWCASE_SMALL_LF4, ShowcaseApp, ShowcaseModel, ShowcaseTab, ViewSub,
    showcase_fonts,
};

fn scroll_strip_until_visible(
    app: &mut AppSession<'_, '_, ShowcaseApp>,
    clock: &mut u64,
    strip_sample_key: u32,
    target_key: u32,
) {
    for _ in 0..4 {
        let vr = app
            .engine()
            .active_tree()
            .node_by_key(Key(target_key))
            .unwrap_or_else(|| panic!("missing key {target_key}"))
            .visible_rect;
        if vr.w > 0 && vr.h > 0 {
            return;
        }
        let sample = app
            .engine()
            .active_tree()
            .node_by_key(Key(strip_sample_key))
            .unwrap_or_else(|| panic!("missing sample key {strip_sample_key}"))
            .layout_rect;
        let y = sample.y + (sample.h / 2) as i32;
        *clock += 16;
        app.step(
            InstantMs(*clock),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(210, y),
            }),
            true,
        )
        .unwrap();
        for x in [160, 100, 40] {
            *clock += 16;
            app.step(
                InstantMs(*clock),
                Some(RawInput::PointerMove {
                    id: PointerId(1),
                    pos: Point::new(x, y),
                }),
                true,
            )
            .unwrap();
        }
        *clock += 16;
        app.step(
            InstantMs(*clock),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(40, y),
            }),
            true,
        )
        .unwrap();
        *clock += 120;
        app.step(InstantMs(*clock), None, true).unwrap();
    }
}

fn tap_key(
    app: &mut AppSession<'_, '_, ShowcaseApp>,
    clock: &mut u64,
    strip_sample_key: Option<u32>,
    key: u32,
) {
    if let Some(sample) = strip_sample_key {
        scroll_strip_until_visible(app, clock, sample, key);
    }
    let mut now = InstantMs(*clock);
    app.tap_key(&mut now, Key(key), true).unwrap();
    *clock = now.0 + 220;
    app.step(InstantMs(*clock), None, true).unwrap();
}

#[test]
fn narrow_portrait_and_locale_switch_overflow_replay() {
    let body = Lf4Font::from_bytes(SHOWCASE_BODY_LF4).unwrap();
    let small = Lf4Font::from_bytes(SHOWCASE_SMALL_LF4).unwrap();
    assert!(body.lookup_exact('…').is_some() || small.lookup_exact('…').is_some());

    let mut storage = Box::new(Storage::new());
    let mut clock = 0u64;
    let size = Size::new(240, 536);
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(clock),
        true,
    )
    .unwrap();
    assert!(app.engine().model().is_zh());
    assert_eq!(app.engine().model().tab, ShowcaseTab::Overview);

    // 1. On Overview tab (charts & rich_text): scroll down and verify rendered text stays clipped inside 240px width.
    for _ in 0..3 {
        clock += 16;
        app.step(
            InstantMs(clock),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(120, 420),
            }),
            true,
        )
        .unwrap();
        for y in [340, 240, 140] {
            clock += 16;
            app.step(
                InstantMs(clock),
                Some(RawInput::PointerMove {
                    id: PointerId(1),
                    pos: Point::new(120, y),
                }),
                true,
            )
            .unwrap();
        }
        clock += 16;
        app.step(
            InstantMs(clock),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(120, 140),
            }),
            true,
        )
        .unwrap();
        clock += 120;
        app.step(InstantMs(clock), None, true).unwrap();
    }
    let text_count = app
        .engine()
        .active_commands()
        .as_slice()
        .iter()
        .filter(|c| matches!(c, PaintCmd::Text { .. } | PaintCmd::InlineText { .. }))
        .count();
    assert!(
        text_count > 0,
        "expected rendered text commands on Overview tab"
    );

    // Toggle ZH -> EN via top locale button (Key(8)) and verify clipping in EN too.
    tap_key(&mut app, &mut clock, None, 8);
    assert!(!app.engine().model().is_zh());
    for cmd in app.engine().active_commands().as_slice() {
        if let PaintCmd::Text { clip, .. } | PaintCmd::InlineText { clip, .. } = *cmd {
            assert!(
                clip.x >= 0 && clip.right64() <= 240,
                "clipped outside 240px width: {clip:?}"
            );
        }
    }

    // 2. Navigate to Views -> TableFlex via raw pointer taps and toggle back EN -> ZH.
    tap_key(&mut app, &mut clock, Some(11), 14); // Views main tab
    assert_eq!(app.engine().model().tab, ShowcaseTab::Views);
    tap_key(&mut app, &mut clock, Some(401), 404); // TableFlex sub-tab
    assert_eq!(app.engine().model().view_sub, ViewSub::TableFlex);

    // Every data_table cell in narrow 240x536 enforces max_lines = 1 cleanly.
    let cell = app
        .engine()
        .active_tree()
        .node_by_key(Key(560 + 101))
        .expect("data table cell");
    assert_eq!(cell.props.max_lines, 1);

    tap_key(&mut app, &mut clock, None, 8); // Locale toggle back to ZH
    assert!(app.engine().model().is_zh());
    for cmd in app.engine().active_commands().as_slice() {
        if let PaintCmd::Text { clip, .. } | PaintCmd::InlineText { clip, .. } = *cmd {
            assert!(
                clip.x >= 0 && clip.right64() <= 240,
                "clipped outside 240px width: {clip:?}"
            );
        }
    }
}

#[test]
fn overview_chart_legend_and_axis_labels_keep_all_glyph_pixels_in_both_locales() {
    use liuli::text::{TextLayoutOptions, a4_pixel, blend_rgb565_a4_u16, visit_layout_glyphs};

    let size = Size::new(800, 480);
    let mut storage = Box::new(Storage::new());
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let face = Lf4Font::from_bytes(SHOWCASE_SMALL_LF4).unwrap();
    let mut clock = 0;
    for legend in [["负载", "温度"], ["Load", "Temp"]] {
        if legend[0] == "Load" {
            tap_key(&mut app, &mut clock, None, 8);
        }
        let chart = app.engine().active_tree().node_by_key(Key(120)).unwrap();
        let bg = rgb565_to_u16(chart.props.bg().unwrap());
        for label in [legend[0], legend[1], "100", "0", "1", "4", "8"] {
            let (origin, clip, width, align, fg) = app
                .engine()
                .active_commands()
                .as_slice()
                .iter()
                .find_map(|cmd| match *cmd {
                    PaintCmd::InlineText {
                        pos,
                        clip,
                        wrap_width,
                        color,
                        packed_style,
                        bytes,
                        len,
                        ..
                    } if chart.visible_rect.contains_point(pos)
                        && &bytes[..usize::from(len)] == label.as_bytes() =>
                    {
                        Some((
                            pos,
                            clip,
                            u32::from(wrap_width),
                            PaintCmd::unpack_inline_style(packed_style).0,
                            rgb565_to_u16(color),
                        ))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing chart label {label}"));
            let opts = TextLayoutOptions {
                max_width: width,
                max_lines: 1,
                ellipsis: false,
                align,
            };
            visit_layout_glyphs(&face, label, opts, |g| {
                let m = g.glyph.metrics;
                for gy in 0..m.height {
                    for gx in 0..m.width {
                        let alpha = a4_pixel(g.glyph.data, m.width, gx, gy);
                        if alpha == 0 {
                            continue;
                        }
                        let p = Point::new(
                            origin.x + g.x + i32::from(gx),
                            origin.y + g.y + i32::from(gy),
                        );
                        assert!(clip.contains_point(p), "{label} clipped at {p:?}");
                        assert_eq!(
                            app.screen().pixel(p.x as u32, p.y as u32),
                            blend_rgb565_a4_u16(fg, bg, alpha),
                            "{label} at {p:?}"
                        );
                    }
                }
            });
        }
    }
}
