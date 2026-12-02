use liuli::{
    Engine, Storage,
    component::{AuxDemand, Demand},
    prelude::{Animation, InstantMs, Rect, Size},
    scene::capacity_full,
};
use liuli_widget_demo::{
    Catalog, Model, Page,
    showcase::{
        DemoTheme, InputSub, ModalKind, ShowcaseApp, ShowcaseModel, ShowcaseTab, showcase_fonts,
    },
};

fn plan_showcase(
    m: &ShowcaseModel,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    storage: Option<&mut Storage>,
    peak_cmds: &mut usize,
) {
    let full = capacity_full::<ShowcaseApp>(m).expect("showcase layout must build");
    *tree = tree.alternative(full.tree);
    *aux = aux.alternative(full.aux);
    if let Some(s) = storage {
        let fonts = showcase_fonts().expect("showcase fonts");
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
    m: &Model,
    size: Size,
    tree: &mut Demand,
    aux: &mut AuxDemand,
    _storage: Option<&mut Storage>,
) {
    let full = capacity_full::<Catalog>(m).expect("studio layout must build");
    *tree = tree.alternative(full.tree);
    *aux = aux.alternative(full.aux);
    let _ = size;
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let print_aux = std::env::var_os("LIULI_PRINT_AUX_CAPACITY").is_some();
    let mut storage = print_aux.then(|| Box::new(Storage::ZERO));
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
                "showcase" => {
                    let mut base = ShowcaseModel::for_size(size);
                    base.overview_chart_mode = 2;
                    plan_showcase(
                        &base,
                        &mut tree,
                        &mut aux,
                        storage.as_deref_mut(),
                        &mut peak_cmds,
                    );
                    let mut themed = ShowcaseModel::for_size(size);
                    themed.tab = ShowcaseTab::Themes;
                    themed.theme_style = DemoTheme::Fluent;
                    themed.toast_until = Some(InstantMs(1000));
                    themed.transition.start(
                        liuli_widgets::TransitionKind::SlideLeft,
                        InstantMs(0),
                        200,
                    );
                    themed.transition.advance(InstantMs(50));
                    plan_showcase(&themed, &mut tree, &mut aux, None, &mut peak_cmds);
                    let mut pickers = ShowcaseModel::for_size(size);
                    pickers.tab = ShowcaseTab::Inputs;
                    pickers.input_sub = InputSub::Pickers;
                    pickers.dropdown.open = true;
                    plan_showcase(&pickers, &mut tree, &mut aux, None, &mut peak_cmds);
                }
                "studio" => {
                    let mut m = Model::for_size(size);
                    plan_studio(&m, size, &mut tree, &mut aux, storage.as_deref_mut());
                    m.page = Page::List;
                    plan_studio(&m, size, &mut tree, &mut aux, None);
                }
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
                let mut m = Model::for_size(size);
                plan_studio(&m, size, &mut tree, &mut aux, None);
                m.page = Page::List;
                plan_studio(&m, size, &mut tree, &mut aux, None);

                let mut s_over = ShowcaseModel::for_size(size);
                s_over.overview_chart_mode = 2;
                plan_showcase(
                    &s_over,
                    &mut tree,
                    &mut aux,
                    storage.as_deref_mut(),
                    &mut peak_cmds,
                );

                let mut s_themes = ShowcaseModel::for_size(size);
                s_themes.tab = ShowcaseTab::Themes;
                s_themes.theme_style = DemoTheme::Fluent;
                s_themes.toast_until = Some(InstantMs(1000));
                s_themes.transition.start(
                    liuli_widgets::TransitionKind::SlideLeft,
                    InstantMs(0),
                    200,
                );
                s_themes.transition.advance(InstantMs(50));
                plan_showcase(&s_themes, &mut tree, &mut aux, None, &mut peak_cmds);

                let mut s_pick = ShowcaseModel::for_size(size);
                s_pick.tab = ShowcaseTab::Inputs;
                s_pick.input_sub = InputSub::Pickers;
                s_pick.dropdown.open = true;
                plan_showcase(&s_pick, &mut tree, &mut aux, None, &mut peak_cmds);

                let mut s_modal = ShowcaseModel::for_size(size);
                s_modal.modal = ModalKind::ThemePicker;
                plan_showcase(&s_modal, &mut tree, &mut aux, None, &mut peak_cmds);
            }
        }
        _ => panic!("supply the view name, width and height together"),
    }

    println!(
        "liuli-capacity-v1 {} {} {}",
        tree.nodes, tree.depth, tree.text_slots
    );
    if print_aux {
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
