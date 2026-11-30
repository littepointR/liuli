use liuli::prelude::*;
use liuli_themes::mono;
use liuli_widgets::{
    BannerKind, ChartAxisSpec, ChartCursor, ChartSeries, DonutSlice, FormRowSpec, GaugeSpec,
    HBarItem, RichTextOptions, TableColumn, TextSpan, Theme, ThresholdBand, TreeNodeSpec,
    WidgetClass, accordion_header, arc_knob, badge_button, banner, calendar, checkbox,
    color_temp_slider, data_table, date_picker, dropdown, duration_picker, empty_state, form_row,
    gauge, hex_input, ipv4_input, multi_line_editor, paint_arc_knob, paint_area_chart,
    paint_bar_chart, paint_calendar, paint_checkbox, paint_color_temp_slider, paint_date_picker,
    paint_donut_chart, paint_duration_picker, paint_gauge, paint_hex_input,
    paint_horizontal_bar_chart, paint_ipv4_input, paint_multi_line_chart, paint_multi_line_editor,
    paint_overscroll_glow, paint_pin_input, paint_qr_code, paint_radio, paint_range_slider,
    paint_rich_text_with, paint_roller, paint_segmented_arc_gauge, paint_soft_keyboard,
    paint_spin_box, paint_spinner, paint_stacked_bar_chart, paint_status_grid,
    paint_telemetry_chart, paint_text_box, paint_ticked_slider, paint_time_picker, paint_tree_row,
    paint_vu_meter, paint_waveform, paint_weekday_repeat, paint_wizard_steps, pin_input, qr_code,
    radio, range_slider, rich_text, roller, soft_keyboard, softkey_bar, spin_box, spinner,
    tabs::tab_strip, text_box_with_focus, time_picker, tree_row, weekday_repeat, wizard_steps,
};

use crate::{
    BANNER_BASE, DRAWER_ITEM_BASE, EMPTY_BASE, FORM_BASE, KEY_CLK_CAL, KEY_CLK_DATE, KEY_CLK_DUR,
    KEY_CLK_HDR, KEY_CLK_MODE, KEY_CLK_REPEAT, KEY_CLK_SEG, KEY_CLK_TIME, KEY_CTL_BADGE_BTN,
    KEY_CTL_BADGE_LBL, KEY_CTL_BADGE_STACK, KEY_CTL_CURSOR, KEY_CTL_GAUGE, KEY_CTL_INV,
    KEY_CTL_KNOB, KEY_CTL_OUT, KEY_CTL_PRI, KEY_CTL_PROGRESS, KEY_CTL_ROW1, KEY_CTL_ROW2,
    KEY_CTL_ROW3, KEY_CTL_ROW4, KEY_CTL_SLIDER, KEY_CTL_SPINNER, KEY_CTL_STATUS_LBL,
    KEY_CTL_TICKED, KEY_CTL_TOGGLE, KEY_NAV_ACCORDION, KEY_NAV_ACCORDION_LBL, KEY_NAV_DRAWER_BODY,
    KEY_NAV_DRAWER_OV, KEY_NAV_DRAWER_PANEL, KEY_NAV_DRAWER_WRAP, KEY_NAV_FORM_TOGGLE, KEY_NAV_HDR,
    KEY_NAV_MODE, KEY_NAV_OPEN_DRAWER, KEY_NAV_OPEN_SHEET, KEY_NAV_OPEN_TOAST, KEY_NAV_SHEET_CLOSE,
    KEY_NAV_SHEET_HANDLE, KEY_NAV_SHEET_OV, KEY_NAV_SHEET_PANEL, KEY_NAV_SHEET_VAL,
    KEY_NAV_TOAST_BTN, KEY_NAV_TOAST_OV, KEY_NAV_TREE, KEY_NAV_WIZARD, KEY_NUM_HDR, KEY_NUM_HEX,
    KEY_NUM_IPV4, KEY_NUM_KELVIN, KEY_NUM_MODE, KEY_NUM_PIN, KEY_NUM_RANGE, KEY_NUM_SEG,
    KEY_NUM_SPIN, KEY_PAGE_BODY, KEY_PAGE_COL, KEY_PAGE_SCROLL, KEY_ROOT, KEY_SEL_CHECK,
    KEY_SEL_COL, KEY_SEL_COLLAPSE, KEY_SEL_COLLAPSE_LBL, KEY_SEL_DROPDOWN_LIST,
    KEY_SEL_DROPDOWN_TRIG, KEY_SEL_DROPDOWN_WRAP, KEY_SEL_GLOW, KEY_SEL_PULL, KEY_SEL_PULL_LBL,
    KEY_SEL_RADIO_A, KEY_SEL_RADIO_B, KEY_SEL_RADIO_ROW, KEY_SEL_ROLLER, KEY_SEL_SCROLL,
    KEY_SEL_STACK, KEY_SEL_SWIPE, KEY_SEL_SWIPE_BTN, KEY_SEL_SWIPE_RESET, KEY_SHELL, KEY_TAB_BAR,
    KEY_TXT_BOX, KEY_TXT_KBD, KEY_TXT_KBD_BTN, KEY_TXT_MULTI, KEY_TXT_RICH, KEY_TXT_ROW,
    KEY_VIS_AREA, KEY_VIS_BAR, KEY_VIS_DONUT, KEY_VIS_GRID, KEY_VIS_HBAR, KEY_VIS_HDR,
    KEY_VIS_MODE, KEY_VIS_MULTI, KEY_VIS_PULSE, KEY_VIS_QR, KEY_VIS_QR_LBL, KEY_VIS_SEG_GAUGE,
    KEY_VIS_SPARK, KEY_VIS_STACK_BAR, KEY_VIS_TELEM, KEY_VIS_VU, KEY_VIS_WAVE, MonoDemoModel,
    MonoPage, SEL_DROPDOWN_ITEM_BASE, SOFTKEY_BASE, TABS, VIS_TABLE_BASE,
};

