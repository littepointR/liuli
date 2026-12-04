use liuli::prelude::*;
use liuli_widgets::{DialogKeys, DialogOutcome, DialogSpec, dialog};

use crate::theme::Theme;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) struct RowDensity {
    pub height: u32,
    pub padding: EdgeInsets,
    pub gap: u16,
    pub toggle_width: u32,
    pub toggle_easing: Option<Easing>,
}

impl RowDensity {
    pub const STANDALONE: Self = Self {
        height: 40,
        padding: EdgeInsets::symmetric(10, 6),
        gap: 8,
        toggle_width: 40,
        toggle_easing: None,
    };

    pub const TERMINAL: Self = Self {
        height: 38,
        padding: EdgeInsets::symmetric(8, 5),
        gap: 5,
        toggle_width: 46,
        toggle_easing: Some(Easing::EaseOutCubic),
    };
}

pub(crate) fn setting_row<F>(
    ui: &mut Children<'_, '_>,
    key: Key,
    t: &Theme,
    density: RowDensity,
    clickable: bool,
    f: F,
) -> Result<(), BuildError>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    let mut row_p = NodeProps::new();
    row_p.width = Length::Fill(1);
    row_p.height = Length::Px(density.height);
    row_p.padding = density.padding;
    row_p.gap = density.gap;
    row_p.align_cross = Align::Center;
    row_p.bg = Some(t.surface);
    row_p.border_color = Some(t.border);
    row_p.border_width = 1;
    row_p.radius = 6;
    row_p.clickable = clickable;
    ui.row(key, row_p, f)
}

pub(crate) fn add_row_label(
    ui: &mut Children<'_, '_>,
    key: Key,
    text: &'static str,
    t: &Theme,
) -> Result<(), BuildError> {
    let p = Props::new()
        .size(Length::Fill(1), Length::Content)
        .fg(t.text)
        .text(TextRef::Static(text))
        .max_lines(1);
    ui.label(key, p)
}

pub(crate) fn toggle_props(t: &Theme, density: RowDensity) -> NodeProps {
    let mut p = t.control();
    p.width = Length::Px(density.toggle_width);
    p.height = Length::Px(24);
    p.bg = Some(t.track_off);
    p.accent = t.accent;
    p.fg = t.knob;
    p.focusable = true;
    if let Some(easing) = density.toggle_easing {
        p.anim_easing = easing;
    }
    p
}

pub(crate) fn add_toggle(
    ui: &mut Children<'_, '_>,
    key: Key,
    checked: bool,
    t: &Theme,
    density: RowDensity,
) -> Result<(), BuildError> {
    ui.toggle(
        key,
        NodeProps {
            checked,
            ..toggle_props(t, density)
        },
    )
}

pub(crate) const fn reset_dialog_keys(
    modal: Key,
    card: Key,
    confirm: Key,
    cancel: Key,
    title: Key,
    body: Key,
    actions: Key,
) -> DialogKeys {
    DialogKeys::new([modal, card, confirm, cancel])
        .with_text_keys(title, body)
        .with_actions_row(actions)
}

pub(crate) fn build_reset_modal(
    ui: &mut Children<'_, '_>,
    dialog_keys: DialogKeys,
    t: &Theme,
) -> Result<(), BuildError> {
    let wt = t.widget_theme();
    dialog(
        ui,
        dialog_keys,
        DialogSpec::confirm("恢复", "取消")
            .with_title("恢复默认设置？")
            .with_body("将恢复出厂默认值。")
            .destructive(true),
        &wt,
    )
}

pub(crate) fn resolve_reset_modal<M>(
    dialog_keys: DialogKeys,
    event: UiAction,
    confirm: M,
    cancel: M,
) -> Option<M> {
    dialog_keys.resolve(event).map(|out| match out {
        DialogOutcome::Confirm => confirm,
        DialogOutcome::Cancel => cancel,
    })
}
