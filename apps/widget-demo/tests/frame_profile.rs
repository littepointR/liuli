#![cfg(all(feature = "desktop", feature = "enhanced"))]
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::{ShowcaseApp, ShowcaseModel, showcase_fonts};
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