const ROLLER_MODES: &[&str] = &["Fast", "Crisp", "Eco", "Step"];
const DROPDOWN_OPTS: &[&str] = &["Direct", "Spring", "Still"];
const SPINBOX_SPEC: liuli_widgets::SpinBoxSpec<'static> =
    liuli_widgets::SpinBoxSpec::DEFAULT.with_suffix(" C");

pub fn drawer_items() -> &'static [(Key, TextRef, IconKind)] {
    &[
        (
            Key(DRAWER_ITEM_BASE),
            TextRef::Static("Home"),
            IconKind::Sliders,
        ),
        (
            Key(DRAWER_ITEM_BASE + 1),
            TextRef::Static("Gauge"),
            IconKind::Gauge,
        ),
        (
            Key(DRAWER_ITEM_BASE + 2),
            TextRef::Static("Info"),
            IconKind::Info,
        ),
    ]
}

fn compact_btn(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: &'static str,
    variant: liuli_widgets::ButtonVariant,
    t: &Theme,
) -> Result<(), BuildError> {
    ui.button(
        key,
        NodeProps {
            width: Length::Fill(1),
            text: TextRef::Static(label),
            max_lines: 1,
            ellipsis: true,
            ..t.button(variant)
        },
    )
}

pub fn build_view(m: &MonoDemoModel) -> impl Scene + '_ {
    let t = m.active_theme();
    let is_micro = m.viewport.height <= 96;
    let body_pad = if is_micro { 1 } else { 4 };
    let gap = if is_micro { 1 } else { t.spacing };
    layout(
        KEY_ROOT,
        NodeProps::new()
            .size(Length::Fill(1), Length::Fill(1))
            .bg(t.background),
        move |ui| {
            ui.column(
                KEY_SHELL,
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .padding(EdgeInsets::symmetric(body_pad, 0))
                    .gap(gap)
                    .align_cross(Align::Stretch),
                |shell| {
                    tab_strip(
                        shell,
                        KEY_TAB_BAR,
                        TABS,
                        m.page.tab_key(),
                        liuli_widgets::TabLayout::Scroll,
                        *t,
                    )?;
                    shell.stack(
                        KEY_PAGE_BODY,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1))
                            .align_cross(Align::Stretch),
                        |body| match m.page {
                            MonoPage::Ctl => build_ctl(body, m, t),
                            MonoPage::Sel => build_sel(body, m, t),
                            MonoPage::Num => build_num(body, m, t),
                            MonoPage::Clk => build_clk(body, m, t),
                            MonoPage::Txt => build_txt(body, m, t),
                            MonoPage::Vis => build_vis(body, m, t),
                            MonoPage::Nav => build_nav(body, m, t),
                        },
                    )?;
                    if m.page_slide.offset_px != 0 {
                        shell.set_offset(KEY_PAGE_BODY, m.page_slide.offset_px, 0)?;
                    }
                    Ok(())
                },
            )
        },
    )
}

