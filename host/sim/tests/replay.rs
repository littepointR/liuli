#![cfg(feature = "replay-reference")]

#[test]
fn reference_builds_the_property_scene_for_every_record() {
    use liuli::prelude::*;
    use liuli_sim::{
        session::AppSession,
        trace::{Trace, compare_rebuilt_trace},
    };
    use std::cell::Cell;
    thread_local! { static BUILDS: [Cell<usize>; 2] = const { [Cell::new(0), Cell::new(0)] }; }
    struct Counter;
    impl App for Counter {
        type Model = usize;
        type Msg = ();
        type ViewState = usize;
        fn update(_: &mut usize, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &usize, _: UiAction) -> Option<()> {
            None
        }
        fn view(id: &usize) -> impl Scene<usize> {
            property_scene(
                *id,
                |id, out| {
                    BUILDS.with(|b| b[*id].set(b[*id].get() + 1));
                    out.root(Key(1), Props::new(), |ui| ui.label(Key(2), Props::new()))
                },
                |p| p.text(Key(2), format_args!("value")),
            )
        }
    }
    let mut live_storage = Box::new(Storage::new());
    let mut ref_storage = Box::new(Storage::new());
    let size = Size::new(80, 32);
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let mut live =
        AppSession::<Counter, _>::new(&mut live_storage, 0, font, size, InstantMs(0), false)
            .unwrap();
    let mut reference =
        AppSession::<Counter, _>::new(&mut ref_storage, 1, font, size, InstantMs(0), false)
            .unwrap();
    let before = BUILDS.with(|b| [b[0].get(), b[1].get()]);
    let mut trace = Trace::new();
    trace.record_tick(InstantMs(10));
    trace.record_tick(InstantMs(20));
    compare_rebuilt_trace(&mut live, &mut reference, trace.as_str()).unwrap();
    BUILDS.with(|b| assert_eq!([b[0].get(), b[1].get()], [before[0], before[1] + 2]));
}
