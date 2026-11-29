#![cfg(all(feature = "desktop", feature = "enhanced"))]
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::{ShowcaseApp, ShowcaseModel, showcase_fonts};
#[test]
fn graphics_drag_reports_path_gradient_and_shadow_visits() {
    for (width, height, trace) in [
        (800, 480, include_str!("fixtures/h743-composition.trace")),
        (
            240,
            536,
            include_str!("fixtures/portrait-composition.trace"),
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