fn page_scroll(
    ui: &mut Children<'_, '_>,
    t: &Theme,
    f: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.scroll_y(
        KEY_PAGE_SCROLL,
        NodeProps {
            scroll: Some(t.scroll_policy(ScrollPolicy::FREE)),
            width: Length::Fill(1),
            height: Length::Fill(1),
            accent: t.accent,
            parts: t.parts.resolve(WidgetClass::SCROLLBAR),
            ..NodeProps::new()
        },
        |sv| {
            sv.column(
                KEY_PAGE_COL,
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .padding(EdgeInsets::symmetric(1, 1))
                    .gap(2)
                    .align_cross(Align::Stretch),
                f,
            )
        },
    )
}

fn build_ctl(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    let badge_s = ui.text_fmt(format_args!("{}", m.badge_hits))?;
    let status_s = ui.text_fmt(format_args!("Tap:{} {}%", m.taps, m.progress_val))?;
    let row_props = NodeProps::new()
        .width(Length::Fill(1))
        .height(Length::Content)
        .gap(2)
        .align_cross(Align::Center);

    page_scroll(ui, t, |col| {
        col.row(KEY_CTL_ROW1, row_props, |r| {
            compact_btn(
                r,
                KEY_CTL_PRI,
                "Pri",
                liuli_widgets::ButtonVariant::Primary,
                t,
            )?;
            compact_btn(
                r,
                KEY_CTL_OUT,
                "Out",
                liuli_widgets::ButtonVariant::Outline,
                t,
            )?;
            compact_btn(
                r,
                KEY_CTL_INV,
                if m.variant.is_dark() { "D/L" } else { "L/D" },
                liuli_widgets::ButtonVariant::Ghost,
                t,
            )
        })?;
        col.row(KEY_CTL_ROW2, row_props, |r| {
            r.toggle(KEY_CTL_TOGGLE, t.toggle(m.toggle_on))?;
            r.slider(
                KEY_CTL_SLIDER,
                NodeProps {
                    width: Length::Fill(1),
                    ..t.slider(m.slider_val)
                },
            )
        })?;
        col.progress_bar(KEY_CTL_PROGRESS, t.progress_bar(m.progress_val))?;
        col.leaf(
            KEY_CTL_CURSOR,
            NodeKind::Custom,
            NodeProps::new()
                .size(Length::Fill(1), Length::Px(15))
                .bg(t.surface)
                .border(t.border, 1)
                .clickable(true)
                .focusable(true)
                .paint_mode(PaintMode::Override),
        )?;
        col.set_custom_rev(KEY_CTL_CURSOR, m.cursor_idx as u32 + 1)?;
        badge_button(
            col,
            [KEY_CTL_BADGE_STACK, KEY_CTL_BADGE_BTN, KEY_CTL_BADGE_LBL],
            TextRef::Static("Hit Badge"),
            badge_s,
            t.accent,
            *t,
        )?;
        col.row(KEY_CTL_ROW3, row_props, |r| {
            r.slider(
                KEY_CTL_TICKED,
                NodeProps {
                    width: Length::Fill(1),
                    paint_mode: PaintMode::Override,
                    ..t.slider(m.ticked_val)
                },
            )?;
            arc_knob(
                r,
                KEY_CTL_KNOB,
                28,
                0..=100,
                m.knob_val,
                5,
                TextRef::Static("K"),
                *t,
            )
        })?;
        col.row(KEY_CTL_ROW4, row_props, |r| {
            spinner(r, KEY_CTL_SPINNER, 22, m.spinner_phase_ms(), *t)?;
            gauge(
                r,
                KEY_CTL_GAUGE,
                GaugeSpec {
                    min: 0,
                    max: 100,
                    value: m.progress_val,
                    ticks: 5,
                    diameter: 30,
                    label: TextRef::Static("G"),
                },
                *t,
            )?;
            r.label(KEY_CTL_STATUS_LBL, t.caption().text(status_s))
        })
    })
}

