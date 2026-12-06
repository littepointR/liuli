use liuli::{
    Engine, Storage,
    component::{AuxDemand, Demand, FullDemand},
    core::i18n::LocaleId,
    prelude::{Animation, InstantMs, Lf4Font, Rect, Size},
    scene::capacity_full_with_fonts,
};
use liuli_widget_demo::{
    Catalog, FONT, Model, PAGES, Page,
    showcase::{
        DemoTheme, InputSub, ModalKind, ShowcaseApp, ShowcaseModel, ShowcaseTab, ViewSub,
        showcase_fonts,
    },
    studio_fonts,
};

fn plan_showcase(
    m: &ShowcaseModel,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    storage: Option<&mut Storage>,
    peak_cmds: &mut usize,
) {
    let fonts = showcase_fonts().expect("showcase fonts");
    let full = capacity_full_with_fonts::<ShowcaseApp>(m, m.viewport, &fonts)
        .expect("showcase layout must build");
    *tree = tree.alternative(full.tree);
    *aux = aux.alternative(full.aux);
    if let Some(s) = storage {
        let mut engine = Engine::<ShowcaseApp, _>::new_in_place_with_fonts(
            s,
            m.clone(),
            fonts,
            Rect::new(0, 0, m.viewport.width, m.viewport.height),
            InstantMs(0),
        )
        .expect("showcase engine must build in capacity planner");
        *peak_cmds = (*peak_cmds).max(engine.active_commands().count);
        let _ = engine.try_advance(InstantMs(25), false);
        *peak_cmds = (*peak_cmds).max(engine.active_commands().count);
    }
}

fn plan_studio(
    m: Model,
    size: Size,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    storage: Option<&mut Storage>,
    peak_cmds: &mut usize,
) {
    let body = Lf4Font::from_bytes(FONT).expect("studio body font");
    let fonts = studio_fonts(body).expect("studio fonts");
    let full =
        capacity_full_with_fonts::<Catalog>(&m, size, &fonts).expect("studio layout must build");
    *tree = tree.alternative(full.tree);
    *aux = aux.alternative(full.aux);
    if let Some(s) = storage {
        let engine = Engine::<Catalog, _>::new_in_place_with_fonts(
            s,
            m,
            fonts,
            Rect::new(0, 0, size.width, size.height),
            InstantMs(0),
        )
        .expect("studio engine must build in capacity planner");
        *peak_cmds = (*peak_cmds).max(engine.active_commands().count);
    }
}

fn plan_all_showcase(
    size: Size,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    mut storage: Option<&mut Storage>,
    peak_cmds: &mut usize,
) {
    // The seeded theme has runtime slider/tab overrides. Include every selectable
    // theme with the page's local tab styling in the product's capacity plan.
    for theme in DemoTheme::ALL {
        let mut model = ShowcaseModel::for_size(size);
        model.theme_style = theme;
        model.tab = ShowcaseTab::Controls;
        plan_showcase(&model, tree, aux, storage.as_deref_mut(), peak_cmds);
    }
    for &tab in &ShowcaseTab::ALL {
        let mut m = ShowcaseModel::for_size(size);
        m.tab = tab;
        match tab {
            ShowcaseTab::Overview => {
                m.overview_chart_mode = 2;
                plan_showcase(&m, tree, aux, storage.as_deref_mut(), peak_cmds);
            }
            ShowcaseTab::Themes => {
                m.theme_style = DemoTheme::Fluent;
                m.toast_until = Some(InstantMs(1000));
                m.toast_presence.set_open(true, InstantMs(0));
                m.transition
                    .start(liuli_widgets::TransitionKind::SlideLeft, InstantMs(0), 200);
                m.transition.advance(InstantMs(50));
                plan_showcase(&m, tree, aux, storage.as_deref_mut(), peak_cmds);
            }
            ShowcaseTab::Views => {
                for &sub in &ViewSub::ALL {
                    let mut mv = ShowcaseModel::for_size(size);
                    mv.tab = tab;
                    mv.view_sub = sub;
                    plan_showcase(&mv, tree, aux, storage.as_deref_mut(), peak_cmds);
                }
            }
            ShowcaseTab::Inputs => {
                for &sub in &InputSub::ALL {
                    let mut mi = ShowcaseModel::for_size(size);
                    mi.tab = tab;
                    mi.input_sub = sub;
                    if sub == InputSub::Pickers {
                        mi.dropdown.open = true;
                        mi.dropdown_presence.set_open(true, InstantMs(0));
                    }
                    plan_showcase(&mi, tree, aux, storage.as_deref_mut(), peak_cmds);
                }
            }
            ShowcaseTab::Controls | ShowcaseTab::Graphics => {
                plan_showcase(&m, tree, aux, storage.as_deref_mut(), peak_cmds);
            }
        }
    }
    for modal in [
        ModalKind::ThemePicker,
        ModalKind::Confirm,
        ModalKind::BottomSheet,
        ModalKind::NavDrawer,
    ] {
        let mut mm = ShowcaseModel::for_size(size);
        mm.modal = modal;
        mm.toast_until = Some(InstantMs(1000));
        mm.toast_presence.set_open(true, InstantMs(0));
        match modal {
            ModalKind::ThemePicker | ModalKind::Confirm => {
                mm.closing_modal = modal;
                mm.modal_presence.set_open(true, InstantMs(0));
            }
            ModalKind::BottomSheet => {
                mm.bottom_sheet.open_detent(1, InstantMs(0));
            }
            ModalKind::NavDrawer => {
                mm.nav_drawer.set_open(true, InstantMs(0));
            }
            ModalKind::None => {}
        }
        plan_showcase(&mm, tree, aux, storage.as_deref_mut(), peak_cmds);
    }
    let mut loc0 = ShowcaseModel::for_size(size);
    loc0.locale = LocaleId(0);
    plan_showcase(&loc0, tree, aux, storage.as_deref_mut(), peak_cmds);
}

