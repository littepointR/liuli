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
    let mut scroll_p = NodeProps::new();
    scroll_p.width = Length::Fill(1);
    scroll_p.height = Length::Fill(1);
    scroll_p.padding = EdgeInsets::symmetric(8, 3);
    scroll_p.gap = 3;
    scroll_p.accent = t.accent;

    let d = model.displayed_diag;

    ui.scroll_y(tk::DIAG_SCROLL, scroll_p, |ui| {
        const SAMPLE: Output = text_output!([ref history = crate::terminal::TerminalInput::History.source(), monitoring = crate::view::SettingsInput::Monitoring.source()],
            "{} · {}/32点",if monitoring {"正常"} else {"暂停"},history.len());
        diag_row(
            ui,
            tk::DIAG_ROW_SAMPLE,
            tk::DIAG_LBL_SAMPLE,
            tk::DIAG_VAL_SAMPLE,
            "采样状态",
            Value::Bound(values,&SAMPLE),
            t,
        )?;

        let xfer_txt = ui.text_fmt(format_args!(
            "{} 条带 / {} 像素",
            d.last_bands, d.last_pixels
        ))?;
        diag_row(
            ui,
            tk::DIAG_ROW_XFER,
            tk::DIAG_LBL_XFER,
            tk::DIAG_VAL_XFER,
            "帧传输",
            xfer_txt,
            t,
        )?;

        let frames_txt = ui.text_fmt(format_args!(
            "{} 帧 · CMD {}",
            d.total_frames, d.last_commands
        ))?;
        diag_row(
            ui,
            tk::DIAG_ROW_FRAMES,
            tk::DIAG_LBL_FRAMES,
            tk::DIAG_VAL_FRAMES,
            "帧总计",
            frames_txt,
            t,
        )?;

        diag_row(
            ui,
            tk::DIAG_ROW_STORAGE,
            tk::DIAG_LBL_STORAGE,
            tk::DIAG_VAL_STORAGE,
            "存储状态",
            TextRef::Static("内存正常 · <80KB"),
            t,
        )?;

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
        diag_row(
            ui,
            tk::DIAG_ROW_TEMP,
            tk::DIAG_LBL_TEMP,
            tk::DIAG_VAL_TEMP,
            "温度负载",
            Value::Bound(values, &TEMPERATURE_LOAD),
            t,
        )?;

        let time_txt = ui.text_fmt(format_args!(
            "{} ms · MEAS {}",
            d.captured_at_ms, d.last_measured
        ))?;
        diag_row(
            ui,
            tk::DIAG_ROW_TIME,
            tk::DIAG_LBL_TIME,
            tk::DIAG_VAL_TIME,
            "当前时间",
            time_txt,
            t,
        )?;

        // Action row (3px vertical padding ensures unclipped 2px focus rings)
        let mut act = NodeProps::new();
        act.width = Length::Fill(1);
        act.height = Length::Px(34);
        act.padding = EdgeInsets::symmetric(4, 3);
        act.gap = 8;
        act.align_cross = Align::Center;
        ui.row(tk::DIAG_ACT_ROW, act, |ui| {
            let ref_p = t.button().size(Length::Fill(1), Length::Px(28)).padding(EdgeInsets::symmetric(10, 3)).bg(t.accent).radius(6).fg(t.on_accent).accent(t.accent).icon(IconKind::Diagnostics).text(TextRef::Static("刷新")).max_lines(1).focusable(true);
            ui.button(tk::DIAG_BTN_REFRESH, ref_p)?;

            let mut mon_p = t.control();
            mon_p.width = Length::Fill(1);
            mon_p.height = Length::Px(28);
            mon_p.padding = EdgeInsets::symmetric(10, 3);
            mon_p.bg = Some(t.surface);
            mon_p.border_color = Some(t.border);
            mon_p.border_width = 1;
            mon_p.radius = 6;
            mon_p.fg = t.text;
            mon_p.accent = t.surface_alt;
            mon_p.icon = IconKind::Waveform;
            const MONITOR: Output = output!(text(NodeKind::Button),[on=crate::view::SettingsInput::Monitoring.source()], "{}", if on {"暂停监测"} else {"开启监测"});

            mon_p.max_lines = 1;
            mon_p.focusable = true;
            ui.output(tk::DIAG_BTN_MONITOR, mon_p,values,&MONITOR)
        })
    })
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
    let mut row_p = NodeProps::new();
    row_p.width = Length::Fill(1);
    row_p.height = Length::Px(21);
    row_p.padding = EdgeInsets::symmetric(8, 2);
    row_p.gap = 6;
    row_p.align_cross = Align::Center;
    row_p.bg = Some(t.surface);
    row_p.border_color = Some(t.border);
    row_p.border_width = 1;
    row_p.radius = 6;
    ui.row(row_key, row_p, |ui| {
        let lbl = Props::new()
            .size(Length::Px(84), Length::Content)
            .fg(t.text_muted)
            .font(FontId::Small12)
            .text(TextRef::Static(label))
            .max_lines(1);
        ui.label(lbl_key, lbl)?;

        let val = Props::<Label>::new()
            .size(Length::Fill(1), Length::Content)
            .font(FontId::Small12)
            .text_align(TextAlign::End)
            .max_lines(1)
            .fg(t.text);
        match value.into() {
            Value::Text(text) => ui.label(val_key, val.text(text)),
            Value::Bound(values, program) => ui.label(val_key, val.text(bind!(values => program))),
        }
    })
}
