use liuli::{
    component::{Bounded, Component, Either, container, leaf},
    prelude::*,
};
use liuli_widgets::{DialogKeys, DialogSpec, Theme, VirtualRows, dialog_component};
pub struct Product;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Model {
    pub first: u32,
    pub count: u32,
    pub confirm: bool,
    pub history: bool,
    pub offset: i32,
}
fn screen(m: &Model) -> impl Component + use<> {
    if m.history {
        Either::First(VirtualRows::<1000, 20, 80>::rows(
            [Key(20), Key(21), Key(22)],
            1000,
            m.offset,
            80,
            ScrollPolicy::FREE,
            |id| {
                leaf(Key(1000 + id), NodeKind::Button, || {
                    NodeProps::new().height(Length::Px(20))
                })
            },
        ))
    } else {
        Either::Second((
            container(
                Key(2),
                NodeKind::Column,
                NodeProps::new,
                Bounded::<3>::rows(Key(2), m.first..m.first + m.count, product_controls::record),
            ),
            m.confirm.then(|| {
                dialog_component(
                    DialogKeys::from_base(Key(30)).with_actions_row(Key(36)),
                    DialogSpec::confirm("OK", "Back")
                        .with_title("Confirm")
                        .with_body("Apply these changes?"),
                    &Theme::DARK,
                )
            }),
        ))
    }
}

impl App for Product {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;
    fn update(model: &mut Model, msg: Model, _: InstantMs) -> Change {
        *model = msg;
        Change::View
    }
    fn view(m: &Model) -> impl Scene {
        scene(Key(1), Props::new(), screen(m))
    }
    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }
}
