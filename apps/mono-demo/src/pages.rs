use crate::{
    ClockInputs, ControlInputs, Inputs, NavInputs, NumberInputs, SelectionInputs, TextInputs,
    VisInputs,
};
use liuli::prelude::*;
use liuli_themes::mono;
use liuli_widgets::{
    BannerKind, ChartAxisSpec, ChartCursor, ChartSeries, DonutSlice, FormRowSpec, GaugeSpec,
    HBarItem, RichTextOptions, TableColumn, TextSpan, Theme, ThemedUi, ThresholdBand, TreeNodeSpec,
    WidgetClass, accordion_header, arc_knob, badge_button, banner, calendar, checkbox,
    color_temp_slider, date_picker, dropdown, duration_picker, empty_state, form_row, gauge,
    hex_input, ipv4_input, multi_line_editor, paint_area_chart, paint_bar_chart, paint_calendar,
    paint_date_picker, paint_donut_chart, paint_duration_picker, paint_hex_input,
    paint_horizontal_bar_chart, paint_ipv4_input, paint_multi_line_chart, paint_multi_line_editor,
    paint_pin_input, paint_qr_code, paint_range_slider, paint_rich_text_with, paint_roller,
    paint_segmented_arc_gauge, paint_soft_keyboard, paint_spin_box, paint_stacked_bar_chart,
    paint_status_grid, paint_telemetry_chart, paint_text_box, paint_time_picker, paint_vu_meter,
    paint_waveform, paint_weekday_repeat, pin_input, qr_code, radio, range_slider, rich_text,
    roller, soft_keyboard, softkey_bar, spin_box, spinner, tabs::tab_strip, ticked_slider,
    time_picker, tree_row, weekday_repeat, wizard_steps,
};

