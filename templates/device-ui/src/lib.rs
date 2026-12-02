#![no_std]
use liuli::component::{Component, container, leaf};
use liuli::prelude::*;
use liuli_widgets::Theme;

pub struct Device;
impl App for Device {
    type Model = bool;
    type Msg = ();
    fn update(value: &mut bool, _: (), _: InstantMs) -> Change {
        *value = !*value;
        Change::View
    }
    fn view(value: &bool) -> impl Scene {
        let theme = if *value { Theme::LIGHT } else { Theme::DARK };
        scene(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(theme.background),
            controls(theme),
        )
    }
    fn on_action(_: &bool, event: UiAction) -> Option<()> {
        (event.key == Key(2) && event.kind == ActionKind::Activate).then_some(())
    }
}

fn controls(theme: Theme) -> impl Component {
    container(
        Key(3),
        NodeKind::Column,
        move || {
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(theme.spacing()))
                .align_cross(Align::Center)
                .justify(Justify::Center)
        },
        leaf(Key(2), NodeKind::Button, move || NodeProps {
            text: TextRef::Static("Theme"),
            ..theme.primary_button()
        }),
    )
}
