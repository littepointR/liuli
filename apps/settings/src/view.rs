use liuli::prelude::*;
use liuli_widgets::bind;

use crate::model::{SettingsModel, SettingsMsg};
use crate::theme::{DARK_THEME, LIGHT_THEME, Theme};

pub mod keys {
    use liuli::prelude::Key;

    pub const ROOT: Key = Key(1);
    pub const STACK: Key = Key(2);
    pub const MAIN_COL: Key = Key(3);

    pub const HEADER: Key = Key(10);
    pub const HEADER_TITLE: Key = Key(11);

    pub const SCROLL: Key = Key(20);

    pub const ROW_BRIGHTNESS: Key = Key(30);
    pub const LBL_BRIGHTNESS: Key = Key(31);
    pub const VAL_BRIGHTNESS: Key = Key(32);
    pub const SLIDER_BRIGHTNESS: Key = Key(33);

    pub const ROW_SOUND: Key = Key(40);
    pub const LBL_SOUND: Key = Key(41);
    pub const STATE_SOUND: Key = Key(42);
    pub const TOGGLE_SOUND: Key = Key(43);

    pub const ROW_THEME: Key = Key(50);
    pub const LBL_THEME: Key = Key(51);
    pub const STATE_THEME: Key = Key(52);
    pub const TOGGLE_THEME: Key = Key(53);

    pub const ROW_MONITOR: Key = Key(60);
    pub const LBL_MONITOR: Key = Key(61);
    pub const STATE_MONITOR: Key = Key(62);
    pub const TOGGLE_MONITOR: Key = Key(63);

    pub const ROW_TEMP: Key = Key(70);
    pub const LBL_TEMP: Key = Key(71);
    pub const VAL_TEMP: Key = Key(72);

    pub const ROW_RESET: Key = Key(80);
    pub const LBL_RESET: Key = Key(81);
    pub const BTN_RESET: Key = Key(82);

    pub const FOOTER: Key = Key(90);
    pub const FOOTER_TEXT: Key = Key(91);

    pub const MODAL: Key = Key(100);
    pub const MODAL_CARD: Key = Key(101);
    pub const MODAL_TITLE: Key = Key(102);
    pub const MODAL_BODY: Key = Key(103);
    pub const MODAL_BTNS: Key = Key(104);
    pub const BTN_CANCEL: Key = Key(105);
    pub const BTN_CONFIRM: Key = Key(106);
}

const MODAL_DIALOG_KEYS: liuli_widgets::DialogKeys = liuli_widgets::DialogKeys::new([
    keys::MODAL,
    keys::MODAL_CARD,
    keys::BTN_CONFIRM,
    keys::BTN_CANCEL,
])
.with_text_keys(keys::MODAL_TITLE, keys::MODAL_BODY)
.with_actions_row(keys::MODAL_BTNS);

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct SettingsLayout {
    pub dark_theme: bool,
    pub reset_modal_open: bool,
}
output_sources! {
    pub struct SettingsInput for SettingsModel {
        Brightness: i16 => brightness,
        Temperature: i16 => temp_deci_c,
        Sound: bool => sound_enabled,
        Theme: bool => dark_theme,
        Monitoring: bool => live_monitoring,
        ResetModal: bool => reset_modal_open,
    }
}
pub const SETTINGS_LAYOUT: LayoutInputs<SettingsLayout> = layout_inputs!(
    [
        dark_theme = SettingsInput::Theme.source(),
        reset_modal_open = SettingsInput::ResetModal.source()
    ],
    SettingsLayout {
        dark_theme,
        reset_modal_open
    }
);
pub const PERCENT: Output =
    text_output!([value = SettingsInput::Brightness.source()], "{value:>3}%");
pub const SLIDER: Output = Output::slider(SettingsInput::Brightness.source());

pub(crate) fn brightness_slider(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: u32,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let control = t.control();
    ui.slider(
        key,
        Props::new()
            .size(Length::Px(width), Length::Px(24))
            .range(0, 100, 5)
            .bg(t.track_off)
            .accent(t.accent)
            .fg(t.knob)
            .focusable(true)
            .focus_ring(control.focus_color, control.focus_ring)
            .value(bind!(values, SettingsInput::Brightness)),
    )
}