use crate::{
    BANNER_BASE, CTL_CURSOR_SLOT_BASE, DRAWER_ITEM_BASE, EMPTY_BASE, FORM_BASE, KEY_CLK_CAL,
    KEY_CLK_DATE, KEY_CLK_DUR, KEY_CLK_HDR, KEY_CLK_MODE, KEY_CLK_REPEAT, KEY_CLK_SEG,
    KEY_CLK_TIME, KEY_CTL_BADGE_BTN, KEY_CTL_BADGE_LBL, KEY_CTL_BADGE_STACK, KEY_CTL_CURSOR,
    KEY_CTL_CURSOR_ROW, KEY_CTL_CURSOR_STACK, KEY_CTL_GAUGE, KEY_CTL_INV, KEY_CTL_KNOB,
    KEY_CTL_OUT, KEY_CTL_PRI, KEY_CTL_PROGRESS, KEY_CTL_ROW1, KEY_CTL_ROW2, KEY_CTL_ROW3,
    KEY_CTL_ROW4, KEY_CTL_SLIDER, KEY_CTL_SPINNER, KEY_CTL_STATUS_LBL, KEY_CTL_TICKED,
    KEY_CTL_TOGGLE, KEY_NAV_ACCORDION, KEY_NAV_ACCORDION_LBL, KEY_NAV_DRAWER_BODY,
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

pub(crate) const ROLLER_MODES: &[&str] = &["Fast", "Crisp", "Eco", "Step"];
const DROPDOWN_OPTS: &[&str] = &["Direct", "Spring", "Still"];
const BADGE: Output = text_output!([n = ControlInputs::Badge.source()], "{n}");
const STATUS: Output = text_output!(
    [
        n = ControlInputs::Taps.source(),
        p = Inputs::Progress.source()
    ],
    "Tap:{n} {p}%"
);
const TOGGLE: Output = output!(
    checked(NodeKind::Toggle),
    [on = ControlInputs::Toggle.source()],
    on
);
const PROGRESS: Output = output!(
    value(NodeKind::ProgressBar),
    [n = Inputs::Progress.source()],
    n
);
const GAUGE: Output = output!(value(NodeKind::Custom), [n = Inputs::Progress.source()], n);
const SPINNER: Output = output!(widget(NodeKind::Custom), [ref clock=Inputs::Spinner.source()], {
    let (start, sweep) = liuli_widgets::data::spinner_arc(clock.phase_ms(), false);
    LeafUpdate::new().value(start).range(0, sweep)
});
const CURSOR: Output = output!(
    widget(NodeKind::Custom),
    [n = ControlInputs::Cursor.source()],
    LeafUpdate::new().revision(n as u32 + 1)
);
const SPIN: Output = output!(
    widget(NodeKind::Custom),
    [ref state = NumberInputs::Spin.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(state.active_segment())
);
const RANGE: Output = output!(
    widget(NodeKind::Custom),
    [ref state = NumberInputs::Range.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_segment()))
);
const PIN: Output = output!(
    widget(NodeKind::Custom),
    [ref state = NumberInputs::Pin.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.len().min(3) as u8))
);
const IP: Output = output!(
    widget(NodeKind::Custom),
    [ref state = NumberInputs::Ip.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_segment()))
);
const HEX: Output = output!(
    widget(NodeKind::Custom),
    [ref state = NumberInputs::Hex.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_nibble.min(state.nibbles.saturating_sub(1))))
);
const REPEAT: Output = output!(
    widget(NodeKind::Custom),
    [ref state = ClockInputs::Repeat.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_segment()))
);
const CALENDAR: Output = output!(
    widget(NodeKind::Custom),
    [ref state = ClockInputs::Calendar.source()],
    LeafUpdate::new().revision(state.revision())
);
const DATE: Output = output!(
    widget(NodeKind::Custom),
    [ref state = ClockInputs::Date.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_field))
);
const TIME: Output = output!(
    widget(NodeKind::Custom),
    [ref state = ClockInputs::Time.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_field))
);
const DURATION: Output = output!(
    widget(NodeKind::Custom),
    [ref state = ClockInputs::Duration.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .segment(Some(state.active_field))
);
const TEXTBOX: Output = output!(
    widget(NodeKind::Custom),
    [ref state = TextInputs::Ime.source()],
    LeafUpdate::new()
        .revision(state.editor.revision())
        .text(format_args!("{}", state.editor.display_or("Type...")))
);
const KEYBOARD: Output = output!(
    widget(NodeKind::Custom),
    [ref state = TextInputs::Ime.source()],
    LeafUpdate::new().revision(state.ime.revision())
);
const MULTILINE: Output = output!(
    widget(NodeKind::Custom),
    [ref state = TextInputs::Multi.source()],
    LeafUpdate::new()
        .revision(state.revision())
        .text(format_args!("{}", state.text()))
);
const SLIDER: Output = output!(
    value(NodeKind::Slider),
    [n = ControlInputs::Slider.source()],
    n
);
const TICKED: Output = output!(
    value(NodeKind::Slider),
    [n = ControlInputs::Ticked.source()],
    n
);
const KNOB: Output = output!(
    value(NodeKind::Custom),
    [n = ControlInputs::Knob.source()],
    n
);
const KELVIN: Output = output!(
    value(NodeKind::Custom),
    [n = NumberInputs::Kelvin.source()],
    n
);
const CHECKED: Output = output!(
    checked(NodeKind::Custom),
    [x = SelectionInputs::Checked.source()],
    x
);
const RADIO_A: Output = output!(
    checked(NodeKind::Custom),
    [n = SelectionInputs::Radio.source()],
    n == 0
);
const RADIO_B: Output = output!(
    checked(NodeKind::Custom),
    [n = SelectionInputs::Radio.source()],
    n == 1
);
fn nav_tree(expanded: bool) -> TreeNodeSpec {
    TreeNodeSpec::new(TextRef::Static("SSD1306"), 1)
        .with_children(true, expanded)
        .with_selected(true)
}
const TREE: Output = output!(
    widget(NodeKind::Custom),
    [expanded = NavInputs::Tree.source()],
    LeafUpdate::new().series(nav_tree(expanded).series())
);
const fn softkey<const I: usize>() -> Output {
    output!(widget(NodeKind::Button), [which=NavInputs::Softkey.source(), ref theme=crate::ACTIVE_THEME], {
        let active = I == which;
        let (bg, fg) = liuli_widgets::hmi::softkey_colors(theme, active);
        LeafUpdate::new().checked(active).palette(Palette{background:Some(bg), foreground:fg, accent: NodeProps::new().accent})
    })
}
const SOFTKEYS: [&Output; 3] = [&softkey::<0>(), &softkey::<1>(), &softkey::<2>()];
pub(super) const TABLE: liuli_widgets::SelectableTable =
    liuli_widgets::selectable_table!(VIS_TABLE_BASE, 2, VisInputs::SelectedRow.source());
const SAMPLES: Output =
    output!(samples, [ref wave=VisInputs::Wave.source()], |dst: &mut [i16]|wave.copy_ordered(dst));
const WAVE: Output = output!(
    widget(NodeKind::Custom),
    [ref wave = VisInputs::Wave.source()],
    LeafUpdate::new().revision(wave.revision())
);
const FORM: Output = output!(
    checked(NodeKind::Toggle),
    [on = NavInputs::Form.source()],
    on
);
const STEP: Output = output!(
    value(NodeKind::Custom),
    [n = NavInputs::Step.source()],
    i16::from(n)
);
const SHEET_LEVEL: Output = text_output!([n = Inputs::Progress.source()], "Sheet Lvl {n}%");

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
        t.button(variant)
            .width(Length::Fill(1))
            .text(TextRef::Static(label))
            .max_lines(1)
            .ellipsis(EllipsisMode::End),
    )
}

