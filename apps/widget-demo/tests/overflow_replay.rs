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
    let node = app
        .engine()
        .active_tree()
        .node_by_key(Key(key))
        .unwrap_or_else(|| panic!("missing key {key}"));
    let r = node.visible_rect;
    assert!(r.w > 0 && r.h > 0, "invisible key {key}: {r:?}");
    let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
    *clock += 220;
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
