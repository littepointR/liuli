use liuli::prelude::*;
use liuli_widgets::bind;

use crate::terminal::{TerminalLayout, terminal_keys as tk};
use crate::theme::Theme;

pub fn build_diagnostics(
    model: &TerminalLayout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
    t: &Theme,
) -> Result<(), BuildError> {
    const SAMPLE: Output = text_output!([ref history = crate::terminal::TerminalInput::History.source(), monitoring = crate::view::SettingsInput::Monitoring.source()],
        "{} · {}/32点",if monitoring {"正常"} else {"暂停"},history.len());
    const TEMPERATURE_LOAD: Output = text_output!(
        [
            temp = crate::view::SettingsInput::Temperature.source(),
            load = crate::terminal::LOAD
        ],
        "{}.{} °C · {}%",
        temp / 10,
        (temp % 10).abs(),
        load
    );
    const MONITOR: Output = output!(
        text(NodeKind::Button),
        [on = crate::view::SettingsInput::Monitoring.source()],
        "{}",
        if on { "暂停监测" } else { "开启监测" }
    );
    let d = model.displayed_diag;
    page! { children(ui) {
        values: values;
        ScrollY(tk::DIAG_SCROLL) {
            width: Fill; height: Fill; padding: EdgeInsets::symmetric(8, 3); gap: 3; accent: t.accent;
            mount diag_row(tk::DIAG_ROW_SAMPLE, tk::DIAG_LBL_SAMPLE, tk::DIAG_VAL_SAMPLE, "采样状态", Value::Bound(values, &SAMPLE), t);
            let transfer = ui.text_fmt(format_args!("{} 条带 / {} 像素", d.last_bands, d.last_pixels))?;
            mount diag_row(tk::DIAG_ROW_XFER, tk::DIAG_LBL_XFER, tk::DIAG_VAL_XFER, "帧传输", transfer, t);
            let frames = ui.text_fmt(format_args!("{} 帧 · CMD {}", d.total_frames, d.last_commands))?;
            mount diag_row(tk::DIAG_ROW_FRAMES, tk::DIAG_LBL_FRAMES, tk::DIAG_VAL_FRAMES, "帧总计", frames, t);
            mount diag_row(tk::DIAG_ROW_STORAGE, tk::DIAG_LBL_STORAGE, tk::DIAG_VAL_STORAGE, "存储状态", TextRef::Static("内存正常 · <80KB"), t);
            mount diag_row(tk::DIAG_ROW_TEMP, tk::DIAG_LBL_TEMP, tk::DIAG_VAL_TEMP, "温度负载", Value::Bound(values, &TEMPERATURE_LOAD), t);
            let time = ui.text_fmt(format_args!("{} ms · MEAS {}", d.captured_at_ms, d.last_measured))?;
            mount diag_row(tk::DIAG_ROW_TIME, tk::DIAG_LBL_TIME, tk::DIAG_VAL_TIME, "当前时间", time, t);
            Row(tk::DIAG_ACT_ROW) {
                width: Fill; height: Px(34); padding: EdgeInsets::symmetric(4, 3); gap: 8; align_cross: Align::Center;
                Button(tk::DIAG_BTN_REFRESH) {
                    props: t.button().into(); width: Fill; height: Px(28); padding: EdgeInsets::symmetric(10, 3);
                    bg: t.accent; radius: 6; fg: t.on_accent; accent: t.accent; icon: IconKind::Diagnostics;
                    text: "刷新"; max_lines: 1; focusable: true;
                }
                Button(tk::DIAG_BTN_MONITOR) {
                    props: t.control(); width: Fill; height: Px(28); padding: EdgeInsets::symmetric(10, 3);
                    bg: t.surface; border: (t.border, 1); radius: 6; fg: t.text; accent: t.surface_alt;
                    icon: IconKind::Waveform; max_lines: 1; focusable: true; output: &MONITOR;
                }
            }
        }
    }}
}

enum Value<'a> {
    Text(TextRef),
    Bound(OutputValues<'a>, &'static Output),
}
impl From<TextRef> for Value<'_> {
    fn from(text: TextRef) -> Self {
        Self::Text(text)
    }
}

fn diag_row<'a>(
    ui: &mut Children<'_, '_>,
    row_key: Key,
    lbl_key: Key,
    val_key: Key,
    label: &'static str,
    value: impl Into<Value<'a>>,
    t: &Theme,
) -> Result<(), BuildError> {
    page! { children(ui) {
        Row(row_key) {
            width: Fill; height: Px(21); padding: EdgeInsets::symmetric(8, 2); gap: 6; align_cross: Align::Center;
            bg: t.surface; border: (t.border, 1); radius: 6;
            Label(lbl_key) {
                width: Px(84); height: Content; fg: t.text_muted; font: FontId::Small12;
                text: TextRef::Static(label); max_lines: 1;
            }
            let val = Props::<Label>::new()
                .size(Length::Fill(1), Length::Content)
                .font(FontId::Small12)
                .text_align(TextAlign::End)
                .max_lines(1)
                .fg(t.text);
            mount |ui| match value.into() {
                Value::Text(text) => ui.label(val_key, val.text(text)),
                Value::Bound(values, program) => ui.label(val_key, val.text(bind!(values => program))),
            };
        }
    }}
}
