use liuli::prelude::*;
use liuli_mono_demo::{
    KEY_PAGE_SCROLL, KEY_SEL_SCROLL, KEY_TAB_BAR, MonoDemoApp, MonoDemoModel, MonoPage, mono_fonts,
};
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

fn drag(
    app: &mut AppSession<'_, 'static, MonoDemoApp>,
    clock: &mut u64,
    from: Point,
    to: Point,
) -> Result<(), String> {
    let mid = Point::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: from,
        }),
        true,
    )?;
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: mid,
        }),
        true,
    )?;
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: to,
        }),
        true,
    )?;
    *clock += 160;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: to,
        }),
        true,
    )?;
    Ok(())
}

fn ensure_visible(
    app: &mut AppSession<'_, 'static, MonoDemoApp>,
    clock: &mut u64,
    key: Key,
) -> Result<(), String> {
    for _ in 0..8 {
        let node = app
            .engine()
            .active_tree()
            .node_by_key(key)
            .ok_or_else(|| format!("missing key {key:?}"))?;
        let lr = node.layout_rect;
        let vr = node.visible_rect;
        if MonoDemoApp::is_tab_key(key) {
            if let Some(bar) = app.engine().active_tree().node_by_key(KEY_TAB_BAR) {
                let sc = bar.visible_rect;
                if vr.h > 0
                    && vr.w >= lr.w.min(sc.w)
                    && vr.x >= sc.x
                    && vr.right64() <= sc.right64()
                {
                    return Ok(());
                }
                let scroll_right = lr.right64() > sc.right64();
                let from_x = if scroll_right {
                    sc.right64() as i32 - 8
                } else {
                    sc.x + 8
                };
                let to_x = if scroll_right {
                    (from_x - 60).max(sc.x + 4)
                } else {
                    (from_x + 60).min(sc.right64() as i32 - 4)
                };
                let y = sc.y + (sc.h as i32 / 2);
                drag(app, clock, Point::new(from_x, y), Point::new(to_x, y))?;
                settle(app, clock)?;
                continue;
            }
        } else {
            let sc_key = if app
                .engine()
                .active_tree()
                .node_by_key(KEY_SEL_SCROLL)
                .is_some()
            {
                KEY_SEL_SCROLL
            } else {
                KEY_PAGE_SCROLL
            };
            if let Some(sv) = app.engine().active_tree().node_by_key(sc_key) {
                let sc = sv.visible_rect;
                if vr.w > 0
                    && vr.h >= lr.h.min(sc.h)
                    && vr.y >= sc.y
                    && vr.bottom64() <= sc.bottom64()
                {
                    return Ok(());
                }
                let scroll_down = lr.bottom64() > sc.bottom64();
                let step = if scroll_down {
                    (lr.bottom64() - sc.bottom64() + 4).clamp(10, 28) as i32
                } else {
                    (sc.y as i64 - lr.y as i64 + 4).clamp(10, 28) as i32
                };
                let from_y = if scroll_down {
                    sc.bottom64() as i32 - 3
                } else {
                    sc.y + 3
                };
                let to_y = if scroll_down {
                    (from_y - step).max(sc.y + 2)
                } else {
                    (from_y + step).min(sc.bottom64() as i32 - 2)
                };
                let x = sc.x;
                drag(app, clock, Point::new(x, from_y), Point::new(x, to_y))?;
                settle(app, clock)?;
                continue;
            }
        }
        break;
    }
    Ok(())
}

fn tap(
    app: &mut AppSession<'_, 'static, MonoDemoApp>,
    clock: &mut u64,
    key: Key,
) -> Result<(), String> {
    ensure_visible(app, clock, key)?;
    let node = app
        .engine()
        .active_tree()
        .node_by_key(key)
        .ok_or_else(|| format!("missing key {key:?}"))?;
    let r = if node.visible_rect.w > 0 && node.visible_rect.h > 0 {
        node.visible_rect
    } else {
        node.layout_rect
    };
    let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos,
        }),
        true,
    )?;
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos,
        }),
        true,
    )?;
    Ok(())
}

fn settle(app: &mut AppSession<'_, 'static, MonoDemoApp>, clock: &mut u64) -> Result<(), String> {
    for _ in 0..40 {
        *clock += 20;
        app.step(InstantMs(*clock), None, true)?;
        if app.engine().wakeup(InstantMs(*clock)) == NextWakeup::OnEvent {
            return Ok(());
        }
    }
    Err("animation failed to settle to OnEvent".to_string())
}

fn run_headless(app: &mut AppSession<'_, 'static, MonoDemoApp>) -> Result<(), String> {
    let mut clock = 0u64;
    for &page in &MonoPage::ALL {
        tap(app, &mut clock, page.tab_key())?;
        settle(app, &mut clock)?;
        assert_eq!(app.engine().model().page, page);
        assert!(app.engine().build_failure().is_none());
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