fn plan_all_studio(
    size: Size,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    mut storage: Option<&mut Storage>,
    peak_cmds: &mut usize,
) {
    let mut m = Model::for_size(size);
    m.page = Page::Home;
    plan_studio(m, size, tree, aux, storage.as_deref_mut(), peak_cmds);
    for &(page, _, _) in PAGES {
        let mut mp = Model::for_size(size);
        mp.page = page;
        plan_studio(mp, size, tree, aux, storage.as_deref_mut(), peak_cmds);
    }
}

fn main() {
    // The planner's maximum-sized scratch storage exceeds the Windows main thread stack.
    thread_local! {
        static SCRATCH: std::cell::RefCell<Storage> = const { std::cell::RefCell::new(Storage::ZERO) };
    }
    if std::env::var_os("LIULI_PRINT_AUX_CAPACITY").is_some() {
        SCRATCH.with_borrow_mut(|storage| print_plan(Some(storage)));
    } else {
        print_plan(None);
    }
}

fn print_plan(mut storage: Option<&mut Storage>) {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut tree = Demand::EMPTY;
    let mut aux = AuxDemand::EMPTY;
    let mut peak_cmds = 0usize;

    match args.as_slice() {
        [app, width, height] => {
            let size = Size::new(
                width.parse().expect("width"),
                height.parse().expect("height"),
            );
            match app.as_str() {
                "showcase" => plan_all_showcase(
                    size,
                    &mut tree,
                    &mut aux,
                    storage.as_deref_mut(),
                    &mut peak_cmds,
                ),
                "studio" => plan_all_studio(
                    size,
                    &mut tree,
                    &mut aux,
                    storage.as_deref_mut(),
                    &mut peak_cmds,
                ),
                _ => panic!("unknown view {app}"),
            }
        }
        [] => {
            let sizes = [
                Size::new(320, 240),
                Size::new(800, 480),
                Size::new(240, 536),
                Size::new(800, 900),
            ];
            for size in sizes {
                plan_all_studio(
                    size,
                    &mut tree,
                    &mut aux,
                    storage.as_deref_mut(),
                    &mut peak_cmds,
                );
                plan_all_showcase(
                    size,
                    &mut tree,
                    &mut aux,
                    storage.as_deref_mut(),
                    &mut peak_cmds,
                );
            }
        }
        _ => panic!("supply the view name, width and height together"),
    }

    println!("{}", FullDemand { tree, aux }.report());
    if storage.is_some() {
        let max_commands = (peak_cmds + 64).max(512);
        let max_text_bytes = (aux.text_bytes + 128).max(2048).div_ceil(32) * 32;
        let max_part_styles = (aux.part_styles + 4).max(8);
        let max_layout_extras = (aux.layout_extras + 4).max(16);
        let max_effects = (aux.effects + 2).max(4);
        let max_sparklines = aux.sparklines.max(4);
        let max_modals = aux.overlays.max(2);
        println!(
            "liuli-aux-v1 MAX_COMMANDS={} MAX_TEXT_BYTES={} MAX_PART_STYLES={} MAX_LAYOUT_EXTRAS={} MAX_EFFECTS={} MAX_SPARKLINES={} MAX_MODALS={} USED_NODE_KINDS={}",
            max_commands,
            max_text_bytes,
            max_part_styles,
            max_layout_extras,
            max_effects,
            max_sparklines,
            max_modals,
            aux.node_kinds_mask,
        );
    }
}
