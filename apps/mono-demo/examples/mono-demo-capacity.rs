use liuli::{
    Engine, Storage,
    component::{AuxDemand, Demand, FullDemand},
    prelude::{InitialFocusRing, InstantMs, Rect, Size},
    scene::capacity_full_with_fonts,
};
use liuli_mono_demo::{MONO_FONTS, MonoDemoApp, MonoDemoModel, MonoPage};

fn full_demand(model: &MonoDemoModel) -> FullDemand {
    match capacity_full_with_fonts::<MonoDemoApp>(model, model.viewport, &MONO_FONTS) {
        Ok(d) => d,
        Err(e) => panic!(
            "mono-demo scene {:?} (page={:?} num={} clk={} vis={} nav={} kbd={} dd={} sheet={} drawer={} toast={}): {:?}",
            model.viewport,
            model.page,
            model.num_sub,
            model.clk_sub,
            model.vis_mode,
            model.nav_sub,
            model.kbd_open,
            model.dropdown.open,
            model.sheet.open,
            model.drawer.open,
            model.toast.is_open(),
            e
        ),
    }
}

fn measure_cmds(storage: &mut Storage, model: MonoDemoModel, size: Size) -> usize {
    let mut engine = Engine::<MonoDemoApp, _>::new_in_place_with_focus(
        storage,
        model,
        MONO_FONTS,
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .expect("mono-demo scene build in capacity planner");
    let mut peak = engine.active_commands().count;
    let _ = engine.try_advance(InstantMs(25), false);
    peak = peak.max(engine.active_commands().count);
    peak
}

fn visit_models(mut visit: impl FnMut(MonoDemoModel, Size)) {
    for size in [
        Size::new(96, 16),
        Size::new(128, 64),
        Size::new(240, 160),
        Size::new(320, 240),
    ] {
        for &page in &MonoPage::ALL {
            let mut m = MonoDemoModel::for_size(size);
            m.page = if page == MonoPage::Ctl {
                MonoPage::Sel
            } else {
                MonoPage::Ctl
            };
            m.switch_page(page, InstantMs(10));
            visit(m, size);
            match page {
                MonoPage::Sel => {
                    let mut m_dd = MonoDemoModel::for_size(size);
                    m_dd.page = page;
                    m_dd.dropdown.open = true;
                    visit(m_dd, size);
                }
                MonoPage::Num => {
                    let mut m_sub = MonoDemoModel::for_size(size);
                    m_sub.page = page;
                    m_sub.num_sub = 1;
                    visit(m_sub, size);
                }
                MonoPage::Clk => {
                    let mut m_sub = MonoDemoModel::for_size(size);
                    m_sub.page = page;
                    m_sub.clk_sub = 1;
                    visit(m_sub, size);
                }
                MonoPage::Txt => {
                    let mut m_kbd = MonoDemoModel::for_size(size);
                    m_kbd.page = page;
                    m_kbd.kbd_open = true;
                    visit(m_kbd, size);
                }
                MonoPage::Vis => {
                    for mode in 1..=5 {
                        let mut m_vis = MonoDemoModel::for_size(size);
                        m_vis.page = page;
                        m_vis.vis_mode = mode;
                        visit(m_vis, size);
                    }
                }
                MonoPage::Nav => {
                    let mut m_hmi = MonoDemoModel::for_size(size);
                    m_hmi.page = page;
                    m_hmi.nav_sub = 1;
                    visit(m_hmi, size);

                    let mut m_open = MonoDemoModel::for_size(size);
                    m_open.page = page;
                    m_open.nav_sub = 1;
                    m_open.accordion_open = true;
                    m_open.tree_expanded = true;
                    m_open.sheet.open_detent(1, InstantMs(10));
                    m_open.drawer.set_open(true, InstantMs(10));
                    m_open.toast.set_open(true, InstantMs(10));
                    visit(m_open, size);
                }
                MonoPage::Ctl => {}
            }
        }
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
    let mut tree = Demand::EMPTY;
    let mut aux = AuxDemand::EMPTY;
    let mut peak_cmds = 0usize;

    visit_models(|model, size| {
        let full = full_demand(&model);
        tree = tree.alternative(full.tree);
        aux = aux.alternative(full.aux);
        if let Some(s) = storage.as_deref_mut() {
            peak_cmds = peak_cmds.max(measure_cmds(s, model, size));
        }
    });

    println!("{}", FullDemand { tree, aux }.report());
    if storage.is_some() {
        let max_commands = (peak_cmds + 48).max(64);
        let max_text_bytes = (aux.text_bytes + 96).max(192).div_ceil(32) * 32;
        let max_part_styles = (aux.part_styles + 4).max(8);
        let max_layout_extras = (aux.layout_extras + 2).max(2);
        let max_effects = (aux.effects + 2).max(2);
        let max_sparklines = aux.sparklines;
        let max_modals = aux.overlays;
        if aux.node_kinds_mask != 0 {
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
        } else {
            println!(
                "liuli-aux-v1 MAX_COMMANDS={} MAX_TEXT_BYTES={} MAX_PART_STYLES={} MAX_LAYOUT_EXTRAS={} MAX_EFFECTS={} MAX_SPARKLINES={} MAX_MODALS={}",
                max_commands,
                max_text_bytes,
                max_part_styles,
                max_layout_extras,
                max_effects,
                max_sparklines,
                max_modals,
            );
        }
    }
}
