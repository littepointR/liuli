use liuli::prelude::*;
use liuli_settings::{
    PageId, TerminalApp, TerminalModel, TerminalMsg, app_fonts, terminal_keys as k,
};
use liuli_sim::screen::MemoryScreen;

// Use the same application and input dispatch, forcing full construction and paint at
// each presentation boundary. A full render of the incremental commands alone would
// miss a stale command that happened to cause the correct damage.
struct FullTerminal;
struct FullView<'a>(&'a TerminalModel);
impl Scene for FullView<'_> {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        TerminalApp::view(self.0).build(out)
    }
}
impl App for FullTerminal {
    type Model = TerminalModel;
    type Msg = TerminalMsg;
    type ViewState = ();
    fn view(m: &TerminalModel) -> impl Scene {
        FullView(m)
    }
    fn update(m: &mut TerminalModel, event: TerminalMsg, now: InstantMs) -> Change {
        TerminalApp::update(m, event, now)
    }
    fn on_action(m: &TerminalModel, action: UiAction) -> Option<TerminalMsg> {
        TerminalApp::on_action(m, action)
    }
    fn page_id(m: &TerminalModel) -> u8 {
        TerminalApp::page_id(m)
    }
    fn is_tab_key(key: Key) -> bool {
        TerminalApp::is_tab_key(key)
    }
    fn page_restore(m: &TerminalModel, page: u8) -> PageRestore {
        TerminalApp::page_restore(m, page)
    }
    fn on_page_committed(
        m: &mut TerminalModel,
        old: u8,
        focus: Option<Key>,
        scroll: Option<Key>,
        offset: i32,
    ) {
        TerminalApp::on_page_committed(m, old, focus, scroll, offset)
    }
}

#[test]
fn terminal_load_and_sound_follow_real_taps_and_match_a_full_scene_on_both_widths() {
    for width in [240, 320] {
        let bounds = Rect::new(0, 0, width, 320);
        let mut storage = Box::new(Storage::new());
        let mut full_storage = Box::new(Storage::new());
        let mut live = Engine::<TerminalApp>::new_in_place_with_profile(
            &mut storage,
            TerminalModel::default(),
            app_fonts(),
            bounds,
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let mut full = Engine::<FullTerminal>::new_in_place_with_profile(
            &mut full_storage,
            TerminalModel::default(),
            app_fonts(),
            bounds,
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let mut screen = MemoryScreen::new(bounds.w, bounds.h);
        let mut reference = MemoryScreen::new(bounds.w, bounds.h);
        let mut scratch = vec![0u16; width as usize * 8];
        live.present(&mut screen, &mut scratch).unwrap();
        full.present(&mut reference, &mut scratch).unwrap();
        assert_eq!(screen.diff_first_mismatch(&reference), None);
        let initial_load = live.model().load_pct;
        let initial_sound = live.model().settings.sound_enabled;
        let mut now = 0;
        for key in [
            k::DASH_BTN_INC,
            k::TAB_SETTINGS,
            k::SET_TOGGLE_SOUND,
            k::TAB_DIAGNOSTICS,
            k::TAB_DASHBOARD,
        ] {
            let slot = full.active_tree().find_slot_by_key(key).unwrap();
            let rect = full.active_tree().screen_visible_rect(slot);
            assert!(!rect.is_empty(), "{key:?} at width {width}");
            let pos = Point::new(rect.x + (rect.w / 2) as i32, rect.y + (rect.h / 2) as i32);
            for event in [
                RawInput::PointerDown {
                    id: PointerId(7),
                    pos,
                },
                RawInput::PointerUp {
                    id: PointerId(7),
                    pos,
                },
            ] {
                now += 1;
                let t = InstantMs(now);
                assert_eq!(
                    live.try_dispatch(event, t, false).unwrap(),
                    full.try_dispatch(event, t, false).unwrap()
                );
                full.invalidate_screen().unwrap();
                live.present(&mut screen, &mut scratch).unwrap();
                full.present(&mut reference, &mut scratch).unwrap();
                assert_eq!(live.model(), full.model());
                assert_eq!(
                    screen.diff_first_mismatch(&reference),
                    None,
                    "{key:?}, {event:?}, width {width}"
                );
            }
            match key {
                k::DASH_BTN_INC => {
                    assert_eq!(live.model().load_pct, initial_load + 5);
                    assert_eq!(
                        live.active_tree()
                            .node_by_key(k::DASH_LOAD_BAR)
                            .unwrap()
                            .props
                            .value,
                        initial_load + 5
                    );
                }
                k::SET_TOGGLE_SOUND => {
                    assert_ne!(live.model().settings.sound_enabled, initial_sound)
                }
                _ => {}
            }
        }
        assert_eq!(live.model().active_page, PageId::Dashboard);
    }
}
