use liuli::prelude::*;

pub struct Label;
impl App for Label {
    type Model = ();
    type ViewState = ();
    type Msg = ();
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
    fn view(_: &()) -> impl Scene {
        layout(Key(1), Props::new(), move |ui| {
            ui.label(Key(2), Props::new().text(TextRef::Static("A")))
        })
    }
}
