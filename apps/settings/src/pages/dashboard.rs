use liuli::prelude::*;

use crate::terminal::{TerminalLayout, terminal_keys as tk};
use crate::theme::Theme;

const LOAD_TEXT: Output = text_output!([value = crate::terminal::LOAD], "{value:>3}%");
const LOAD_BAR: Output = Output::progress(crate::terminal::LOAD);

pub fn build_dashboard(
    _layout: &TerminalLayout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
    t: &Theme,
) -> Result<(), BuildError> {
    let mut scroll_p = NodeProps::new();
    scroll_p.width = Length::Fill(1);
    scroll_p.height = Length::Fill(1);
    scroll_p.padding = EdgeInsets::symmetric(8, 6);
    scroll_p.gap = 8;
    scroll_p.accent = t.accent;

    ui.scroll_y(tk::DASH_SCROLL, scroll_p, |ui| {
        // 1. Top KPI row: Temperature + System Load ProgressBar
        let mut kpi_p = NodeProps::new();
        kpi_p.width = Length::Fill(1);
        kpi_p.height = Length::Px(46);
        kpi_p.gap = 6;
        kpi_p.align_cross = Align::Stretch;
        ui.row(tk::DASH_KPI_ROW, kpi_p, |ui| {
            let card_p = Props::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::symmetric(8, 4)).gap(2).bg(t.surface).radius(6).border(t.border, 1);
            ui.column(tk::DASH_TEMP_CARD, card_p, |ui| {
                let lbl = Props::new().size(Length::Fill(1), Length::Content).fg(t.text_muted).font(FontId::Small12).text(TextRef::Static("设备温度")).max_lines(1);
                ui.label(tk::DASH_TEMP_LBL, lbl)?;

                let mut val = NodeProps::new();
                val.width = Length::Fill(1);
                val.height = Length::Content;
                val.fg = t.text;
                val.font = FontId::Body16;
                val.max_lines = 1;
                ui.output(tk::DASH_TEMP_VAL, val, values, &crate::view::TEMPERATURE)
            })?;

            ui.column(tk::DASH_LOAD_CARD, card_p, |ui| {
                let mut hdr = NodeProps::new();
                hdr.width = Length::Fill(1);
                hdr.height = Length::Px(16);
                hdr.align_cross = Align::Center;
                ui.row(tk::DASH_LOAD_HDR, hdr, |ui| {
                    let lbl = Props::new().size(Length::Fill(1), Length::Content).fg(t.text_muted).font(FontId::Small12).text(TextRef::Static("系统负载")).max_lines(1);
                    ui.label(tk::DASH_LOAD_LBL, lbl)?;

                    let mut val = NodeProps::new();
                    val.width = Length::Px(42);
                    val.height = Length::Content;
                    val.fg = t.text;
                    val.font = FontId::Small12;
                    val.text_align = TextAlign::End;
                    val.max_lines = 1;
                    ui.output(tk::DASH_LOAD_VAL, val, values, &LOAD_TEXT)
                })?;

                let mut bar = NodeProps::new();
                bar.width = Length::Fill(1);
                bar.height = Length::Px(10);
                bar.bg = Some(t.track_off);
                bar.accent = t.accent;
                bar.radius = 4;
                bar.min = 0;
                bar.max = 100;
                ui.output(tk::DASH_LOAD_BAR, bar, values, &LOAD_BAR)
            })
        })?;

        // 2. Sparkline History Card
        let wave_card = Props::new().size(Length::Fill(1), Length::Px(80)).padding(EdgeInsets::symmetric(8, 5)).gap(4).align_cross(Align::Stretch).bg(t.surface).radius(6).border(t.border, 1);
        ui.column(tk::DASH_WAVE_CARD, wave_card, |ui| {
            let mut hdr = NodeProps::new();
            hdr.width = Length::Fill(1);
            hdr.height = Length::Px(16);
            hdr.align_cross = Align::Center;
            ui.row(tk::DASH_WAVE_HDR, hdr, |ui| {
                let title = Props::new().size(Length::Fill(1), Length::Content).fg(t.text).font(FontId::Small12).text(TextRef::Static("实时波形")).max_lines(1);
                ui.label(tk::DASH_WAVE_TITLE, title)?;

                const COUNT: Output = text_output!([ref h = crate::terminal::TerminalInput::History.source()], "{:>2}/32 点", h.len());
                let mut meta = NodeProps::new();
                meta.width = Length::Px(64);
                meta.height = Length::Content;
                meta.fg = t.text_muted;
                meta.font = FontId::Small12;
                meta.text_align = TextAlign::End;
                meta.max_lines = 1;
                ui.output(tk::DASH_WAVE_META,meta,values,&COUNT)
            })?;

            let mut spark = NodeProps::new();
            spark.width = Length::Fill(1);
            spark.height = Length::Px(50);
            spark.bg = Some(t.surface_alt);
            spark.border_color = Some(t.border);
            spark.border_width = 1;
            spark.radius = 4;
            spark.accent = t.accent;
            spark.min = 220;
            spark.max = 260;
            const HISTORY:Output = Output::samples(crate::terminal::TerminalInput::History.source());
            ui.output(tk::DASH_SPARKLINE,spark,values,&HISTORY)
        })?;

        // 3. Action Controls Row (padding gives 3px clearance for unclipped 2px focus rings)
        let mut act = NodeProps::new();
        act.width = Length::Fill(1);
        act.height = Length::Px(34);
        act.padding = EdgeInsets::symmetric(4, 3);
        act.gap = 6;
        act.align_cross = Align::Center;
        ui.row(tk::DASH_ACT_ROW, act, |ui| {
            let mut pause_p = t.control();
            pause_p.width = Length::Px(108);
            pause_p.height = Length::Px(28);
            pause_p.padding = EdgeInsets::symmetric(8, 3);
            pause_p.bg = Some(t.surface);
            pause_p.border_color = Some(t.border);
            pause_p.border_width = 1;
            pause_p.radius = 6;
            pause_p.fg = t.text;
            pause_p.accent = t.surface_alt;
            pause_p.icon = IconKind::Waveform;
            const MONITOR: Output = output!(text(NodeKind::Button),[on=crate::view::SettingsInput::Monitoring.source()], "{}", if on {"暂停采样"} else {"开启采样"});

            pause_p.max_lines = 1;
            pause_p.focusable = true;
            ui.output(tk::DASH_BTN_PAUSE, pause_p,values,&MONITOR)?;

            let adj_p = t.button().size(Length::Px(34), Length::Px(28)).padding(EdgeInsets::symmetric(6, 3)).bg(t.surface_alt).radius(6).fg(t.text).accent(t.surface_alt).text_align(TextAlign::Center).max_lines(1).input(InputSpec::READ_ONLY.with_focusable(true).with_repeatable(true)).border(t.border, 1);
            ui.button(tk::DASH_BTN_DEC, adj_p.text("-"))?;

            ui.button(tk::DASH_BTN_INC, adj_p.text("+"))?;

            let mut status = NodeProps::new();
            status.width = Length::Fill(1);
            status.height = Length::Content;
            status.fg = t.text_muted;
            status.font = FontId::Small12;
            status.text_align = TextAlign::End;
            const SAMPLE_STATUS: Output = output!(text(NodeKind::Label),[on=crate::view::SettingsInput::Monitoring.source()], "{}", if on {"采样正常"} else {"采样暂停"});

            status.max_lines = 1;
            ui.output(tk::DASH_STATUS_LBL, status,values,&SAMPLE_STATUS)
        })?;

        // 4. Below-the-fold status summary row (allows Dashboard independent scroll testing)
        let mut note_p = NodeProps::new();
        note_p.width = Length::Fill(1);
        note_p.height = Length::Px(28);
        note_p.padding = EdgeInsets::symmetric(8, 4);
        note_p.align_cross = Align::Center;
        note_p.bg = Some(t.surface);
        note_p.border_color = Some(t.border);
        note_p.border_width = 1;
        note_p.radius = 6;
        ui.row(tk::DASH_NOTE_ROW, note_p, |ui| {
            let n_lbl = Props::new().size(Length::Fill(1), Length::Content).fg(t.text_muted).font(FontId::Small12).text(TextRef::Static("实时监测 · 温度负载波形")).max_lines(1);
            ui.label(tk::DASH_NOTE_LBL, n_lbl)
        })
    })
}
