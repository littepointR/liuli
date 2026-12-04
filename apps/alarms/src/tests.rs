extern crate std;

use super::*;
use core::cell::Cell;
use liuli_sim::{preview::replay_trace, session::AppSession};

std::thread_local! {
    pub(super) static BUILDS: Cell<usize> = const { Cell::new(0) };
    pub(super) static ROWS: Cell<usize> = const { Cell::new(0) };
    pub(super) static LAYOUTS: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn threshold_drag_patches_both_controls_and_preserves_the_recorded_screen() {
    // Captured from the original full-build application at each raw input boundary.
    let mut expected_frames = [
        0x983befe566f8347b,
        0x0dbd52fcf563211f,
        0x0dbd52fcf563211f,
        0xa971c585006e4bf9,
        0xcbd9652de17871c5,
        0xd1e56580efce5c08,
        0x589bc53a1af253e3,
        0x589bc53a1af253e3,
        0x0673edf61a9d1d4b,
        0x0673edf61a9d1d4b,
        0x767f8fd5b22f94ec,
        0x338524586e087049,
        0x338524586e087049,
        0xefc191fa2aa73ea5,
        0x34d753c95c00f5df,
        0x0dbd52fcf563211f,
    ];
    if liuli::core::capacity::MAX_ANIMATIONS == 0 {
        // The confirmation button immediately enters its pressed style.
        expected_frames[12] = 0x3ec7e1fbae57bdad;
    }
    const TEST_VIEWPORT: u16 = viewport_for(536);
    let font = Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).unwrap();
    let mut storage = Storage::ZERO;
    let mut app = AppSession::<AlarmApp<TEST_VIEWPORT>>::new(
        &mut storage,
        Model::new(536),
        FontSet::single(font),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    assert!(ROWS.get() > 0 && ROWS.get() < COUNT as usize);
    assert!(LAYOUTS.get() > 0);
    let mut full_storage = std::boxed::Box::new(Storage::ZERO);
    let mut full = AppSession::<AlarmApp<TEST_VIEWPORT>>::new(
        &mut full_storage,
        Model::new(536),
        FontSet::single(font),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    let trace = include_str!("../replays/touch-workflow.trace");
    assert_eq!(trace.lines().skip(1).count(), expected_frames.len());
    for (line, expected) in trace.lines().skip(1).zip(expected_frames) {
        let calls = (BUILDS.get(), ROWS.get(), LAYOUTS.get());
        let frame = std::format!("liuli-trace 1\n{line}\n");
        replay_trace(&mut app, &frame).unwrap();
        let actual = app
            .screen()
            .words()
            .iter()
            .fold(0xcbf29ce484222325u64, |h, p| {
                (h ^ u64::from(*p)).wrapping_mul(0x100000001b3)
            });
        assert_eq!(actual, expected, "{line}");
        let delta = (
            BUILDS.get() - calls.0,
            ROWS.get() - calls.1,
            LAYOUTS.get() - calls.2,
        );
        let (time, input) = line.split_once(' ').unwrap();
        // An unrestricted mutable borrow requires the next model change to rebuild.
        full.engine_mut().try_with_model(|_| ()).unwrap();
        let full_builds = BUILDS.get();
        replay_trace(&mut full, &frame).unwrap();
        assert!(app.screen().words() == full.screen().words(), "{line}");
        std::println!(
            "alarm-frame,{},{time},{input},{:?},{},{},{},{},{actual:016x},{expected:016x}",
            liuli::core::capacity::MAX_ANIMATIONS,
            app.engine().model().routes.current(),
            app.engine().model().draft,
            delta.0,
            delta.1,
            delta.2
        );
        if line.starts_with("336 ") {
            assert_eq!(app.engine().model().draft, 75);
            let tree = app.engine().active_tree();
            for key in [METER, Key(5)] {
                assert_eq!(tree.node_by_key(key).unwrap().props.value, 75);
            }
            assert_eq!(delta, (0, 0, 0));
            assert!(BUILDS.get() > full_builds);
        }
    }

    app.message(InstantMs(600), Msg::Open(COUNT - 1), true)
        .unwrap();
    app.message(InstantMs(620), Msg::Edit, true).unwrap();
    replay_trace(&mut app, "liuli-trace 1\n640 kind=down&v=1&x=120&y=60\n").unwrap();
    let builds = BUILDS.get();
    replay_trace(&mut app, "liuli-trace 1\n656 kind=move&v=1&x=0&y=60\n").unwrap();
    assert_eq!(app.engine().model().draft, 0);
    assert!(
        BUILDS.get() > builds,
        "zero removes the meter's fill command"
    );
    let tree = app.engine().active_tree();
    assert_eq!(tree.node_by_key(METER).unwrap().props.value, 0);
    assert_eq!(tree.node_by_key(Key(5)).unwrap().props.value, 0);

    #[cfg(feature = "scene-planner")]
    {
        let model = Model::new(536);
        let theme = &Theme::DARK;
        let read = |s| Fields::read(&model, s);
        let children = controls::<TEST_VIEWPORT>(&model, theme, OutputValues::new(&read));
        let declared = scene(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(theme.background),
            children,
        )
        .static_full_demand()
        .unwrap();
        let actual =
            liuli::scene::capacity_full_for::<AlarmApp<TEST_VIEWPORT>>(&model, Size::new(240, 536))
                .unwrap();
        assert_eq!(
            (
                declared.tree.nodes,
                declared.tree.depth,
                declared.tree.text_slots
            ),
            (32, 5, 26)
        );
        assert_eq!(actual.tree, declared.tree);
        for plan in [declared, actual] {
            assert_eq!(plan.aux.property_bindings, 2);
            assert_eq!(plan.aux.output_sources, Fields::Draft.source().mask());
            assert_eq!(plan.aux.output_kinds, 1 << NodeKind::Slider as u8);
            assert_eq!(plan.aux.output_behavior_kinds, 1 << NodeKind::Custom as u8);
        }
    }
}
