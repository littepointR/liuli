use liuli::prelude::*;

#[derive(Default)]
struct Model {
    page: u8,
    reuse_key: bool,
    remove_editor: bool,
    switch_at: Option<InstantMs>,
    color: Rgb565,
}
struct Editors;
impl App for Editors {
    type Model = Model;
    type Msg = ();
    fn view(m: &Model) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new()
                .bg(m.color)
                .size(Length::Fill(1), Length::Fill(1)),
            |ui| {
                if m.page == 0 || !m.remove_editor {
                    let key = if m.page == 0 || m.reuse_key {
                        Key(2)
                    } else {
                        Key(3)
                    };
                    ui.custom(
                        key,
                        NodeProps::new()
                            .size(Length::Px(8), Length::Px(8))
                            .focusable(true)
                            .clickable(true),
                    )?;
                }
                Ok(())
            },
        )
    }
    fn page_id(m: &Model) -> u8 {
        m.page
    }
    fn on_action(_: &Model, _: UiAction) -> Option<()> {
        None
    }
    fn update(_: &mut Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_timer(m: &mut Model, now: InstantMs) -> Change {
        if m.switch_at.is_some_and(|time| now >= time) {
            m.switch_at = None;
            m.page = 1;
            m.color = Rgb565::new(31, 63, 31);
            return Change::View;
        }
        Change::Unchanged
    }
    fn accepts_text(_: &Model, key: Key) -> bool {
        matches!(key, Key(2) | Key(3))
    }
    fn update_text(m: &mut Model, _: Key, op: TextInput<'_>, now: InstantMs) -> Option<Change> {
        match op {
            TextInput::Compose(s) if m.page == 0 => {
                m.switch_at = Some(now.saturating_add(100));
                m.reuse_key = s == "reuse";
                m.remove_editor = s == "remove";
            }
            TextInput::Commit("old") if m.page == 0 => m.color = Rgb565::new(0, 63, 0),
            TextInput::Commit("new") => m.color = Rgb565::new(0, 63, 0),
            _ => m.color = Rgb565::new(31, 0, 0), // Any stale edit is visible.
        }
        Some(Change::View)
    }
}
liuli_web::export_app!(|storage, bounds| Engine::<Editors>::new_in_place(
    storage,
    Model::default(),
    Lf4Font::from_bytes(include_bytes!("../body.lf4")).unwrap(),
    bounds,
    InstantMs(0)
));
