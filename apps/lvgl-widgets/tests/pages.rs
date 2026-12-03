use liuli::prelude::*;
use liuli_lvgl_widgets::{BIRTHDAY, Model, Page, WidgetsApp, fonts};
use liuli_sim::session::AppSession;
use std::path::PathBuf;

fn capture(app: &AppSession<'_, '_, WidgetsApp>, name: &str) {
    if let Some(dir) = std::env::var_os("LIULI_WIDGET_FRAMES") {
        let dir = PathBuf::from(dir).join(format!(
            "{}x{}",
            app.screen().width(),
            app.screen().height()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.png")), app.screen().to_png()).unwrap();
    }
}
fn tap(app: &mut AppSession<'_, '_, WidgetsApp>, clock: &mut InstantMs, key: Key) {
    app.tap_key(clock, key, true).unwrap();
}
fn reveal(app: &mut AppSession<'_, '_, WidgetsApp>, clock: &mut InstantMs, key: Key) {
    for _ in 0..24 {
        let node = app.engine().active_tree().node_by_key(key).unwrap();
        if node.layout_rect.h > 0 && node.layout_rect.intersect(node.clip_rect) == node.layout_rect
        {
            return;
        }
        clock.0 += 32;
        let screen = app.engine().screen();
        app.step(
            *clock,
            Some(RawInput::PointerWheel {
                pos: Point::new(screen.w as i32 / 2, screen.h as i32 - 20),
                delta: Point::new(0, 72),
            }),
            true,
        )
        .unwrap();
    }
    panic!("failed to scroll to {key:?}")
}
#[test]
fn raw_profile_analytics_shop_across_viewports() {
    for size in [Size::new(320, 240), Size::new(800, 480)] {
        let mut storage = Box::new(Storage::new());
        let mut now = InstantMs(0);
        let mut app =
            AppSession::<WidgetsApp>::new(&mut storage, Model::new(size), fonts(), size, now, true)
                .unwrap();
        capture(&app, "profile");
        let node = |app: &AppSession<'_, '_, WidgetsApp>, key: Key| {
            app.engine()
                .active_tree()
                .node_by_key(key)
                .unwrap()
                .layout_rect
        };
        assert!(node(&app, Key(25)).w > 0 && node(&app, Key(26)).w > 0);
        reveal(&mut app, &mut now, BIRTHDAY);
        tap(&mut app, &mut now, BIRTHDAY);
        assert!(app.engine().model().birthday.is_open());
        capture(&app, "calendar");
        let picker = Key(1200);
        reveal(&mut app, &mut now, picker);
        tap(&mut app, &mut now, picker);
        capture(&app, "birthday-years");
        tap(&mut app, &mut now, picker.sub(1));
        tap(&mut app, &mut now, picker.sub(3)); // first year on the preceding page
        tap(&mut app, &mut now, picker.sub(4)); // February
        let date = &app.engine().model().birthday;
        assert_eq!(date.draft().unwrap().month, 2);
        assert!(date.draft().unwrap().year < date.value().year);
        tap(&mut app, &mut now, BIRTHDAY.sub(7));
        assert!(!app.engine().model().birthday.is_open());
        assert_eq!(app.engine().focus().focused_key(), Some(BIRTHDAY));
        tap(&mut app, &mut now, Key(11));
        assert_eq!(app.engine().model().page, Page::Analytics);
        let plot = node(&app, Key(220));
        capture(&app, "analytics");
        let point = Point::new(plot.x + (plot.w / 2) as i32, plot.y + 46);
        now.0 += 16;
        app.step(
            now,
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: point,
            }),
            true,
        )
        .unwrap();
        now.0 += 32;
        app.step(
            now,
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: point,
            }),
            true,
        )
        .unwrap();
        assert!(app.engine().model().revenue.cursor.sample_index.is_some());
        capture(&app, "revenue-selected");
        reveal(&mut app, &mut now, Key(232));
        capture(&app, "speed");
        tap(&mut app, &mut now, Key(12));
        assert_eq!(app.engine().model().page, Page::Shop);
        capture(&app, "shop");
        reveal(&mut app, &mut now, Key(404));
        assert!(
            !app.engine()
                .active_tree()
                .node_by_key(Key(404))
                .unwrap()
                .props
                .enabled()
        );
        assert!(
            app.engine()
                .active_tree()
                .node_by_key(Key(404))
                .unwrap()
                .props
                .checked()
        );
    }
}

#[test]
fn automatic_demo_scrolls_changes_tabs_and_yields_to_a_user_tab_press() {
    let size = Size::new(320, 240);
    let mut model = Model::new(size);
    model.start_slideshow(InstantMs(0));
    let mut storage = Box::new(Storage::new());
    let mut app =
        AppSession::<WidgetsApp>::new(&mut storage, model, fonts(), size, InstantMs(0), true)
            .unwrap();
    let start = app
        .engine()
        .active_tree()
        .node_by_key(Key(25))
        .unwrap()
        .layout_rect
        .y;
    for ms in (32..=1408).step_by(32) {
        app.step(InstantMs(ms), None, true).unwrap();
    }
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(25))
            .unwrap()
            .layout_rect
            .y
            < start
    );
    for ms in (1440..=9000).step_by(32) {
        app.step(InstantMs(ms), None, true).unwrap();
        if app.engine().model().page == Page::Analytics {
            let mut clock = InstantMs(ms);
            tap(&mut app, &mut clock, Key(12));
            assert_eq!(app.engine().model().page, Page::Shop);
            assert!(!app.engine().model().slideshow_running());
            app.step(InstantMs(20000), None, true).unwrap();
            assert_eq!(app.engine().model().page, Page::Shop);
            return;
        }
    }
    panic!("automatic demo failed to advance");
}
