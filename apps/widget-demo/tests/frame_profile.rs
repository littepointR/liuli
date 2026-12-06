#![cfg(all(feature = "desktop", feature = "enhanced"))]
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::{
    DemoTheme, DisplayProfile, ModalKind, ShowcaseApp, ShowcaseModel, ShowcaseTab, showcase_fonts,
};

#[test]
fn sheet_motion_keeps_stationary_themed_cards_out_of_drag_damage() {
    for theme in DemoTheme::ALL {
        for dark in [false, true] {
            check_sheet_motion(theme, DisplayProfile::FullColor, dark);
        }
    }
    check_sheet_motion(DemoTheme::Liuli, DisplayProfile::Mono1BitLight, false);
    check_sheet_motion(DemoTheme::Liuli, DisplayProfile::Mono1BitDark, true);
}

fn check_sheet_motion(theme: DemoTheme, profile: DisplayProfile, dark: bool) {
    use liuli::core::profile::RasterStage;

    let size = Size::new(800, 480);
    let mut model = ShowcaseModel::for_size(size);
    model.tab = ShowcaseTab::Themes;
    model.theme_style = theme;
    model.dark = dark;
    model.display_profile = profile;
    let verify_animation = theme == DemoTheme::Ios;
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        model,
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        verify_animation,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(1024 * 1024).unwrap();
    let mut now = InstantMs(1000);
    app.tap_key(&mut now, Key(280), verify_animation).unwrap();
    assert_eq!(app.engine().model().active_modal(), ModalKind::BottomSheet);
    let card = app.engine().active_tree().node_by_key(Key(260)).unwrap();
    let card_pixels = card.visible_rect.area64();
    let radius = u64::from(card.props.radius);
    if matches!(theme, DemoTheme::Ios | DemoTheme::Md2) {
        assert!(app.engine().active_commands().as_slice().iter().any(|cmd| matches!(
            cmd, liuli::core::paint::PaintCmd::MaskGroup { rect, .. } if *rect == card.layout_rect
        )));
    }
    let mut local_drag = false;
    let mut step = |app: &mut AppSession<'_, '_, ShowcaseApp>, input| {
        now.0 += 16;
        let verify = verify_animation
            || matches!(
                input,
                Some(RawInput::PointerDown { .. } | RawInput::PointerUp { .. })
            );
        app.step(now, input, verify).unwrap();
        let p = app.last_profile();
        if p.now_ms == now.0 {
            let visits = p.stage_pixel_visits[RasterStage::Composite as usize];
            if theme == DemoTheme::Ios {
                assert!(
                    visits <= 4 * radius * radius,
                    "{visits} masked pixels for a card with radius {radius}"
                );
            } else if theme == DemoTheme::Md2 {
                assert!(
                    visits < card_pixels / 2,
                    "nested path masks composited {visits} pixels"
                );
            }
            if matches!(input, Some(RawInput::PointerMove { .. })) {
                assert!(
                    u64::from(p.dirty_pixels) < card_pixels,
                    "{theme:?} {profile:?} dark={dark}: {} dirty pixels",
                    p.dirty_pixels
                );
                local_drag |= p.dirty_pixels > 0;
            }
        }
    };
    for _ in 0..24 {
        step(&mut app, None);
    }
    let start = app.visible_center(Key(942)).unwrap();
    let id = PointerId(1);
    step(&mut app, Some(RawInput::PointerDown { id, pos: start }));
    let end = Point::new(start.x, start.y - 78);
    for dy in (6..=78).step_by(6) {
        step(
            &mut app,
            Some(RawInput::PointerMove {
                id,
                pos: Point::new(start.x, start.y - dy),
            }),
        );
    }
    step(&mut app, Some(RawInput::PointerUp { id, pos: end }));
    assert!(
        local_drag,
        "dragging should not invalidate the whole stationary card"
    );
    assert!(app.engine().model().bottom_sheet.current_height() > 200);
}