fn build_sel(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    let hdr_s = ui.text_fmt(format_args!("Pulls:{}", m.refreshes))?;
    ui.stack(
        KEY_SEL_STACK,
        NodeProps::new()
            .size(Length::Fill(1), Length::Fill(1))
            .align_cross(Align::Stretch),
        |st| {
            st.scroll_y(
                KEY_SEL_SCROLL,
                NodeProps {
                    scroll: Some(t.scroll_policy(ScrollPolicy::FREE)),
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    accent: t.accent,
                    parts: t.parts.resolve(WidgetClass::SCROLLBAR),
                    ..NodeProps::new()
                },
                |sv| {
                    sv.column(
                        KEY_SEL_COL,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .padding(EdgeInsets::symmetric(1, 1))
                            .gap(2)
                            .align_cross(Align::Stretch),
                        |col| {
                            m.pull.indicator_view(
                                col,
                                KEY_SEL_PULL,
                                KEY_SEL_PULL_LBL,
                                TextRef::Static("Pull"),
                                TextRef::Static("Sync"),
                                *t,
                            )?;
                            m.header.view(
                                col,
                                KEY_SEL_COLLAPSE,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .bg(t.surface)
                                    .border(t.border, 1)
                                    .padding(EdgeInsets::symmetric(4, 1)),
                                |hcol, _p| {
                                    hcol.label(KEY_SEL_COLLAPSE_LBL, t.caption().text(hdr_s))
                                },
                            )?;
                            checkbox(
                                col,
                                KEY_SEL_CHECK,
                                TextRef::Static("1-bit Mode"),
                                m.checked,
                                *t,
                            )?;
                            col.row(
                                KEY_SEL_RADIO_ROW,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .gap(2),
                                |r| {
                                    r.column(
                                        Key(219),
                                        NodeProps::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Content),
                                        |c| {
                                            radio(
                                                c,
                                                KEY_SEL_RADIO_A,
                                                TextRef::Static("R1"),
                                                m.radio_idx == 0,
                                                *t,
                                            )
                                        },
                                    )?;
                                    r.column(
                                        Key(218),
                                        NodeProps::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Content),
                                        |c| {
                                            radio(
                                                c,
                                                KEY_SEL_RADIO_B,
                                                TextRef::Static("R2"),
                                                m.radio_idx == 1,
                                                *t,
                                            )
                                        },
                                    )
                                },
                            )?;
                            dropdown(
                                col,
                                KEY_SEL_DROPDOWN_WRAP,
                                KEY_SEL_DROPDOWN_TRIG,
                                KEY_SEL_DROPDOWN_LIST,
                                SEL_DROPDOWN_ITEM_BASE,
                                DROPDOWN_OPTS,
                                m.dropdown,
                                *t,
                            )?;
                            roller(
                                col,
                                KEY_SEL_ROLLER,
                                Length::Fill(1),
                                36,
                                ROLLER_MODES,
                                m.roller,
                                *t,
                            )?;
                            m.swipe.view(
                                col,
                                KEY_SEL_SWIPE,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .bg(t.surface)
                                    .border(t.border, 1)
                                    .padding(EdgeInsets::symmetric(4, 2)),
                                |card| {
                                    card.button(
                                        KEY_SEL_SWIPE_BTN,
                                        NodeProps {
                                            text: TextRef::Static("Swipe Card ->"),
                                            ..t.ghost_button()
                                        },
                                    )
                                },
                            )?;
                            if col.optional(m.swipe.is_fully_dismissed()) {
                                compact_btn(
                                    col,
                                    KEY_SEL_SWIPE_RESET,
                                    "Restore Card",
                                    liuli_widgets::ButtonVariant::Outline,
                                    t,
                                )?;
                            }
                            Ok(())
                        },
                    )
                },
            )?;
            st.leaf(
                KEY_SEL_GLOW,
                NodeKind::Custom,
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .paint_mode(PaintMode::Override),
            )?;
            let (top_g, bot_g) = m.glow.intensity();
            st.set_custom_rev(KEY_SEL_GLOW, (u32::from(top_g) << 16) | u32::from(bot_g))
        },
    )
}

fn build_num(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    page_scroll(ui, t, |col| {
        col.row(
            KEY_NUM_HDR,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(2),
            |r| {
                compact_btn(
                    r,
                    KEY_NUM_MODE,
                    if m.num_sub == 0 { "Grp:Val" } else { "Grp:Net" },
                    liuli_widgets::ButtonVariant::Outline,
                    t,
                )?;
                compact_btn(
                    r,
                    KEY_NUM_SEG,
                    "Seg>",
                    liuli_widgets::ButtonVariant::Ghost,
                    t,
                )
            },
        )?;
        if m.num_sub == 0 {
            spin_box(col, KEY_NUM_SPIN, m.spin, Length::Fill(1), *t)?;
            range_slider(col, KEY_NUM_RANGE, m.range, Length::Fill(1), *t)?;
            color_temp_slider(col, KEY_NUM_KELVIN, m.kelvin, 2700, 6500, *t)
        } else {
            pin_input(col, KEY_NUM_PIN, &m.pin, Length::Fill(1), *t)?;
            ipv4_input(col, KEY_NUM_IPV4, m.ipv4, Length::Fill(1), *t)?;
            hex_input(col, KEY_NUM_HEX, m.hex, Length::Fill(1), *t)
        }
    })
}

