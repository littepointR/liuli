use liuli::prelude::*;

struct Editor;
impl App for Editor {
    type Model = Rgb565;
    type Msg = Rgb565;
    fn view(model: &Rgb565) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(*model),
            |root| {
                root.button(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Px(8), Length::Px(8))
                        .focusable(true),
                )
            },
        )
    }
    fn on_action(_: &Rgb565, _: UiAction) -> Option<Rgb565> {
        None
    }
    fn update(model: &mut Rgb565, color: Rgb565, _: InstantMs) -> Change {
        *model = color;
        Change::View
    }
    fn accepts_text(_: &Rgb565, key: Key) -> bool {
        key == Key(2)
    }
    fn on_text(_: &Rgb565, _: Key, text: TextInput<'_>) -> Option<Rgb565> {
        Some(match text {
            TextInput::Compose("输入") => Rgb565::new(31, 0, 0),
            TextInput::Commit("é🙂") => Rgb565::new(0, 63, 0),
            TextInput::Cancel => Rgb565::new(0, 0, 31),
            _ => return None,
        })
    }
}
liuli_web::export_app!(|storage, bounds| Engine::<Editor>::new_in_place(
    storage,
    Rgb565::new(0, 0, 0),
    Lf4Font::from_bytes(include_bytes!("../body.lf4")).unwrap(),
    bounds,
    InstantMs(0)
));