#[test]
fn graphics_drag_reports_path_gradient_and_shadow_visits() {
    for (width, height, trace) in [
        (
            800,
            480,
            include_str!("../replays/landscape-composition.trace"),
        ),
        (
            240,
            536,
            include_str!("../replays/portrait-composition.trace"),
        ),
    ] {
        let size = Size::new(width, height);
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        app.engine_mut().set_layer_budget(1024 * 1024).unwrap();
        let mut visits = [0u64; liuli::core::profile::RasterStage::COUNT];
        for s in trace.lines().skip(1) {
            liuli_sim::preview::replay_trace(&mut app, &format!("liuli-trace 1\n{s}")).unwrap();
            if s.contains("move") {
                for (sum, n) in visits.iter_mut().zip(app.last_profile().stage_pixel_visits) {
                    *sum += n;
                }
                println!(
                    "FRAME {width} {} {:?}",
                    s.split_whitespace().next().unwrap(),
                    app.last_profile().stage_us
                );
            }
        }
        use liuli::core::profile::RasterStage::*;
        for stage in [Path, Gradient, Shadow] {
            assert!(
                visits[stage as usize] > 0,
                "{width}x{height}: missing {stage:?}"
            );
        }
    }
}

#[cfg(feature = "layer-pool")]
#[test]
fn bounded_layer_backends_match_the_reference_at_every_touch() {
    use liuli::core::layer_memory::{BlockLayout, LayerMemory};
    for (size, trace) in [
        (
            Size::new(240, 536),
            include_str!("../replays/portrait-composition.trace"),
        ),
        (
            Size::new(800, 480),
            include_str!("../replays/landscape-composition.trace"),
        ),
    ] {
        for memory in [
            LayerMemory::contiguous(2 * 1024 * 1024),
            LayerMemory::blocks(BlockLayout {
                block_bytes: 512,
                rgb_blocks: 3072,
                alpha_blocks: 1024,
            })
            .unwrap(),
        ] {
            let mut storage = Storage::new();
            storage.configure_layer_memory(memory.clone()).unwrap();
            let mut app = AppSession::<ShowcaseApp>::new(
                &mut storage,
                ShowcaseModel::for_size(size),
                showcase_fonts().unwrap(),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            app.engine_mut().set_layer_budget(1024 * 1024).unwrap();
            for row in trace.lines().skip(1) {
                liuli_sim::preview::replay_trace(&mut app, &format!("liuli-trace 1\n{row}"))
                    .unwrap();
            }
            assert!(memory.stats().peak_occupied_bytes > 0);
            assert_eq!(app.last_profile().layer_memory.unwrap(), memory.stats());
            assert!(app.last_profile().to_json().contains("\"layer_memory\""));
            assert!(memory.stats().occupied_bytes <= memory.stats().budget_bytes);
            drop(app);
            drop(storage);
            assert_eq!(memory.stats().occupied_bytes, 0);
        }
    }
}

#[cfg(feature = "layer-pool")]
#[test]
fn portrait_replay_opens_a_translucent_dialog_after_dragging_the_graphic() {
    use liuli::core::layer_memory::{BlockLayout, LayerMemory};
    use liuli_widget_demo::showcase::ModalKind;
    let size = Size::new(240, 536);
    let mut storage = Storage::new();
    let memory =
        LayerMemory::blocks(BlockLayout::from_byte_budgets(4096, 768 * 1024, 256 * 1024).unwrap())
            .unwrap();
    storage.configure_layer_memory(memory).unwrap();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    liuli_sim::preview::replay_trace(
        &mut app,
        include_str!("../replays/portrait-layer-blend.trace"),
    )
    .unwrap();
    assert_eq!(app.engine().model().active_modal(), ModalKind::Confirm);
    assert!(
        app.engine()
            .active_commands()
            .as_slice()
            .iter()
            .any(|c| matches!(
                c,
                liuli::core::paint::PaintCmd::Overlay { alpha: 1..=14, .. }
            ))
    );
}