fn build_clk(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    let picker_h = if m.viewport.height <= 96 { 18 } else { 76 };
    let cal_h = if m.viewport.height <= 96 { 96 } else { 130 };
    page_scroll(ui, t, |col| {
        col.row(
            KEY_CLK_HDR,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(2),
            |r| {
                compact_btn(
                    r,
                    KEY_CLK_MODE,
                    if m.clk_sub == 0 { "Pickers" } else { "Month" },
                    liuli_widgets::ButtonVariant::Outline,
                    t,
                )?;
                compact_btn(
                    r,
                    KEY_CLK_SEG,
                    "Field>",
                    liuli_widgets::ButtonVariant::Ghost,
                    t,
                )
            },
        )?;
        if m.clk_sub == 0 {
            date_picker(col, KEY_CLK_DATE, m.date, Length::Fill(1), picker_h, *t)?;
            time_picker(col, KEY_CLK_TIME, m.time, Length::Fill(1), picker_h, *t)?;
            duration_picker(col, KEY_CLK_DUR, m.dur, Length::Fill(1), *t)?;
            weekday_repeat(col, KEY_CLK_REPEAT, m.repeat, Length::Fill(1), *t)
        } else {
            calendar(col, KEY_CLK_CAL, m.cal, Length::Fill(1), cal_h, *t)
        }
    })
}

fn build_txt(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    page_scroll(ui, t, |col| {
        col.row(
            KEY_TXT_ROW,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(2)
                .align_cross(Align::Center),
            |r| {
                r.column(
                    Key(509),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content),
                    |c| {
                        text_box_with_focus(c, KEY_TXT_BOX, &m.editor, "Type...", m.kbd_open, *t)?;
                        c.style_parts(KEY_TXT_BOX, mono::input_parts())
                    },
                )?;
                r.button(
                    KEY_TXT_KBD_BTN,
                    NodeProps {
                        width: Length::Px(34),
                        text: TextRef::Static(if m.kbd_open { "Hide" } else { "Kbd" }),
                        ..t.outline_button()
                    },
                )
            },
        )?;
        if col.optional(m.kbd_open) {
            let kbd_h = if m.viewport.height <= 96 { 46 } else { 112 };
            soft_keyboard(col, KEY_TXT_KBD, &m.ime, kbd_h, *t)?;
        }
        multi_line_editor(col, KEY_TXT_MULTI, Length::Fill(1), 28, &m.multi, *t)?;
        rich_text(col, KEY_TXT_RICH, Length::Fill(1), 16, *t)
    })
}

fn build_vis(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    let mode_lbl = match m.vis_mode {
        0 => "0:Wave",
        1 => "1:Area",
        2 => "2:Telem",
        3 => "3:Bars",
        4 => "4:Donut",
        _ => "5:QR",
    };
    let qr_lbl = ui.text_fmt(format_args!("LIULI-U545 v{}", crate::U545_QR.version()))?;
    page_scroll(ui, t, |col| {
        col.row(
            KEY_VIS_HDR,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(2),
            |r| {
                compact_btn(
                    r,
                    KEY_VIS_MODE,
                    mode_lbl,
                    liuli_widgets::ButtonVariant::Outline,
                    t,
                )?;
                compact_btn(
                    r,
                    KEY_VIS_PULSE,
                    "Sample+",
                    liuli_widgets::ButtonVariant::Ghost,
                    t,
                )
            },
        )?;
        match m.vis_mode {
            0 => {
                let mut spark_samples = [0i16; 16];
                let spark_len = m.wave.len().min(spark_samples.len());
                for (i, slot) in spark_samples[..spark_len].iter_mut().enumerate() {
                    *slot = m.wave.sample_at(i).unwrap_or(0);
                }
                col.sparkline(
                    KEY_VIS_SPARK,
                    &spark_samples[..spark_len],
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(18),
                        bg: Some(t.surface),
                        accent: t.accent,
                        border_color: Some(t.border),
                        border_width: 1,
                        parts: t.parts.resolve(WidgetClass::SPARKLINE),
                        ..NodeProps::new()
                    },
                )?;
                col.custom(
                    KEY_VIS_WAVE,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(26))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )?;
                col.set_custom_rev(KEY_VIS_WAVE, m.wave.revision())?;
                col.custom(
                    KEY_VIS_VU,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(14))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )
            }
            1 => {
                col.custom(
                    KEY_VIS_AREA,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(32))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )?;
                col.custom(
                    KEY_VIS_MULTI,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(32))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )
            }
            2 => col.custom(
                KEY_VIS_TELEM,
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(34))
                    .bg(t.surface)
                    .fg(t.text)
                    .accent(t.accent)
                    .border(t.border, 1),
            ),
            3 => {
                col.custom(
                    KEY_VIS_BAR,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(26))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )?;
                col.custom(
                    KEY_VIS_STACK_BAR,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(26))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )?;
                col.custom(
                    KEY_VIS_HBAR,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(28))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )?;
                col.custom(
                    KEY_VIS_GRID,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(26))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )
            }
            4 => {
                col.row(
                    Key(619),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(2),
                    |r| {
                        r.custom(
                            KEY_VIS_DONUT,
                            NodeProps::new()
                                .width(Length::Px(46))
                                .height(Length::Px(36))
                                .bg(t.surface)
                                .fg(t.text)
                                .accent(t.accent)
                                .border(t.border, 1),
                        )?;
                        r.custom(
                            KEY_VIS_SEG_GAUGE,
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(36))
                                .bg(t.surface)
                                .fg(t.text)
                                .accent(t.accent)
                                .border(t.border, 1),
                        )
                    },
                )?;
                data_table(
                    col,
                    VIS_TABLE_BASE,
                    &[
                        TableColumn::new("CH", Length::Fill(1), TextAlign::Start),
                        TableColumn::new("VAL", Length::Px(36), TextAlign::End),
                    ],
                    &[&["SPI1", "40MHz"], &["I2C1", "400k"]],
                    m.table_sel,
                    14,
                    *t,
                )
            }
            _ => col.row(
                Key(642),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(4)
                    .align_cross(Align::Center),
                |r| {
                    qr_code(r, KEY_VIS_QR, &crate::U545_QR, 44, t)?;
                    r.label(
                        KEY_VIS_QR_LBL,
                        NodeProps {
                            width: Length::Fill(1),
                            wrap: WrapMode::Word,
                            text: qr_lbl,
                            ..t.caption()
                        },
                    )
                },
            ),
        }
    })
}

