use liuli::prelude::*;
use liuli_lvgl_widgets::{Model, WidgetsApp, fonts};
use liuli_sim::{
    session::AppSession,
    window::{DesktopWindow, WindowConfig},
};

fn main() -> Result<(), String> {
    let size = Size::new(800, 480);
    let mut model = Model::new(size);
    for option in std::env::args().skip(1) {
        match option.as_str() {
            "--slideshow" => model.start_slideshow(InstantMs(0)),
            _ => {
                return Err(format!(
                    "unknown option {option}; use --slideshow for automatic playback"
                ));
            }
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut session =
        AppSession::<WidgetsApp>::new(&mut storage, model, fonts(), size, InstantMs(0), true)?;
    DesktopWindow::run_app(
        &mut session,
        WindowConfig::new("Liuli | LVGL Widgets").with_hud(false),
    )
}
