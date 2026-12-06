use crate::{
    ClockInputs, ControlInputs, Inputs, NavInputs, NumberInputs, SelectionInputs, TextInputs,
    VisInputs,
};
use liuli::prelude::*;
use liuli_themes::mono;
use liuli_widgets::dsl::{
    AccordionHeader, Banner, Calendar, Checkbox, DatePicker, Dropdown, DurationPicker, EmptyState,
    FormRow, Radio, Roller, SoftkeyBar, TimePicker, TreeRow, WeekdayRepeat, WizardSteps,
};
use liuli_widgets::{
    BannerKind, ChartAxisSpec, ChartCursor, ChartSeries, DonutSlice, FormRowSpec, GaugeSpec,
    HBarItem, RichTextOptions, TableColumn, TextSpan, Theme, ThresholdBand, TreeNodeSpec,
    WidgetClass, badge_button, color_temp_slider, gauge, hex_input, ipv4_input, multi_line_editor,
    paint_area_chart, paint_bar_chart, paint_calendar, paint_date_picker, paint_donut_chart,
    paint_duration_picker, paint_hex_input, paint_horizontal_bar_chart, paint_ipv4_input,
    paint_multi_line_chart, paint_multi_line_editor, paint_pin_input, paint_qr_code,
    paint_range_slider, paint_rich_text_with, paint_roller, paint_segmented_arc_gauge,
    paint_soft_keyboard, paint_spin_box, paint_stacked_bar_chart, paint_status_grid,
    paint_telemetry_chart, paint_text_box, paint_time_picker, paint_vu_meter, paint_waveform,
    paint_weekday_repeat, pin_input, range_slider, rich_text, soft_keyboard, spin_box, spinner,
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
    value(NodeKind::Slider),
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

#[liuli::page_widget(name = CompactButton)]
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
    page! { scene(KEY_ROOT) {
        values: values;
        bg: t.background;
        monochrome: t.is_monochrome();
        Column(KEY_SHELL) {
            width: Fill; height: Fill;
            padding: EdgeInsets::symmetric(body_pad, 0);
            gap: gap;
            align_cross: Align::Stretch;
            liuli_widgets::dsl::TabStrip(KEY_TAB_BAR) {
                items: TABS;
                selected: m.page.tab_key();
                layout: liuli_widgets::TabLayout::Scroll;
                theme: t;
            }
            Stack(KEY_PAGE_BODY) {
                width: Fill; height: Fill;
                align_cross: Align::Stretch;
                offset: (m.page_slide.offset_px, 0);
                match m.page {
                    MonoPage::Ctl => { ControlsPage { m: m; theme: t; values: values; } }
                    MonoPage::Sel => { SelectionPage { m: m; theme: t; values: values; } }
                    MonoPage::Num => { NumericPage { m: m; theme: t; values: values; } }
                    MonoPage::Clk => { ClockPage { m: m; theme: t; values: values; } }
                    MonoPage::Txt => { TextPage { m: m; theme: t; values: values; } }
                    MonoPage::Vis => { VisualPage { m: m; theme: t; values: values; } }
                    MonoPage::Nav => { NavigationPage { m: m; theme: t; values: values; } }
                }
            }
        }
    }}
    .build(out)
}

