use liuli::prelude::*;
use liuli_alarms::{AlarmApp, Model};
use liuli_sim::{preview::PreviewServer, session::AppSession};
fn main() -> Result<(), String> {
    let file = std::env::args_os()
        .nth(1)
        .ok_or("usage: preview <font.lf4>")?;
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let fonts = FontSet::single(Lf4Font::from_bytes(&bytes).map_err(|e| format!("{e:?}"))?);
    let mount = |store| {
        AppSession::<AlarmApp<{ liuli_alarms::viewport_for(536) }>>::new(
            store,
            Model::new(536),
            fonts,
            Size::new(240, 536),
            InstantMs(0),
            true,
        )
    };
    let mut storage = Storage::new();
    let mut app = mount(&mut storage)?;
    if let Some(path) = std::env::args_os()
        .skip_while(|arg| arg != "--replay")
        .nth(1)
    {
        let trace = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut full_storage = Box::new(Storage::new());
        let mut full = mount(&mut full_storage)?;
        let samples = liuli_sim::trace::compare_rebuilt_trace(&mut app, &mut full, &trace)?;
        println!(
            "{} input frames match the rebuilt alarm view",
            samples.len()
        );
        return Ok(());
    }
    let server = PreviewServer::bind(7878)?;
    println!("http://{}", server.addr());
    server.serve_app(&mut app)
}
