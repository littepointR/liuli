use crate::settings_helpers::AddRowLabel;
use crate::settings_helpers::{RowDensity, setting_row_props, toggle_props};
use crate::terminal::{TerminalLayout, terminal_keys as tk};
use crate::theme::Theme;
use crate::view::{PERCENT, SLIDER, SOUND_SWITCH, SOUND_TEXT, TEMPERATURE, brightness_slider};
use liuli::prelude::*;

#[liuli::page_widget(name = Settings)]
pub fn build_settings(
    model: &TerminalLayout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
    t: &Theme,
) -> Result<(), BuildError> {
    let density = RowDensity::TERMINAL;
    let step = t
        .button()
        .size(Length::Px(24), Length::Px(24))
        .padding(EdgeInsets::symmetric(4, 2))
        .bg(t.surface_alt)
        .radius(5)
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
        ScrollY(tk::SET_SCROLL) {
            width: Fill; height: Fill; padding: EdgeInsets { top: 6, right: 8, bottom: 6, left: 6 };
            gap: 4; accent: t.accent;
            Row(tk::SET_ROW_BRIGHTNESS) {
                props: setting_row_props(t, density, false);
                AddRowLabel(tk::SET_LBL_BRIGHTNESS) { text: "屏幕亮度"; theme: t; }
                Label(tk::SET_VAL_BRIGHTNESS) { width: Px(38); height: Content; max_lines: 1; font: FontId::Small12; text_align: TextAlign::End; fg: t.text_muted; output: &PERCENT; }
                Button(tk::SET_BTN_BRIGHT_DEC) { props: step.into(); fg: t.text; text: "-"; }
                Slider(tk::SET_SLIDER_BRIGHTNESS) { props: brightness_slider(t, 74); range: 0..=100; step: 5; output: &SLIDER; }
                Button(tk::SET_BTN_BRIGHT_INC) { props: step.into(); fg: t.text; text: "+"; }
            }
            Row(tk::SET_ROW_SOUND) {
                props: setting_row_props(t, density, true);
                AddRowLabel(tk::SET_LBL_SOUND) { text: "提示音"; theme: t; }
                Label(tk::SET_STATE_SOUND) { width: Px(44); height: Content; max_lines: 1; font: FontId::Small12; text_align: TextAlign::End; fg: t.text_muted; output: &SOUND_TEXT; }
                Toggle(tk::SET_TOGGLE_SOUND) { props: toggle_props(t, density); output: &SOUND_SWITCH; }
            }
            Row(tk::SET_ROW_THEME) {
                props: setting_row_props(t, density, true);
                AddRowLabel(tk::SET_LBL_THEME) { text: "深色主题"; theme: t; }
                Label(tk::SET_STATE_THEME) { width: Px(44); height: Content; max_lines: 1; font: FontId::Small12; text_align: TextAlign::End; fg: t.text_muted; text: if model.settings.dark_theme { "开启" } else { "关闭" }; }
                Toggle(tk::SET_TOGGLE_THEME) { props: toggle_props(t, density); checked: model.settings.dark_theme; }
            }
            Row(tk::SET_ROW_MONITOR) {
                props: setting_row_props(t, density, true);
                AddRowLabel(tk::SET_LBL_MONITOR) { text: "实时监测"; theme: t; }
                Label(tk::SET_STATE_MONITOR) { width: Px(44); height: Content; max_lines: 1; font: FontId::Small12; text_align: TextAlign::End; fg: t.text_muted; output: &crate::view::MONITOR_TEXT; }
                Toggle(tk::SET_TOGGLE_MONITOR) { props: toggle_props(t, density); output: &crate::view::MONITOR_SWITCH; }
            }
            Row(tk::SET_ROW_TEMP) {
                props: setting_row_props(t, density, false);
                AddRowLabel(tk::SET_LBL_TEMP) { text: "设备温度"; theme: t; }
                Label(tk::SET_VAL_TEMP) { width: Px(80); height: Content; max_lines: 1; font: FontId::Small12; text_align: TextAlign::End; fg: t.text_muted; output: &TEMPERATURE; }
            }
            Row(tk::SET_ROW_RESET) {
                props: setting_row_props(t, density, true);
                AddRowLabel(tk::SET_LBL_RESET) { text: "恢复默认"; theme: t; }
                Button(tk::SET_BTN_RESET) {
                    props: t.button().into(); icon: IconKind::Reset; width: Px(84); height: Px(26); padding: EdgeInsets::symmetric(8, 3);
                    bg: t.surface_alt; radius: 6; fg: t.danger_text; accent: t.surface_alt; text: "重设";
                    max_lines: 1; focusable: true; border: (t.border, 1);
                }
            }
        }
    }}
}
