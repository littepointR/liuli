use crate::view::{PERCENT, SOUND_SWITCH, SOUND_TEXT, TEMPERATURE, brightness_slider};
use liuli::prelude::*;
use liuli_widgets::bind;

use crate::terminal::{TerminalLayout, terminal_keys as tk};
use crate::theme::Theme;

pub fn build_settings(
    model: &TerminalLayout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
    t: &Theme,
) -> Result<(), BuildError> {
    let mut scroll_p = NodeProps::new();
    scroll_p.width = Length::Fill(1);
    scroll_p.height = Length::Fill(1);
    scroll_p.padding = EdgeInsets {
        top: 6,
        right: 8,
        bottom: 6,
        left: 6,
    };
    scroll_p.gap = 4;
    scroll_p.accent = t.accent;

    ui.scroll_y(tk::SET_SCROLL, scroll_p, |ui| {
        let value_label = |width| {
            Props::<Label>::new()
                .size(Length::Px(width), Length::Content)
                .max_lines(1)
                .font(FontId::Small12)
                .text_align(TextAlign::End)
                .fg(t.text_muted)
        };

        // Row 0: 屏幕亮度 (repeatable - / + + Slider)
        setting_row(ui, tk::SET_ROW_BRIGHTNESS, t, false, |ui| {
            add_row_label(ui, tk::SET_LBL_BRIGHTNESS, "屏幕亮度", t)?;
            ui.label(
                tk::SET_VAL_BRIGHTNESS,
                value_label(38).text(bind!(values => &PERCENT)),
            )?;

            let step_btn = t
                .button()
                .size(Length::Px(24), Length::Px(24))
                .padding(EdgeInsets::symmetric(4, 2))
                .bg(t.surface_alt)
                .radius(5)
                .fg(t.text)
                .accent(t.surface_alt)
                .text_align(TextAlign::Center)
                .max_lines(1)
                .input(
                    InputSpec::READ_ONLY
                        .with_focusable(true)
                        .with_repeatable(true),
                )
                .border(t.border, 1);
            ui.button(tk::SET_BTN_BRIGHT_DEC, step_btn.text("-"))?;

            brightness_slider(ui, tk::SET_SLIDER_BRIGHTNESS, 74, t, values)?;

            ui.button(tk::SET_BTN_BRIGHT_INC, step_btn.text("+"))
        })?;

        // Row 1: 提示音
        setting_row(ui, tk::SET_ROW_SOUND, t, true, |ui| {
            add_row_label(ui, tk::SET_LBL_SOUND, "提示音", t)?;
            ui.label(
                tk::SET_STATE_SOUND,
                value_label(44).text(bind!(values => &SOUND_TEXT)),
            )?;
            ui.output(tk::SET_TOGGLE_SOUND, toggle_props(t), values, &SOUND_SWITCH)
        })?;

        // Row 2: 深色主题
        setting_row(ui, tk::SET_ROW_THEME, t, true, |ui| {
            add_row_label(ui, tk::SET_LBL_THEME, "深色主题", t)?;
            let th_str = if model.settings.dark_theme {
                "开启"
            } else {
                "关闭"
            };
            ui.label(tk::SET_STATE_THEME, value_label(44).text(th_str))?;
            add_cubic_toggle(ui, tk::SET_TOGGLE_THEME, model.settings.dark_theme, t)
        })?;

        // Row 3: 实时监测
        setting_row(ui, tk::SET_ROW_MONITOR, t, true, |ui| {
            add_row_label(ui, tk::SET_LBL_MONITOR, "实时监测", t)?;
            ui.label(
                tk::SET_STATE_MONITOR,
                value_label(44).text(bind!(values => &crate::view::MONITOR_TEXT)),
            )?;
            ui.output(
                tk::SET_TOGGLE_MONITOR,
                toggle_props(t),
                values,
                &crate::view::MONITOR_SWITCH,
            )
        })?;

        // Row 4: 设备温度
        setting_row(ui, tk::SET_ROW_TEMP, t, false, |ui| {
            add_row_label(ui, tk::SET_LBL_TEMP, "设备温度", t)?;
            ui.label(
                tk::SET_VAL_TEMP,
                value_label(80).text(bind!(values => &TEMPERATURE)),
            )
        })?;

        // Row 5: 恢复默认
        setting_row(ui, tk::SET_ROW_RESET, t, true, |ui| {
            add_row_label(ui, tk::SET_LBL_RESET, "恢复默认", t)?;
            let reset_btn = t
                .button()
                .size(Length::Px(84), Length::Px(26))
                .padding(EdgeInsets::symmetric(8, 3))
                .bg(t.surface_alt)
                .radius(6)
                .fg(t.danger_text)
                .accent(t.surface_alt)
                .icon(IconKind::Reset)
                .text(TextRef::Static("重设"))
                .max_lines(1)
                .focusable(true)
                .border(t.border, 1);
            ui.button(tk::SET_BTN_RESET, reset_btn)
        })
    })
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
    row_p.height = Length::Px(38);
    row_p.padding = EdgeInsets::symmetric(8, 5);
    row_p.gap = 5;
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
    let lp = Props::new()
        .size(Length::Fill(1), Length::Content)
        .fg(t.text)
        .text(TextRef::Static(text))
        .max_lines(1);
    ui.label(key, lp)
}

fn add_cubic_toggle(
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
    let mut tp = t.control();
    tp.width = Length::Px(46);
    tp.height = Length::Px(24);
    tp.bg = Some(t.track_off);
    tp.accent = t.accent;
    tp.fg = t.knob;
    tp.focusable = true;
    tp.anim_easing = Easing::EaseOutCubic;
    tp
}