pub fn build_view(
    m: &MonoDemoModel,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    let t = m.active_theme();
    let is_micro = liuli_widgets::ViewportClass::from_size(m.viewport).is_micro();
    let body_pad = if is_micro { 1 } else { 4 };
    let gap = if is_micro { 1 } else { t.spacing() };
    layout(
        KEY_ROOT,
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .bg(t.background)
            .monochrome(t.is_monochrome()),
        move |ui| {
            ui.column(
                KEY_SHELL,
                Props::new()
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
                        t,
                    )?;
                    shell.stack(
                        KEY_PAGE_BODY,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1))
                            .align_cross(Align::Stretch),
                        |body| match body
                            .variant_with(m.page, MonoPage::ALL.len(), |i| MonoPage::ALL[i])
                        {
                            MonoPage::Ctl => build_ctl(body, m, t, values),
                            MonoPage::Sel => build_sel(body, m, t, values),
                            MonoPage::Num => build_num(body, m, t, values),
                            MonoPage::Clk => build_clk(body, m, t, values),
                            MonoPage::Txt => build_txt(body, m, t, values),
                            MonoPage::Vis => build_vis(body, m, t, values),
                            MonoPage::Nav => build_nav(body, m, t, values),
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
    .build(out)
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
                Props::new()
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

fn build_ctl(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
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
            r.output(KEY_CTL_TOGGLE, t.toggle(false), values, &TOGGLE)?;
            r.output(
                KEY_CTL_SLIDER,
                NodeProps {
                    width: Length::Fill(1),
                    ..t.slider(0)
                },
                values,
                &SLIDER,
            )
        })?;
        col.output(KEY_CTL_PROGRESS, t.progress_bar(0), values, &PROGRESS)?;
        col.stack(
            KEY_CTL_CURSOR_STACK,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Px(u32::from(t.density.control_height.max(15))))
                .align_cross(Align::Stretch),
            |st| {
                st.row(
                    KEY_CTL_CURSOR_ROW,
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .padding(EdgeInsets::symmetric(2, 0))
                        .gap(4)
                        .align_cross(Align::Center),
                    |r| {
                        for (idx, lbl) in ["SYS", "BUS", "DMA"].iter().enumerate() {
                            r.label(
                                Key(CTL_CURSOR_SLOT_BASE + idx as u32),
                                Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .fg(t.text)
                                    .font(FontId::Small12)
                                    .text_align(TextAlign::Center)
                                    .text(TextRef::Static(lbl)),
                            )?;
                        }
                        Ok(())
                    },
                )?;
                st.leaf(
                    KEY_CTL_CURSOR,
                    NodeKind::Custom,
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .fg(t.text)
                        .accent(t.accent)
                        .clickable(true)
                        .focusable(true),
                )?;
                st.bind_output(KEY_CTL_CURSOR, values, &CURSOR)
            },
        )?;
        badge_button(
            col,
            [KEY_CTL_BADGE_STACK, KEY_CTL_BADGE_BTN, KEY_CTL_BADGE_LBL],
            TextRef::Static("Hit Badge"),
            TextRef::Static(""),
            t.accent,
            t,
        )?;
        col.bind_output(KEY_CTL_BADGE_LBL, values, &BADGE)?;
        col.row(KEY_CTL_ROW3, row_props, |r| {
            ticked_slider(r, KEY_CTL_TICKED, 0..=100, 0, 10, 5, t)?;
            r.bind_output(KEY_CTL_TICKED, values, &TICKED)?;
            arc_knob(r, KEY_CTL_KNOB, 28, 0..=100, 0, 5, TextRef::Static("K"), t)?;
            r.bind_output(KEY_CTL_KNOB, values, &KNOB)
        })?;
        col.row(KEY_CTL_ROW4, row_props, |r| {
            spinner(r, KEY_CTL_SPINNER, 22, m.spinner_phase_ms(), t)?;
            if !t.motion.reduced {
                r.bind_output(KEY_CTL_SPINNER, values, &SPINNER)?;
            }
            gauge(
                r,
                KEY_CTL_GAUGE,
                GaugeSpec {
                    min: 0,
                    max: 100,
                    value: 0,
                    ticks: 5,
                    diameter: 30,
                    label: TextRef::Static("G"),
                },
                t,
            )?;
            r.bind_output(KEY_CTL_GAUGE, values, &GAUGE)?;
            r.output(KEY_CTL_STATUS_LBL, t.caption(), values, &STATUS)
        })
    })
}

