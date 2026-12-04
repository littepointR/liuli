use liuli::prelude::*;

#[derive(Clone, Copy, Default, PartialEq)]
enum Replacement {
    #[default]
    OtherKey,
    ReuseKey,
    Remove,
    OtherKind,
    ModalRoot,
}

#[derive(Default)]
struct Model {
    page: u8,
    replacement: Replacement,
    switch_at: Option<InstantMs>,
    color: Rgb565,
}
struct Editors;
impl App for Editors {
    type Model = Model;
    type ViewState = ();
    type Msg = ();
    fn view(m: &Model) -> impl Scene {
        let switched = m.page != 0;
        let modal = switched && m.replacement == Replacement::ModalRoot;
        layout(
            if modal { Key(4) } else { Key(1) },
            Props::new()
                .bg(m.color)
                .size(Length::Fill(1), Length::Fill(1)),
            move |ui| {
                if switched && m.replacement == Replacement::Remove {
                    return Ok(());
                }
                let key = if switched && m.replacement == Replacement::OtherKey {
                    Key(3)
                } else {
                    Key(2)
                };
                let field = NodeProps::new()
                    .size(Length::Px(8), Length::Px(8))
                    .focusable(true)
                    .clickable(true);
                if modal {
                    ui.modal(Key(1), NodeProps::new(), |ui| ui.custom(key, field))
                } else if switched && m.replacement == Replacement::OtherKind {
                    ui.button(key, Props::new().size(Length::Px(8), Length::Px(8)))
                } else {
                    ui.custom(key, field)
                }
            },
        )
    }
    fn page_id(m: &Model) -> u8 {
        match m.replacement {
            Replacement::OtherKind | Replacement::ModalRoot => 0,
            _ => m.page,
        }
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
        let color = match op {
            TextInput::Compose(s) if m.page == 0 => {
                m.switch_at = Some(now.saturating_add(100));
                m.replacement = match s {
                    "reuse" => Replacement::ReuseKey,
                    "remove" => Replacement::Remove,
                    "kind" => Replacement::OtherKind,
                    "modal" => Replacement::ModalRoot,
                    _ => Replacement::OtherKey,
                };
                // Scheduling a replacement leaves the mounted editor and its surface intact.
                return Some(Change::Unchanged);
            }
            TextInput::Commit("old") if m.page == 0 => Rgb565::new(0, 63, 0),
            TextInput::Commit("new") => Rgb565::new(0, 63, 0),
            _ => Rgb565::new(31, 0, 0), // Any stale edit is visible.
        };
        if color == m.color {
            return Some(Change::Unchanged);
        }
        // Descendants inherit this surface when a control supplies no background.
        m.color = color;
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

#[cfg(feature = "scene-planner")]
pub fn capacity() -> liuli::component::FullDemand {
    let mut demand = liuli::scene::capacity_full::<Editors>(&Model::default()).unwrap();
    for replacement in [
        Replacement::OtherKey,
        Replacement::ReuseKey,
        Replacement::Remove,
        Replacement::OtherKind,
        Replacement::ModalRoot,
    ] {
        let state = Model {
            page: 1,
            replacement,
            ..Model::default()
        };
        let page = liuli::scene::capacity_full::<Editors>(&state).unwrap();
        demand.tree = demand.tree.alternative(page.tree);
        demand.aux = demand.aux.alternative(page.aux);
    }
    demand
}
