//! Host reference frames and touch checkpoints for the FK743 LTDC comparison.
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widget_demo::{Catalog, FONT, Model, PAGES, Page, studio_fonts};
use std::path::{Path, PathBuf};

type Session<'s> = AppSession<'s, 'static, Catalog>;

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

fn panel_checkpoints(app: &mut Session<'_>, dir: &Path) -> Result<(), String> {
    let mut clock = 0;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut trace = String::new();
    let mut save = |app: &Session<'_>, seq: usize, point: Point| -> Result<(), String> {
        use std::fmt::Write;
        let name = format!("frame-{seq:02}.rgb565");
        let pixels: Vec<u8> = app
            .screen()
            .words()
            .iter()
            .flat_map(|p| p.to_le_bytes())
            .collect();
        std::fs::write(dir.join(&name), pixels).map_err(|e| e.to_string())?;
        writeln!(
            trace,
            "{} {} {} {}",
            point.x,
            point.y,
            app.engine().model().page as u8,
            name
        )
        .unwrap();
        Ok(())
    };
    save(app, 0, Point::new(-1, -1))?;
    let mut seq = 0;
    for &(page, _, _) in PAGES {
        let mut steps = Vec::new();
        if page.parent() != Page::Home {
            steps.push((page.parent().route_key().0, page.parent()));
        }
        steps.push((page.route_key().0, page));
        steps.push((3, page.parent()));
        if page.parent() != Page::Home {
            steps.push((Page::Home.route_key().0, Page::Home));
        }
        for (key, expected) in steps {
            let point = center(app, key)?;
            let id = PointerId(1);
            for event in [
                RawInput::PointerDown { id, pos: point },
                RawInput::PointerUp { id, pos: point },
            ] {
                clock += 16;
                app.step(InstantMs(clock), Some(event), true)?;
            }
            if app.engine().model().page != expected {
                return Err(format!("tap {key} missed {expected:?}"));
            }
            seq += 1;
            save(app, seq, point)?;
        }
    }
    std::fs::write(dir.join("frames.txt"), trace).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let directory = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("expected output directory")?,
    );
    let size = Size::new(800, 480);
    let fonts = studio_fonts(Lf4Font::from_bytes(FONT).map_err(|e| format!("{e:?}"))?)
        .map_err(|e| format!("{e:?}"))?;
    let mut storage = Storage::new();
    let mut app = AppSession::<Catalog>::new(
        &mut storage,
        Model::for_size(size),
        fonts,
        size,
        InstantMs(0),
        true,
    )?;
    #[cfg(feature = "enhanced")]
    app.engine_mut()
        .set_layer_budget(1024 * 1024)
        .map_err(|e| format!("{e:?}"))?;
    panel_checkpoints(&mut app, &directory)
}