fn build_sel(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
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
                        Props::new()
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
                                t,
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
                                    ThemedUi::new(hcol, t).caption(KEY_SEL_COLLAPSE_LBL, hdr_s)
                                },
                            )?;
                            checkbox(col, KEY_SEL_CHECK, TextRef::Static("1-bit Mode"), false, t)?;
                            col.bind_output(KEY_SEL_CHECK, values, &CHECKED)?;
                            col.row(
                                KEY_SEL_RADIO_ROW,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .gap(2),
                                |r| {
                                    r.column(
                                        Key(219),
                                        Props::new().width(Length::Fill(1)).height(Length::Content),
                                        |c| {
                                            radio(
                                                c,
                                                KEY_SEL_RADIO_A,
                                                TextRef::Static("R1"),
                                                false,
                                                t,
                                            )?;
                                            c.bind_output(KEY_SEL_RADIO_A, values, &RADIO_A)
                                        },
                                    )?;
                                    r.column(
                                        Key(218),
                                        Props::new().width(Length::Fill(1)).height(Length::Content),
                                        |c| {
                                            radio(
                                                c,
                                                KEY_SEL_RADIO_B,
                                                TextRef::Static("R2"),
                                                false,
                                                t,
                                            )?;
                                            c.bind_output(KEY_SEL_RADIO_B, values, &RADIO_B)
                                        },
                                    )
                                },
                            )?;
                            dropdown(
                                col,
                                [
                                    KEY_SEL_DROPDOWN_TRIG,
                                    KEY_SEL_DROPDOWN_WRAP,
                                    KEY_SEL_DROPDOWN_LIST,
                                ],
                                SEL_DROPDOWN_ITEM_BASE,
                                DROPDOWN_OPTS,
                                m.dropdown,
                                t,
                            )?;
                            roller(col, KEY_SEL_ROLLER, Length::Fill(1), 36, m.roller, t)?;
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
                                        t.ghost_button().text(TextRef::Static("Swipe Card ->")),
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
            m.glow
                .view(st, KEY_SEL_GLOW, Length::Fill(1), Length::Fill(1), t)
        },
    )
}

