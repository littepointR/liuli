use liuli::prelude::*;

use crate::terminal::{TerminalLayout, terminal_keys as tk};
use crate::theme::Theme;

const LOAD_TEXT: Output = text_output!([value = crate::terminal::LOAD], "{value:>3}%");
const LOAD_BAR: Output = Output::progress(crate::terminal::LOAD);

#[liuli::page_widget(name = Dashboard)]
pub fn build_dashboard(
    _layout: &TerminalLayout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
    t: &Theme,
) -> Result<(), BuildError> {
    const COUNT: Output = text_output!([ref h = crate::terminal::TerminalInput::History.source()], "{:>2}/32 点", h.len());
    const HISTORY: Output = Output::samples(crate::terminal::TerminalInput::History.source());
    const MONITOR: Output = output!(
        text(NodeKind::Button),
        [on = crate::view::SettingsInput::Monitoring.source()],
        "{}",
        if on { "暂停采样" } else { "开启采样" }
    );
    const SAMPLE_STATUS: Output = text_output!(
        [on = crate::view::SettingsInput::Monitoring.source()],
        "{}",
        if on { "采样正常" } else { "采样暂停" }
    );
    let card = NodeProps::new()
        .size(Length::Fill(1), Length::Fill(1))
        .padding(EdgeInsets::symmetric(8, 4))
        .gap(2)
        .bg(t.surface)
        .radius(6)
        .border(t.border, 1);
    let adjust = t
        .button()
        .size(Length::Px(34), Length::Px(28))
        .padding(EdgeInsets::symmetric(6, 3))
        .bg(t.surface_alt)
        .radius(6)
        .accent(t.surface_alt)
        .text_align(TextAlign::Center)
        .max_lines(1)
        .input(
            InputSpec::READ_ONLY
                .with_focusable(true)
                .with_repeatable(true),
        )
        .border(t.border, 1);
    page! { children(ui) {
        values: values;
        ScrollY(tk::DASH_SCROLL) {
            width: Fill; height: Fill; padding: EdgeInsets::symmetric(8, 6); gap: 8; accent: t.accent;
            Row(tk::DASH_KPI_ROW) {
                width: Fill; height: Px(46); gap: 6; align_cross: Align::Stretch;
                Column(tk::DASH_TEMP_CARD) {
                    props: card;
                    Label(tk::DASH_TEMP_LBL) { width: Fill; height: Content; fg: t.text_muted; font: FontId::Small12; text: "设备温度"; max_lines: 1; }
                    Label(tk::DASH_TEMP_VAL) { width: Fill; height: Content; fg: t.text; font: FontId::Body16; max_lines: 1; output: &crate::view::TEMPERATURE; }
                }
                Column(tk::DASH_LOAD_CARD) {
                    props: card;
                    Row(tk::DASH_LOAD_HDR) {
                        width: Fill; height: Px(16); align_cross: Align::Center;
                        Label(tk::DASH_LOAD_LBL) { width: Fill; height: Content; fg: t.text_muted; font: FontId::Small12; text: "系统负载"; max_lines: 1; }
                        Label(tk::DASH_LOAD_VAL) { width: Px(42); height: Content; fg: t.text; font: FontId::Small12; text_align: TextAlign::End; max_lines: 1; output: &LOAD_TEXT; }
                    }
                    ProgressBar(tk::DASH_LOAD_BAR) { width: Fill; height: Px(10); bg: t.track_off; accent: t.accent; radius: 4; range: 0..=100; output: &LOAD_BAR; }
                }
            }
            Column(tk::DASH_WAVE_CARD) {
                width: Fill; height: Px(80); padding: EdgeInsets::symmetric(8, 5); gap: 4;
                align_cross: Align::Stretch; bg: t.surface; radius: 6; border: (t.border, 1);
                Row(tk::DASH_WAVE_HDR) {
                    width: Fill; height: Px(16); align_cross: Align::Center;
                    Label(tk::DASH_WAVE_TITLE) { width: Fill; height: Content; fg: t.text; font: FontId::Small12; text: "实时波形"; max_lines: 1; }
                    Label(tk::DASH_WAVE_META) { width: Px(64); height: Content; fg: t.text_muted; font: FontId::Small12; text_align: TextAlign::End; max_lines: 1; output: &COUNT; }
                }
                Sparkline(tk::DASH_SPARKLINE) { width: Fill; height: Px(50); bg: t.surface_alt; border: (t.border, 1); radius: 4; accent: t.accent; range: 220..=260; output: &HISTORY; }
            }
            Row(tk::DASH_ACT_ROW) {
                width: Fill; height: Px(34); padding: EdgeInsets::symmetric(4, 3); gap: 6; align_cross: Align::Center;
                Button(tk::DASH_BTN_PAUSE) {
                    props: t.control(); width: Px(108); height: Px(28); padding: EdgeInsets::symmetric(8, 3);
                    bg: t.surface; border: (t.border, 1); radius: 6; fg: t.text; accent: t.surface_alt;
                    icon: IconKind::Waveform; max_lines: 1; focusable: true; output: &MONITOR;
                }
                Button(tk::DASH_BTN_DEC) { props: adjust.into(); fg: t.text; text: "-"; }
                Button(tk::DASH_BTN_INC) { props: adjust.into(); fg: t.text; text: "+"; }
                Label(tk::DASH_STATUS_LBL) { width: Fill; height: Content; fg: t.text_muted; font: FontId::Small12; text_align: TextAlign::End; max_lines: 1; output: &SAMPLE_STATUS; }
            }
            Row(tk::DASH_NOTE_ROW) {
                width: Fill; height: Px(28); padding: EdgeInsets::symmetric(8, 4); align_cross: Align::Center;
                bg: t.surface; border: (t.border, 1); radius: 6;
                Label(tk::DASH_NOTE_LBL) { width: Fill; height: Content; fg: t.text_muted; font: FontId::Small12; text: "实时监测 · 温度负载波形"; max_lines: 1; }
            }
        }
    }}
}