pub const TEMPERATURE: Output = text_output!(
    [t = SettingsInput::Temperature.source()],
    "{}.{} °C",
    t / 10,
    (t % 10).abs()
);

pub const SOUND_TEXT: Output = text_output!(
    [on = SettingsInput::Sound.source()],
    "{}",
    if on { "开启" } else { "关闭" }
);
pub const MONITOR_SWITCH: Output = Output::toggle(SettingsInput::Monitoring.source());
pub const MONITOR_TEXT: Output = text_output!(
    [on = SettingsInput::Monitoring.source()],
    "{}",
    if on { "开启" } else { "关闭" }
);
pub const SOUND_SWITCH: Output = Output::toggle(SettingsInput::Sound.source());

pub struct SettingsApp;

impl SettingsApp {
    pub fn theme(model: &SettingsModel) -> &'static Theme {
        if model.dark_theme {
            &DARK_THEME
        } else {
            &LIGHT_THEME
        }
    }
}

impl App for SettingsApp {
    type Model = SettingsModel;
    type ViewState = SettingsLayout;
    type Msg = SettingsMsg;

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            SettingsMsg::SetBrightness(v) => {
                let clamped = (v.clamp(0, 100) + 2) / 5 * 5;
                SettingsInput::Brightness.set(model, clamped)
            }
            SettingsMsg::ToggleSound => {
                let next = !model.sound_enabled;
                SettingsInput::Sound.set(model, next)
            }
            SettingsMsg::ToggleTheme => SettingsInput::Theme.set(model, !model.dark_theme),
            SettingsMsg::ToggleMonitoring => {
                let change = SettingsInput::Monitoring.set(model, !model.live_monitoring);
                if model.live_monitoring {
                    model.sample_origin_ms = now;
                    model.next_sample_ms = Some(now.saturating_add(1000));
                } else {
                    model.next_sample_ms = None;
                }
                change
            }
            SettingsMsg::OpenResetModal => SettingsInput::ResetModal.set(model, true),
            SettingsMsg::CancelReset => SettingsInput::ResetModal.set(model, false),
            SettingsMsg::ConfirmReset => {
                model.restore_defaults(now);
                Change::View
            }
        }
    }

    fn on_action(model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        if model.reset_modal_open {
            return MODAL_DIALOG_KEYS.resolve(event).map(|out| match out {
                liuli_widgets::DialogOutcome::Confirm => SettingsMsg::ConfirmReset,
                liuli_widgets::DialogOutcome::Cancel => SettingsMsg::CancelReset,
            });
        }
        match (event.key, event.kind) {
            (keys::SLIDER_BRIGHTNESS, ActionKind::SetValue(v)) => {
                Some(SettingsMsg::SetBrightness(v))
            }
            (keys::TOGGLE_SOUND | keys::ROW_SOUND, ActionKind::Toggle | ActionKind::Activate) => {
                Some(SettingsMsg::ToggleSound)
            }
            (keys::TOGGLE_THEME | keys::ROW_THEME, ActionKind::Toggle | ActionKind::Activate) => {
                Some(SettingsMsg::ToggleTheme)
            }
            (
                keys::TOGGLE_MONITOR | keys::ROW_MONITOR,
                ActionKind::Toggle | ActionKind::Activate,
            ) => Some(SettingsMsg::ToggleMonitoring),
            (keys::BTN_RESET | keys::ROW_RESET, ActionKind::Activate) => {
                Some(SettingsMsg::OpenResetModal)
            }
            _ => MODAL_DIALOG_KEYS.resolve(event).map(|out| match out {
                liuli_widgets::DialogOutcome::Confirm => SettingsMsg::ConfirmReset,
                liuli_widgets::DialogOutcome::Cancel => SettingsMsg::CancelReset,
            }),
        }
    }

    fn next_deadline(model: &Self::Model, _now: InstantMs) -> Option<InstantMs> {
        if model.live_monitoring {
            model.next_sample_ms
        } else {
            None
        }
    }

    fn on_timer(model: &mut Self::Model, now: InstantMs) -> Change {
        if model.sample_temperature(now) {
            Change::Sources(SettingsInput::Temperature.source().mask())
        } else {
            Change::Unchanged
        }
    }

    const OUTPUT_VIEW: Option<OutputView<SettingsModel, SettingsLayout>> = Some(
        OutputView::tracked(SETTINGS_LAYOUT, SettingsInput::read, settings_layout),
    );
}