fn build_num(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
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
        if col.variant(m.num_sub == 0, &[true, false]) {
            spin_box(col, KEY_NUM_SPIN, m.spin, Length::Fill(1), t)?;
            col.bind_output(KEY_NUM_SPIN, values, &SPIN)?;
            range_slider(col, KEY_NUM_RANGE, m.range, Length::Fill(1), t)?;
            col.bind_output(KEY_NUM_RANGE, values, &RANGE)?;
            color_temp_slider(col, KEY_NUM_KELVIN, 2700, 2700, 6500, t)?;
            col.bind_output(KEY_NUM_KELVIN, values, &KELVIN)
        } else {
            pin_input(col, KEY_NUM_PIN, &m.pin, Length::Fill(1), t)?;
            col.bind_output(KEY_NUM_PIN, values, &PIN)?;
            ipv4_input(col, KEY_NUM_IPV4, m.ipv4, Length::Fill(1), t)?;
            col.bind_output(KEY_NUM_IPV4, values, &IP)?;
            hex_input(col, KEY_NUM_HEX, m.hex, Length::Fill(1), t)?;
            col.bind_output(KEY_NUM_HEX, values, &HEX)
        }
    })
}

fn build_clk(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let is_micro = liuli_widgets::ViewportClass::from_size(m.viewport).is_micro();
    let picker_h = if is_micro { 18 } else { 76 };
    let cal_h = if is_micro { 56 } else { 130 };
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
        if col.variant(m.clk_sub == 0, &[true, false]) {
            date_picker(col, KEY_CLK_DATE, m.date, Length::Fill(1), picker_h, t)?;
            col.bind_output(KEY_CLK_DATE, values, &DATE)?;
            time_picker(col, KEY_CLK_TIME, m.time, Length::Fill(1), picker_h, t)?;
            col.bind_output(KEY_CLK_TIME, values, &TIME)?;
            duration_picker(col, KEY_CLK_DUR, m.dur, Length::Fill(1), t)?;
            col.bind_output(KEY_CLK_DUR, values, &DURATION)?;
            weekday_repeat(col, KEY_CLK_REPEAT, m.repeat, Length::Fill(1), t)?;
            col.bind_output(KEY_CLK_REPEAT, values, &REPEAT)
        } else {
            calendar(col, KEY_CLK_CAL, m.cal, Length::Fill(1), cal_h, t)?;
            col.bind_output(KEY_CLK_CAL, values, &CALENDAR)
        }
    })
}

fn build_txt(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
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
                    Props::new().width(Length::Fill(1)).height(Length::Content),
                    |c| {
                        c.output(
                            KEY_TXT_BOX,
                            liuli_widgets::ime::text_box_props(t).checked(m.kbd_open),
                            values,
                            &TEXTBOX,
                        )?;
                        c.style_parts(KEY_TXT_BOX, mono::input_parts())
                    },
                )?;
                r.button(
                    KEY_TXT_KBD_BTN,
                    t.outline_button()
                        .width(Length::Px(34))
                        .text(TextRef::Static(if m.kbd_open { "Hide" } else { "Kbd" })),
                )
            },
        )?;
        if col.optional(m.kbd_open) {
            let is_micro = liuli_widgets::ViewportClass::from_size(m.viewport).is_micro();
            let kbd_h = if is_micro {
                46
            } else {
                (m.viewport.height * 55 / 100).clamp(80, 140) as u16
            };
            soft_keyboard(col, KEY_TXT_KBD, &m.ime_ctrl.ime, kbd_h, t)?;
            col.bind_output(KEY_TXT_KBD, values, &KEYBOARD)?;
        }
        multi_line_editor(col, KEY_TXT_MULTI, Length::Fill(1), 28, &m.multi, t)?;
        col.bind_output(KEY_TXT_MULTI, values, &MULTILINE)?;
        rich_text(col, KEY_TXT_RICH, Length::Fill(1), 16, t)
    })
}

