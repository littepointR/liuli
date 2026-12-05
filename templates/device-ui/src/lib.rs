#![no_std]
use liuli::prelude::*;
use liuli_widgets::Theme;

pub struct Device;
#[derive(Default)]
pub struct DeviceModel {
    light: bool,
    brightness: i16,
}
pub enum Message {
    Theme,
    Brightness(i16),
}
output_sources! { struct Input for DeviceModel { Brightness: i16 => brightness, Light: bool => light } }

const ROOT: Key = Key(1);
const THEME: Key = Key(2);
const READOUT: Key = Key(4);
const BRIGHTNESS: Key = Key(5);

page! {
    page CONTROLS(ROOT) {
        inputs: Input;
        theme: if light { Theme::LIGHT } else { Theme::DARK };

        Column {
            width: Fill;
            height: Fill;
            align: Center;
            Button(THEME) {
                text: "Theme";
                variant: Primary;
                activated => Message::Theme;
            }
            Label(READOUT) {
                text: "{brightness:>3}%";
                max_lines: 1;
            }
            Slider(BRIGHTNESS) {
                range: 0..=100;
                value: brightness;
                changed(v) => Message::Brightness(v);
            }
        }
    }
}

impl App for Device {
    type Model = DeviceModel;
    type Msg = Message;
    CONTROLS!();

    fn update(model: &mut DeviceModel, msg: Message, _: InstantMs) -> Change {
        match msg {
            Message::Theme => Input::Light.set(model, !model.light),
            Message::Brightness(v) => Input::Brightness.set(model, v),
        }
    }
}
