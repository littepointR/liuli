use liuli::prelude::*;
use liuli_mono_demo::{MonoDemoApp, MonoDemoModel, MonoPage, mono_fonts};
use liuli_sim::{
    preview::{PreviewServer, replay_trace},
    session::AppSession,
    window::{DesktopWindow, DisplayFilter, WindowConfig},
};

fn parse_size(s: &str) -> Result<Size, String> {
    let (w, h) = s
        .split_once('x')
        .ok_or_else(|| format!("expected WxH size, got {s}"))?;
    Ok(Size::new(
        w.parse().map_err(|_| format!("invalid width in {s}"))?,
        h.parse().map_err(|_| format!("invalid height in {s}"))?,
    ))
}

fn run_headless(app: &mut AppSession<'_, 'static, MonoDemoApp>) -> Result<(), String> {
    let mut now = InstantMs(0);
    for &page in &MonoPage::ALL {
        if app.visible_center(page.tab_key()).is_none() {
            now = InstantMs(now.0 + 16);
            app.step(now, Some(RawInput::Back), true)?;
            for _ in 0..MonoPage::ALL.len() {
                if app.visible_center(page.tab_key()).is_some() {
                    break;
                }
                now = InstantMs(now.0 + 16);
                app.step(now, Some(RawInput::Nav(NavDir::Next)), true)?;
            }
        }
        let _ = app.node_text(page.tab_key());
        app.tap_key(&mut now, page.tab_key(), true)?;
        if app.engine().wakeup(now) != NextWakeup::OnEvent {
            app.settle(&mut now, 20, 40, true)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut headless = false;
    let mut force_window = false;
    let mut use_web = false;
    let mut explicit_port = false;
    let mut size = Size::new(128, 64);
    let mut port = 7879u16;
    let mut scale = 0u32;
    let mut filter = DisplayFilter::OledWhite;
    let mut close_after_ms: Option<u64> = None;
    let mut replay: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--window" => force_window = true,
            "--web" => use_web = true,
            "--size" => {
                let val = args.next().ok_or("missing --size WxH")?;
                size = parse_size(&val)?;
            }
            "--port" => {
                let val = args.next().ok_or("missing --port")?;
                port = val.parse().map_err(|_| format!("invalid port {val}"))?;
                explicit_port = true;
            }
            "--scale" => {
                let val = args.next().ok_or("missing --scale")?;
                scale = val.parse().map_err(|_| format!("invalid scale {val}"))?;
            }
            "--filter" => {
                let val = args.next().ok_or("missing --filter")?;
                filter = DisplayFilter::from_name(&val)?;
            }
            "--close-after-ms" => {
                let val = args.next().ok_or("missing --close-after-ms")?;
                close_after_ms = Some(
                    val.parse()
                        .map_err(|_| format!("invalid close-after-ms {val}"))?,
                );
            }
            "--replay" => {
                replay = Some(args.next().ok_or("missing --replay path")?);
            }
            other => return Err(format!("unknown option {other}")),
        }
    }

    let fonts = mono_fonts().map_err(|e| format!("{e:?}"))?;
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        fonts,
        size,
        InstantMs(0),
        true,
    )?;

    if let Some(path) = replay {
        let trace = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        return replay_trace(&mut app, &trace);
    }
    if headless {
        return run_headless(&mut app);
    }
    if !(use_web || (explicit_port && !force_window)) {
        let config = WindowConfig::new("liuli MonoDemo")
            .with_filter(filter)
            .with_scale(scale)
            .with_auto_close_ms(close_after_ms);
        match DesktopWindow::run_app(&mut app, config) {
            Ok(()) => return Ok(()),
            Err(err) if force_window => return Err(err),
            Err(err) => {
                eprintln!("native window unavailable ({err}), falling back to web preview");
            }
        }
    }
    let server = PreviewServer::bind(port)?;
    println!("MonoDemo http://{}", server.addr());
    server.serve_app(&mut app)
}
