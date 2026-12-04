use liuli::prelude::*;

struct Editor;
const PREEDIT: Rgb565 = Rgb565::new(31, 0, 0);
const CANCELLED: Rgb565 = Rgb565::new(0, 0, 31);
const PRESS_SAW_PREEDIT: Rgb565 = Rgb565::new(31, 63, 0);
const SAME_EDITOR: Rgb565 = Rgb565::new(0, 63, 31);
const SECOND_EDITOR: Rgb565 = Rgb565::new(31, 0, 31);
const NON_EDITOR: Rgb565 = Rgb565::new(31, 63, 31);
impl App for Editor {
    type Model = Rgb565;
    type ViewState = ();
    type Msg = Rgb565;
    fn view(model: &Rgb565) -> impl Scene {
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(*model),
            |root| {
                root.row(Key(4), NodeProps::new(), |row| {
                    for key in [Key(2), Key(3), Key(5)] {
                        row.custom(
                            key,
                            NodeProps::new()
                                .size(Length::Px(8), Length::Px(8))
                                .focusable(true)
                                .clickable(true)
                                .pointer_capture(PointerCaptureMode::Free),
                        )?;
                    }
                    Ok(())
                })
            },
        )
    }
    fn on_action(_: &Rgb565, _: UiAction) -> Option<Rgb565> {
        None
    }
    fn update(model: &mut Rgb565, color: Rgb565, _: InstantMs) -> Change {
        if *model == color {
            return Change::Unchanged;
        }
        // Root background also supplies the fallback surface color to descendants.
        *model = color;
        Change::View
    }
    fn accepts_text(_: &Rgb565, key: Key) -> bool {
        matches!(key, Key(2) | Key(3))
    }
    fn on_pointer(color: &Rgb565, key: Key, event: PointerEvent) -> Option<Rgb565> {
        if event.phase != PointerPhase::Down {
            return None;
        }
        match key {
            Key(2) if *color == PREEDIT => Some(PRESS_SAW_PREEDIT),
            Key(3) if *color == CANCELLED => Some(SECOND_EDITOR),
            Key(5) if *color == CANCELLED => Some(NON_EDITOR),
            _ => None,
        }
    }
    fn on_text(color: &Rgb565, key: Key, text: TextInput<'_>) -> Option<Rgb565> {
        Some(match text {
            TextInput::Compose("输入") => PREEDIT,
            TextInput::Commit("é🙂") => Rgb565::new(0, 63, 0),
            TextInput::Cancel if key == Key(2) && *color == PRESS_SAW_PREEDIT => SAME_EDITOR,
            TextInput::Cancel => CANCELLED,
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

#[cfg(feature = "scene-planner")]
pub fn capacity() -> liuli::component::FullDemand {
    liuli::scene::capacity_full::<Editor>(&Rgb565::default()).unwrap()
}