fn build_nav(ui: &mut Children<'_, '_>, m: &MonoDemoModel, t: &Theme) -> Result<(), BuildError> {
    m.drawer.view(
        ui,
        [
            KEY_NAV_DRAWER_WRAP,
            KEY_NAV_DRAWER_OV,
            KEY_NAV_DRAWER_PANEL,
            KEY_NAV_DRAWER_BODY,
        ],
        drawer_items(),
        m.viewport.width as u16,
        *t,
        |content| {
            content.row(
                KEY_NAV_HDR,
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(2),
                |r| {
                    compact_btn(
                        r,
                        KEY_NAV_MODE,
                        if m.nav_sub == 0 { "Vw:Menu" } else { "Vw:HMI" },
                        liuli_widgets::ButtonVariant::Outline,
                        t,
                    )?;
                    compact_btn(
                        r,
                        KEY_NAV_OPEN_SHEET,
                        "Sht",
                        liuli_widgets::ButtonVariant::Ghost,
                        t,
                    )?;
                    compact_btn(
                        r,
                        KEY_NAV_OPEN_DRAWER,
                        "Drw",
                        liuli_widgets::ButtonVariant::Ghost,
                        t,
                    )?;
                    compact_btn(
                        r,
                        KEY_NAV_OPEN_TOAST,
                        "Tst",
                        liuli_widgets::ButtonVariant::Ghost,
                        t,
                    )
                },
            )?;
            if m.nav_sub == 0 {
                crate::with_nav_menu(m.progress_val, m.variant, |menu| {
                    content.show(menu.component(&m.menu, t))
                })?;
            } else {
                page_scroll(content, t, |col| {
                    banner(
                        col,
                        BANNER_BASE,
                        BannerKind::Warning,
                        TextRef::Static("I2C Sync"),
                        Some(TextRef::Static("Max")),
                        *t,
                    )?;
                    form_row(
                        col,
                        FORM_BASE,
                        FormRowSpec::new(TextRef::Static("Turbo")).with_compact(true),
                        *t,
                        |r| r.toggle(KEY_NAV_FORM_TOGGLE, t.toggle(m.form_opt)),
                    )?;
                    accordion_header(
                        col,
                        KEY_NAV_ACCORDION,
                        TextRef::Static("Bus Tree"),
                        Some(TextRef::Static("2 ch")),
                        m.accordion_open,
                        *t,
                    )?;
                    if col.optional(m.accordion_open) {
                        col.label(
                            KEY_NAV_ACCORDION_LBL,
                            t.caption().text(TextRef::Static("SPI + I2C1")),
                        )?;
                    }
                    tree_row(
                        col,
                        KEY_NAV_TREE,
                        TreeNodeSpec::new(TextRef::Static("SSD1306"), 1)
                            .with_children(true, m.tree_expanded)
                            .with_selected(true),
                        *t,
                    )?;
                    wizard_steps(col, KEY_NAV_WIZARD, &["1", "2", "3"], m.wizard_step, 18, *t)?;
                    softkey_bar(
                        col,
                        SOFTKEY_BASE,
                        &["F1", "Ok", "Esc"],
                        Some(m.softkey_sel),
                        *t,
                    )?;
                    empty_state(
                        col,
                        EMPTY_BASE,
                        IconKind::Info,
                        TextRef::Static("Idle"),
                        TextRef::Static("Ready"),
                        Some(TextRef::Static("Step0")),
                        *t,
                    )
                })?;
            }

            m.sheet.view(
                content,
                [KEY_NAV_SHEET_OV, KEY_NAV_SHEET_PANEL, KEY_NAV_SHEET_HANDLE],
                m.viewport.width as u16,
                *t,
                |panel| {
                    let s = panel.text_fmt(format_args!("Sheet Lvl {}%", m.progress_val))?;
                    panel.label(KEY_NAV_SHEET_VAL, t.caption().text(s))?;
                    compact_btn(
                        panel,
                        KEY_NAV_SHEET_CLOSE,
                        "Close Sheet",
                        liuli_widgets::ButtonVariant::Primary,
                        t,
                    )
                },
            )?;
            if content.optional(m.toast.is_mounted()) {
                content.overlay(
                    KEY_NAV_TOAST_OV,
                    m.toast.policy(OverlayPolicy::LightDismiss),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .stack_align(StackAlign::BottomCenter)
                        .padding(EdgeInsets::all(4)),
                    |ov| {
                        ov.button(
                            KEY_NAV_TOAST_BTN,
                            NodeProps {
                                text: TextRef::Static("Saved! (Tap)"),
                                ..t.primary_button()
                            },
                        )?;
                        m.toast.apply_toast(ov, KEY_NAV_TOAST_BTN)
                    },
                )?;
            }
            Ok(())
        },
    )
}

