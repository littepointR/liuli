#![no_std]
use liuli::prelude::*;
use liuli_widgets::{ButtonVariant, Theme, bind};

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

impl App for Device {
    type Model = DeviceModel;
    type ViewState = bool;
    type Msg = Message;
    const OUTPUT_VIEW: Option<OutputView<DeviceModel, bool>> = Some(OutputView::fixed(
        layout_inputs!([light = Input::Light.source()], light),
        Input::read,
        &CONTROLS,
        style,
    ));

    fn update(model: &mut DeviceModel, msg: Message, _: InstantMs) -> Change {
        match msg {
            Message::Theme => Input::Light.set(model, !model.light),
            Message::Brightness(v) => Input::Brightness.set(model, v),
        }
    }
    fn on_action(_: &DeviceModel, event: UiAction) -> Option<Message> {
        match (event.key, event.kind) {
            (THEME, ActionKind::Activate) => Some(Message::Theme),
            (BRIGHTNESS, ActionKind::SetValue(v)) => Some(Message::Brightness(v)),
            _ => None,
        }
    }
}

const ROOT: Key = Key(1);
const THEME: Key = Key(2);
const COLUMN: Key = Key(3);
const READOUT: Key = Key(4);
const BRIGHTNESS: Key = Key(5);

fixed_page! {
    static CONTROLS = [
        PageNode::root(
            ROOT,
            Props::new().size(Length::Fill(1), Length::Fill(1)),
        ),
        PageNode::column(
            COLUMN,
            ROOT,
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .align_cross(Align::Center)
                .justify(Justify::Center),
        ),
        PageNode::leaf(
            THEME,
            COLUMN,
            Props::<Button>::new().text("Theme").fixed(),
        ),
        PageNode::leaf(
            READOUT,
            COLUMN,
            Props::<Label>::new()
                .size(Length::Content, Length::Content)
                .max_lines(1)
                .text(bind!(Input::Brightness, "{:>3}%"))
                .fixed(),
        ),
        PageNode::leaf(
            BRIGHTNESS,
            COLUMN,
            Props::<Slider>::new()
                .size(Length::Content, Length::Content)
                .range(0, 100, 1)
                .focusable(true)
                .value(bind!(Input::Brightness))
                .fixed(),
        ),
    ];
}

fn style(light: &bool, _: Key, node: PageStyle<'_>) {
    let theme = if *light { &Theme::LIGHT } else { &Theme::DARK };
    match node {
        PageStyle::Root(mut root) => root.bg(theme.background),
        PageStyle::Column(mut column) => column.padding(EdgeInsets::all(theme.spacing())),
        PageStyle::Button(mut button) => theme.style_button(&mut button, ButtonVariant::Primary),
        PageStyle::Label(mut label) => label.fg(theme.text),
        PageStyle::Slider(mut slider) => {
            slider.fg(theme.text);
            slider.accent(theme.accent);
        }
        _ => {}
    }
}
