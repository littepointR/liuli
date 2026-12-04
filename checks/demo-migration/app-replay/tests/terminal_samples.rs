use liuli::prelude::*;
use liuli_settings::{SAMPLE_INTERVAL_MS, TerminalApp, TerminalModel, TerminalMsg, app_fonts};
use liuli_sim::screen::MemoryScreen;

#[test]
fn terminal_timer_matches_a_fresh_dashboard_through_ring_wrap_and_pause() {
    let rect = Rect::new(0, 0, 320, 240);
    let mut model = TerminalModel::default();
    let mut storage = Box::new(Storage::new());
    let mut live = Engine::<TerminalApp>::new_in_place_with_profile(
        &mut storage,
        model.clone(),
        app_fonts(),
        rect,
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();
    let mut screen = MemoryScreen::new(rect.w, rect.h);
    let mut scratch = vec![0; rect.w as usize * 8];
    live.present(&mut screen, &mut scratch).unwrap();
    let mut retained_samples = 0;
    println!("tick,sequence,history_len,retained_tree,commands_equal,pixels_equal");
    for tick in 1..=42 {
        let now = InstantMs(tick * SAMPLE_INTERVAL_MS);
        let previous = live.active_tree() as *const _;
        if tick == 36 || tick == 39 {
            live.try_message(TerminalMsg::ToggleMonitoring, now, false)
                .unwrap();
            TerminalApp::update(&mut model, TerminalMsg::ToggleMonitoring, now);
        }
        let sampled = model.sample_tick(now);
        live.try_advance(now, false).unwrap();
        assert_eq!(live.model(), &model);
        live.present(&mut screen, &mut scratch).unwrap();

        let mut reference_storage = Box::new(Storage::new());
        let mut full = Engine::<TerminalApp>::new_in_place_with_profile(
            &mut reference_storage,
            model.clone(),
            app_fonts(),
            rect,
            now,
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let mut reference = MemoryScreen::new(rect.w, rect.h);
        full.present(&mut reference, &mut scratch).unwrap();
        assert_eq!(
            live.active_commands().as_slice(),
            full.active_commands().as_slice(),
            "tick {tick}"
        );
        assert_eq!(screen.diff_first_mismatch(&reference), None, "tick {tick}");
        let retained = std::ptr::eq(previous, live.active_tree());
        retained_samples += usize::from(sampled && retained);
        println!(
            "{tick},{},{},{retained},true,true",
            model.sample_seq,
            model.temp_history.len()
        );
    }
    assert_eq!(model.temp_history.len(), 32);
    assert_eq!(model.sample_seq, 38);
    assert!(retained_samples > 0);
}