pub fn paint_model(
    m: &MonoDemoModel,
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let t = m.active_theme();
    let mono = t.is_monochrome();
    let s0 = ChartSeries {
        name: "A",
        color: props.accent,
        values: &[22, 48, 70, 52, 86, 68],
    };
    let s1 = ChartSeries {
        name: "B",
        color: props.fg,
        values: &[35, 30, 44, 60, 50, 74],
    };
    match key {
        KEY_CTL_CURSOR => {
            let sz = canvas.size();
            let col_w = (sz.width / 3).max(20);
            for (i, lbl) in ["SYS", "BUS", "DMA"].iter().enumerate() {
                canvas.text(
                    Rect::new(
                        4 + i as i32 * col_w as i32,
                        2,
                        col_w.saturating_sub(4),
                        sz.height,
                    ),
                    lbl,
                    props.fg,
                    FontId::Small12,
                    TextAlign::Start,
                )?;
            }
            m.cursor
                .paint_invert(1, sz.height.saturating_sub(2), true, 1, canvas)
        }
        KEY_CTL_TICKED => paint_ticked_slider(props, canvas.state, 5, canvas).map(|_| ()),
        KEY_CTL_KNOB => paint_arc_knob(props, canvas.state, canvas),
        KEY_CTL_SPINNER => paint_spinner(m.spinner_phase_ms(), props, canvas),
        KEY_CTL_GAUGE => paint_gauge(
            GaugeSpec {
                min: 0,
                max: 100,
                value: m.progress_val,
                ticks: 5,
                diameter: 30,
                label: TextRef::Static("G"),
            },
            props,
            canvas,
        ),
        KEY_SEL_CHECK => paint_checkbox(props, canvas.state, canvas),
        KEY_SEL_RADIO_A | KEY_SEL_RADIO_B => paint_radio(props, canvas.state, canvas),
        KEY_SEL_ROLLER => paint_roller(ROLLER_MODES, m.roller, props, canvas.state, canvas),
        KEY_SEL_GLOW => {
            let (top_p, bot_p) = m.glow.intensity();
            paint_overscroll_glow(canvas, canvas.size(), t.accent, top_p, bot_p)
        }
        KEY_NUM_SPIN => paint_spin_box(m.spin, SPINBOX_SPEC, props, canvas.state, canvas),
        KEY_NUM_RANGE => paint_range_slider(m.range, props, canvas.state, canvas),
        KEY_NUM_KELVIN => paint_color_temp_slider(props, canvas.state, canvas),
        KEY_NUM_PIN => paint_pin_input(&m.pin, props, canvas.state, canvas),
        KEY_NUM_IPV4 => paint_ipv4_input(m.ipv4, props, canvas.state, canvas),
        KEY_NUM_HEX => paint_hex_input(m.hex, props, canvas.state, canvas),
        KEY_CLK_DATE => paint_date_picker(m.date, props, canvas.state, canvas),
        KEY_CLK_TIME => paint_time_picker(m.time, props, canvas.state, canvas),
        KEY_CLK_DUR => paint_duration_picker(m.dur, props, canvas.state, canvas),
        KEY_CLK_REPEAT => paint_weekday_repeat(m.repeat, None, props, canvas.state, canvas),
        KEY_CLK_CAL => paint_calendar(m.cal, props, canvas.state, canvas),
        KEY_TXT_BOX => paint_text_box(
            &m.editor,
            "Type...",
            props,
            canvas.state,
            Some(crate::MONO_FONTS.body16()),
            canvas,
        ),
        KEY_TXT_KBD => paint_soft_keyboard(&m.ime, &crate::ACTIVE_IME_DICT, props, t, canvas),
        KEY_TXT_MULTI => paint_multi_line_editor(&m.multi, props, canvas.state, canvas),
        KEY_TXT_RICH => {
            let spans = [
                TextSpan::badge("OK", t.on_accent, props.accent),
                TextSpan::new(" Node ").with_bold(true),
                TextSpan::new("v1").with_underline(true).with_link(1),
            ];
            paint_rich_text_with(
                &spans,
                RichTextOptions::DEFAULT.with_mono(mono),
                props,
                canvas,
            )
        }
        KEY_VIS_WAVE => paint_waveform(&m.wave, -100, 100, true, mono, props, canvas),
        KEY_VIS_VU => paint_vu_meter(72, 100, 88, 10, false, mono, props, canvas),
        KEY_VIS_AREA => paint_area_chart(s0, ChartAxisSpec::DEFAULT.with_mono(mono), props, canvas),
        KEY_VIS_MULTI => paint_multi_line_chart(&[s0, s1], 0, 100, props, canvas),
        KEY_VIS_TELEM => paint_telemetry_chart(
            &[s0, s1],
            ChartAxisSpec::DEFAULT
                .with_auto_range(true)
                .with_unit("%")
                .with_mono(mono),
            Some(ThresholdBand::new(props.fg).with_upper(80).with_lower(25)),
            ChartCursor {
                sample_index: Some(4),
            },
            props,
            canvas,
        ),
        KEY_VIS_BAR => paint_bar_chart(&[s0, s1], 0, 100, props, canvas),
        KEY_VIS_STACK_BAR => paint_stacked_bar_chart(&[s0, s1], 160, mono, props, canvas),
        KEY_VIS_HBAR => paint_horizontal_bar_chart(
            &[
                HBarItem {
                    label: "IO",
                    value: 68,
                    color: props.accent,
                },
                HBarItem {
                    label: "RAM",
                    value: 42,
                    color: props.fg,
                },
            ],
            100,
            "%",
            mono,
            props,
            canvas,
        ),
        KEY_VIS_GRID => paint_status_grid(
            2,
            3,
            &[15, 50, 95, 25, 75, 40],
            0,
            100,
            props.fg,
            props.accent,
            mono,
            props,
            canvas,
        ),
        KEY_VIS_DONUT => paint_donut_chart(
            &[
                DonutSlice {
                    label: "A",
                    value: 60,
                    color: props.accent,
                },
                DonutSlice {
                    label: "B",
                    value: 40,
                    color: props.fg,
                },
            ],
            55,
            "60%",
            mono,
            props,
            canvas,
        ),
        KEY_VIS_SEG_GAUGE => paint_segmented_arc_gauge(6, 8, 5, 7, mono, "75%", props, canvas),
        KEY_VIS_QR => paint_qr_code(&crate::U545_QR, 1, props, canvas),
        KEY_NAV_TREE => paint_tree_row(
            TreeNodeSpec::new(TextRef::Static("SSD1306"), 1)
                .with_children(true, m.tree_expanded)
                .with_selected(true),
            props,
            canvas.state,
            canvas,
        ),
        KEY_NAV_WIZARD => paint_wizard_steps(&["1", "2", "3"], m.wizard_step, 0, props, canvas),
        _ => Ok(()),
    }
}
