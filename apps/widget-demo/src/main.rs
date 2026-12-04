use liuli::prelude::*;
use liuli_sim::{
    preview::{PreviewServer, replay_trace},
    session::AppSession,
    window::{DesktopWindow, DisplayFilter, WindowConfig},
};
use liuli_widget_demo::{Catalog, FONT, Model, PAGES, Page};
use std::path::{Path, PathBuf};

type Session<'s> = AppSession<'s, 'static, Catalog>;
fn input(app: &mut Session<'_>, clock: &mut u64, event: RawInput) -> Result<(), String> {
    *clock += 16;
    app.step(InstantMs(*clock), Some(event), true)?;
    Ok(())
}
fn center(app: &Session<'_>, key: u32) -> Result<Point, String> {
    let node = app
        .engine()
        .active_tree()
        .node_by_key(Key(key))
        .ok_or_else(|| format!("missing key {key}"))?;
    let r = node.visible_rect;
    if r.w == 0 || r.h == 0 {
        return Err(format!("key {key} is clipped"));
    }
    Ok(Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32))
}
fn tap(app: &mut Session<'_>, clock: &mut u64, key: u32) -> Result<(), String> {
    let pos = center(app, key)?;
    let id = PointerId(1);
    input(app, clock, RawInput::PointerDown { id, pos })?;
    input(app, clock, RawInput::PointerUp { id, pos })
}
fn shot(app: &Session<'_>, dir: Option<&Path>, name: &str) -> Result<(), String> {
    if let Some(dir) = dir {
        std::fs::write(dir.join(format!("{name}.png")), app.screen().to_png())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn exercise(app: &mut Session<'_>, dir: Option<&Path>) -> Result<(), String> {
    let mut clock = 0u64;
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    shot(app, dir, "00-home")?;
    input(app, &mut clock, RawInput::Nav(NavDir::Next))?;
    input(app, &mut clock, RawInput::Nav(NavDir::Prev))?;
    tap(app, &mut clock, 5)?;
    shot(app, dir, "00-home-alternate")?;
    tap(app, &mut clock, 5)?;
    for (i, &(page, name, _)) in PAGES.iter().enumerate() {
        if page.parent() != Page::Home {
            tap(app, &mut clock, page.parent().route_key().0)?;
        }
        tap(app, &mut clock, page.route_key().0)?;
        shot(app, dir, &format!("{:02}-{page:?}", i + 1))?;
        match page {
            Page::Inputs => {
                tap(app, &mut clock, 30)?;
                tap(app, &mut clock, 31)?;
                tap(app, &mut clock, 32)?;
            }
            Page::Data => {
                tap(app, &mut clock, 44)?;
            }
            Page::Choices => {
                tap(app, &mut clock, 54)?;
                tap(app, &mut clock, 51)?;
                tap(app, &mut clock, 57)?;
                shot(app, dir, "03-value")?;
            }
            Page::Feedback => {
                tap(app, &mut clock, 60)?;
                clock += 3100;
                app.step(InstantMs(clock), None, true)?;
                tap(app, &mut clock, 60)?;
                shot(app, dir, "04-dialog")?;
                clock += 4000;
                app.step(InstantMs(clock), None, true)?;
                input(app, &mut clock, RawInput::Back)?;
                tap(app, &mut clock, 60)?;
                tap(app, &mut clock, 63)?;
                shot(app, dir, "04-toast")?;
                clock += 2100;
                app.step(InstantMs(clock), None, true)?;
            }
            Page::List => {
                tap(app, &mut clock, 2000)?;
                tap(app, &mut clock, 90)?;
                clock += 1100;
                app.step(InstantMs(clock), None, true)?;
                tap(app, &mut clock, 90)?;
                tap(app, &mut clock, Page::List.route_key().0)?;
                input(app, &mut clock, RawInput::Nav(NavDir::Next))?;
                let id = PointerId(1);
                input(
                    app,
                    &mut clock,
                    RawInput::PointerDown {
                        id,
                        pos: Point::new(120, 430),
                    },
                )?;
                input(
                    app,
                    &mut clock,
                    RawInput::PointerMove {
                        id,
                        pos: Point::new(120, 110),
                    },
                )?;
                clock += 140;
                input(
                    app,
                    &mut clock,
                    RawInput::PointerUp {
                        id,
                        pos: Point::new(120, 110),
                    },
                )?;
                let tree = app.engine().active_tree();
                let row = tree
                    .nodes
                    .iter()
                    .find(|n| {
                        n.occupied
                            && (1000..2000).contains(&n.key.0)
                            && n.layout_rect.intersect(n.clip_rect) == n.layout_rect
                    })
                    .ok_or_else(|| String::from("missing visible tape library row"))?
                    .key
                    .0;
                tap(app, &mut clock, row)?;
                tap(app, &mut clock, Page::List.route_key().0)?;
            }
            Page::Icons => {
                for key in 200..211 {
                    tap(app, &mut clock, key)?;
                }
            }
            Page::Image => {
                tap(app, &mut clock, 72)?;
                tap(app, &mut clock, 73)?;
                tap(app, &mut clock, 74)?;
            }
            #[cfg(feature = "enhanced")]
            Page::Text => {
                tap(app, &mut clock, 80)?;
                clock += 16;
                app.text(InstantMs(clock), TextInput::Compose("告警"), true)?;
                clock += 16;
                app.text(InstantMs(clock), TextInput::Cancel, true)?;
                for key in 81..=84 {
                    tap(app, &mut clock, key)?;
                }
                tap(app, &mut clock, 863)?;
                tap(app, &mut clock, 85)?;
                tap(app, &mut clock, 85)?;
            }
            Page::Depth => exercise_depth(app, &mut clock, dir)?,
            Page::Motion => exercise_motion(app, &mut clock, dir)?,
            Page::Home => unreachable!(),
        }
        tap(app, &mut clock, 3)?;
        if page.parent() != Page::Home {
            tap(app, &mut clock, Page::Home.route_key().0)?;
        }
        println!("{name}: passed");
    }
    Ok(())
}
fn exercise_motion(
    app: &mut Session<'_>,
    clock: &mut u64,
    dir: Option<&Path>,
) -> Result<(), String> {
    tap(app, clock, 406)?;
    *clock += 600;
    app.step(InstantMs(*clock), None, true)?;
    shot(app, dir, "animations-halfway")?;
    tap(app, clock, 406)?;
    *clock += 1700;
    app.step(InstantMs(*clock), None, true)?;
    tap(app, clock, 410)?;
    tap(app, clock, 406)?;
    *clock += 60;
    app.step(InstantMs(*clock), None, true)?;
    tap(app, clock, 412)?;
    *clock += 2640;
    app.step(InstantMs(*clock), None, true)?;
    tap(app, clock, 406)?;
    tap(app, clock, 407)?;
    tap(app, clock, 406)?;
    Ok(())
}
fn exercise_depth(
    app: &mut Session<'_>,
    clock: &mut u64,
    dir: Option<&Path>,
) -> Result<(), String> {
    let id = PointerId(3);
    let pos = center(app, 305)?;
    input(app, clock, RawInput::PointerDown { id, pos })?;
    *clock += 60;
    app.step(InstantMs(*clock), None, true)?;
    shot(app, dir, "depth-press")?;
    input(app, clock, RawInput::PointerUp { id, pos })?;
    tap(app, clock, 306)?;
    #[cfg(feature = "enhanced")]
    {
        *clock += 200;
        app.step(InstantMs(*clock), None, true)?;
        tap(app, clock, 307)?;
        let start = *clock;
        *clock = start + 160;
        app.step(InstantMs(*clock), None, true)?;
        shot(app, dir, "depth-tilt")?;
        *clock = start + 320;
        app.step(InstantMs(*clock), None, true)?;
        shot(app, dir, "depth-edge")?;
        *clock = start + 640;
        app.step(InstantMs(*clock), None, true)?;
        tap(app, clock, 308)?;
        tap(app, clock, 310)?;
        shot(app, dir, "depth-glass")?;
        tap(app, clock, 309)?;
    }
    Ok(())
}
fn save_scanout<A: App>(app: &AppSession<'_, '_, A>, path: &Path) -> Result<(), String> {
    let bytes: Vec<u8> = app
        .screen()
        .words()
        .iter()
        .flat_map(|p| p.to_le_bytes())
        .collect();
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn run_interactive<A: App>(
    app: &mut AppSession<'_, '_, A>,
    label: &str,
    port: u16,
    force_window: bool,
    use_web: bool,
    config: WindowConfig,
) -> Result<(), String> {
    if !use_web {
        match DesktopWindow::run_app(app, config) {
            Ok(()) => return Ok(()),
            Err(err) if force_window => return Err(err),
            Err(err) => {
                eprintln!("native window unavailable ({err}), falling back to web preview");
            }
        }
    }
    let server = PreviewServer::bind(port)?;
    println!("{label}   http://{}", server.addr());
    server.serve_app(app)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut headless = false;
    let mut showcase = true;
    let mut framebuffer_copy = false;
    let mut force_window = false;
    let mut use_web = false;
    let mut explicit_port = false;
    let mut scale = 0u32;
    let mut filter = DisplayFilter::Rgb565;
    let mut close_after_ms: Option<u64> = None;
    let mut directory = None;
    let mut replay = None;
    let mut scanout = None;
    let mut port = 7878u16;
    let mut size = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--showcase" => showcase = true,
            "--studio" => showcase = false,
            "--framebuffer-copy" => framebuffer_copy = true,
            "--window" => force_window = true,
            "--web" => use_web = true,
            "--scale" => {
                scale = args
                    .next()
                    .ok_or("missing scale")?
                    .parse()
                    .map_err(|_| "invalid scale")?;
            }
            "--filter" => {
                filter = DisplayFilter::from_name(&args.next().ok_or("missing filter")?)?;
            }
            "--close-after-ms" => {
                close_after_ms = Some(
                    args.next()
                        .ok_or("missing close-after-ms")?
                        .parse()
                        .map_err(|_| "invalid close-after-ms")?,
                );
            }
            "--size" => {
                let raw = args.next().ok_or("missing --size WxH")?;
                let Some((ws, hs)) = raw.split_once('x').or_else(|| raw.split_once('X')) else {
                    return Err("expected --size WxH (e.g. 800x480 or 240x536)".into());
                };
                let w: u32 = ws.parse().map_err(|_| "invalid --size width")?;
                let h: u32 = hs.parse().map_err(|_| "invalid --size height")?;
                if !(64..=4096).contains(&w) || !(48..=4096).contains(&h) {
                    return Err("--size dimensions must be within 64..=4096 x 48..=4096".into());
                }
                size = Some(Size::new(w, h));
            }
            "--port" => {
                port = args
                    .next()
                    .ok_or("missing port")?
                    .parse()
                    .map_err(|_| "invalid port")?;
                explicit_port = true;
            }
            "--screenshots" => {
                directory = Some(PathBuf::from(
                    args.next().ok_or("missing screenshot directory")?,
                ))
            }
            "--replay" => replay = Some(args.next().ok_or("missing trace file")?),
            "--scanout" => {
                scanout = Some(PathBuf::from(
                    args.next().ok_or("missing RGB565 output path")?,
                ))
            }
            "-h" | "--help" => {
                println!(
                    "liuli-widget-demo [--showcase|--studio] [--framebuffer-copy] [--window|--web] [--scale N] [--filter rgb|oled|cyan|amber|lcd|eink] [--close-after-ms MS] [--port PORT] [--headless] [--size 240x536|800x480] [--screenshots DIR] [--replay TRACE [--scanout FILE]]"
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    let mut storage = Storage::new();
    if scanout.is_some() && replay.is_none() {
        return Err("--scanout requires --replay".into());
    }
    let web_mode = use_web || (explicit_port && !force_window);
    if showcase {
        use liuli_widget_demo::showcase::{ShowcaseApp, ShowcaseModel, showcase_fonts};
        let size = size.unwrap_or(Size::new(800, 480));
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().map_err(|e| format!("{e:?}"))?,
            size,
            InstantMs(0),
            true,
        )?;
        if framebuffer_copy {
            app.enable_framebuffer_copy();
        }
        #[cfg(feature = "enhanced")]
        app.engine_mut()
            .set_layer_budget(1024 * 1024)
            .map_err(|e| format!("{e:?}"))?;
        if headless || replay.is_some() || directory.is_some() {
            let trace = match replay {
                Some(path) => std::fs::read_to_string(path).map_err(|e| e.to_string())?,
                None if size.width < 600 => include_str!("../replays/portrait-motion.trace").into(),
                None => include_str!("../replays/landscape-style.trace").into(),
            };
            replay_trace(&mut app, &trace)?;
            if let Some(path) = scanout {
                save_scanout(&app, &path)?;
            }
            if let Some(dir) = directory {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                std::fs::write(dir.join("showcase.png"), app.screen().to_png())
                    .map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let config = WindowConfig::new("liuli Widget Demo")
            .with_scale(scale)
            .with_filter(filter)
            .with_auto_close_ms(close_after_ms);
        return run_interactive(
            &mut app,
            "Widget Demo",
            port,
            force_window,
            web_mode,
            config,
        );
    }
    let size = size.unwrap_or(Size::new(240, 536));
    let fonts =
        liuli_widget_demo::studio_fonts(Lf4Font::from_bytes(FONT).map_err(|e| format!("{e:?}"))?)
            .map_err(|e| format!("{e:?}"))?;
    let mut app = AppSession::<Catalog>::new(
        &mut storage,
        Model::for_size(size),
        fonts,
        size,
        InstantMs(0),
        true,
    )?;
    if framebuffer_copy {
        app.enable_framebuffer_copy();
    }
    #[cfg(feature = "enhanced")]
    if size.width == 800 {
        app.engine_mut()
            .set_layer_budget(1024 * 1024)
            .map_err(|e| format!("{e:?}"))?;
    }
    if let Some(path) = replay {
        replay_trace(
            &mut app,
            &std::fs::read_to_string(path).map_err(|e| e.to_string())?,
        )?;
        if let Some(path) = scanout {
            save_scanout(&app, &path)?;
        }
        return Ok(());
    }
    if headless || directory.is_some() {
        return exercise(&mut app, directory.as_deref());
    }
    let config = WindowConfig::new("liuli Studio")
        .with_scale(scale)
        .with_filter(filter)
        .with_auto_close_ms(close_after_ms);
    run_interactive(&mut app, "Spool", port, force_window, web_mode, config)
}
