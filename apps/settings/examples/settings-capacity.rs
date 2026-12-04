use liuli::{
    component::{AuxDemand, Demand, FullDemand},
    prelude::{InstantMs, Size},
    scene::capacity_full_for,
};
use liuli_settings::{
    PREVIEW_SIZE, PageId, SettingsApp, SettingsModel, TerminalApp, TerminalModel,
};

fn merge_full(a: FullDemand, b: FullDemand) -> FullDemand {
    FullDemand {
        tree: a.tree.alternative(b.tree),
        aux: a.aux.alternative(b.aux),
    }
}

fn settings_full(size: Size) -> FullDemand {
    let base = SettingsModel::default();
    let mut modal = SettingsModel::default();
    modal.reset_modal_open = true;
    merge_full(
        capacity_full_for::<SettingsApp>(&base, size).unwrap(),
        capacity_full_for::<SettingsApp>(&modal, size).unwrap(),
    )
}

fn terminal_full(size: Size) -> FullDemand {
    let mut peak: Option<FullDemand> = None;
    for &page in &[PageId::Dashboard, PageId::Settings, PageId::Diagnostics] {
        for modal in [false, true] {
            for toast in [false, true] {
                let mut m = TerminalModel::new(InstantMs(0));
                m.active_page = page;
                m.settings.reset_modal_open = modal;
                if toast {
                    m.show_toast("已恢复默认", InstantMs(0));
                }
                let d = capacity_full_for::<TerminalApp>(&m, size).unwrap();
                peak = Some(match peak {
                    Some(prev) => merge_full(prev, d),
                    None => d,
                });
            }
        }
    }
    peak.unwrap()
}

fn main() {
    let size = PREVIEW_SIZE;
    let settings = settings_full(size);
    let terminal = terminal_full(size);
    let full = match std::env::args().nth(1).as_deref() {
        Some("terminal") => terminal,
        Some("settings") => settings,
        None => merge_full(terminal, settings),
        Some(name) => panic!("unknown view {name}"),
    };
    let d: Demand = full.tree;
    let aux: AuxDemand = full.aux;
    println!("{}", full.report());
    if std::env::var_os("LIULI_PRINT_AUX_CAPACITY").as_deref() == Some(std::ffi::OsStr::new("1")) {
        let max_commands = (d.nodes * 4).clamp(64, 256);
        let max_text_bytes = (aux.text_bytes + 64).max(192).div_ceil(32) * 32;
        let max_part_styles = aux.part_styles.max(4);
        let max_layout_extras = aux.layout_extras.max(2);
        let max_effects = aux.effects;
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
