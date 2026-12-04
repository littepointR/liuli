use liuli::prelude::*;
use liuli_alarms::{AlarmApp, LIST_VIEWPORT, Model};

pub type App = AlarmApp<LIST_VIEWPORT>;

pub fn font() -> Lf4Font<'static> {
    liuli_alarms::BODY_FONT
}

pub fn create(storage: &mut Storage, screen: Rect) -> Result<Engine<'_, 'static, App>, BuildError> {
    Engine::new_in_place(
        storage,
        Model::new(screen.h as u16),
        font(),
        screen,
        InstantMs(0),
    )
}

liuli_web::export_app!(create);