fn build_vis(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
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
        match col.variant_with(usize::from(m.vis_mode), 6, |i| i) {
            0 => {
                col.output(
                    KEY_VIS_SPARK,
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
                    values,
                    &SAMPLES,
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
                col.bind_output(KEY_VIS_WAVE, values, &WAVE)?;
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
            2 => {
                let telem_h = if liuli_widgets::ViewportClass::from_size(m.viewport).is_micro() {
                    34
                } else {
                    (m.viewport.height * 65 / 100).clamp(68, 160)
                };
                col.custom(
                    KEY_VIS_TELEM,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(telem_h))
                        .bg(t.surface)
                        .fg(t.text)
                        .accent(t.accent)
                        .border(t.border, 1),
                )
            }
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
                TABLE.show(
                    col,
                    values,
                    &[
                        TableColumn::new("CH", Length::Fill(1), TextAlign::Start),
                        TableColumn::new("VAL", Length::Px(36), TextAlign::End),
                    ],
                    &[&["SPI1", "40MHz"], &["I2C1", "400k"]],
                    14,
                    t,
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
                    r.leaf(
                        KEY_VIS_QR_LBL,
                        NodeKind::Label,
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

fn build_nav(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    m.drawer.view(
        ui,
        [
            KEY_NAV_DRAWER_WRAP,
            KEY_NAV_DRAWER_OV,
            KEY_NAV_DRAWER_PANEL,
            KEY_NAV_DRAWER_BODY,
        ],
        drawer_items(),
        0,
        t,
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
                    if r.optional(!m.drawer.is_wide(m.viewport.width as u16)) {
                        compact_btn(
                            r,
                            KEY_NAV_OPEN_DRAWER,
                            "Drw",
                            liuli_widgets::ButtonVariant::Ghost,
                            t,
                        )?;
                    }
                    compact_btn(
                        r,
                        KEY_NAV_OPEN_TOAST,
                        "Tst",
                        liuli_widgets::ButtonVariant::Ghost,
                        t,
                    )
                },
            )?;
            if content.variant(m.nav_sub == 0, &[true, false]) {
                crate::with_nav_menu(m.progress_val, m.variant, |menu| {
                    content.show(m.menu.view(menu, t))
                })?;
            } else {
                page_scroll(content, t, |col| {
                    banner(
                        col,
                        BANNER_BASE,
                        BannerKind::Warning,
                        TextRef::Static("I2C Sync"),
                        Some(TextRef::Static("Max")),
                        t,
                    )?;
                    form_row(
                        col,
                        FORM_BASE,
                        FormRowSpec::new(TextRef::Static("Turbo")).with_compact(true),
                        t,
                        |r| r.output(KEY_NAV_FORM_TOGGLE, t.toggle(false), values, &FORM),
                    )?;
                    accordion_header(
                        col,
                        KEY_NAV_ACCORDION,
                        TextRef::Static("Bus Tree"),
                        Some(TextRef::Static("2 ch")),
                        m.accordion_open,
                        t,
                    )?;
                    if col.optional(m.accordion_open) {
                        ThemedUi::new(col, t)
                            .caption(KEY_NAV_ACCORDION_LBL, TextRef::Static("SPI + I2C1"))?;
                    }
                    tree_row(col, KEY_NAV_TREE, nav_tree(m.tree_expanded), t)?;
                    col.bind_output(KEY_NAV_TREE, values, &TREE)?;
                    wizard_steps(col, KEY_NAV_WIZARD, &["1", "2", "3"], 0, 18, t)?;
                    col.bind_output(KEY_NAV_WIZARD, values, &STEP)?;
                    softkey_bar(
                        col,
                        SOFTKEY_BASE,
                        &["F1", "Ok", "Esc"],
                        Some(m.softkey_sel),
                        t,
                    )?;
                    for (idx, out) in SOFTKEYS.iter().enumerate() {
                        col.bind_output(Key(SOFTKEY_BASE + 1 + idx as u32), values, out)?;
                    }
                    empty_state(
                        col,
                        EMPTY_BASE,
                        IconKind::Info,
                        TextRef::Static("Idle"),
                        TextRef::Static("Ready"),
                        Some(TextRef::Static("Step0")),
                        t,
                    )
                })?;
            }

            m.sheet.view_responsive(
                content,
                [KEY_NAV_SHEET_OV, KEY_NAV_SHEET_PANEL, KEY_NAV_SHEET_HANDLE],
                t,
                |panel| {
                    panel.output(KEY_NAV_SHEET_VAL, t.caption(), values, &SHEET_LEVEL)?;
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
                            t.primary_button().text(TextRef::Static("Saved! (Tap)")),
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
            m.cursor
                .paint_invert(1, sz.height.saturating_sub(2), true, 1, canvas)
        }
        KEY_SEL_ROLLER => paint_roller(m.roller, props, canvas.state, canvas),
        KEY_NUM_SPIN => paint_spin_box(m.spin, props, canvas.state, canvas),
        KEY_NUM_RANGE => paint_range_slider(m.range, props, canvas.state, canvas),
        KEY_NUM_PIN => paint_pin_input(&m.pin, props, canvas.state, canvas),
        KEY_NUM_IPV4 => paint_ipv4_input(m.ipv4, props, canvas.state, canvas),
        KEY_NUM_HEX => paint_hex_input(m.hex, props, canvas.state, canvas),
        KEY_CLK_DATE => paint_date_picker(m.date, props, canvas.state, canvas),
        KEY_CLK_TIME => paint_time_picker(m.time, props, canvas.state, canvas),
        KEY_CLK_DUR => paint_duration_picker(m.dur, props, canvas.state, canvas),
        KEY_CLK_REPEAT => paint_weekday_repeat(m.repeat, None, props, canvas.state, canvas),
        KEY_CLK_CAL => paint_calendar(m.cal, props, canvas.state, canvas),
        KEY_TXT_BOX => paint_text_box(&m.ime_ctrl.editor, props, canvas.state, canvas),
        KEY_TXT_KBD => paint_soft_keyboard(&m.ime_ctrl.ime, &crate::ACTIVE_IME_DICT, props, canvas),
        KEY_TXT_MULTI => paint_multi_line_editor(&m.multi, props, canvas.state, canvas),
        KEY_TXT_RICH => {
            let spans = [
                TextSpan::badge("OK", t.on_accent, props.accent),
                TextSpan::new(" Node ").with_bold(true),
                TextSpan::new("v1").with_underline(true),
            ];
            paint_rich_text_with(&spans, RichTextOptions::DEFAULT, props, canvas)
        }
        KEY_VIS_WAVE => paint_waveform(&m.wave, -100, 100, true, props, canvas),
        KEY_VIS_VU => paint_vu_meter(72, 100, 88, 10, false, props, canvas),
        KEY_VIS_AREA => paint_area_chart(s0, ChartAxisSpec::DEFAULT, props, canvas),
        KEY_VIS_MULTI => paint_multi_line_chart(&[s0, s1], 0, 100, props, canvas),
        KEY_VIS_TELEM => paint_telemetry_chart(
            &[s0, s1],
            ChartAxisSpec::DEFAULT.with_auto_range(true).with_unit("%"),
            Some(ThresholdBand::new(props.fg).with_upper(80).with_lower(25)),
            ChartCursor {
                sample_index: Some(4),
            },
            props,
            canvas,
        ),
        KEY_VIS_BAR => paint_bar_chart(&[s0, s1], 0, 100, props, canvas),
        KEY_VIS_STACK_BAR => paint_stacked_bar_chart(&[s0, s1], 160, props, canvas),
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
            props,
            canvas,
        ),
        KEY_VIS_SEG_GAUGE => paint_segmented_arc_gauge(6, 8, 5, 7, "75%", props, canvas),
        KEY_VIS_QR => paint_qr_code(&crate::U545_QR, 1, props, canvas),
        _ => Ok(()),
    }
}