#[liuli::page_widget(name = PageScroll)]
fn page_scroll(
    ui: &mut Children<'_, '_>,
    t: &Theme,
    f: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    ui.scroll_y(
        KEY_PAGE_SCROLL,
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1))
            .accent(t.accent)
            .scroll_policy(t.scroll_policy(ScrollPolicy::FREE))
            .with_parts(t.parts.resolve(WidgetClass::SCROLLBAR)),
        |scroll| {
            scroll.column(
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

#[liuli::page_widget(name = ControlsPage)]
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
        page! { children(col) {
            values: values;
            Row(KEY_CTL_ROW1) {
                props: row_props;
                CompactButton(KEY_CTL_PRI) {
                    label: "Pri";
                    variant: liuli_widgets::ButtonVariant::Primary;
                    theme: t;
                }
                CompactButton(KEY_CTL_OUT) {
                    label: "Out";
                    variant: liuli_widgets::ButtonVariant::Outline;
                    theme: t;
                }
                CompactButton(KEY_CTL_INV) {
                    label: if m.variant.is_dark() { "D/L" } else { "L/D" };
                    variant: liuli_widgets::ButtonVariant::Ghost;
                    theme: t;
                }
            }
            Row(KEY_CTL_ROW2) {
                props: row_props;
                Toggle(KEY_CTL_TOGGLE) { props: t.toggle(false); output: &TOGGLE; }
                Slider(KEY_CTL_SLIDER) {
                    props: t.slider(0); width: Fill;
                    output: &SLIDER;
                }
            }
            ProgressBar(KEY_CTL_PROGRESS) { props: t.progress_bar(0); output: &PROGRESS; }
            Stack(KEY_CTL_CURSOR_STACK) {
                width: Fill; height: Px(u32::from(t.density.control_height.max(15)));
                align_cross: Align::Stretch;
                Row(KEY_CTL_CURSOR_ROW) {
                    width: Fill; height: Fill; padding: EdgeInsets::symmetric(2, 0); gap: 4;
                    align_cross: Align::Center;
                    for idx in 0..3 {
                        Label(Key(CTL_CURSOR_SLOT_BASE + idx as u32)) {
                            width: Fill; height: Content; fg: t.text; font: FontId::Small12; text_align: TextAlign::Center;
                            text: TextRef::Static(["SYS", "BUS", "DMA"][idx]);
                        }
                    }
                }
                Custom(KEY_CTL_CURSOR) {
                    width: Fill; height: Fill; fg: t.text; accent: t.accent; clickable: true;
                    focusable: true; output: &CURSOR;
                }
            }
        }}?;
        badge_button(
            col,
            [KEY_CTL_BADGE_STACK, KEY_CTL_BADGE_BTN, KEY_CTL_BADGE_LBL],
            TextRef::Static("Hit Badge"),
            TextRef::Static(""),
            t.accent,
            t,
        )?;
        col.bind_output(KEY_CTL_BADGE_LBL, values, &BADGE)?;
        page! { children(col) {
            values: values;
            Row(KEY_CTL_ROW3) {
                props: row_props;
                liuli_widgets::dsl::TickedSlider(KEY_CTL_TICKED) {
                    range: 0..=100;
                    value: 0;
                    step: 10;
                    ticks: 5;
                    theme: t;
                    output: &TICKED;
                }
                Slider(KEY_CTL_KNOB) {
                    props: t.slider(0);
                    track: liuli_widgets::SliderTrack::ARC;
                    size: (Px(28), Px(28));
                    range: 0..=100;
                    value: 0;
                    step: 5;
                    text: "K"; fg: t.text; font: t.font();
                    output: &KNOB;
                }
            }
        }}?;
        col.row(KEY_CTL_ROW4, row_props, |r| {
            spinner(r, KEY_CTL_SPINNER, 22, m.spinner_phase_ms(), t)?;
            if !t.motion.reduced {
                r.bind_output(KEY_CTL_SPINNER, values, &SPINNER)?;
            }
            gauge(
                r,
                KEY_CTL_GAUGE,
                GaugeSpec {
                    dial: &liuli_widgets::GaugeDial::DEFAULT,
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

#[liuli::page_widget(name = SelectionPage)]
fn build_sel(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let hdr_s = ui.text_fmt(format_args!("Pulls:{}", m.refreshes))?;
    page! { children(ui) {
        values: values;
        Stack(KEY_SEL_STACK) {
            width: Fill; height: Fill; align_cross: Align::Stretch;
            ScrollY(KEY_SEL_SCROLL) {
                props: NodeProps {
                    scroll: Some(t.scroll_policy(ScrollPolicy::FREE)),
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    accent: t.accent,
                    parts: t.parts.resolve(WidgetClass::SCROLLBAR),
                    ..NodeProps::new()
                };
                Column(KEY_SEL_COL) {
                    width: Fill; height: Content; padding: EdgeInsets::symmetric(1, 1); gap: 2;
                    align_cross: Align::Stretch;
                    liuli_widgets::dsl::RefreshIndicator(KEY_SEL_PULL) { controller: &m.pull; label_key: KEY_SEL_PULL_LBL; idle_text: TextRef::Static("Pull"); refreshing_text: TextRef::Static("Sync"); theme: t; }
                    liuli_widgets::dsl::CollapsingHeader(KEY_SEL_COLLAPSE) { controller: &m.header; props: NodeProps::new()
                            .width(Length::Fill(1))
                            .bg(t.surface)
                            .border(t.border, 1)
                            .padding(EdgeInsets::symmetric(4, 1)); content: slot! { |_, _progress| Label(KEY_SEL_COLLAPSE_LBL) { props: t.caption(); text: hdr_s; } }; }
                    Checkbox(KEY_SEL_CHECK) { label: TextRef::Static("1-bit Mode"); checked: false; theme: t; output: &CHECKED; }
                    Row(KEY_SEL_RADIO_ROW) {
                        width: Fill; height: Content; gap: 2;
                        Column(Key(219)) {
                            width: Fill; height: Content;
                            Radio(KEY_SEL_RADIO_A) { label: TextRef::Static("R1"); selected: false; theme: t; output: &RADIO_A; }
                        }
                        Column(Key(218)) {
                            width: Fill; height: Content;
                            Radio(KEY_SEL_RADIO_B) { label: TextRef::Static("R2"); selected: false; theme: t; output: &RADIO_B; }
                        }
                    }
                    Dropdown {
                        keys: [KEY_SEL_DROPDOWN_TRIG, KEY_SEL_DROPDOWN_WRAP, KEY_SEL_DROPDOWN_LIST];
                        item_base_key: SEL_DROPDOWN_ITEM_BASE; options: DROPDOWN_OPTS; state: m.dropdown; theme: t;
                    }
                    Roller(KEY_SEL_ROLLER) { width: Fill; height: 36; state: m.roller; theme: t; }
                    liuli_widgets::dsl::SwipeDismiss(KEY_SEL_SWIPE) { controller: &m.swipe; props: NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .bg(t.surface)
                            .border(t.border, 1)
                            .padding(EdgeInsets::symmetric(4, 2)); content: slot! { Button(KEY_SEL_SWIPE_BTN) { props: t.ghost_button().into(); text: "Swipe Card ->"; } }; }
                    if m.swipe.is_fully_dismissed() {
                        CompactButton(KEY_SEL_SWIPE_RESET) {
                            label: "Restore Card";
                            variant: liuli_widgets::ButtonVariant::Outline;
                            theme: t;
                        }
                    }
                }
            }
            liuli_widgets::dsl::OverscrollGlow(KEY_SEL_GLOW) { controller: &m.glow; width: Fill; height: Fill; theme: t; }
        }
    }}
}

#[liuli::page_widget(name = NumericPage)]
fn build_num(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    page_scroll(ui, t, |col| {
        page! { children(col) {
            Row(KEY_NUM_HDR) {
                width: Fill; height: Content; gap: 2;
                CompactButton(KEY_NUM_MODE) {
                    label: if m.num_sub == 0 { "Grp:Val" } else { "Grp:Net" };
                    variant: liuli_widgets::ButtonVariant::Outline;
                    theme: t;
                }
                CompactButton(KEY_NUM_SEG) {
                    label: "Seg>";
                    variant: liuli_widgets::ButtonVariant::Ghost;
                    theme: t;
                }
            }
        }}?;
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

#[liuli::page_widget(name = ClockPage)]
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
        page! { children(col) {
            values: values;
            Row(KEY_CLK_HDR) {
                width: Fill; height: Content; gap: 2;
                CompactButton(KEY_CLK_MODE) {
                    label: if m.clk_sub == 0 { "Pickers" } else { "Month" };
                    variant: liuli_widgets::ButtonVariant::Outline;
                    theme: t;
                }
                CompactButton(KEY_CLK_SEG) {
                    label: "Field>";
                    variant: liuli_widgets::ButtonVariant::Ghost;
                    theme: t;
                }
            }
            if m.clk_sub == 0 {
                DatePicker(KEY_CLK_DATE) { state: m.date; width: Fill; height: picker_h; theme: t; output: &DATE; }
                TimePicker(KEY_CLK_TIME) { state: m.time; width: Fill; height: picker_h; theme: t; output: &TIME; }
                DurationPicker(KEY_CLK_DUR) { state: m.dur; width: Fill; theme: t; output: &DURATION; }
                WeekdayRepeat(KEY_CLK_REPEAT) { state: m.repeat; width: Fill; theme: t; output: &REPEAT; }
            } else {
                Calendar(KEY_CLK_CAL) { state: m.cal; width: Fill; height: cal_h; theme: t; output: &CALENDAR; }
            }
        }}
    })
}

#[liuli::page_widget(name = TextPage)]
fn build_txt(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    page_scroll(ui, t, |col| {
        page! { children(col) {
            values: values;
            Row(KEY_TXT_ROW) {
                width: Fill; height: Content; gap: 2; align_cross: Align::Center;
                Column(Key(509)) {
                    width: Fill; height: Content;
                    Custom(KEY_TXT_BOX) {
                        props: liuli_widgets::ime::text_box_props(t).checked(m.kbd_open);
                        output: &TEXTBOX; parts: mono::input_parts().resolved();
                    }
                }
                Button(KEY_TXT_KBD_BTN) {
                    props: t.outline_button().into(); width: Px(34);
                    text: TextRef::Static(if m.kbd_open { "Hide" } else { "Kbd" });
                }
            }
        }}?;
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

#[liuli::page_widget(name = VisualPage)]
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
        page! { children(col) {
            Row(KEY_VIS_HDR) {
                width: Fill; height: Content; gap: 2;
                CompactButton(KEY_VIS_MODE) {
                    label: mode_lbl;
                    variant: liuli_widgets::ButtonVariant::Outline;
                    theme: t;
                }
                CompactButton(KEY_VIS_PULSE) {
                    label: "Sample+";
                    variant: liuli_widgets::ButtonVariant::Ghost;
                    theme: t;
                }
            }
        }}?;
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
                page! { children(col) {
                    Row(Key(619)) {
                        width: Fill; height: Content; gap: 2;
                        Custom(KEY_VIS_DONUT) {
                            width: Px(46); height: Px(36); bg: t.surface; fg: t.text; accent: t.accent;
                            border: (t.border, 1);
                        }
                        Custom(KEY_VIS_SEG_GAUGE) {
                            width: Fill; height: Px(36); bg: t.surface; fg: t.text; accent: t.accent;
                            border: (t.border, 1);
                        }
                    }
                }}?;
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
            _ => page! { children(col) {
                Row(Key(642)) {
                    width: Fill; height: Content; gap: 4; align_cross: Align::Center;
                    liuli_widgets::dsl::QrCode(KEY_VIS_QR) { qr: &crate::U545_QR; side_px: 44; theme: t; }
                    Label(KEY_VIS_QR_LBL) {
                        props: NodeProps {
                            width: Length::Fill(1),
                            wrap: WrapMode::Word,
                            text: qr_lbl,
                            ..t.caption()
                        };
                    }
                }
            }},
        }
    })
}

#[liuli::page_widget(name = NavigationMenu)]
fn navigation_menu(
    ui: &mut Children<'_, '_>,
    model: &MonoDemoModel,
    theme: &Theme,
) -> Result<(), BuildError> {
    crate::with_nav_menu(model.progress_val, model.variant, |menu| {
        ui.show(model.menu.view(menu, theme))
    })
}

#[liuli::page_widget(name = NavigationPage)]
fn build_nav(
    ui: &mut Children<'_, '_>,
    m: &MonoDemoModel,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    page! { children(ui) {
        values: values;
        liuli_widgets::dsl::NavigationDrawer {
            controller: &m.drawer; keys: [KEY_NAV_DRAWER_WRAP, KEY_NAV_DRAWER_OV, KEY_NAV_DRAWER_PANEL, KEY_NAV_DRAWER_BODY]; items: drawer_items(); viewport_width: 0; theme: t;
            content: slot! {
                Row(KEY_NAV_HDR) {
                    width: Fill; height: Content; gap: 2;
                    CompactButton(KEY_NAV_MODE) {
                        label: if m.nav_sub == 0 { "Vw:Menu" } else { "Vw:HMI" };
                        variant: liuli_widgets::ButtonVariant::Outline;
                        theme: t;
                    }
                    CompactButton(KEY_NAV_OPEN_SHEET) {
                        label: "Sht";
                        variant: liuli_widgets::ButtonVariant::Ghost;
                        theme: t;
                    }
                    if !m.drawer.is_wide(m.viewport.width as u16) {
                        CompactButton(KEY_NAV_OPEN_DRAWER) {
                            label: "Drw";
                            variant: liuli_widgets::ButtonVariant::Ghost;
                            theme: t;
                        }
                    }
                    CompactButton(KEY_NAV_OPEN_TOAST) {
                        label: "Tst";
                        variant: liuli_widgets::ButtonVariant::Ghost;
                        theme: t;
                    }
                }
                if m.nav_sub == 0 {
                    NavigationMenu { model: m; theme: t; }
                } else {
                    PageScroll {
                        theme: t;
                        f: slot! {
                        Banner {
                            base_key: BANNER_BASE; kind: BannerKind::Warning;
                            message: TextRef::Static("I2C Sync"); action_label: Some(TextRef::Static("Max")); theme: t;
                        }
                        FormRow {
                            base_key: FORM_BASE; spec: FormRowSpec::new(TextRef::Static("Turbo")).with_compact(true); theme: t;
                            trailing: slot! { Toggle(KEY_NAV_FORM_TOGGLE) { props: t.toggle(false); output: &FORM; } };
                        }
                        AccordionHeader(KEY_NAV_ACCORDION) {
                            title: TextRef::Static("Bus Tree"); summary: Some(TextRef::Static("2 ch")); expanded: m.accordion_open; theme: t;
                        }
                        if m.accordion_open {
                            Label(KEY_NAV_ACCORDION_LBL) {
                                props: t.caption();
                                text: TextRef::Static("SPI + I2C1");
                            }
                        }
                        TreeRow(KEY_NAV_TREE) { spec: nav_tree(m.tree_expanded); theme: t; output: &TREE; }
                        WizardSteps(KEY_NAV_WIZARD) { steps: &["1", "2", "3"]; current: 0; height: 18; theme: t; output: &STEP; }
                        SoftkeyBar { base_key: SOFTKEY_BASE; labels: &["F1", "Ok", "Esc"]; active_idx: Some(m.softkey_sel); theme: t; }
                        for i in 0..SOFTKEYS.len() { bind Key(SOFTKEY_BASE + 1 + i as u32) => SOFTKEYS[i]; }
                        EmptyState {
                            base_key: EMPTY_BASE; icon: IconKind::Info; title: TextRef::Static("Idle"); subtitle: TextRef::Static("Ready");
                            action_label: Some(TextRef::Static("Step0")); theme: t;
                        }
                    };
                    }
                }
                liuli_widgets::dsl::BottomSheet { controller: &m.sheet; keys: [KEY_NAV_SHEET_OV, KEY_NAV_SHEET_PANEL, KEY_NAV_SHEET_HANDLE]; theme: t; content: slot! {
                    Label(KEY_NAV_SHEET_VAL) { props: t.caption().into(); output: &SHEET_LEVEL; }
                    CompactButton(KEY_NAV_SHEET_CLOSE) {
                        label: "Close Sheet";
                        variant: liuli_widgets::ButtonVariant::Primary;
                        theme: t;
                    }
                }; }
                if m.toast.is_mounted() {
                    Modal(KEY_NAV_TOAST_OV) {
                        width: Fill; height: Fill; stack_align: StackAlign::BottomCenter; padding: 4;
                        overlay_policy: m.toast.policy(OverlayPolicy::LightDismiss);
                        Button(KEY_NAV_TOAST_BTN) {
                            props: t.primary_button().into(); text: "Saved! (Tap)";
                            apply: m.toast.apply_toast();
                        }
                    }
                }
            };
        }
    }}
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
