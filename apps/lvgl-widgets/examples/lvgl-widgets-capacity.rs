use liuli::{component::FullDemand, prelude::*, scene::capacity_full_with_fonts};
use liuli_lvgl_widgets::{BIRTHDAY, Message, Model, Page, Presentation, WidgetsApp, fonts};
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

/// Measure live custom paint storage independently of structural scene alternatives.
fn sample<F: FontProvider + liuli::core::layout::TextMeasurer>(
    storage: &mut Storage,
    model: Model,
    screen: Rect,
    fonts: F,
    peak: &mut FullDemand,
    commands: &mut usize,
) {
    let mut engine = Engine::<WidgetsApp, F>::new_in_place_with_provider(
        storage,
        model,
        fonts,
        screen,
        InstantMs(0),
    )
    .unwrap();
    for ms in [0, 100, 500, 1500] {
        engine.try_advance(InstantMs(ms), false).unwrap();
        let list = engine.active_commands();
        *commands = (*commands).max(list.count);
        let run_bytes: usize = list.cmds[..list.count]
            .iter()
            .filter_map(|cmd| match cmd {
                liuli::core::paint::PaintCmd::TextRun { len, .. } => Some(usize::from(*len)),
                _ => None,
            })
            .sum();
        peak.aux.text_bytes = peak.aux.text_bytes.max(run_bytes);
    }
}

fn print_plan(storage: &mut Storage) {
    let mut peak = FullDemand::default();
    let mut commands = 0;
    let presentations = [Presentation::default()];
    #[cfg(feature = "international")]
    let presentations = presentations.into_iter().chain(
        [
            liuli_lvgl_widgets::Locale::LongEnglish,
            liuli_lvgl_widgets::Locale::Chinese,
            liuli_lvgl_widgets::Locale::Arabic,
        ]
        .map(|locale| Presentation {
            locale,
            dark: true,
            large_text: true,
        }),
    );
    let base_fonts = fonts();
    for options in presentations {
        let metrics: &dyn liuli::core::layout::TextMeasurer = &base_fonts;
        #[cfg(feature = "international")]
        let shaped = options.uses_shaping().then(|| options.shaped_fonts());
        #[cfg(feature = "international")]
        let metrics = shaped
            .as_ref()
            .map_or(metrics, |f| f as &dyn liuli::core::layout::TextMeasurer);
        for size in [
            Size::new(320, 240),
            Size::new(240, 536),
            Size::new(800, 480),
            Size::new(480, 480),
            Size::new(1024, 600),
        ] {
            let screen = Rect::new(0, 0, size.width, size.height);
            let full = capacity_full_with_fonts::<WidgetsApp>(
                &Model::with_presentation(size, options),
                size,
                metrics,
            )
            .expect("enumerate widgets scenes");
            peak.tree = peak.tree.alternative(full.tree);
            peak.aux = peak.aux.alternative(full.aux);
            for (page, action) in [
                (Page::Profile, None),
                (Page::Profile, Some(BIRTHDAY)),
                (Page::Profile, Some(Key(1200))),
                (Page::Profile, Some(Key(50))),
                (Page::Profile, Some(Key(54))),
                (Page::Analytics, None),
                (Page::Analytics, Some(Key(13))),
                (Page::Shop, None),
            ] {
                let mut model = Model::with_presentation(size, options);
                model.page = page;
                model.revenue.cursor = ChartCursor {
                    sample_index: Some(3),
                };
                if let Some(key) = action {
                    if key == Key(1200) {
                        activate(&mut model, BIRTHDAY);
                    }
                    activate(&mut model, key);
                }
                #[cfg(feature = "international")]
                if options.uses_shaping() {
                    sample(
                        storage,
                        model,
                        screen,
                        options.shaped_fonts(),
                        &mut peak,
                        &mut commands,
                    );
                    continue;
                }
                sample(storage, model, screen, fonts(), &mut peak, &mut commands);
            }
        }
    }
    println!("{}", peak.report());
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
