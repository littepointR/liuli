use crate::settings_helpers::AddRowLabel;
use crate::settings_helpers::ResetModal;
use liuli::prelude::*;

use crate::model::{SettingsModel, SettingsMsg};
use crate::settings_helpers::{
    RowDensity, reset_dialog_keys, resolve_reset_modal, setting_row_props, toggle_props,
};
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

const MODAL_DIALOG_KEYS: liuli_widgets::DialogKeys = reset_dialog_keys(
    keys::MODAL,
    keys::MODAL_CARD,
    keys::BTN_CONFIRM,
    keys::BTN_CANCEL,
    keys::MODAL_TITLE,
    keys::MODAL_BODY,
    keys::MODAL_BTNS,
);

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

#[liuli::page_widget(name = BrightnessSlider)]
pub(crate) fn brightness_slider(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: u32,
    t: &Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let control = t.control();
    page! { children(ui) {
        values: values;
        Slider(key) {
            width: Px(width); height: Px(24); range: 0..=100; step: 5;
            bg: t.track_off; accent: t.accent; fg: t.knob; focusable: true;
            focus_ring: (control.focus_color, control.focus_ring); output: &SLIDER;
        }
    }}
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
            return resolve_reset_modal(
                MODAL_DIALOG_KEYS,
                event,
                SettingsMsg::ConfirmReset,
                SettingsMsg::CancelReset,
            );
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
            _ => resolve_reset_modal(
                MODAL_DIALOG_KEYS,
                event,
                SettingsMsg::ConfirmReset,
                SettingsMsg::CancelReset,
            ),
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

    let density = RowDensity::STANDALONE;
    page! { scene(keys::ROOT) {
        values: values; bg: t.bg; theme_id: t.id;
        Stack(keys::STACK) {
            width: Fill; height: Fill;
            Column(keys::MAIN_COL) {
                width: Fill; height: Fill; align_cross: Align::Stretch;
                Row(keys::HEADER) {
                    width: Fill; height: Px(32); padding: EdgeInsets::symmetric(12, 6);
                    bg: t.header_bg; border: (t.border, 1); align_cross: Align::Center;
                    Label(keys::HEADER_TITLE) { width: Fill; height: Content; fg: t.text; text: "设备设置"; max_lines: 1; }
                }
                ScrollY(keys::SCROLL) {
                    width: Fill; height: Fill; gap: 4; accent: t.accent;
                    padding: EdgeInsets { top: 10, right: 8, bottom: 10, left: 6 };
                    Row(keys::ROW_BRIGHTNESS) {
                        props: setting_row_props(t, density, false);
                        AddRowLabel(keys::LBL_BRIGHTNESS) { text: "屏幕亮度"; theme: t; }
                        Label(keys::VAL_BRIGHTNESS) { width: Px(48); height: Content; max_lines: 1; fg: t.text_muted; output: &PERCENT; }
                        BrightnessSlider(keys::SLIDER_BRIGHTNESS) { width: 96; theme: t; values: values; }
                    }
                    Row(keys::ROW_SOUND) {
                        props: setting_row_props(t, density, true);
                        AddRowLabel(keys::LBL_SOUND) { text: "提示音"; theme: t; }
                        Label(keys::STATE_SOUND) { width: Px(44); height: Content; max_lines: 1; fg: t.text_muted; output: &SOUND_TEXT; }
                        Toggle(keys::TOGGLE_SOUND) { props: toggle_props(t, density); output: &SOUND_SWITCH; }
                    }
                    Row(keys::ROW_THEME) {
                        props: setting_row_props(t, density, true);
                        AddRowLabel(keys::LBL_THEME) { text: "深色主题"; theme: t; }
                        Label(keys::STATE_THEME) { width: Px(44); height: Content; max_lines: 1; fg: t.text_muted; text: if model.dark_theme { "开启" } else { "关闭" }; }
                        Toggle(keys::TOGGLE_THEME) { props: toggle_props(t, density); checked: model.dark_theme; }
                    }
                    Row(keys::ROW_MONITOR) {
                        props: setting_row_props(t, density, true);
                        AddRowLabel(keys::LBL_MONITOR) { text: "实时监测"; theme: t; }
                        Label(keys::STATE_MONITOR) { width: Px(44); height: Content; max_lines: 1; fg: t.text_muted; output: &MONITOR_TEXT; }
                        Toggle(keys::TOGGLE_MONITOR) { props: toggle_props(t, density); output: &MONITOR_SWITCH; }
                    }
                    Row(keys::ROW_TEMP) {
                        props: setting_row_props(t, density, false);
                        AddRowLabel(keys::LBL_TEMP) { text: "设备温度"; theme: t; }
                        Label(keys::VAL_TEMP) { width: Px(80); height: Content; max_lines: 1; fg: t.text_muted; output: &TEMPERATURE; }
                    }
                    Row(keys::ROW_RESET) {
                        props: setting_row_props(t, density, true);
                        AddRowLabel(keys::LBL_RESET) { text: "恢复默认"; theme: t; }
                        Button(keys::BTN_RESET) {
                            props: t.button().into(); width: Px(76); height: Px(26); padding: EdgeInsets::symmetric(8, 3);
                            bg: t.surface_alt; radius: 6; fg: t.danger_text; accent: t.surface_alt; text: "重设";
                            max_lines: 1; focusable: true; border: (t.border, 1);
                        }
                    }
                }
                Row(keys::FOOTER) {
                    width: Fill; height: Px(24); padding: EdgeInsets::symmetric(10, 3);
                    bg: t.header_bg; border: (t.border, 1); align_cross: Align::Center;
                    Label(keys::FOOTER_TEXT) { width: Fill; height: Content; fg: t.text_muted; text: "旋钮切换 · 确认编辑 · 返回"; max_lines: 1; }
                }
            }
            if model.reset_modal_open { ResetModal { dialog_keys: MODAL_DIALOG_KEYS; theme: t; } }
        }
    }}.build(out)
}
