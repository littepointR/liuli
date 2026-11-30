use device_ui::Device;
use liuli::prelude::*;
use liuli_sim::{
    preview::PreviewServer,
    session::AppSession,
    window::{DesktopWindow, WindowConfig},
};
fn main() -> Result<(), String> {
    let font =
        Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).map_err(|e| format!("{e:?}"))?;
    let mut storage = Storage::new();
    let mut session = AppSession::<Device>::new(
        &mut storage,
        false,
        FontSet::single(font),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )?;
    let mut force_window = false;
    let mut use_web = false;
    let mut close_after_ms: Option<u64> = None;
    let mut replay: Option<std::ffi::OsString> = None;
    let mut headless = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--headless") => headless = true,
            Some("--window") => force_window = true,
            Some("--web") => use_web = true,
            Some("--close-after-ms") => {
                let val = args
                    .next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or("missing --close-after-ms value")?;
                close_after_ms = Some(val.parse().map_err(|_| format!("invalid ms {val}"))?);
            }
            Some("--replay") => {
                replay = Some(args.next().ok_or("missing --replay path")?);
            }
            _ => {}
        }
    }
    if headless {
        session.step(InstantMs(1), Some(RawInput::Activate), true)?;
        println!("frame {}", session.snapshot().frame_id);
        return Ok(());
    }
    if let Some(path) = replay {
        let trace = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        return liuli_sim::preview::replay_trace(&mut session, &trace);
    }
    if !use_web {
        let config = WindowConfig::new("Device UI").with_auto_close_ms(close_after_ms);
        match DesktopWindow::run_app(&mut session, config) {
            Ok(()) => return Ok(()),
            Err(err) if force_window => return Err(err),
            Err(err) => {
                eprintln!("native window unavailable ({err}), falling back to web preview");
            }
        }
    }
    let server = PreviewServer::bind(7878)?;
    println!("http://{}", server.addr());
    server.serve_app(&mut session)
}