fn settings_layout(
    model: &SettingsLayout,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    let t = if model.dark_theme {
        &DARK_THEME
    } else {
        &LIGHT_THEME
    };

    let root_p = Props::new()
        .size(Length::Fill(1), Length::Fill(1))
        .bg(t.bg)
        .theme_id(t.id);

    layout(keys::ROOT, root_p, move |ui| {
        let mut stack_p = NodeProps::new();
        stack_p.width = Length::Fill(1);
        stack_p.height = Length::Fill(1);

        ui.stack(keys::STACK, stack_p, |ui| {
            let col_p = Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .align_cross(Align::Stretch);

            ui.column(keys::MAIN_COL, col_p, |ui| {
                // 1. Header (32 px)
                let mut header_p = NodeProps::new();
                header_p.width = Length::Fill(1);
                header_p.height = Length::Px(32);
                header_p.padding = EdgeInsets::symmetric(12, 6);
                header_p.bg = Some(t.header_bg);
                header_p.border_color = Some(t.border);
                header_p.border_width = 1;
                header_p.align_cross = Align::Center;
                ui.row(keys::HEADER, header_p, |ui| {
                    let h_lbl = Props::new()
                        .size(Length::Fill(1), Length::Content)
                        .fg(t.text)
                        .text(TextRef::Static("设备设置"))
                        .max_lines(1);
                    ui.label(keys::HEADER_TITLE, h_lbl)
                })?;

                // 2. Scrollable list viewport (fills remaining height; 184 px on 320x240)
                let mut scroll_p = NodeProps::new();
                scroll_p.width = Length::Fill(1);
                scroll_p.height = Length::Fill(1);
                scroll_p.padding = EdgeInsets {
                    top: 10,
                    right: 8,
                    bottom: 10,
                    left: 6,
                };
                scroll_p.gap = 4;
                scroll_p.accent = t.accent;
                ui.scroll_y(keys::SCROLL, scroll_p, |ui| {
                    let value_label = |width| {
                        Props::<Label>::new()
                            .size(Length::Px(width), Length::Content)
                            .max_lines(1)
                            .fg(t.text_muted)
                    };

                    // Row 0: 屏幕亮度
                    setting_row(ui, keys::ROW_BRIGHTNESS, t, false, |ui| {
                        add_row_label(ui, keys::LBL_BRIGHTNESS, "屏幕亮度", t)?;
                        ui.label(
                            keys::VAL_BRIGHTNESS,
                            value_label(48).text(bind!(values => &PERCENT)),
                        )?;
                        brightness_slider(ui, keys::SLIDER_BRIGHTNESS, 96, t, values)
                    })?;

                    // Row 1: 提示音
                    setting_row(ui, keys::ROW_SOUND, t, true, |ui| {
                        add_row_label(ui, keys::LBL_SOUND, "提示音", t)?;
                        ui.label(
                            keys::STATE_SOUND,
                            value_label(44).text(bind!(values => &SOUND_TEXT)),
                        )?;
                        ui.output(keys::TOGGLE_SOUND, toggle_props(t), values, &SOUND_SWITCH)
                    })?;

                    // Row 2: 深色主题
                    setting_row(ui, keys::ROW_THEME, t, true, |ui| {
                        add_row_label(ui, keys::LBL_THEME, "深色主题", t)?;
                        let theme_str = if model.dark_theme { "开启" } else { "关闭" };
                        ui.label(keys::STATE_THEME, value_label(44).text(theme_str))?;
                        add_toggle(ui, keys::TOGGLE_THEME, model.dark_theme, t)
                    })?;

                    // Row 3: 实时监测
                    setting_row(ui, keys::ROW_MONITOR, t, true, |ui| {
                        add_row_label(ui, keys::LBL_MONITOR, "实时监测", t)?;
                        ui.label(
                            keys::STATE_MONITOR,
                            value_label(44).text(bind!(values => &MONITOR_TEXT)),
                        )?;
                        ui.output(
                            keys::TOGGLE_MONITOR,
                            toggle_props(t),
                            values,
                            &MONITOR_SWITCH,
                        )
                    })?;

                    // Row 4: 设备温度 (只读，不可聚焦，固定宽度文本字段)
                    setting_row(ui, keys::ROW_TEMP, t, false, |ui| {
                        add_row_label(ui, keys::LBL_TEMP, "设备温度", t)?;
                        ui.label(
                            keys::VAL_TEMP,
                            value_label(80).text(bind!(values => &TEMPERATURE)),
                        )
                    })?;

                    // Row 5: 恢复默认
                    setting_row(ui, keys::ROW_RESET, t, true, |ui| {
                        add_row_label(ui, keys::LBL_RESET, "恢复默认", t)?;
                        let reset_btn = t
                            .button()
                            .size(Length::Px(76), Length::Px(26))
                            .padding(EdgeInsets::symmetric(8, 3))
                            .bg(t.surface_alt)
                            .radius(6)
                            .fg(t.danger_text)
                            .accent(t.surface_alt)
                            .text(TextRef::Static("重设"))
                            .max_lines(1)
                            .focusable(true)
                            .border(t.border, 1);
                        ui.button(keys::BTN_RESET, reset_btn)
                    })
                })?;

                // 3. Footer (24 px)
                let mut footer_p = NodeProps::new();
                footer_p.width = Length::Fill(1);
                footer_p.height = Length::Px(24);
                footer_p.padding = EdgeInsets::symmetric(10, 3);
                footer_p.bg = Some(t.header_bg);
                footer_p.border_color = Some(t.border);
                footer_p.border_width = 1;
                footer_p.align_cross = Align::Center;
                ui.row(keys::FOOTER, footer_p, |ui| {
                    let f_lbl = Props::new()
                        .size(Length::Fill(1), Length::Content)
                        .fg(t.text_muted)
                        .text(TextRef::Static("旋钮切换 · 确认编辑 · 返回"))
                        .max_lines(1);
                    ui.label(keys::FOOTER_TEXT, f_lbl)
                })
            })?;

            // 4. Optional Modal
            if ui.optional(model.reset_modal_open) {
                let wt = t.widget_theme();
                liuli_widgets::dialog(
                    ui,
                    MODAL_DIALOG_KEYS,
                    liuli_widgets::DialogSpec::confirm("恢复", "取消")
                        .with_title("恢复默认设置？")
                        .with_body("将恢复出厂默认值。")
                        .destructive(true),
                    &wt,
                )?;
            }

            Ok(())
        })
    })
    .build(out)
}

fn setting_row<F>(
    ui: &mut Children<'_, '_>,
    key: Key,
    t: &Theme,
    clickable: bool,
    f: F,
) -> Result<(), BuildError>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    let mut row_p = NodeProps::new();
    row_p.width = Length::Fill(1);
    row_p.height = Length::Px(40);
    row_p.padding = EdgeInsets::symmetric(10, 6);
    row_p.gap = 8;
    row_p.align_cross = Align::Center;
    row_p.bg = Some(t.surface);
    row_p.border_color = Some(t.border);
    row_p.border_width = 1;
    row_p.radius = 6;
    row_p.clickable = clickable;
    ui.row(key, row_p, f)
}

fn add_row_label(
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

fn add_toggle(
    ui: &mut Children<'_, '_>,
    key: Key,
    checked: bool,
    t: &Theme,
) -> Result<(), BuildError> {
    ui.toggle(
        key,
        NodeProps {
            checked,
            ..toggle_props(t)
        },
    )
}

fn toggle_props(t: &Theme) -> NodeProps {
    let mut p = t.control();
    p.width = Length::Px(40);
    p.height = Length::Px(24);
    p.bg = Some(t.track_off);
    p.accent = t.accent;
    p.fg = t.knob;
    p.focusable = true;
    p
}
