use liuli::{component::FullDemand, prelude::*, scene::capacity_full};
use liuli_lvgl_widgets::{BIRTHDAY, Message, Model, Page, WidgetsApp, fonts};
use liuli_widgets::ChartCursor;

fn activate(model: &mut Model, key: Key) {
    WidgetsApp::update(
        model,
        Message::Action(UiAction {
            key,
            kind: ActionKind::Activate,
        }),
        InstantMs(0),
    );
}

fn print_plan(storage: &mut Storage) {
    let mut peak = FullDemand::default();
    let mut commands = 0;
    for size in [Size::new(320, 240), Size::new(800, 480)] {
        let screen = Rect::new(0, 0, size.width, size.height);
        // The scene planner enumerates hidden structural alternatives. Separately
        // render the live states whose paint demand depends on actual model data.
        let full =
            capacity_full::<WidgetsApp>(&Model::new(size)).expect("enumerate widgets scenes");
        peak.tree = peak.tree.alternative(full.tree);
        peak.aux = peak.aux.alternative(full.aux);
        for (page, action) in [
            (Page::Profile, None),
            (Page::Profile, Some(BIRTHDAY)),
            (Page::Profile, Some(Key(50))),
            (Page::Profile, Some(Key(54))),
            (Page::Analytics, None),
            (Page::Analytics, Some(Key(13))),
            (Page::Shop, None),
        ] {
            let mut model = Model::new(size);
            model.page = page;
            model.revenue.cursor = ChartCursor {
                sample_index: Some(3),
            };
            if let Some(key) = action {
                activate(&mut model, key);
            }
            let mut engine = Engine::<WidgetsApp>::new_in_place_with_fonts(
                storage,
                model,
                fonts(),
                screen,
                InstantMs(0),
            )
            .unwrap();
            for ms in [0, 100, 500, 1500] {
                engine.try_advance(InstantMs(ms), false).unwrap();
                commands = commands.max(engine.active_commands().count);
            }
        }
    }
    let d = peak.tree;
    println!("liuli-capacity-v1 {} {} {}", d.nodes, d.depth, d.text_slots);
    if std::env::var_os("LIULI_PRINT_AUX_CAPACITY").is_some() {
        let a = peak.aux;
        println!(
            "liuli-aux-v1 MAX_COMMANDS={} MAX_TEXT_BYTES={} MAX_PART_STYLES={} MAX_LAYOUT_EXTRAS={} MAX_EFFECTS={} MAX_MODALS={} USED_NODE_KINDS={}",
            (commands + 32).next_multiple_of(16),
            (a.text_bytes + 128).max(256),
            a.part_styles + 4,
            a.layout_extras + 4,
            a.effects + 2,
            a.overlays,
            a.node_kinds_mask
        );
    }
}

fn main() {
    // The planner provisions a larger arena than a Windows main thread's stack.
    thread_local! {static STORAGE: std::cell::RefCell<Storage> = const {std::cell::RefCell::new(Storage::ZERO)};}
    STORAGE.with_borrow_mut(print_plan);
}
