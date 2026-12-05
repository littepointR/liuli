use device_ui::Device;
use liuli::prelude::*;
use liuli_sim::{
    preview::PreviewServer,
    session::AppSession,
    window::{DesktopWindow, WindowConfig},
};
const DEFAULT_PREVIEW_SIZE: Size = Size::new(240, 536);

fn parse_size(spec: &str) -> Result<Size, String> {
    let (w, h) = spec
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("invalid --size {spec}, expected WxH"))?;
    let width: u32 = w
        .parse()
        .map_err(|_| format!("invalid width in --size {spec}"))?;
    let height: u32 = h
        .parse()
        .map_err(|_| format!("invalid height in --size {spec}"))?;
    if width == 0 || height == 0 {
        return Err(format!("--size dimensions must be positive: {spec}"));
    }
    Ok(Size::new(width, height))
}

fn main() -> Result<(), String> {
    let font =
        Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).map_err(|e| format!("{e:?}"))?;
    let mut size = DEFAULT_PREVIEW_SIZE;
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
            Some("--size") => {
                let val = args
                    .next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or("missing --size WxH value")?;
                size = parse_size(&val)?;
            }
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
    let mut storage = Storage::new();
    let mut session = AppSession::<Device>::new(
        &mut storage,
        device_ui::DeviceModel::default(),
        FontSet::single(font),
        size,
        InstantMs(0),
        true,
    )?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use liuli_sim::trace::{Trace, compare_rebuilt_trace};

    #[test]
    fn brightness_drag_and_theme_change_match_full_rebuilds() {
        use liuli_widgets::Theme;
        let mount = |store| {
            let font = Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).unwrap();
            AppSession::<Device>::new(
                store,
                Default::default(),
                FontSet::single(font),
                DEFAULT_PREVIEW_SIZE,
                InstantMs(0),
                true,
            )
            .unwrap()
        };
        let mut store = Box::new(Storage::new());
        let mut full_store = Box::new(Storage::new());
        let mut live = mount(&mut store);
        let mut full = mount(&mut full_store);
        let check_theme = |session: &AppSession<'_, '_, Device>, theme: Theme| {
            let tree = session.engine().active_tree();
            let root = &tree.node_by_key(Key(1)).unwrap().props;
            let button = &tree.node_by_key(Key(2)).unwrap().props;
            let label = &tree.node_by_key(Key(4)).unwrap().props;
            let slider = &tree.node_by_key(Key(5)).unwrap().props;
            assert_eq!(root.bg(), Some(theme.background));
            assert_eq!(
                (button.bg(), button.fg),
                (Some(theme.accent), theme.on_accent)
            );
            assert_eq!(label.fg, theme.text);
            assert_eq!(
                (slider.bg(), slider.fg, slider.accent),
                (Some(theme.surface_alt), theme.colors.knob, theme.accent)
            );
        };
        check_theme(&live, Theme::DARK);
        let area = live
            .engine()
            .active_tree()
            .node_by_key(Key(5))
            .unwrap()
            .layout_rect;
        let at = |percent: i32| {
            Point::new(
                area.x + area.w as i32 * percent / 100,
                area.y + area.h as i32 / 2,
            )
        };
        let id = PointerId(1);
        let mut trace = Trace::new();
        for (index, event) in [
            RawInput::PointerDown { id, pos: at(30) },
            RawInput::PointerMove { id, pos: at(45) },
            RawInput::PointerMove { id, pos: at(70) },
            RawInput::PointerUp { id, pos: at(70) },
        ]
        .into_iter()
        .enumerate()
        {
            trace.record_raw(InstantMs(16 * (index as u64 + 1)), event);
        }
        let reused = compare_rebuilt_trace(&mut live, &mut full, trace.as_str()).unwrap();
        assert_eq!(live.engine().focus().focused_key(), Some(Key(5)));
        let value = live
            .engine()
            .active_tree()
            .node_by_key(Key(5))
            .unwrap()
            .props
            .value;
        assert!(value > 50);
        assert_eq!(
            live.node_text(Key(4)),
            Some(format!("{value:>3}%").as_str())
        );
        assert_eq!(
            &reused[1..3],
            &[true, true],
            "stable drag rebuilt: {reused:?}"
        );

        let button = live
            .engine()
            .active_tree()
            .node_by_key(Key(2))
            .unwrap()
            .layout_rect;
        let pos = Point::new(
            button.x + button.w as i32 / 2,
            button.y + button.h as i32 / 2,
        );
        let mut theme = Trace::new();
        theme.record_raw(InstantMs(80), RawInput::PointerDown { id, pos });
        theme.record_raw(InstantMs(96), RawInput::PointerUp { id, pos });
        compare_rebuilt_trace(&mut live, &mut full, theme.as_str()).unwrap();
        check_theme(&live, Theme::LIGHT);
        assert_eq!(live.engine().focus().focused_key(), Some(Key(2)));
        let tree = live.engine().active_tree();
        assert_eq!(tree.node_by_key(Key(5)).unwrap().props.value, value);

        let mut drag = Trace::new();
        // Finish the theme button's release animation before measuring steady dragging.
        drag.record_tick(InstantMs(400));
        drag.record_raw(InstantMs(416), RawInput::PointerDown { id, pos: at(70) });
        drag.record_raw(InstantMs(432), RawInput::PointerMove { id, pos: at(40) });
        drag.record_raw(InstantMs(448), RawInput::PointerUp { id, pos: at(40) });
        let reused = compare_rebuilt_trace(&mut live, &mut full, drag.as_str()).unwrap();
        assert_eq!(live.engine().focus().focused_key(), Some(Key(5)));
        assert!(
            reused[2],
            "second drag rebuilt after theme change: {reused:?}"
        );
        let next = live
            .engine()
            .active_tree()
            .node_by_key(Key(5))
            .unwrap()
            .props
            .value;
        assert!(next < value);
        assert_eq!(live.node_text(Key(4)), Some(format!("{next:>3}%").as_str()));
    }
}
