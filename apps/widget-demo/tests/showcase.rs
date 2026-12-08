#![cfg(feature = "desktop")]

#[path = "showcase/tabs.rs"]
mod tabs;

use liuli::prelude::*;
use liuli_sim::preview::replay_trace;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::{
    CurvePreset, DemoTheme, DisplayProfile, InputSub, ModalKind, MotionPreset, SHOWCASE_BODY_LF4,
    SHOWCASE_SMALL_LF4, ShowcaseApp, ShowcaseModel, ShowcaseTab, ViewSub, i18n, showcase_fonts,
    verify_locale_entries,
};
use liuli_widgets::{TransitionFrame, TransitionKind, rgb8};

fn rect(app: &AppSession<'_, '_, ShowcaseApp>, key: u32) -> Rect {
    app.engine()
        .active_tree()
        .node_by_key(Key(key))
        .unwrap_or_else(|| panic!("missing key {key}"))
        .layout_rect
}

fn center(app: &AppSession<'_, '_, ShowcaseApp>, key: u32) -> Point {
    app.visible_center(Key(key))
        .unwrap_or_else(|| panic!("missing or invisible key {key}"))
}

fn tap_pos(app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, pos: Point) {
    let id = PointerId(1);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown { id, pos }),
        true,
    )
    .unwrap();
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp { id, pos }),
        true,
    )
    .unwrap();
}

fn tap(app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, key: u32) {
    let mut now = InstantMs(*clock);
    app.tap_key(&mut now, Key(key), true).unwrap();
    *clock = now.0;
}

fn tap_after_reveal(app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, key: u32) {
    // A visible button can still move past the finger between down and up.
    for _ in 0..32 {
        let model = app.engine().model();
        if [&model.modal_presence, &model.dropdown_presence]
            .iter()
            .all(|overlay| {
                matches!(
                    overlay.presence.phase(),
                    PresencePhase::Hidden | PresencePhase::Visible
                )
            })
        {
            let pos = center(app, key);
            let tree = app.engine().active_tree();
            let hit = liuli::core::focus::hit_test_interactive(tree, pos)
                .map(|slot| tree.nodes[usize::from(slot)].key);
            assert_eq!(hit, Some(Key(key)), "tap at {pos:?}");
            tap_pos(app, clock, pos);
            return;
        }
        *clock += 16;
        app.step(InstantMs(*clock), None, true).unwrap();
    }
    panic!("overlay transition for key {key} did not settle");
}

fn switch_tab(app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, key: u32) {
    tap(app, clock, key);
    *clock += 220;
    app.step(InstantMs(*clock), None, true).unwrap();
}

fn ensure_visible(
    app: &mut AppSession<'_, '_, ShowcaseApp>,
    clock: &mut u64,
    scroller_key: u32,
    target_key: u32,
) -> Rect {
    for _ in 0..8 {
        let target = app
            .engine()
            .active_tree()
            .node_by_key(Key(target_key))
            .unwrap_or_else(|| panic!("missing key {target_key}"));
        let Some(scroller) = app.engine().active_tree().node_by_key(Key(scroller_key)) else {
            assert!(
                target.visible_rect.w > 0 && target.visible_rect.h > 0,
                "key {target_key} invisible without scroller {scroller_key}: {:?}",
                target.visible_rect
            );
            return target.visible_rect;
        };
        let sc = scroller.visible_rect;
        let lr = target.layout_rect;
        let vr = target.visible_rect;
        let full_h = lr.h.min(sc.h);
        if vr.w > 0 && vr.h >= full_h && vr.y >= sc.y && vr.bottom64() <= sc.bottom64() {
            return vr;
        }
        let scroll_down_content = lr.bottom64() > sc.bottom64();
        let from_y = if scroll_down_content {
            sc.bottom64() as i32 - 8
        } else {
            sc.y + 8
        };
        let drag_x = sc.x + (sc.w as i32) / 2;
        let to_y = if scroll_down_content {
            (from_y - 120).max(sc.y + 4)
        } else {
            (from_y + 120).min(sc.bottom64() as i32 - 4)
        };
        drag(
            app,
            clock,
            Point::new(drag_x, from_y),
            Point::new(drag_x, to_y),
            80,
        );
        *clock += 200;
        app.step(InstantMs(*clock), None, true).unwrap();
    }
    let vr = app
        .engine()
        .active_tree()
        .node_by_key(Key(target_key))
        .unwrap()
        .visible_rect;
    assert!(
        vr.w > 0 && vr.h > 0,
        "key {target_key} stayed invisible after scrolling {scroller_key}: {vr:?}"
    );
    vr
}

fn drag(
    app: &mut AppSession<'_, '_, ShowcaseApp>,
    clock: &mut u64,
    from: Point,
    to: Point,
    hold_release_ms: u64,
) {
    let id = PointerId(2);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown { id, pos: from }),
        true,
    )
    .unwrap();
    let mid = Point::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerMove { id, pos: mid }),
        true,
    )
    .unwrap();
    *clock += 16;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerMove { id, pos: to }),
        true,
    )
    .unwrap();
    *clock += hold_release_ms;
    app.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp { id, pos: to }),
        true,
    )
    .unwrap();
}

fn step_idle_wakeup(app: &mut AppSession<'_, '_, ShowcaseApp>, now: InstantMs) -> bool {
    let due = match app.engine().wakeup(now) {
        NextWakeup::Now => true,
        NextWakeup::At(t) => t <= now,
        NextWakeup::OnEvent => false,
    };
    if due {
        app.step(now, None, true).unwrap();
    }
    due
}

#[test]
fn overview_idle_animates_automatically_and_other_tabs_sleep() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let initial_words = app.screen().words().to_vec();
    let mut now = 0u64;
    let mut active_ticks = 0u32;
    for _ in 0..60 {
        now += 16;
        if step_idle_wakeup(&mut app, InstantMs(now)) {
            active_ticks += 1;
        }
    }
    assert!(
        active_ticks >= 25,
        "Overview must wake repeatedly on idle (ticks={active_ticks})"
    );
    assert!(
        app.engine().model().last_spinner_ms.0 >= 900,
        "spinner must advance every ~32ms on idle: {:?}",
        app.engine().model().last_spinner_ms
    );
    assert!(
        app.engine().model().sample_rev >= 3,
        "telemetry must advance every ~320ms on idle: rev={}",
        app.engine().model().sample_rev
    );
    assert_ne!(
        app.screen().words(),
        initial_words.as_slice(),
        "Overview pixels must change automatically with zero touch input"
    );

    // Pausing live telemetry stops background timers and sleeps on event.
    tap(&mut app, &mut now, 105);
    assert!(!app.engine().model().live_sample);
    let paused_rev = app.engine().model().sample_rev;
    for _ in 0..25 {
        now += 16;
        let _ = step_idle_wakeup(&mut app, InstantMs(now));
    }
    assert_eq!(app.engine().model().sample_rev, paused_rev);
    assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);

    // Resume live telemetry, then test manual controls on Overview.
    tap(&mut app, &mut now, 105);
    assert!(app.engine().model().live_sample);
    let load_before = app.engine().model().load;
    tap(&mut app, &mut now, 111);
    assert_eq!(app.engine().model().load, (load_before - 8).clamp(5, 98));
    tap(&mut app, &mut now, 112);
    tap(&mut app, &mut now, 106);
    assert!(app.engine().model().sample_rev > paused_rev);

    // Switching away from Overview must settle to NextWakeup::OnEvent even with live_sample=true.
    tap(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    for _ in 0..20 {
        now += 16;
        let _ = step_idle_wakeup(&mut app, InstantMs(now));
    }
    assert_eq!(
        app.engine().wakeup(InstantMs(now)),
        NextWakeup::OnEvent,
        "non-Overview tabs must sleep when idle transitions settle"
    );
}

#[test]
fn all_locale_entries_and_showcase_strings_fit_in_both_fonts() {
    let body = Lf4Font::from_bytes(SHOWCASE_BODY_LF4).unwrap();
    let small = Lf4Font::from_bytes(SHOWCASE_SMALL_LF4).unwrap();
    let mut cjk_min_h = u16::MAX;
    let mut cjk_max_h = 0u16;

    let mut check_str = |ctx: &str, text: &str| {
        for ch in text.chars() {
            if ch == '\n' {
                continue;
            }
            let gb = body.lookup_exact(ch).unwrap_or_else(|| {
                panic!(
                    "missing glyph '{ch}' (U+{:04X}) in SHOWCASE_BODY_LF4 for {ctx}: {text:?}",
                    ch as u32
                )
            });
            small.lookup_exact(ch).unwrap_or_else(|| {
                panic!(
                    "missing glyph '{ch}' (U+{:04X}) in SHOWCASE_SMALL_LF4 for {ctx}: {text:?}",
                    ch as u32
                )
            });
            if ('\u{4E00}'..='\u{9FFF}').contains(&ch) {
                cjk_min_h = cjk_min_h.min(gb.metrics.height);
                cjk_max_h = cjk_max_h.max(gb.metrics.height);
            }
        }
    };

    for (loc_idx, entries) in verify_locale_entries().iter().enumerate() {
        for (entry_idx, text) in entries.iter().enumerate() {
            check_str(&format!("locale[{loc_idx}][{entry_idx}]"), text);
        }
    }
    for s in i18n::THEME_ZH_NAMES
        .iter()
        .chain(&i18n::THEME_EN_NAMES)
        .chain(&i18n::SEED_ZH_NAMES)
        .chain(&i18n::FEED_TITLES_ZH)
        .chain(&i18n::FEED_TITLES_EN)
        .chain(&i18n::BAUD_OPTIONS)
        .chain(&i18n::REFRESH_MODES)
        .chain(&i18n::VLIST_LABELS_ZH)
        .chain(&i18n::VLIST_LABELS_EN)
    {
        check_str("dataset", s);
    }
    for (a, b, _) in &i18n::SCROLL_CARDS {
        check_str("scroll_card_a", a);
        check_str("scroll_card_b", b);
    }
    for (_, a, b) in &i18n::JUSTIFY_CHOICES {
        check_str("justify_zh", a);
        check_str("justify_en", b);
    }
    for row in i18n::TABLE_ROWS_ZH.iter().chain(&i18n::TABLE_ROWS_EN) {
        for cell in *row {
            check_str("table_cell", cell);
        }
    }

    assert!(
        cjk_max_h >= cjk_min_h && (cjk_max_h - cjk_min_h) <= 3,
        "showcase CJK glyph heights must be uniform (min={cjk_min_h}, max={cjk_max_h})"
    );
}

fn verify_visible_labels_fit(
    app: &AppSession<'_, '_, ShowcaseApp>,
    size: Size,
    locale: LocaleId,
    tab: ShowcaseTab,
    theme: DemoTheme,
) {
    let tree = app.engine().active_tree();
    // Skip nodes inside horizontally scrollable strips or ScrollY cards clipped vertically.
    let mut scroll_ancestors = Vec::new();
    for node in &tree.nodes {
        if node.occupied && matches!(node.key.0, 10 | 400 | 700 | 450) {
            scroll_ancestors.push(node.layout_rect);
        }
    }
    for node in &tree.nodes {
        if !node.occupied {
            continue;
        }
        let has_text = match node.props.text() {
            TextRef::Static(s) => !s.is_empty(),
            TextRef::Dynamic(r) => r.len > 0,
        };
        if !has_text {
            continue;
        }
        let in_horiz_scroller = scroll_ancestors.iter().any(|sr| {
            sr.contains_point(Point::new(node.layout_rect.x + 1, node.layout_rect.y + 1))
        });
        if in_horiz_scroller && size.width < 600 {
            continue;
        }
        if node.visible_rect.w > 0 && node.visible_rect.h > 0 {
            assert!(
                node.measured_size.width <= node.layout_rect.w + 2,
                "label overflow at {:?} {size:?} loc={} {tab:?} {theme:?}: measured={} > box={}",
                node.key,
                locale.0,
                node.measured_size.width,
                node.layout_rect.w
            );
            if node.layout_rect.x >= 0 && node.layout_rect.right64() <= i64::from(size.width) {
                assert_eq!(
                    node.visible_rect.intersect(node.layout_rect).w,
                    node.layout_rect.w,
                    "text clipped horizontally at {:?} {size:?} loc={} {tab:?} {theme:?}: vis={:?} layout={:?}",
                    node.key,
                    locale.0,
                    node.visible_rect,
                    node.layout_rect
                );
            }
        }
    }
}

#[test]
fn full_matrix_fits_stock_capacity_matches_reference_and_fits_labels() {
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        for locale in [LocaleId(1), LocaleId(0)] {
            for theme_style in DemoTheme::ALL {
                for dark in [true, false] {
                    for tab in ShowcaseTab::ALL {
                        let verify_ref = locale == LocaleId(1)
                            && (dark || matches!(theme_style, DemoTheme::Liuli | DemoTheme::Md3));
                        let mut model = ShowcaseModel::for_size(size);
                        model.locale = locale;
                        model.theme_style = theme_style;
                        model.dark = dark;
                        model.tab = tab;
                        model.live_sample = false;
                        let mut storage = Storage::new();
                        let app = AppSession::<ShowcaseApp>::new(
                            &mut storage,
                            model,
                            showcase_fonts().unwrap(),
                            size,
                            InstantMs(0),
                            verify_ref,
                        )
                        .unwrap_or_else(|e| {
                            panic!(
                                "capacity/build error at {size:?} loc={} {theme_style:?} dark={dark} {tab:?}: {e:?}",
                                locale.0
                            )
                        });
                        if dark && theme_style == DemoTheme::Liuli {
                            verify_visible_labels_fit(&app, size, locale, tab, theme_style);
                        }
                    }

                    // Check subviews & modals in stock capacity (+ reference render on Representative themes).
                    if !dark {
                        continue;
                    }
                    let verify_ref = matches!(
                        theme_style,
                        DemoTheme::Liuli | DemoTheme::Md2 | DemoTheme::Ios
                    );
                    for sub in ViewSub::ALL {
                        let mut model = ShowcaseModel::for_size(size);
                        model.locale = locale;
                        model.theme_style = theme_style;
                        model.tab = ShowcaseTab::Views;
                        model.view_sub = sub;
                        model.live_sample = false;
                        let mut storage = Storage::new();
                        let _ = AppSession::<ShowcaseApp>::new(
                            &mut storage,
                            model,
                            showcase_fonts().unwrap(),
                            size,
                            InstantMs(0),
                            verify_ref,
                        )
                        .unwrap_or_else(|e| {
                            panic!(
                                "Views/{sub:?} failed at {size:?} loc={} {theme_style:?}: {e:?}",
                                locale.0
                            )
                        });
                    }
                    for sub in InputSub::ALL {
                        let mut model = ShowcaseModel::for_size(size);
                        model.locale = locale;
                        model.theme_style = theme_style;
                        model.tab = ShowcaseTab::Inputs;
                        model.input_sub = sub;
                        model.live_sample = false;
                        let mut storage = Storage::new();
                        let _ = AppSession::<ShowcaseApp>::new(
                            &mut storage,
                            model,
                            showcase_fonts().unwrap(),
                            size,
                            InstantMs(0),
                            verify_ref,
                        )
                        .unwrap_or_else(|e| {
                            panic!(
                                "Inputs/{sub:?} failed at {size:?} loc={} {theme_style:?}: {e:?}",
                                locale.0
                            )
                        });
                    }
                    for modal in [
                        ModalKind::ThemePicker,
                        ModalKind::Confirm,
                        ModalKind::BottomSheet,
                        ModalKind::NavDrawer,
                    ] {
                        let mut model = ShowcaseModel::for_size(size);
                        model.locale = locale;
                        model.theme_style = theme_style;
                        model.modal = modal;
                        if modal == ModalKind::BottomSheet {
                            model.bottom_sheet.open_detent(1, InstantMs(0));
                        } else if modal == ModalKind::NavDrawer {
                            model.nav_drawer.set_open(true, InstantMs(0));
                        } else if matches!(modal, ModalKind::ThemePicker | ModalKind::Confirm) {
                            model.closing_modal = modal;
                            model.modal_presence.set_open(true, InstantMs(0));
                        }
                        model.live_sample = false;
                        let mut storage = Storage::new();
                        let _ = AppSession::<ShowcaseApp>::new(
                            &mut storage,
                            model,
                            showcase_fonts().unwrap(),
                            size,
                            InstantMs(0),
                            verify_ref,
                        )
                        .unwrap_or_else(|e| {
                            panic!(
                                "Modal/{modal:?} failed at {size:?} loc={} {theme_style:?}: {e:?}",
                                locale.0
                            )
                        });
                    }
                }
            }
        }
        let mut fluent_anim = ShowcaseModel::for_size(size);
        fluent_anim.tab = ShowcaseTab::Themes;
        fluent_anim.theme_style = DemoTheme::Fluent;
        fluent_anim.toast_until = Some(InstantMs(1000));
        fluent_anim.toast_presence.set_open(true, InstantMs(0));
        fluent_anim
            .transition
            .start(TransitionKind::SlideLeft, InstantMs(0), 200);
        fluent_anim.transition.advance(InstantMs(50));
        let mut fluent_storage = Storage::new();
        AppSession::<ShowcaseApp>::new(
            &mut fluent_storage,
            fluent_anim,
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            false,
        )
        .expect("Fluent Themes tab with transition + toast must fit stock MAX_LAYOUT_EXTRAS");
    }
}

#[test]
fn adaptive_layout_adapts_automatically_across_diverse_resolutions() {
    let screens = [
        Size::new(240, 536),
        Size::new(320, 240),
        Size::new(480, 272),
        Size::new(800, 480),
        Size::new(1280, 720),
    ];
    for size in screens {
        for locale in [LocaleId(1), LocaleId(0)] {
            for tab in ShowcaseTab::ALL {
                let mut model = ShowcaseModel::new();
                model.locale = locale;
                model.tab = tab;
                model.live_sample = false;
                let mut storage = Storage::new();
                let app = AppSession::<ShowcaseApp>::new(
                    &mut storage,
                    model,
                    showcase_fonts().unwrap(),
                    size,
                    InstantMs(0),
                    true,
                )
                .unwrap_or_else(|e| {
                    panic!(
                        "adaptive init failed at {size:?} loc={} {tab:?}: {e:?}",
                        locale.0
                    )
                });
                assert_eq!(
                    app.engine().model().viewport,
                    size,
                    "resolve_layout must dynamically sync viewport to {size:?}"
                );
                let root = rect(&app, 1);
                assert_eq!(root, Rect::new(0, 0, size.width, size.height));
                let topbar = rect(&app, 3);
                assert!(
                    topbar.x >= 0 && topbar.right64() <= i64::from(size.width),
                    "topbar overflowed horizontally at {size:?}: {topbar:?}"
                );
                let max_topbar_h = if size.height < 360 { 62 } else { 88 };
                assert!(
                    topbar.h <= max_topbar_h,
                    "topbar consumed too much height at {size:?}: {topbar:?}"
                );
                let panel = rect(&app, 50);
                assert!(
                    panel.w >= size.width / 2 && panel.h >= 80,
                    "panel starved at {size:?} {tab:?}: {panel:?}"
                );
                verify_visible_labels_fit(&app, size, locale, tab, DemoTheme::Liuli);
            }

            // Verify all theme styles & modals dynamically fit at extreme short/wide sizes.
            for theme_style in DemoTheme::ALL {
                let mut model = ShowcaseModel::new();
                model.locale = locale;
                model.theme_style = theme_style;
                model.tab = ShowcaseTab::Themes;
                model.live_sample = false;
                let mut storage = Storage::new();
                let app = AppSession::<ShowcaseApp>::new(
                    &mut storage,
                    model,
                    showcase_fonts().unwrap(),
                    size,
                    InstantMs(0),
                    matches!(
                        theme_style,
                        DemoTheme::Liuli | DemoTheme::Md1 | DemoTheme::Md3
                    ),
                )
                .unwrap_or_else(|e| {
                    panic!(
                        "Themes failed at {size:?} loc={} {theme_style:?}: {e:?}",
                        locale.0
                    )
                });
                assert_eq!(app.engine().model().viewport, size);
            }

            // Verify all Views & Inputs subviews stay within stock limits and never panic.
            for sub in ViewSub::ALL {
                let mut model = ShowcaseModel::new();
                model.locale = locale;
                model.tab = ShowcaseTab::Views;
                model.view_sub = sub;
                model.live_sample = false;
                let mut storage = Storage::new();
                let _ = AppSession::<ShowcaseApp>::new(
                    &mut storage,
                    model,
                    showcase_fonts().unwrap(),
                    size,
                    InstantMs(0),
                    true,
                )
                .unwrap_or_else(|e| panic!("Views/{sub:?} failed at {size:?}: {e:?}"));
            }
            for sub in InputSub::ALL {
                let mut model = ShowcaseModel::new();
                model.locale = locale;
                model.tab = ShowcaseTab::Inputs;
                model.input_sub = sub;
                model.live_sample = false;
                let mut storage = Storage::new();
                let _ = AppSession::<ShowcaseApp>::new(
                    &mut storage,
                    model,
                    showcase_fonts().unwrap(),
                    size,
                    InstantMs(0),
                    true,
                )
                .unwrap_or_else(|e| panic!("Inputs/{sub:?} failed at {size:?}: {e:?}"));
            }
        }
    }

    // Verify dynamic interaction at 320x240 and 480x272 starting from ShowcaseModel::new().
    for size in [Size::new(320, 240), Size::new(480, 272)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::new(),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        assert_eq!(app.engine().model().viewport, size);
        let mut now = 0u64;
        switch_tab(&mut app, &mut now, 12);
        assert_eq!(app.engine().model().tab, ShowcaseTab::Themes);
        if app
            .engine()
            .active_tree()
            .node_by_key(Key(280))
            .unwrap()
            .visible_rect
            .h
            == 0
        {
            let vp = rect(&app, 200);
            let mid_x = vp.x + vp.w as i32 / 2;
            drag(
                &mut app,
                &mut now,
                Point::new(mid_x, vp.y + vp.h as i32 - 12),
                Point::new(mid_x, vp.y + 12),
                40,
            );
        }
        tap(&mut app, &mut now, 280);
        assert_eq!(app.engine().model().modal, ModalKind::BottomSheet);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        let sh = rect(&app, 942);
        assert!(
            sh.h <= (size.height * 60 / 100).max(150),
            "sheet too tall at {size:?}: {sh:?}"
        );
        tap(&mut app, &mut now, 946);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(app.engine().model().modal, ModalKind::None);
    }
}

#[test]
fn gallery_button_focus_follows_the_button_corners() {
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut checked_rounded = 0u32;
        for index in 0..8u64 {
            app.step(
                InstantMs((index + 1) * 16),
                Some(RawInput::Nav(NavDir::Next)),
                true,
            )
            .unwrap();
            let key = app.engine().focus().focused_key().unwrap();
            if index == 0 {
                assert!(
                    matches!(key.0, 6 | 11),
                    "initial focus must enter top shell controls cleanly, got {key:?}"
                );
            }
            let node = app.engine().active_tree().node_by_key(key).unwrap();
            if node.props.radius < 4 {
                continue;
            }
            checked_rounded += 1;
            let rect = node.layout_rect;
            let clip = node.clip_rect.intersect(app.engine().screen());
            let offset = (0..=u32::from(node.props.focus_ring().offset))
                .rev()
                .find(|&d| rect.expand(d).intersect(clip) == rect.expand(d))
                .unwrap_or_else(|| {
                    panic!("expected visible focus ring space around {key:?} at {size:?}")
                });
            let ring = rect.expand(offset);
            assert!(
                app.engine().active_commands().as_slice().iter().any(|cmd| {
                    matches!(
                        cmd,
                        liuli::core::paint::PaintCmd::StrokeRoundedRect {
                            rect: bounds,
                            radius,
                            color,
                            ..
                        } if *bounds == ring
                            && *radius == node.props.radius + offset as u8
                            && *color == node.props.focus_color
                    )
                }),
                "focus must use the button's radius and available outward offset ({size:?} {key:?})"
            );
            let color = liuli::core::geometry::rgb565_to_u16(node.props.focus_color);
            let pixel = |x: i32, y: i32| app.screen().pixel(x as u32, y as u32);
            let right = ring.right64() as i32 - 1;
            let bottom = ring.bottom64() as i32 - 1;
            for (x, y) in [
                (ring.x, ring.y),
                (right, ring.y),
                (ring.x, bottom),
                (right, bottom),
            ] {
                assert_ne!(
                    pixel(x, y),
                    color,
                    "{size:?} {key:?} has a square focus corner at ({x},{y})"
                );
            }
        }
        assert!(
            checked_rounded >= 2,
            "expected at least 2 rounded focused buttons at {size:?}"
        );
    }
}

#[test]
fn themes_modals_reveal_and_ink_ripple() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;

    // 1. Themes page: cycle all 6 themes, dark/light, seeds, reveal, ink ripple, BottomSheet.
    switch_tab(&mut app, &mut now, 12);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Themes);
    for (idx, theme) in DemoTheme::ALL.into_iter().enumerate() {
        tap(&mut app, &mut now, 201 + idx as u32);
        assert_eq!(app.engine().model().theme_style, theme);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
    }
    let dark_before = app.engine().model().dark;
    tap(&mut app, &mut now, 210);
    assert_ne!(app.engine().model().dark, dark_before);
    tap(&mut app, &mut now, 210);

    for seed in 0..4u32 {
        tap(&mut app, &mut now, 212 + seed);
        assert_eq!(app.engine().model().theme_style, DemoTheme::Md3);
        assert_eq!(app.engine().model().md3_seed_idx, seed as usize);
    }

    // Reveal replay animates stage and settles cleanly.
    tap(&mut app, &mut now, 211);
    assert_ne!(
        app.engine().model().reveal_anim.next_wakeup(InstantMs(now)),
        NextWakeup::OnEvent
    );
    for _ in 0..6 {
        now += 64;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_eq!(
        app.engine().model().reveal_anim.next_wakeup(InstantMs(now)),
        NextWakeup::OnEvent
    );

    // Ink ripple on MD3 stage buttons 262 & 263.
    tap(&mut app, &mut now, 262);
    assert_eq!(app.engine().model().theme_stage_hits, 1);
    tap(&mut app, &mut now, 263);
    assert!(app.engine().model().theme_stage_checked);
    for _ in 0..5 {
        now += 64;
        app.step(InstantMs(now), None, true).unwrap();
    }

    // BottomSheet modal detents & light-dismiss (wait for spring open/close animations).
    tap(&mut app, &mut now, 280);
    assert_eq!(app.engine().model().modal, ModalKind::BottomSheet);
    now += 400;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 948);
    assert_eq!(app.engine().model().bottom_sheet.spring.active_detent(), 2);
    tap(&mut app, &mut now, 946);
    now += 400;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().modal, ModalKind::None);
    tap(&mut app, &mut now, 280);
    assert_eq!(app.engine().model().modal, ModalKind::BottomSheet);
    now += 400;
    app.step(InstantMs(now), None, true).unwrap();
    tap_pos(&mut app, &mut now, Point::new(400, 10));
    now += 400;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().modal, ModalKind::None);

    // 2. Top-bar NavDrawer navigates directly to Controls.
    tap(&mut app, &mut now, 6);
    assert_eq!(app.engine().model().modal, ModalKind::NavDrawer);
    now += 320;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 954);
    now += 320;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().modal, ModalKind::None);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);

    // 3. Top-bar ThemePicker & Confirm/Toast on badge clear.
    tap(&mut app, &mut now, 9);
    assert_eq!(app.engine().model().modal, ModalKind::ThemePicker);
    tap_after_reveal(&mut app, &mut now, 914);
    assert_eq!(app.engine().model().theme_style, DemoTheme::Ios);
    tap(&mut app, &mut now, 926);
    assert_eq!(app.engine().model().modal, ModalKind::None);

    let initial_badges = app.engine().model().badge_count;
    assert!(initial_badges > 0);
    tap(&mut app, &mut now, 316);
    assert_eq!(app.engine().model().modal, ModalKind::Confirm);
    tap_after_reveal(&mut app, &mut now, 933);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    assert_eq!(app.engine().model().badge_count, initial_badges);

    tap(&mut app, &mut now, 316);
    tap_after_reveal(&mut app, &mut now, 932);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    assert_eq!(app.engine().model().badge_count, 0);
    assert!(app.engine().active_tree().node_by_key(Key(51)).is_some());
    now += 1700;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(51)).is_none());
}

#[test]
fn controls_variants_disabled_dial_slider_editor_and_selection_widgets() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;
    switch_tab(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);

    for (idx, k) in (304..=309).enumerate() {
        tap(&mut app, &mut now, k);
        assert_eq!(app.engine().model().last_button, Some(idx));
    }
    let hits = app.engine().model().button_hits;
    tap(&mut app, &mut now, 310);
    assert_eq!(app.engine().model().button_hits, hits);

    tap(&mut app, &mut now, 312);
    assert_eq!(app.engine().model().icon_idx, 1);

    // Nav+Activate+Adjust from Key(312) reaches slider (712) & number_editor (713) directly.
    let mut visited = Vec::new();
    for _ in 0..10 {
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Next)), true)
            .unwrap();
        let fk = app.engine().focus().focused_key();
        visited.push(fk);
        if fk == Some(Key(712)) {
            break;
        }
    }
    assert_eq!(
        app.engine().focus().focused_key(),
        Some(Key(712)),
        "Nav(Next) from Key(312) should reach slider Key(712), visited={visited:?}"
    );
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Activate), true)
        .unwrap();
    let lvl0 = app.engine().model().level;
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Adjust(2)), true)
        .unwrap();
    let lvl1 = app.engine().model().level;
    assert!(
        lvl1 > lvl0,
        "Adjust(2) in slider edit mode should increase {lvl0} -> {lvl1}"
    );
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Activate), true)
        .unwrap();
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Next)), true)
        .unwrap();
    assert_eq!(app.engine().focus().focused_key(), Some(Key(713)));
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Activate), true)
        .unwrap();
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Adjust(-1)), true)
        .unwrap();
    assert_eq!(app.engine().model().level, (lvl1 - 5).clamp(0, 100));
    now += 16;
    app.step(InstantMs(now), Some(RawInput::Activate), true)
        .unwrap();

    // Pointer interaction on slider (712) and arc slider (710).
    let before_ptr = app.engine().model().level;
    let slider_r = rect(&app, 712);
    tap_pos(
        &mut app,
        &mut now,
        Point::new(
            slider_r.x + (slider_r.w as i32 * 4) / 5,
            slider_r.y + slider_r.h as i32 / 2,
        ),
    );
    assert_ne!(app.engine().model().level, before_ptr);
    let before_dial = app.engine().model().level;
    let dial = rect(&app, 710);
    let right_pt = Point::new(dial.x + dial.w as i32 - 6, dial.y + dial.h as i32 / 2);
    tap_pos(&mut app, &mut now, right_pt);
    assert_ne!(app.engine().model().level, before_dial);

    // Selector, Toggle, Checkbox, Radio.
    for k in 326..=328 {
        tap(&mut app, &mut now, k);
        assert_eq!(app.engine().model().choice_key, Key(k));
    }
    tap(&mut app, &mut now, 330);
    assert!(app.engine().model().high_contrast);
    tap(&mut app, &mut now, 331);
    assert!(!app.engine().model().high_contrast);
    tap(&mut app, &mut now, 333);
    assert_eq!(app.engine().model().radio_idx, 1);
    tap(&mut app, &mut now, 332);
    assert_eq!(app.engine().model().radio_idx, 0);
}

#[test]
fn views_virtual_list_coord_scroll_and_table_interact_cleanly() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;
    switch_tab(&mut app, &mut now, 14);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Views);
    assert_eq!(app.engine().model().view_sub, ViewSub::ListSnap);

    // Drag virtual list and check virtualized node count.
    let v_top = center(&app, 2004);
    let v_bot = Point::new(v_top.x, v_top.y - 80);
    drag(&mut app, &mut now, v_top, v_bot, 160);
    assert!(app.engine().model().vlist_offset > 0);
    let mat_count = app
        .engine()
        .active_tree()
        .nodes
        .iter()
        .filter(|n| n.occupied && (2000..3000).contains(&n.key.0))
        .count();
    assert!(
        mat_count <= 12,
        "unexpected virtual list row count {mat_count}"
    );
    if app.engine().active_tree().node_by_key(Key(2005)).is_some() {
        tap(&mut app, &mut now, 2005);
        assert_eq!(app.engine().model().vlist_selected, 5);
    }

    // Cancel a second drag, then scroll by wheel. The visible rows must follow the reported offset.
    let list = app
        .engine()
        .active_tree()
        .node_by_key(Key(720))
        .unwrap()
        .visible_rect;
    let pos = Point::new(list.x + list.w as i32 / 2, list.y + list.h as i32 / 2);
    let id = PointerId(2);
    for event in [
        RawInput::PointerDown { id, pos },
        RawInput::PointerMove {
            id,
            pos: Point::new(pos.x, pos.y - 25),
        },
        RawInput::PointerCancel { id },
    ] {
        now += 16;
        app.step(InstantMs(now), Some(event), true).unwrap();
    }
    let offset = app.engine().model().vlist_offset;
    let selected_before_wheel = app.engine().model().vlist_selected;
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown { id, pos }),
        true,
    )
    .unwrap();
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerWheel {
            pos,
            delta: Point::new(0, 84),
        }),
        true,
    )
    .unwrap();
    let after = app.engine().model().vlist_offset;
    assert_eq!(after, offset + 84);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(720))
            .unwrap()
            .scroll_y,
        after
    );
    now += 16;
    app.step(InstantMs(now), Some(RawInput::PointerUp { id, pos }), true)
        .unwrap();
    assert_eq!(app.engine().model().vlist_selected, selected_before_wheel);
    let hit_row = {
        let tree = app.engine().active_tree();
        let slot = liuli::core::focus::hit_test_interactive(tree, pos).unwrap();
        tree.nodes[usize::from(slot)].key
    };
    assert!((2000..2500).contains(&hit_row.0));
    tap_pos(&mut app, &mut now, pos);
    assert_eq!(app.engine().model().vlist_selected, hit_row.0 - 2000);
    let visible_row = Key(2000 + (after as u32).div_ceil(28));
    let row_center = app.visible_center(visible_row).unwrap();
    for input in [
        RawInput::CancelAll,
        RawInput::PointerUp {
            id,
            pos: row_center,
        },
        RawInput::CancelAll,
    ] {
        now += 16;
        app.step(InstantMs(now), Some(input), true).unwrap();
    }
    tap_pos(&mut app, &mut now, row_center);
    assert_eq!(app.engine().model().vlist_selected, visible_row.0 - 2000);

    tap(&mut app, &mut now, 411);
    assert_eq!(app.engine().model().vlist_selected, 499);
    let saved_offset = app.engine().model().vlist_offset;
    switch_tab(&mut app, &mut now, 11);
    switch_tab(&mut app, &mut now, 14);
    let restored_y = app
        .engine()
        .active_tree()
        .node_by_key(Key(720))
        .unwrap()
        .scroll_y;
    assert!(
        (restored_y - saved_offset).abs() <= 8,
        "restored scroll_y={restored_y} diverged from saved={saved_offset}"
    );
    assert_eq!(app.engine().model().vlist_selected, 499);
    assert!(app.engine().active_tree().node_by_key(Key(2499)).is_some());

    // CoordScroll: CollapsingHeader, PullToRefresh, SwipeDismiss, OverscrollGlow.
    tap(&mut app, &mut now, 403);
    assert_eq!(app.engine().model().view_sub, ViewSub::CoordScroll);
    let hdr_h0 = rect(&app, 520).h;
    let sc = rect(&app, 530);
    let mid = Point::new(sc.x + sc.w as i32 / 2, sc.y + sc.h as i32 / 2);
    drag(&mut app, &mut now, mid, Point::new(mid.x, mid.y - 80), 40);
    assert!(rect(&app, 520).h < hdr_h0, "CollapsingHeader should shrink");

    // Drag back down past top to trigger PullToRefresh + OverscrollGlow.
    drag(
        &mut app,
        &mut now,
        Point::new(mid.x, sc.y + 10),
        Point::new(mid.x, sc.y + 140),
        16,
    );
    drag(
        &mut app,
        &mut now,
        Point::new(mid.x, sc.y + 10),
        Point::new(mid.x, sc.y + 150),
        16,
    );
    if app.engine().model().refresh_until.is_some() {
        now += 700;
        app.step(InstantMs(now), None, true).unwrap();
        assert!(app.engine().model().refresh_count >= 1);
    }

    // SwipeDismiss card 531 & restore 523.
    let c531 = rect(&app, 531);
    drag(
        &mut app,
        &mut now,
        Point::new(c531.x + 12, c531.y + c531.h as i32 / 2),
        Point::new(c531.x + c531.w as i32 - 8, c531.y + c531.h as i32 / 2),
        16,
    );
    tap(&mut app, &mut now, 523);
    assert_eq!(rect(&app, 520).h, hdr_h0);

    // TableFlex: row select + Justify alignment buttons.
    tap(&mut app, &mut now, 404);
    assert_eq!(app.engine().model().view_sub, ViewSub::TableFlex);
    tap(&mut app, &mut now, 676);
    assert_eq!(app.engine().model().selected_row, Some(1));
    for (idx, k) in (581..=584).enumerate() {
        tap(&mut app, &mut now, k);
        assert_eq!(app.engine().model().justify, i18n::JUSTIFY_CHOICES[idx].0);
    }
}

fn settle_strip(app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, direction: i32) {
    let card_x = |app: &AppSession<'_, '_, ShowcaseApp>| rect(app, 452).x;
    let initial = app.engine().model().strip_physics.offset();
    let origin = card_x(app) + initial;
    let mut previous = initial;
    let mut previous_speed = i32::MAX;
    for _ in 0..128 {
        if !app.engine().model().strip_physics.is_active() {
            return;
        }
        *clock += 16;
        app.step(InstantMs(*clock), None, true).unwrap();
        let offset = app.engine().model().strip_physics.offset();
        assert_eq!(card_x(app), origin - offset);
        let speed = (offset - previous) * direction;
        assert!(
            (0..=previous_speed.saturating_add(1)).contains(&speed),
            "arrow from {initial} at {clock} ms: {previous} -> {offset}, prev step {previous_speed} px"
        );
        if !app.engine().model().strip_physics.is_active() {
            assert!(speed <= 1, "last frame moved {speed} px");
        }
        previous = offset;
        previous_speed = speed;
    }
    panic!("strip animation did not settle");
}

#[test]
fn strip_continues_after_a_fast_finger_release_in_mid_content() {
    let trace = include_str!("../replays/landscape-strip-fling.trace");
    let purple = liuli::core::geometry::rgb565_to_u16(rgb8(116, 76, 176));
    let mut purple_xs = Vec::new();
    for reduced in [false, true] {
        let mut storage = Storage::new();
        let size = Size::new(800, 480);
        let mut model = ShowcaseModel::for_size(size);
        model.motion.reduced = reduced;
        model.live_sample = false;
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            model,
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut released = None;
        for line in trace.lines().skip(1) {
            replay_trace(&mut app, &format!("liuli-trace 1\n{line}")).unwrap();
            if line.contains("kind=up") && app.engine().model().tab == ShowcaseTab::Views {
                let off = app
                    .engine()
                    .active_tree()
                    .node_by_key(Key(450))
                    .unwrap()
                    .scroll_y;
                if off > 0 {
                    released = Some(off);
                }
            }
            if !reduced && app.engine().model().tab == ShowcaseTab::Views {
                let row_y = 274usize;
                let row = &app.screen().words()[row_y * 800..(row_y + 1) * 800];
                if let Some(x) = row.iter().position(|&px| px == purple) {
                    purple_xs.push(x);
                }
            }
        }
        let released = released.expect("expected scrolled offset after strip fling");
        let final_off = app
            .engine()
            .active_tree()
            .node_by_key(Key(450))
            .unwrap()
            .scroll_y;
        if reduced {
            assert_eq!(final_off, released);
        } else {
            assert!(
                final_off > released,
                "fling should glide past {released}, got {final_off}"
            );
            assert!(
                purple_xs.windows(2).all(|w| w[1] <= w[0]),
                "Key(454) purple card must move left monotonically at y=274: {purple_xs:?}"
            );
            assert!(
                purple_xs.first() > purple_xs.last(),
                "Key(454) purple card did not move left: {purple_xs:?}"
            );
        }
        assert!(!app.engine().model().strip_physics.is_active());
    }
}

#[test]
fn layout_strip_drag_and_arrow_share_bounds_and_pixels() {
    for (width, height) in [(800, 480), (1040, 480), (1120, 480), (240, 536)] {
        let size = Size::new(width, height);
        let mut storage = Storage::new();
        let model = ShowcaseModel {
            live_sample: false,
            ..ShowcaseModel::for_size(size)
        };
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            model,
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut clock = 0;
        tap(&mut app, &mut clock, 14);
        clock += 500;
        app.step(InstantMs(clock), None, true).unwrap();
        let strip = app.engine().active_tree().node_by_key(Key(450)).unwrap();
        let r = strip.layout_rect;
        let first = app.engine().active_tree().node_by_key(Key(452)).unwrap();
        assert_eq!(
            first.layout_rect.intersect(first.clip_rect).w,
            first.layout_rect.w,
            "first card cropped horizontally at {width}x{height}"
        );
        let last_card = rect(&app, 457);
        let limit = (last_card.right64() + i64::from(strip.props.padding.right) - r.right64())
            .max(0) as i32;
        let snapshot = |app: &AppSession<'_, '_, ShowcaseApp>| {
            app.screen()
                .words()
                .chunks_exact(width as usize)
                .skip(r.y as usize)
                .take(r.h as usize)
                .flat_map(|row| {
                    row[r.x as usize..r.x as usize + r.w as usize]
                        .iter()
                        .copied()
                })
                .collect::<Vec<_>>()
        };
        let check = |app: &AppSession<'_, '_, ShowcaseApp>, expected| {
            let tree = app.engine().active_tree();
            assert_eq!(tree.node_by_key(Key(450)).unwrap().scroll_y, expected);
            assert_eq!(app.engine().model().strip_physics.offset(), expected);
            assert_eq!(
                tree.node_by_key(Key(457)).unwrap().layout_rect.x,
                last_card.x - expected
            );
        };
        let initial = snapshot(&app);
        let start = Point::new(r.x + r.w as i32 - 10, r.y + r.h as i32 / 2);
        let end = Point::new(r.x + 10, start.y);
        let id = PointerId(1);
        let down = RawInput::PointerDown { id, pos: start };
        let step = |app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, event| {
            *clock += 16;
            app.step(InstantMs(*clock), Some(event), true).unwrap();
        };
        let drag_distance = start.x - end.x;
        for _ in 0..(limit / drag_distance + 1) {
            for ev in [
                down,
                RawInput::PointerMove { id, pos: end },
                RawInput::PointerUp { id, pos: end },
            ] {
                step(&mut app, &mut clock, ev);
            }
        }
        check(&app, limit);
        let last = app.engine().active_tree().node_by_key(Key(457)).unwrap();
        assert_eq!(
            last.layout_rect.intersect(last.clip_rect).w,
            last.layout_rect.w,
            "last card cropped horizontally at {width}x{height}"
        );
        let dragged = snapshot(&app);
        let snap_step = i32::from(app.engine().model().strip_physics.snap_step);
        for (button, expected) in [(448, 0), (449, limit), (449, limit)] {
            for _ in 0..=(limit / snap_step + 1) {
                tap(&mut app, &mut clock, button);
                settle_strip(&mut app, &mut clock, if button == 448 { -1 } else { 1 });
            }
            check(&app, expected);
            assert_eq!(
                snapshot(&app),
                if expected == 0 { &initial } else { &dragged }.as_slice()
            );
        }
    }
}

#[test]
fn menu_gallery_opens_branches_applies_a_preset_and_returns() {
    for (size, trace) in [
        (
            Size::new(240, 536),
            include_str!("../replays/portrait-menu.trace"),
        ),
        (
            Size::new(800, 480),
            include_str!("../replays/landscape-menu.trace"),
        ),
    ] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        replay_trace(&mut app, trace).unwrap();
        let m = app.engine().model();
        assert_eq!(m.tab, ShowcaseTab::Views);
        assert_eq!(m.view_sub, ViewSub::Menu);
        assert!(
            m.menu_inverse,
            "menu trace must toggle inverse preset at {size:?}"
        );
        assert_ne!(m.level, 35, "menu trace must adjust level at {size:?}");
        assert_eq!(
            m.menu.depth(),
            0,
            "menu trace must return to root via Back at {size:?}"
        );

        // Stay on the preset page while switching between two values. The gallery
        // reports only its level field; the visible rows own the check-mark binding.
        let mut clock = 4000;
        let key = |id: u32| 10000 + (id + 1) * 8;
        for id in [1, 3, 35, 60] {
            tap(&mut app, &mut clock, key(id));
            clock += 480;
            app.step(InstantMs(clock), None, true).unwrap();
            if id == 35 || id == 60 {
                let tree = app.engine().active_tree();
                let icon = |row| tree.node_by_key(Key(key(row))).unwrap().props.icon;
                assert_eq!(icon(id), IconKind::Check);
                assert_eq!(icon(if id == 35 { 60 } else { 35 }), IconKind::None);
                assert_eq!(tree.node_by_key(Key(804)).unwrap().props.value, if id == 35 { 25 } else { 50 });
            }
        }
    }
}

#[test]
fn inputs_ime_pinyin_complex_scripts_dropdown_roller_and_multiline() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;
    switch_tab(&mut app, &mut now, 15);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Inputs);
    assert_eq!(app.engine().model().input_sub, InputSub::Keyboard);

    // Tap Pinyin keys for "zhong", then Space to commit "中".
    let kb = rect(&app, 741);
    for lbl in ["z", "h", "o", "n", "g", "Space"] {
        let r = app
            .engine()
            .model()
            .ime_ctrl
            .ime
            .key_rect(&i18n::DICT, kb.size(), lbl)
            .unwrap_or_else(|| panic!("missing soft key {lbl:?}"));
        let pos = Point::new(kb.x + r.x + r.w as i32 / 2, kb.y + r.y + r.h as i32 / 2);
        tap_pos(&mut app, &mut now, pos);
    }
    assert_eq!(
        app.engine().model().ime_ctrl.editor.text(),
        "中",
        "Pinyin key + space should commit Chinese text from DICT"
    );

    // Toggle EN mode, type via real RawInput nav/adjust/activate on SoftKeyboard Key(741), then clear.
    tap(&mut app, &mut now, 742);
    let len_before = app.engine().model().ime_ctrl.editor.text().len();
    for _ in 0..32 {
        if app.engine().focus().focused_key() == Some(Key(741)) {
            break;
        }
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Next)), true)
            .unwrap();
    }
    assert_eq!(app.engine().focus().focused_key(), Some(Key(741)));
    for input in [
        RawInput::Activate,
        RawInput::Nav(NavDir::Down),
        RawInput::Nav(NavDir::Right),
        RawInput::Activate,
        RawInput::Back,
    ] {
        now += 16;
        app.step(InstantMs(now), Some(input), true).unwrap();
    }
    assert!(
        app.engine().model().ime_ctrl.editor.text().len() > len_before,
        "SoftKeyboard RawInput replay must commit text"
    );
    let a = app
        .engine()
        .model()
        .ime_ctrl
        .ime
        .key_rect(&i18n::DICT, kb.size(), "a")
        .unwrap();
    tap_pos(
        &mut app,
        &mut now,
        Point::new(kb.x + a.x + a.w as i32 / 2, kb.y + a.y + a.h as i32 / 2),
    );
    assert!(app.engine().model().ime_ctrl.editor.text().ends_with('a'));
    tap(&mut app, &mut now, 743);
    assert!(app.engine().model().ime_ctrl.editor.text().is_empty());

    // Complex script switcher (enhanced profile).
    #[cfg(feature = "enhanced")]
    {
        let before_px = app.screen().words().to_vec();
        tap(&mut app, &mut now, 744);
        assert_eq!(app.engine().model().script, 1);
        assert_ne!(app.screen().words(), before_px.as_slice());
        tap(&mut app, &mut now, 744);
        assert_eq!(app.engine().model().script, 2);
    }

    // Sub-tab Pickers: anchored_dropdown, roller, multi_line_editor.
    tap(&mut app, &mut now, 702);
    assert_eq!(app.engine().model().input_sub, InputSub::Pickers);
    tap(&mut app, &mut now, 750);
    assert!(app.engine().model().dropdown.open);
    tap_after_reveal(&mut app, &mut now, 756);
    assert!(!app.engine().model().dropdown.open);
    assert_eq!(app.engine().model().dropdown.selected, 1);

    let r0 = app.engine().model().roller.selected;
    tap(&mut app, &mut now, 762);
    assert_eq!(
        app.engine().model().roller.selected,
        (r0 + 1) % i18n::REFRESH_MODES.len()
    );
    tap(&mut app, &mut now, 761);
    assert_eq!(app.engine().model().roller.selected, r0);

    tap(&mut app, &mut now, 241);
    assert!(app.engine().model().editor.text().contains("OK"));
    tap(&mut app, &mut now, 242);
    assert!(app.engine().model().editor.text().contains("Liuli"));
    tap(&mut app, &mut now, 246);
    assert_eq!(app.engine().model().editor.text(), "琉璃 UI\n文本编辑");
}

#[cfg(feature = "enhanced")]
#[test]
fn graphics_wheel_waits_for_the_layer_to_fit_before_moving_hit_targets() {
    let size = Size::new(360, 480);
    let mut model = ShowcaseModel::for_size(size);
    model.tab = ShowcaseTab::Graphics;
    model.gfx_glass = true;
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        model,
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    let pos = center(&app, 734);
    let down = RawInput::PointerDown {
        id: PointerId(1),
        pos,
    };
    app.step(InstantMs(now), Some(down), true).unwrap();
    let frame = app.screen().words().to_vec();
    let version = app.engine().scene_version();
    let offset = |app: &AppSession<ShowcaseApp>| {
        app.engine()
            .active_tree()
            .node_by_key(Key(8800))
            .unwrap()
            .scroll_y
    };
    let previous = offset(&app);
    let wheel = RawInput::PointerWheel {
        pos,
        delta: Point::new(0, 32),
    };
    app.engine_mut().set_layer_budget(16).unwrap();
    let error = app.step(InstantMs(now), Some(wheel), true).unwrap_err();
    assert!(error.contains("dispatch: Build(LayerPixels)"), "{error}");
    assert_eq!(offset(&app), previous);
    assert_eq!(app.engine().scene_version(), version);
    assert_eq!(app.screen().words(), frame);
    assert_eq!(center(&app, 734), pos);
    assert_eq!(
        app.engine_mut().handle_input(
            RawInput::PointerUp {
                id: PointerId(1),
                pos
            },
            InstantMs(now)
        ),
        Err(TransactionError::Build(BuildError::LayerPixels))
    );
    assert_eq!(app.engine().model().gfx_angle, 16);
    app.engine_mut().set_layer_budget(512 * 1024).unwrap();
    app.recover(InstantMs(now), |_| {}).unwrap();
    assert_eq!(offset(&app), previous + 32);
    let moved = center(&app, 734);
    assert_eq!(moved, Point::new(pos.x, pos.y - 32));
    assert_ne!(app.screen().words(), frame);
    tap_pos(&mut app, &mut now, moved);
    assert_eq!(app.engine().model().gfx_angle, 32);
}

#[test]
fn graphics_projection_transitions_motion_and_trace_replays() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;
    switch_tab(&mut app, &mut now, 16);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Graphics);

    tap(&mut app, &mut now, 734);
    assert_eq!(app.engine().model().gfx_angle, 16);
    tap(&mut app, &mut now, 735);
    assert!(app.engine().model().gfx_glass);

    #[cfg(feature = "enhanced")]
    {
        let at = center(&app, 732);
        let left = Point::new(at.x - 18, at.y);
        let right = Point::new(at.x + 18, at.y);
        for ev in [
            RawInput::PointerDown {
                id: PointerId(2),
                pos: left,
            },
            RawInput::PointerDown {
                id: PointerId(3),
                pos: right,
            },
            RawInput::PointerMove {
                id: PointerId(3),
                pos: Point::new(right.x + 15, right.y + 12),
            },
            RawInput::PointerUp {
                id: PointerId(3),
                pos: Point::new(right.x + 15, right.y + 12),
            },
            RawInput::PointerUp {
                id: PointerId(2),
                pos: left,
            },
        ] {
            now += 16;
            app.step(InstantMs(now), Some(ev), true).unwrap();
        }
        assert!(app.engine().model().gfx_scale > 85);
        assert_ne!(app.engine().model().gfx_angle, 16);
    }

    // All 7 TransitionKind presets animate & settle.
    let stage_box = rect(&app, 475);
    let crop = |app: &AppSession<'_, '_, ShowcaseApp>| {
        app.screen()
            .words()
            .chunks_exact(size.width as usize)
            .skip(stage_box.y as usize)
            .take(stage_box.h as usize)
            .flat_map(|row| {
                row[stage_box.x as usize..stage_box.x as usize + stage_box.w as usize]
                    .iter()
                    .copied()
            })
            .collect::<Vec<_>>()
    };
    for (idx, kind) in TransitionKind::ALL.into_iter().enumerate() {
        if idx == 0 {
            tap(&mut app, &mut now, 472);
        } else {
            tap(&mut app, &mut now, 473);
        }
        assert_eq!(TransitionKind::ALL[app.engine().model().preset_index], kind);
        now += 140;
        app.step(InstantMs(now), None, true).unwrap();
        let mid = crop(&app);
        now += 420;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(mid, crop(&app), "{kind:?} showed no visible frame change");
        assert_eq!(
            app.engine().model().preview.frame(),
            TransitionFrame::IDENTITY
        );
        assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);
    }

    // Motion presets + 480ms meter driven without app timer.
    tap(&mut app, &mut now, 602);
    assert_eq!(
        app.engine().model().motion.state_ms,
        liuli_widgets::Motion::SNAPPY.state_ms
    );
    tap(&mut app, &mut now, 605);
    assert!(app.engine().model().indicator_on);
    assert_eq!(
        ShowcaseApp::next_deadline(app.engine().model(), InstantMs(now)),
        None
    );
    for _ in 0..18 {
        now += 32;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);

    // Trace replays across desktop & portrait layouts.
    for (s, trace) in [
        (
            Size::new(800, 480),
            include_str!("../replays/landscape-style.trace"),
        ),
        (
            Size::new(800, 480),
            include_str!("../replays/landscape-motion.trace"),
        ),
        (
            Size::new(800, 480),
            include_str!("../replays/landscape-widgets.trace"),
        ),
        (
            Size::new(240, 536),
            include_str!("../replays/portrait-motion.trace"),
        ),
        (
            Size::new(240, 536),
            include_str!("../replays/portrait-widgets.trace"),
        ),
        (
            Size::new(240, 536),
            include_str!("../replays/portrait-catalog.trace"),
        ),
    ] {
        let mut st = Storage::new();
        let mut session = AppSession::<ShowcaseApp>::new(
            &mut st,
            ShowcaseModel::for_size(s),
            showcase_fonts().unwrap(),
            s,
            InstantMs(0),
            true,
        )
        .unwrap();
        replay_trace(&mut session, trace).unwrap();
    }
}

#[test]
fn full_demo_animations_interpolate_smoothly_and_respond_to_global_tuning() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0u64;

    // Helper: capture RGB565 slice inside a node's layout_rect
    let crop_rect = |app: &AppSession<'_, '_, ShowcaseApp>, r: Rect| {
        app.screen()
            .words()
            .chunks_exact(size.width as usize)
            .skip(r.y.max(0) as usize)
            .take(r.h as usize)
            .flat_map(|row| {
                row[r.x.max(0) as usize..r.x.max(0) as usize + r.w as usize]
                    .iter()
                    .copied()
            })
            .collect::<Vec<_>>()
    };

    // 1. Overview charts, sparkline, gauges, and progress bars interpolate smoothly.
    tap(&mut app, &mut now, 105);
    now += 320;
    app.step(InstantMs(now), None, true).unwrap();
    let prev_last = app.engine().model().overview_anim.chart_a.values()[7];
    let target_before = app.engine().model().load;
    assert_eq!(prev_last, target_before);
    tap(&mut app, &mut now, 106);
    let target_after = app.engine().model().load;
    assert_ne!(target_after, prev_last);
    now += 96;
    app.step(InstantMs(now), None, true).unwrap();
    let mid_val = app.engine().model().overview_anim.chart_a.values()[7];
    let lo = prev_last.min(target_after);
    let hi = prev_last.max(target_after);
    assert!(
        mid_val > lo && mid_val < hi,
        "chart_a[7] must interpolate smoothly (prev={prev_last}, mid={mid_val}, target={target_after})"
    );
    now += 240;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(
        app.engine().model().overview_anim.chart_a.values()[7],
        target_after
    );
    assert_eq!(
        app.engine().model().overview_anim.spark.values()[11],
        target_after
    );
    assert!(app.engine().active_tree().node_by_key(Key(117)).is_some());

    // 2. Global Motion & Curve controls inside ThemePicker popup.
    tap(&mut app, &mut now, 9);
    assert_eq!(app.engine().model().modal, ModalKind::ThemePicker);
    now += 240;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 920);
    assert_eq!(app.engine().model().motion_preset, MotionPreset::Snappy);
    tap(&mut app, &mut now, 921);
    assert_eq!(app.engine().model().curve_preset, CurvePreset::Back);
    tap(&mut app, &mut now, 926);
    assert_eq!(app.engine().model().modal, ModalKind::None);

    // 3. Controls: selector preset smoothly animates arc Slider (710), Slider (712), and Bar (319).
    switch_tab(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    let bar_box = rect(&app, 319);
    let bar_start = crop_rect(&app, bar_box);
    tap(&mut app, &mut now, 328);
    assert_eq!(app.engine().model().level, 85);
    now += 16;
    app.step(InstantMs(now), None, true).unwrap();
    let bar_mid = crop_rect(&app, bar_box);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let bar_peak = crop_rect(&app, bar_box);
    now += 180;
    app.step(InstantMs(now), None, true).unwrap();
    let bar_end = crop_rect(&app, bar_box);
    assert_ne!(bar_mid, bar_start, "progress bar must animate off start");
    assert_ne!(
        bar_mid, bar_end,
        "progress bar must show mid-animation frame"
    );
    assert_ne!(
        bar_peak, bar_end,
        "progress bar must show EaseOutBack overshoot frame"
    );

    // 4. Views: #500 virtual list jump & TableFlex pad HeroTransition FLIP.
    switch_tab(&mut app, &mut now, 14);
    tap(&mut app, &mut now, 411);
    assert_eq!(app.engine().model().vlist_selected, 499);
    assert!(app.engine().model().vlist_jump.is_active(InstantMs(now)));
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(!app.engine().model().vlist_jump.is_active(InstantMs(now)));

    tap(&mut app, &mut now, 404);
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    let x_before = rect(&app, 587).x;
    tap(&mut app, &mut now, 581);
    assert_eq!(app.engine().model().justify, Justify::Start);
    assert!(app.engine().model().flex_pads.pads[0].active());
    now += 16;
    app.step(InstantMs(now), None, true).unwrap();
    let x_mid = rect(&app, 587).x;
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let x_peak = rect(&app, 587).x;
    now += 180;
    app.step(InstantMs(now), None, true).unwrap();
    let x_end = rect(&app, 587).x;
    assert!(
        x_mid < x_before && x_mid > x_end,
        "flex pad 587 must FLIP smoothly from {x_before} to {x_end}, got {x_mid}"
    );
    assert!(
        x_peak < x_end,
        "flex pad 587 should overshoot on EaseOutBack before {x_end}, got {x_peak}"
    );

    // 5. Inputs: Pickers roller interpolates smoothly.
    switch_tab(&mut app, &mut now, 15);
    tap(&mut app, &mut now, 702);
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    let roller_box = rect(&app, 760);
    let r_start = crop_rect(&app, roller_box);
    tap(&mut app, &mut now, 762);
    now += 16;
    app.step(InstantMs(now), None, true).unwrap();
    let r_mid = crop_rect(&app, roller_box);
    now += 180;
    app.step(InstantMs(now), None, true).unwrap();
    let r_end = crop_rect(&app, roller_box);
    assert_ne!(r_mid, r_start, "roller must move on step");
    assert_ne!(r_mid, r_end, "roller must interpolate mid-roll");

    // 6. Graphics Motion Studio: Speed Slow + Curve Bounce + Page SlideUp + Reduced settle.
    switch_tab(&mut app, &mut now, 16);
    tap(&mut app, &mut now, 601);
    if app.engine().model().motion_preset != MotionPreset::Slow {
        tap(&mut app, &mut now, 601);
    }
    drag(
        &mut app,
        &mut now,
        Point::new(200, 380),
        Point::new(200, 260),
        40,
    );
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 611);
    tap(&mut app, &mut now, 615);
    assert_eq!(app.engine().model().motion_preset, MotionPreset::Slow);
    assert_eq!(app.engine().model().curve_preset, CurvePreset::Bounce);
    assert_eq!(app.engine().model().page_anim_idx, 1);

    tap(&mut app, &mut now, 11);
    assert_eq!(
        app.engine().model().transition.kind(),
        TransitionKind::SlideUp
    );
    now += 400;
    app.step(InstantMs(now), None, true).unwrap();

    switch_tab(&mut app, &mut now, 16);
    now += 160;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 603);
    assert!(app.engine().model().effective_reduced());
    assert!(app.engine().model().motion.reduced);
    tap(&mut app, &mut now, 13);
    assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);
}

#[test]
fn all_floating_overlays_animate_on_both_open_and_close() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 16u64;
    let step_frames = |app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, n: usize| {
        for _ in 0..n {
            *clock += 16;
            app.step(InstantMs(*clock), None, true).unwrap();
        }
    };

    // 1. ThemePicker: open -> settle -> reverse close -> pass-through tab tap while closing -> unmount
    tap(&mut app, &mut now, 9);
    assert_eq!(app.engine().model().modal, ModalKind::ThemePicker);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let tp_open_mid_w = rect(&app, 901).w;
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    let tp_full_w = rect(&app, 901).w;
    let tp_full_alpha = app
        .engine()
        .active_tree()
        .node_by_key(Key(900))
        .unwrap()
        .props
        .overlay_alpha;
    assert!(tp_open_mid_w < tp_full_w);
    assert!(tp_full_alpha > 0);

    tap(&mut app, &mut now, 926);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let tp_closing_panel = rect(&app, 901);
    let tp_closing_ov = app.engine().active_tree().node_by_key(Key(900)).unwrap();
    assert!(tp_closing_panel.w < tp_full_w);
    assert!(tp_closing_ov.props.overlay_alpha < tp_full_alpha);
    assert_eq!(
        tp_closing_ov.props.overlay_policy(),
        OverlayPolicy::Modeless
    );

    // Switching tabs behind closing modal must work immediately without waiting for exit end
    tap(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    now += 220;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(900)).is_none());
    assert!(app.engine().active_tree().node_by_key(Key(901)).is_none());

    // 2. Confirm dialog + Toast: Confirm animates out while Toast animates in, then Toast reverses out
    tap(&mut app, &mut now, 316);
    assert_eq!(app.engine().model().modal, ModalKind::Confirm);
    now += 220;
    app.step(InstantMs(now), None, true).unwrap();
    let cf_full_w = rect(&app, 931).w;
    let cf_full_alpha = app
        .engine()
        .active_tree()
        .node_by_key(Key(930))
        .unwrap()
        .props
        .overlay_alpha;

    tap(&mut app, &mut now, 932);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(rect(&app, 931).w < cf_full_w);
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(930))
            .unwrap()
            .props
            .overlay_alpha
            < cf_full_alpha
    );
    let toast_mid_w = rect(&app, 51).w;

    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(930)).is_none());
    let toast_full = rect(&app, 51);
    let top_bar = rect(&app, 10);
    assert!(
        toast_mid_w < toast_full.w && toast_full.y > top_bar.y + top_bar.h as i32,
        "Modeless toast must anchor near bottom rather than occluding top TabBar: toast={toast_full:?}, bar={top_bar:?}"
    );

    // Advance just past TOAST_DURATION_MS (1400ms from Confirm Yes; 232ms already elapsed -> +1200ms)
    now += 1200;
    app.step(InstantMs(now), None, true).unwrap();
    let toast_closing = rect(&app, 51);
    assert!(toast_closing.w < toast_full.w && toast_closing.y > toast_full.y);
    now += 220;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(51)).is_none());

    // 3. BottomSheet: spring closes smoothly and unmounts after exit settles
    switch_tab(&mut app, &mut now, 12);
    tap(&mut app, &mut now, 280);
    step_frames(&mut app, &mut now, 45);
    let sheet_full_h = rect(&app, 941).h;
    let sheet_full_alpha = app
        .engine()
        .active_tree()
        .node_by_key(Key(940))
        .unwrap()
        .props
        .overlay_alpha;
    assert!(sheet_full_alpha > 0);
    tap(&mut app, &mut now, 946);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    now += 48;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(rect(&app, 941).h < sheet_full_h);
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(940))
            .unwrap()
            .props
            .overlay_alpha
            < sheet_full_alpha
    );
    step_frames(&mut app, &mut now, 55);
    assert!(app.engine().active_tree().node_by_key(Key(940)).is_none());

    // 4. NavDrawer: docked at x=0, slides off-screen leftward with fading scrim on close
    tap(&mut app, &mut now, 6);
    step_frames(&mut app, &mut now, 50);
    let drw_open = rect(&app, 951);
    assert_eq!(drw_open.x, 0);
    let drw_full_alpha = app
        .engine()
        .active_tree()
        .node_by_key(Key(950))
        .unwrap()
        .props
        .overlay_alpha;
    tap(&mut app, &mut now, 958);
    assert_eq!(app.engine().model().modal, ModalKind::None);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let drw_closing = rect(&app, 951);
    assert!(drw_closing.x < 0);
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(950))
            .unwrap()
            .props
            .overlay_alpha
            < drw_full_alpha
    );
    step_frames(&mut app, &mut now, 55);
    assert!(app.engine().active_tree().node_by_key(Key(950)).is_none());

    // 5. anchored_dropdown (Inputs -> Pickers): opens and folds back smoothly on selection
    switch_tab(&mut app, &mut now, 15);
    tap(&mut app, &mut now, 702);
    now += 200;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 750);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let dd_open_mid_h = rect(&app, 751).h;
    now += 180;
    app.step(InstantMs(now), None, true).unwrap();
    let dd_full_h = rect(&app, 751).h;
    assert!(dd_open_mid_h < dd_full_h);

    tap(&mut app, &mut now, 756);
    assert!(!app.engine().model().dropdown.open);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let dd_closing = app.engine().active_tree().node_by_key(Key(751)).unwrap();
    assert!(dd_closing.layout_rect.h < dd_full_h);
    assert_eq!(dd_closing.props.overlay_policy(), OverlayPolicy::Modeless);
    now += 160;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(751)).is_none());

    // 6. Global motion speed tuning: Slow scales close duration; Reduced unmounts immediately
    switch_tab(&mut app, &mut now, 16);
    tap(&mut app, &mut now, 601);
    if app.engine().model().motion_preset != MotionPreset::Slow {
        tap(&mut app, &mut now, 601);
    }
    assert_eq!(app.engine().model().motion_preset, MotionPreset::Slow);
    tap(&mut app, &mut now, 9);
    now += 380;
    app.step(InstantMs(now), None, true).unwrap();
    tap(&mut app, &mut now, 926);
    now += 180;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(
        app.engine().active_tree().node_by_key(Key(901)).is_some(),
        "Slow mode should keep ThemePicker mid-exit past 180ms (270ms exit)"
    );
    now += 150;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().active_tree().node_by_key(Key(901)).is_none());

    tap(&mut app, &mut now, 603);
    assert!(app.engine().model().effective_reduced());
    tap(&mut app, &mut now, 9);
    assert_eq!(rect(&app, 901).w, tp_full_w);
    tap(&mut app, &mut now, 926);
    assert!(
        app.engine().active_tree().node_by_key(Key(900)).is_none(),
        "Reduced mode must close ThemePicker immediately"
    );
}

#[test]
fn tabs_press_rounded_and_bottom_sheet_never_locks_navigation() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 16u64;
    let step_frames = |app: &mut AppSession<'_, '_, ShowcaseApp>, clock: &mut u64, n: usize| {
        for _ in 0..n {
            *clock += 16;
            app.step(InstantMs(*clock), None, true).unwrap();
        }
    };

    app.step(InstantMs(now), None, true).unwrap();

    // 1a. Underline tab (initial Liuli theme): pressed tab keeps rounded outer (0,0) corner.
    let r12 = rect(&app, 12);
    let liuli_corner = app.screen().pixel(r12.x as u32, r12.y as u32);
    let liuli_inner = app
        .screen()
        .pixel((r12.x + r12.w as i32 / 2) as u32, (r12.y + 5) as u32);
    let r12_mid = Point::new(r12.x + r12.w as i32 / 2, r12.y + 5);
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: r12_mid,
        }),
        true,
    )
    .unwrap();
    assert_eq!(
        app.screen().pixel(r12.x as u32, r12.y as u32),
        liuli_corner,
        "pressed underline tab corner (0,0) must not square off"
    );
    assert_ne!(
        app.screen()
            .pixel((r12.x + r12.w as i32 / 2) as u32, (r12.y + 5) as u32),
        liuli_inner,
        "pressed underline tab interior must show press feedback"
    );
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: r12_mid,
        }),
        true,
    )
    .unwrap();
    now += 220;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().tab, ShowcaseTab::Themes);

    // 1b. Pill/segmented tab (Ios theme): pressed tab uses inset rounded pill corners.
    tap(&mut app, &mut now, 205);
    assert_eq!(app.engine().model().theme_style, DemoTheme::Ios);
    step_frames(&mut app, &mut now, 25);

    let r13 = rect(&app, 13);
    let pill_corner = app.screen().pixel((r13.x + 1) as u32, (r13.y + 1) as u32);
    let pill_inner = app
        .screen()
        .pixel((r13.x + r13.w as i32 / 2) as u32, (r13.y + 5) as u32);
    let r13_mid = Point::new(r13.x + r13.w as i32 / 2, r13.y + 5);
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: r13_mid,
        }),
        true,
    )
    .unwrap();
    assert_eq!(
        app.screen().pixel((r13.x + 1) as u32, (r13.y + 1) as u32),
        pill_corner,
        "pressed pill tab outer corner outside inset must remain background"
    );
    assert_ne!(
        app.screen()
            .pixel((r13.x + r13.w as i32 / 2) as u32, (r13.y + 5) as u32),
        pill_inner,
        "pressed pill tab interior must show press feedback"
    );
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: r13_mid,
        }),
        true,
    )
    .unwrap();
    now += 220;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    switch_tab(&mut app, &mut now, 12);

    // 2. Open BottomSheet: inert panel tap must not dismiss; handle tap cycles detents;
    //    drag dismisses cleanly and never leaves phantom modal locking navigation.
    tap(&mut app, &mut now, 280);
    step_frames(&mut app, &mut now, 45);
    assert_eq!(app.engine().model().active_modal(), ModalKind::BottomSheet);
    assert!(app.engine().model().bottom_sheet.open);
    assert_eq!(app.engine().model().bottom_sheet.spring.active_detent(), 1);

    let r941 = rect(&app, 941);
    let inert_panel_pt = Point::new(r941.x + 24, r941.y + 28);
    tap_pos(&mut app, &mut now, inert_panel_pt);
    assert!(
        app.engine().model().bottom_sheet.open,
        "tapping inert panel interior must not leak ScrimDismiss"
    );
    assert_eq!(app.engine().model().active_modal(), ModalKind::BottomSheet);

    tap(&mut app, &mut now, 942);
    assert!(
        app.engine().model().bottom_sheet.open,
        "tapping BottomSheet handle must cycle detent instead of dismissing"
    );
    assert_eq!(app.engine().model().bottom_sheet.spring.active_detent(), 2);
    assert_eq!(app.engine().model().active_modal(), ModalKind::BottomSheet);
    step_frames(&mut app, &mut now, 40);

    let h_mid = center(&app, 942);
    drag(
        &mut app,
        &mut now,
        h_mid,
        Point::new(h_mid.x, h_mid.y + 220),
        6,
    );
    assert!(
        !app.engine().model().bottom_sheet.open,
        "dragging handle downward must close BottomSheet"
    );
    assert_eq!(app.engine().model().active_modal(), ModalKind::None);
    assert_eq!(app.engine().model().modal, ModalKind::None);

    // Immediately switch tabs and open other menus/modals (even before exit spring unmounts)
    tap(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    step_frames(&mut app, &mut now, 55);
    assert!(app.engine().active_tree().node_by_key(Key(940)).is_none());

    tap(&mut app, &mut now, 6);
    assert_eq!(app.engine().model().active_modal(), ModalKind::NavDrawer);
    step_frames(&mut app, &mut now, 45);
    tap(&mut app, &mut now, 958);
    assert_eq!(app.engine().model().active_modal(), ModalKind::None);
    step_frames(&mut app, &mut now, 50);

    tap(&mut app, &mut now, 9);
    assert_eq!(app.engine().model().active_modal(), ModalKind::ThemePicker);
    step_frames(&mut app, &mut now, 25);
    tap(&mut app, &mut now, 926);
    assert_eq!(app.engine().model().active_modal(), ModalKind::None);
}

fn is_neutral_gray_rgb565(px: u16) -> bool {
    let r = ((px >> 11) & 0x1F) as i32;
    let g5 = ((px >> 6) & 0x1F) as i32;
    let b = (px & 0x1F) as i32;
    (r - b).abs() <= 1 && (g5 - r).abs() <= 1
}

#[test]
fn expanded_inputs_charts_hmi_qr_and_display_profiles_replay_cleanly() {
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        let mut storage = Storage::new();
        let mut model = ShowcaseModel::for_size(size);
        model.range_slider.step = 7;
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            model,
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut now = 0u64;

        let crop_rect = |app: &AppSession<'_, '_, ShowcaseApp>, r: Rect| -> Vec<u16> {
            app.screen()
                .words()
                .chunks_exact(size.width as usize)
                .skip(r.y.max(0) as usize)
                .take(r.h as usize)
                .flat_map(|row| {
                    row[r.x.max(0) as usize..r.x.max(0) as usize + r.w as usize]
                        .iter()
                        .copied()
                })
                .collect()
        };

        let ensure_visible = |app: &mut AppSession<'_, '_, ShowcaseApp>,
                              clock: &mut u64,
                              scroller_key: u32,
                              target_key: u32|
         -> Rect {
            for _ in 0..8 {
                let target = app
                    .engine()
                    .active_tree()
                    .node_by_key(Key(target_key))
                    .unwrap_or_else(|| panic!("missing key {target_key}"));
                let Some(scroller) = app.engine().active_tree().node_by_key(Key(scroller_key))
                else {
                    assert!(
                        target.visible_rect.w > 0 && target.visible_rect.h > 0,
                        "key {target_key} invisible without scroller {scroller_key}: {:?}",
                        target.visible_rect
                    );
                    return target.visible_rect;
                };
                let sc = scroller.visible_rect;
                let lr = target.layout_rect;
                let vr = target.visible_rect;
                let full_h = lr.h.min(sc.h);
                if vr.w > 0 && vr.h >= full_h && vr.y >= sc.y && vr.bottom64() <= sc.bottom64() {
                    return vr;
                }

                let lock_y_blocks: [Option<Rect>; 2] = [775u32, 776u32].map(|k| {
                    app.engine()
                        .active_tree()
                        .node_by_key(Key(k))
                        .map(|n| n.visible_rect)
                        .filter(|r| r.w > 0 && r.h > 0)
                });
                let safe_y = |y: i32| -> bool {
                    lock_y_blocks
                        .iter()
                        .flatten()
                        .all(|r| y < r.y - 2 || y > r.bottom64() as i32 + 2)
                };
                let scroll_down_content = lr.bottom64() > sc.bottom64();
                let mut drag_y = None;
                if scroll_down_content {
                    let top_bound = (sc.y + 100).min(sc.bottom64() as i32 - 20);
                    let mut y = sc.bottom64() as i32 - 8;
                    while y >= top_bound {
                        if safe_y(y) {
                            drag_y = Some(y);
                            break;
                        }
                        y -= 8;
                    }
                } else {
                    let bot_bound = (sc.bottom64() as i32 - 100).max(sc.y + 20);
                    let mut y = sc.y + 8;
                    while y <= bot_bound {
                        if safe_y(y) {
                            drag_y = Some(y);
                            break;
                        }
                        y += 8;
                    }
                }
                let from_y = drag_y.unwrap_or_else(|| sc.y + (sc.h as i32) / 2);
                let drag_x = sc.x + (sc.w as i32) / 2;
                let to_y = if scroll_down_content {
                    (from_y - 120).max(sc.y + 4)
                } else {
                    (from_y + 120).min(sc.bottom64() as i32 - 4)
                };
                drag(
                    app,
                    clock,
                    Point::new(drag_x, from_y),
                    Point::new(drag_x, to_y),
                    80,
                );
                *clock += 200;
                app.step(InstantMs(*clock), None, true).unwrap();
            }
            let vr = app
                .engine()
                .active_tree()
                .node_by_key(Key(target_key))
                .unwrap()
                .visible_rect;
            assert!(
                vr.w > 0 && vr.h > 0,
                "key {target_key} stayed invisible after scrolling {scroller_key}: {vr:?}"
            );
            vr
        };

        // Pause background timer on Overview so pixel diffs reflect our exact interactions
        let _ = ensure_visible(&mut app, &mut now, 100, 105);
        tap(&mut app, &mut now, 105);
        assert!(!app.engine().model().live_sample);

        // 1. Overview telemetry cursor (Key 120), secondary chart cycler (Key 121), & rich text link (Key 103)
        let r120 = ensure_visible(&mut app, &mut now, 100, 120);
        let c120_before = crop_rect(&app, r120);
        tap_pos(
            &mut app,
            &mut now,
            Point::new(r120.x + r120.w as i32 - 10, r120.y + r120.h as i32 / 2),
        );
        assert_eq!(app.engine().model().chart_cursor, Some(7));
        assert_ne!(crop_rect(&app, r120), c120_before);

        drag(
            &mut app,
            &mut now,
            Point::new(r120.x + r120.w as i32 - 10, r120.y + r120.h as i32 / 2),
            Point::new(r120.x + 34, r120.y + r120.h as i32 / 2),
            4,
        );
        assert!(app.engine().model().chart_cursor < Some(3));

        let r121 = ensure_visible(&mut app, &mut now, 100, 121);
        let mut mode_frames = Vec::new();
        for expected in 1..=4u8 {
            mode_frames.push(crop_rect(&app, r121));
            tap(&mut app, &mut now, 121);
            assert_eq!(app.engine().model().overview_chart_mode, expected % 4);
        }
        assert_ne!(mode_frames[0], mode_frames[1]);
        assert_ne!(mode_frames[1], mode_frames[2]);
        assert_ne!(mode_frames[2], mode_frames[3]);

        // Probe real RichText link vs non-link hit region and deliver raw touch
        let r103 = ensure_visible(&mut app, &mut now, 100, 103);
        let non_link_pt = Point::new(r103.x + 8, r103.y + 8);
        tap_pos(&mut app, &mut now, non_link_pt);
        assert_eq!(app.engine().model().overview_chart_mode, 0);

        // The rendered link is the underlined span in the telemetry label.
        let link_point = app
            .engine()
            .active_commands()
            .as_slice()
            .iter()
            .find_map(|cmd| {
                if let liuli::core::paint::PaintCmd::Line { p0, p1, clip, .. } = *cmd {
                    let point = Point::new((p0.x + p1.x) / 2, p0.y);
                    if p0.y == p1.y
                        && p0.x < p1.x
                        && r103.contains_point(point)
                        && clip.contains_point(point)
                    {
                        return Some(point);
                    }
                }
                None
            })
            .expect("Overview chart link must have a visible underline");
        let tree = app.engine().active_tree();
        let target = liuli::core::focus::hit_test_interactive(tree, link_point)
            .expect("the painted link must receive the tap");
        assert_eq!(tree.nodes[target as usize].key, Key(103));
        let plain = Point::new(non_link_pt.x, link_point.y);
        drag(&mut app, &mut now, plain, link_point, 16);
        assert_eq!(app.engine().model().overview_chart_mode, 0);
        let id = PointerId(1);
        for event in [
            RawInput::PointerDown {
                id,
                pos: link_point,
            },
            RawInput::PointerMove { id, pos: plain },
            RawInput::PointerMove {
                id,
                pos: link_point,
            },
            RawInput::PointerUp {
                id,
                pos: link_point,
            },
            RawInput::PointerDown {
                id,
                pos: link_point,
            },
            RawInput::PointerCancel { id },
            RawInput::PointerUp {
                id,
                pos: link_point,
            },
        ] {
            now += 16;
            app.step(InstantMs(now), Some(event), true).unwrap();
        }
        assert_eq!(app.engine().model().overview_chart_mode, 0);
        // A full host rebuild during a press keeps the telemetry link's input handler.
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerDown {
                id,
                pos: link_point,
            }),
            true,
        )
        .unwrap();
        now += 16;
        app.engine_mut().commit_view(InstantMs(now)).unwrap();
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerUp {
                id,
                pos: link_point,
            }),
            true,
        )
        .unwrap();
        assert_eq!(app.engine().model().overview_chart_mode, 1);
        tap_pos(&mut app, &mut now, non_link_pt);
        assert_eq!(app.engine().model().overview_chart_mode, 1);

        if let Some(scroller) = app.engine().active_tree().node_by_key(Key(100))
            && scroller
                .scroll_limit()
                .is_some_and(|limit| limit > scroller.scroll_y)
        {
            let previous = scroller.scroll_y;
            let dest = Point::new(link_point.x, link_point.y - 42);
            for event in [
                RawInput::PointerDown {
                    id,
                    pos: link_point,
                },
                RawInput::PointerMove { id, pos: dest },
            ] {
                now += 40;
                app.step(InstantMs(now), Some(event), true).unwrap();
            }
            // The viewport must move on the first accepted sample while the finger is still down.
            assert!(
                app.engine()
                    .active_tree()
                    .node_by_key(Key(100))
                    .unwrap()
                    .scroll_y
                    > previous
            );
            now += 40;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerUp { id, pos: dest }),
                true,
            )
            .unwrap();
            assert_eq!(app.engine().model().overview_chart_mode, 1);
        }

        // Scrolling can place the secondary chart elsewhere on the screen; compare its local pixels.
        let chart = ensure_visible(&mut app, &mut now, 100, 121);
        assert_eq!(
            crop_rect(&app, chart),
            mode_frames[1],
            "{size:?}: link selected the second chart"
        );

        // 2. Inputs -> Structured sub-tab (SpinBox, IPv4, DatePicker, TimePicker, WeekdayRepeat, RangeSlider, ColorTemp)
        switch_tab(&mut app, &mut now, 15);
        tap(&mut app, &mut now, 703);
        now += 220;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(app.engine().model().input_sub, InputSub::Structured);

        let r772 = ensure_visible(&mut app, &mut now, 770, 772);
        let spin_before = app.engine().model().spin_box.value;
        tap_pos(
            &mut app,
            &mut now,
            Point::new(r772.x + r772.w as i32 - 8, r772.y + r772.h as i32 / 2),
        );
        assert_eq!(app.engine().model().spin_box.value, spin_before + 1);
        assert_eq!(app.engine().model().spin_box.cursor_digit, Some(0));

        tap(&mut app, &mut now, 772);
        assert_eq!(app.engine().model().spin_box.cursor_digit, Some(3));

        let r773 = ensure_visible(&mut app, &mut now, 770, 773);
        let oct_pt = Point::new(r773.x + (r773.w as i32 * 3) / 8, r773.y + 6);
        tap_pos(&mut app, &mut now, oct_pt);
        assert_eq!(app.engine().model().ipv4_input.active_octet, 1);
        tap_pos(&mut app, &mut now, oct_pt);
        assert_eq!(app.engine().model().ipv4_input.octets[1], 169);

        let r775 = ensure_visible(&mut app, &mut now, 770, 775);
        let date_m_pt = Point::new(r775.x + r775.w as i32 / 2, r775.y + r775.h as i32 * 4 / 5);
        tap_pos(&mut app, &mut now, date_m_pt);
        assert_eq!(app.engine().model().date_picker.active_field, 1);
        assert_eq!(app.engine().model().date_picker.date.month, 12);

        let r776 = ensure_visible(&mut app, &mut now, 770, 776);
        let time_h_pt = Point::new(r776.x + r776.w as i32 / 6, r776.y + r776.h as i32 * 4 / 5);
        tap_pos(&mut app, &mut now, time_h_pt);
        assert_eq!(app.engine().model().time_picker.time.hour, 15);

        let r777 = ensure_visible(&mut app, &mut now, 770, 777);
        assert!(!app.engine().model().weekday_repeat.mask.has(6));
        tap_pos(
            &mut app,
            &mut now,
            Point::new(r777.x + r777.w as i32 - 8, r777.y + r777.h as i32 / 2),
        );
        assert!(app.engine().model().weekday_repeat.mask.has(6));

        let r779 = ensure_visible(&mut app, &mut now, 770, 779);
        let low_before = app.engine().model().range_slider.low;
        drag(
            &mut app,
            &mut now,
            Point::new(r779.x + 14, r779.y + r779.h as i32 / 2),
            Point::new(r779.x + r779.w as i32 * 2 / 5, r779.y + r779.h as i32 / 2),
            4,
        );
        assert!(app.engine().model().range_slider.low > low_before);
        assert!(app.engine().model().range_slider.low <= app.engine().model().range_slider.high);

        // Switch from touch to keyboard editing, then move the lower thumb onto
        // the upper one. Its solid focus border must remain visible there.
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Activate), true)
            .unwrap();
        assert_eq!(app.engine().focus().focused_key(), Some(Key(779)));
        let range = app.engine().model().range_slider;
        let thumb_center = |value: i16| {
            let offset = i32::from(value - range.min) * (r779.w as i32 - 16)
                / i32::from(range.max - range.min);
            Point::new(r779.x + 8 + offset, r779.y + r779.h as i32 / 2)
        };
        let low = thumb_center(range.low);
        let high = thumb_center(range.high);
        let radius = (r779.h / 2).saturating_sub(2).clamp(4, 8) as i32;
        let top_edge = |p: Point| Rect::new(p.x - 1, p.y - radius + 1, 3, 1);
        let focused_edge = crop_rect(&app, top_edge(low));
        assert_ne!(focused_edge, crop_rect(&app, top_edge(high)));
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Adjust(100)), true)
            .unwrap();
        let range = app.engine().model().range_slider;
        assert_eq!((range.low, range.active_thumb), (range.high, 0));
        assert_eq!(crop_rect(&app, top_edge(high)), focused_edge);

        // Switch thumbs by touch while editing, then step down the same grid with the rotary.
        tap_pos(&mut app, &mut now, thumb_center(100));
        assert_eq!(app.engine().model().range_slider.high, 100);
        assert!(app.engine().focus().editing);
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Adjust(-1)), true)
            .unwrap();
        assert_eq!(app.engine().model().range_slider.high, 98);

        let r780 = ensure_visible(&mut app, &mut now, 770, 780);
        tap_pos(
            &mut app,
            &mut now,
            Point::new(r780.x + r780.w as i32 - 12, r780.y + r780.h as i32 / 2),
        );
        assert!(app.engine().model().kelvin > 4200);

        // 3. Views -> TableFlex HMI & QR stage
        switch_tab(&mut app, &mut now, 14);
        tap(&mut app, &mut now, 404);
        now += 220;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(app.engine().model().view_sub, ViewSub::TableFlex);

        let _ = ensure_visible(&mut app, &mut now, 559, 590);
        tap(&mut app, &mut now, 590);
        assert!(app.engine().model().hmi_stage);
        let qr_r = ensure_visible(&mut app, &mut now, 559, 579);
        let qr_before = crop_rect(&app, qr_r);
        assert!(
            qr_before.iter().any(|&px| px != qr_before[0]),
            "QR matrix must render dark modules inside quiet zone"
        );

        let _ = ensure_visible(&mut app, &mut now, 559, 595);
        tap(&mut app, &mut now, 595);
        assert_eq!(app.engine().model().wizard_step, 2);
        let qr_r_after = ensure_visible(&mut app, &mut now, 559, 579);
        assert_ne!(crop_rect(&app, qr_r_after), qr_before);

        let tree_was = app.engine().model().tree_expanded;
        let _ = ensure_visible(&mut app, &mut now, 559, 578);
        tap(&mut app, &mut now, 578);
        assert_ne!(app.engine().model().tree_expanded, tree_was);

        let _ = ensure_visible(&mut app, &mut now, 559, 599);
        tap(&mut app, &mut now, 599);
        assert!(!app.engine().model().hmi_stage);

        // 4. Themes -> DisplayProfile switching (Grayscale / Mono1BitDark / Mono1BitLight)
        switch_tab(&mut app, &mut now, 12);
        let _ = ensure_visible(&mut app, &mut now, 200, 283);
        tap(&mut app, &mut now, 283);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::Grayscale
        );

        let _ = ensure_visible(&mut app, &mut now, 200, 284);
        tap(&mut app, &mut now, 284);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::Mono1BitDark
        );
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&px| is_neutral_gray_rgb565(px)),
            "Mono1BitDark on Themes must contain zero chromatic pixels at {size:?}"
        );

        // Cross-check Mono1BitDark across Overview, Inputs/Structured, and Views HMI+QR
        switch_tab(&mut app, &mut now, 11);
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&px| is_neutral_gray_rgb565(px)),
            "Mono1BitDark on Overview must contain zero chromatic pixels at {size:?}"
        );
        switch_tab(&mut app, &mut now, 15);
        tap(&mut app, &mut now, 703);
        now += 220;
        app.step(InstantMs(now), None, true).unwrap();
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&px| is_neutral_gray_rgb565(px)),
            "Mono1BitDark on Inputs/Structured must contain zero chromatic pixels at {size:?}"
        );
        switch_tab(&mut app, &mut now, 14);
        tap(&mut app, &mut now, 404);
        now += 220;
        app.step(InstantMs(now), None, true).unwrap();
        let _ = ensure_visible(&mut app, &mut now, 559, 590);
        tap(&mut app, &mut now, 590);
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&px| is_neutral_gray_rgb565(px)),
            "Mono1BitDark on HMI/QR must contain zero chromatic pixels at {size:?}"
        );

        switch_tab(&mut app, &mut now, 12);
        let _ = ensure_visible(&mut app, &mut now, 200, 285);
        tap(&mut app, &mut now, 285);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::Mono1BitLight
        );
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&px| is_neutral_gray_rgb565(px)),
            "Mono1BitLight on Themes must contain zero chromatic pixels at {size:?}"
        );
        assert_eq!(app.screen().pixel(1, 1), 0xFFFF);

        let _ = ensure_visible(&mut app, &mut now, 200, 282);
        tap(&mut app, &mut now, 282);
        now += 400;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::FullColor
        );
    }
}

#[test]
fn mono_1bit_profiles_u545_animations_compact_layout_and_menu_slide_replay() {
    for size in [Size::new(240, 536), Size::new(800, 480)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let full_tab_h = app.engine().model().tab_height();
        let full_pad = app.engine().model().pad();
        let mut now = 16u64;

        // 1. Switch to Themes and enable Mono1BitDark (Key 284).
        switch_tab(&mut app, &mut now, 12);
        let _ = ensure_visible(&mut app, &mut now, 200, 284);
        tap(&mut app, &mut now, 284);
        now += 300;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::Mono1BitDark
        );
        assert!(app.engine().model().tab_height() <= full_tab_h);
        assert!(app.engine().model().pad() <= full_pad);
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&p| is_neutral_gray_rgb565(p)),
            "Mono1BitDark Themes initial screen must have zero chroma at {size:?}"
        );

        // 2. Press & release Mono stage button (Key 262): XOR squeeze animates, then settles.
        let _ = ensure_visible(&mut app, &mut now, 200, 262);
        let btn_pt = center(&app, 262);
        let before_btn = app.screen().words().to_vec();
        let hits_before = app.engine().model().theme_stage_hits;
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: btn_pt,
            }),
            true,
        )
        .unwrap();
        now += 56;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(before_btn, app.screen().words());
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&p| is_neutral_gray_rgb565(p))
        );
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: btn_pt,
            }),
            true,
        )
        .unwrap();
        assert_eq!(app.engine().model().theme_stage_hits, hits_before + 1);
        now += 280;
        app.step(InstantMs(now), None, true).unwrap();

        // 3. Switch to Controls tab while capturing intermediate IndicatorShape::Invert slide frames.
        let ctl_tab_pt = center(&app, 13);
        tap_pos(&mut app, &mut now, ctl_tab_pt);
        assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
        now += 48;
        app.step(InstantMs(now), None, true).unwrap();
        let mid_tab = app.screen().words().to_vec();
        assert!(mid_tab.iter().all(|&p| is_neutral_gray_rgb565(p)));
        now += 240;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(mid_tab, app.screen().words());
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&p| is_neutral_gray_rgb565(p))
        );
        assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);

        // Toggle Key(330) on Controls -> U545 dual-edge stretch frames + OnEvent settle.
        let _ = ensure_visible(&mut app, &mut now, 299, 330);
        let tog_was = app.engine().model().high_contrast;
        tap(&mut app, &mut now, 330);
        assert_ne!(app.engine().model().high_contrast, tog_was);
        now += 56;
        app.step(InstantMs(now), None, true).unwrap();
        let mid_tog = app.screen().words().to_vec();
        assert!(mid_tog.iter().all(|&p| is_neutral_gray_rgb565(p)));
        now += 260;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(mid_tog, app.screen().words());
        assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);

        // 4. Views -> Menu: verify directional SlideLeft push & SlideRight Back transition + OnEvent settle.
        switch_tab(&mut app, &mut now, 14);
        tap(&mut app, &mut now, 402);
        now += 240;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(app.engine().model().view_sub, ViewSub::Menu);
        assert_eq!(app.engine().model().menu.depth(), 0);
        tap(&mut app, &mut now, 10016);
        assert_eq!(app.engine().model().menu.depth(), 1);
        now += 64;
        app.step(InstantMs(now), None, true).unwrap();
        let mid_push = app.screen().words().to_vec();
        assert!(mid_push.iter().all(|&p| is_neutral_gray_rgb565(p)));
        now += 240;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(mid_push, app.screen().words());

        now += 16;
        app.step(InstantMs(now), Some(RawInput::Back), true)
            .unwrap();
        assert_eq!(app.engine().model().menu.depth(), 0);
        now += 64;
        app.step(InstantMs(now), None, true).unwrap();
        let mid_pop = app.screen().words().to_vec();
        assert!(mid_pop.iter().all(|&p| is_neutral_gray_rgb565(p)));
        now += 240;
        app.step(InstantMs(now), None, true).unwrap();
        assert_ne!(mid_pop, app.screen().words());
        assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);

        // Moving focus via Nav after submenu pop and rebuilding via an unrelated state change preserves focus.
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Next)), true)
            .unwrap();
        assert_eq!(app.engine().focus().focused_key(), Some(Key(10024)));
        now += 16;
        app.recover(InstantMs(now), |m| m.dark = !m.dark).unwrap();
        assert_eq!(app.engine().focus().focused_key(), Some(Key(10024)));
        assert_eq!(app.engine().model().menu.selected(), Some(2));
        now += 16;
        app.recover(InstantMs(now), |m| m.dark = !m.dark).unwrap();

        // 5. Switch to Mono1BitLight (Key 285): verify crisp 0xFFFF background and stage toggle/press.
        switch_tab(&mut app, &mut now, 12);
        let _ = ensure_visible(&mut app, &mut now, 200, 285);
        tap(&mut app, &mut now, 285);
        now += 300;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(
            app.engine().model().display_profile,
            DisplayProfile::Mono1BitLight
        );
        assert_eq!(app.screen().pixel(1, 1), 0xFFFF);
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&p| is_neutral_gray_rgb565(p))
        );
        let _ = ensure_visible(&mut app, &mut now, 200, 263);
        let st_before = app.engine().model().theme_stage_checked;
        tap(&mut app, &mut now, 263);
        assert_ne!(app.engine().model().theme_stage_checked, st_before);
        now += 280;
        app.step(InstantMs(now), None, true).unwrap();
        assert!(
            app.screen()
                .words()
                .iter()
                .all(|&p| is_neutral_gray_rgb565(p))
        );
        assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);
    }
}

#[test]
fn showcase_roller_and_datetime_gesture_drag_replay_switches_and_animates() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let crop_rect = |app: &AppSession<'_, '_, ShowcaseApp>, r: Rect| -> Vec<u16> {
        let mut out = Vec::new();
        let scr = app.screen();
        for y in r.y.max(0)..(r.y + r.h as i32).min(size.height as i32) {
            for x in r.x.max(0)..(r.x + r.w as i32).min(size.width as i32) {
                out.push(scr.pixel(x as u32, y as u32));
            }
        }
        out
    };
    let mut now = 16u64;

    // 1. Navigate to Inputs -> Pickers and drag Key(760) roller vertically via RawInput
    switch_tab(&mut app, &mut now, 15);
    tap(&mut app, &mut now, 702);
    now += 240;
    app.step(InstantMs(now), None, true).unwrap();

    let r_box = rect(&app, 760);
    let r_before = crop_rect(&app, r_box);
    let sel0 = app.engine().model().roller.selected;
    let c = Point::new(r_box.x + r_box.w as i32 / 2, r_box.y + r_box.h as i32 / 2);

    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: c,
        }),
        true,
    )
    .unwrap();
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerMove {
            id: PointerId(1),
            pos: Point::new(c.x, c.y - 12),
        }),
        true,
    )
    .unwrap();
    let r_dragging = crop_rect(&app, r_box);
    assert_ne!(
        r_dragging, r_before,
        "roller must visibly track vertical drag mid-gesture"
    );

    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerMove {
            id: PointerId(1),
            pos: Point::new(c.x, c.y - 34),
        }),
        true,
    )
    .unwrap();
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: Point::new(c.x, c.y - 36),
        }),
        true,
    )
    .unwrap();
    assert_ne!(
        app.engine().model().roller.selected,
        sel0,
        "vertical gesture drag on ShowcaseApp roller must switch selection"
    );
    let r_release = crop_rect(&app, r_box);
    for _ in 0..12 {
        now += 24;
        app.step(InstantMs(now), None, true).unwrap();
    }
    let r_settled = crop_rect(&app, r_box);
    assert_ne!(
        r_release, r_settled,
        "roller must smoothly animate settle after finger release"
    );

    // 2. Navigate to Inputs -> Structured and drag DatePicker (775) & TimePicker (776) columns
    tap(&mut app, &mut now, 703);
    now += 240;
    app.step(InstantMs(now), None, true).unwrap();

    let d_box = rect(&app, 775);
    let d_before = app.engine().model().date_picker.date;
    let d_col1 = Point::new(
        d_box.x + (d_box.w * 55 / 100) as i32,
        d_box.y + d_box.h as i32 / 2,
    );
    drag(
        &mut app,
        &mut now,
        d_col1,
        Point::new(d_col1.x, d_col1.y - 34),
        48,
    );
    for _ in 0..10 {
        now += 24;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_ne!(
        app.engine().model().date_picker.date.month,
        d_before.month,
        "vertical drag on DatePicker month column must switch month"
    );

    let t_box = rect(&app, 776);
    let t_before = app.engine().model().time_picker.time;
    let t_col1 = Point::new(t_box.x + t_box.w as i32 / 2, t_box.y + t_box.h as i32 / 2);
    drag(
        &mut app,
        &mut now,
        t_col1,
        Point::new(t_col1.x, t_col1.y - 34),
        48,
    );
    for _ in 0..10 {
        now += 24;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_ne!(
        app.engine().model().time_picker.time.minute,
        t_before.minute,
        "vertical drag on TimePicker minute column must switch minute"
    );
}

#[test]
fn bottom_sheet_and_nav_drawer_support_anytime_interruption_full_panel_drag_and_edge_pull() {
    let size = Size::new(480, 360);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 16u64;

    // 1. Left-edge bezel drag opens NavDrawer smoothly from ModalKind::None
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: Point::new(3, 180),
        }),
        true,
    )
    .unwrap();
    for x in [20, 90, 175] {
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(x, 180),
            }),
            true,
        )
        .unwrap();
    }
    assert_eq!(app.engine().model().rendered_modal(), ModalKind::NavDrawer);
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: Point::new(175, 180),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().active_modal(), ModalKind::NavDrawer);
    for _ in 0..20 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
    }

    // Drag drawer panel (Key 951) leftward past midpoint to close, then catch mid-close and pull back open!
    let drw_c = center(&app, 951);
    drag(
        &mut app,
        &mut now,
        Point::new(drw_c.x + 60, drw_c.y),
        Point::new((drw_c.x - 95).max(8), drw_c.y),
        120,
    );
    assert_eq!(app.engine().model().active_modal(), ModalKind::None);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(app.engine().model().rendered_modal(), ModalKind::NavDrawer);
    let closing_drw = app
        .engine()
        .active_tree()
        .node_by_key(Key(951))
        .unwrap()
        .visible_rect;
    assert!(
        closing_drw.w > 20,
        "closing NavDrawer must still be visibly on screen 32ms after close"
    );
    let catch_drw = Point::new(
        closing_drw.x + closing_drw.w as i32 / 2,
        closing_drw.y + closing_drw.h as i32 / 2,
    );
    drag(
        &mut app,
        &mut now,
        catch_drw,
        Point::new(catch_drw.x + 150, catch_drw.y),
        16,
    );
    assert_eq!(
        app.engine().model().active_modal(),
        ModalKind::NavDrawer,
        "catching closing NavDrawer and pulling right must reopen it"
    );
    // Close NavDrawer via close button (958) and let settle
    tap(&mut app, &mut now, 958);
    for _ in 0..55 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_eq!(app.engine().model().rendered_modal(), ModalKind::None);

    // 2. Open BottomSheet via Themes -> Key(280)
    switch_tab(&mut app, &mut now, 12);
    let _ = ensure_visible(&mut app, &mut now, 200, 280);
    tap(&mut app, &mut now, 280);
    assert_eq!(app.engine().model().active_modal(), ModalKind::BottomSheet);

    // Advance 32ms mid-open and grab the moving handle/panel -> freezes immediately on PointerDown!
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    let mid_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(941))
        .unwrap()
        .visible_rect;
    let grab_pt = Point::new(
        mid_rect.x + mid_rect.w as i32 / 2,
        mid_rect.y + (mid_rect.h as i32 / 2).max(2),
    );
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: grab_pt,
        }),
        true,
    )
    .unwrap();
    let frozen_h = app.engine().model().bottom_sheet.current_height();
    let frozen_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(941))
        .unwrap()
        .visible_rect;
    for _ in 0..4 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
    }
    assert_eq!(
        app.engine().model().bottom_sheet.current_height(),
        frozen_h,
        "touching moving BottomSheet must freeze spring height immediately"
    );
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(941))
            .unwrap()
            .visible_rect,
        frozen_rect,
        "frozen BottomSheet visible_rect must stay completely stationary while finger holds"
    );
    // Drag upward from that mid-flight grab to expand to detent 2 (Full)!
    for dy in [-30, -80, -130] {
        now += 16;
        app.step(
            InstantMs(now),
            Some(RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(grab_pt.x, (grab_pt.y + dy).max(8)),
            }),
            true,
        )
        .unwrap();
    }
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: Point::new(grab_pt.x, (grab_pt.y - 130).max(8)),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().bottom_sheet.spring.active_detent(), 2);
    for _ in 0..25 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
    }

    // Drag downward starting directly on child detent button (Key 948) -> sheet collapses to detent 1 without triggering button!
    let btn948 = center(&app, 948);
    drag(
        &mut app,
        &mut now,
        btn948,
        Point::new(btn948.x, (btn948.y + 76).min(size.height as i32 - 6)),
        120,
    );
    assert_eq!(
        app.engine().model().bottom_sheet.spring.active_detent(),
        1,
        "dragging down from inner sheet button must drag sheet to mid detent"
    );
    for _ in 0..25 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
    }

    // Tap Close button (Key 946), then catch the closing sheet mid-flight and pull it back open!
    tap(&mut app, &mut now, 946);
    assert_eq!(app.engine().model().active_modal(), ModalKind::None);
    now += 32;
    app.step(InstantMs(now), None, true).unwrap();
    assert_eq!(
        app.engine().model().rendered_modal(),
        ModalKind::BottomSheet
    );
    let closing_sheet = app
        .engine()
        .active_tree()
        .node_by_key(Key(941))
        .unwrap()
        .visible_rect;
    assert!(
        closing_sheet.h > 20,
        "sheet must still be visibly on screen 32ms after close"
    );
    let catch_pt = Point::new(
        closing_sheet.x + closing_sheet.w as i32 / 2,
        closing_sheet.y + (closing_sheet.h as i32 / 2).max(2),
    );
    drag(
        &mut app,
        &mut now,
        catch_pt,
        Point::new(catch_pt.x, (catch_pt.y - 120).max(20)),
        16,
    );
    assert_eq!(
        app.engine().model().active_modal(),
        ModalKind::BottomSheet,
        "catching closing ShowcaseApp BottomSheet and dragging up must restore active modal"
    );
}

#[test]
fn demo_hover_and_ripple_silhouettes_match_rounded_pill_cut_and_fluent_buttons() {
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut now = 10u64;

        // Open Themes tab (`Key(12)`) where MD1, MD2 Cut, MD3 Morph Pill & Toggle Morph, and Fluent live.
        switch_tab(&mut app, &mut now, 12);

        // Verify MD3 ("Morph Pill" Key 262, radius 18; "Toggle Morph" Key 263, radius 12 -> 20)
        // and MD2 ("Cut Button" Key 262) and Fluent (Key 206) via raw PointerHover & PointerDown.
        for (selector_key, expected_theme) in [
            (204u32, DemoTheme::Md3),
            (203u32, DemoTheme::Md2),
            (206u32, DemoTheme::Fluent),
        ] {
            let _ = ensure_visible(&mut app, &mut now, 200, selector_key);
            tap(&mut app, &mut now, selector_key);
            now += 260;
            app.step(InstantMs(now), None, true).unwrap();
            assert_eq!(app.engine().model().theme_style, expected_theme);

            let btn_rect = ensure_visible(&mut app, &mut now, 200, 262);
            // Move pointer away first so we capture exact unhovered corner pixels on the stage card.
            now += 20;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerHover {
                    id: PointerId(7),
                    pos: Point::new(2, 2),
                }),
                true,
            )
            .unwrap();
            let corners = [
                (btn_rect.x, btn_rect.y),
                (btn_rect.right64() as i32 - 1, btn_rect.y),
                (btn_rect.x, btn_rect.bottom64() as i32 - 1),
                (
                    btn_rect.right64() as i32 - 1,
                    btn_rect.bottom64() as i32 - 1,
                ),
            ];
            let base_corners = corners.map(|(x, y)| app.screen().pixel(x as u32, y as u32));
            let mid = Point::new(
                btn_rect.x + btn_rect.w as i32 / 2,
                btn_rect.y + btn_rect.h as i32 / 2,
            );
            let sample = Point::new(btn_rect.x + 10, mid.y);
            let base_sample = app.screen().pixel(sample.x as u32, sample.y as u32);

            // Raw hover directly over Key(262)
            now += 20;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerHover {
                    id: PointerId(7),
                    pos: mid,
                }),
                true,
            )
            .unwrap();
            let hover_corners = corners.map(|(x, y)| app.screen().pixel(x as u32, y as u32));
            assert_eq!(
                hover_corners, base_corners,
                "{size:?} {expected_theme:?}: PointerHover leaked outside button corners of Key(262)"
            );
            if expected_theme == DemoTheme::Md3 || expected_theme == DemoTheme::Md2 {
                assert_ne!(
                    app.screen().pixel(sample.x as u32, sample.y as u32),
                    base_sample,
                    "{size:?} {expected_theme:?}: interior of Key(262) must show hover highlight"
                );
            }

            // Raw press + ripple expansion on Key(262)
            now += 20;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerDown {
                    id: PointerId(7),
                    pos: mid,
                }),
                true,
            )
            .unwrap();
            now += 150;
            app.step(InstantMs(now), None, true).unwrap();
            let press_corners = corners.map(|(x, y)| app.screen().pixel(x as u32, y as u32));
            if expected_theme == DemoTheme::Md2 {
                // MD2 Cut Button has a downward drop shadow (`y: 2`) that lifts on press_depth;
                // its top two chamfer corners sit above the shadow and must remain unblemished.
                assert_eq!(
                    &press_corners[..2],
                    &base_corners[..2],
                    "{size:?} Md2: PointerDown ripple leaked outside top chamfer corners of Key(262)"
                );
            } else {
                assert_eq!(
                    press_corners, base_corners,
                    "{size:?} {expected_theme:?}: PointerDown ripple leaked outside button corners of Key(262)"
                );
            }
            now += 20;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerUp {
                    id: PointerId(7),
                    pos: mid,
                }),
                true,
            )
            .unwrap();
            now += 300;
            app.step(InstantMs(now), None, true).unwrap();
        }
    }
}

#[test]
fn demo_swipe_left_delete_exits_full_viewport_and_collapses_smoothly_across_resolutions() {
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut now = 16u64;

        // 1. Navigate to Views (`Key(14)`) -> CoordScroll (`Key(403)`) and let page entrance settle.
        switch_tab(&mut app, &mut now, 14);
        tap(&mut app, &mut now, 403);
        now += 320;
        app.step(InstantMs(now), None, true).unwrap();
        assert_eq!(app.engine().model().view_sub, ViewSub::CoordScroll);

        let list_clip = app
            .engine()
            .active_tree()
            .node_by_key(Key(530))
            .unwrap()
            .clip_rect;
        let card_a = rect(&app, 531);
        let card_b0 = rect(&app, 534);
        assert!(
            card_a.w > size.width / 2,
            "{size:?}: card 531 should span full list width, got {card_a:?}"
        );

        // Capture background color in the gap between card A and card B so we can verify
        // zero card pixels remain inside the viewport right before card A unmounts.
        let gap_y = (card_a.bottom64() as i32 + card_b0.y) / 2;
        let list_bg_px = app
            .screen()
            .pixel((card_a.x + card_a.w as i32 / 2) as u32, gap_y as u32);

        // Raw left-swipe across 40% of card A (`Key(531)`).
        let start = Point::new(
            card_a.x + (card_a.w * 3 / 4) as i32,
            card_a.y + card_a.h as i32 / 2,
        );
        let end = Point::new(start.x - (card_a.w * 2 / 5).max(72) as i32, start.y);
        drag(&mut app, &mut now, start, end, 12);
        assert!(
            app.engine().model().scroll_anim.swipes[0].dismissed,
            "{size:?}: left swipe across 40% of card A must trigger dismissal"
        );

        let mut saw_full_exit = false;
        let mut prev_b_y = rect(&app, 534).y;
        let mut unmount_jump = None;
        let probe_y = (card_a.y + card_a.h as i32 / 2) as u32;

        for _ in 0..60 {
            now += 16;
            app.step(InstantMs(now), None, true).unwrap();
            let b_y = rect(&app, 534).y;
            let step_dy = (prev_b_y - b_y).abs();
            if let Some(node_a) = app.engine().active_tree().node_by_key(Key(531)) {
                if node_a.layout_rect.right64() <= i64::from(list_clip.x) {
                    if !saw_full_exit {
                        // At the exact frame card A clears the left clip boundary, no card A pixels
                        // may remain anywhere across the middle of card A's original row!
                        let mid_x = (card_a.x + card_a.w as i32 / 2) as u32;
                        if b_y > probe_y as i32 + 2 {
                            assert_eq!(
                                app.screen().pixel(mid_x, probe_y),
                                list_bg_px,
                                "{size:?}: card A still left visible pixels mid-screen after clearing left edge"
                            );
                        }
                    }
                    saw_full_exit = true;
                }
            } else {
                unmount_jump = Some(step_dy);
                break;
            }
            prev_b_y = b_y;
        }

        assert!(
            saw_full_exit,
            "{size:?}:左滑删除记录 A must slide completely out past list_clip.x ({}) instead of vanishing mid-screen",
            list_clip.x
        );
        assert!(
            app.engine().active_tree().node_by_key(Key(531)).is_none(),
            "{size:?}: card A must unmount after completing exit + collapse"
        );
        assert_eq!(
            rect(&app, 534).y,
            card_a.y,
            "{size:?}: card B must settle into card A's exact original Y position"
        );
        assert!(
            unmount_jump.unwrap_or(0) <= 2,
            "{size:?}: card B must not snap abruptly on unmount (got {:?}px)",
            unmount_jump
        );

        // 2. On 240x536 portrait, verify NavigationDrawer left-edge drag tracks finger 1:1.
        if size.width == 240 {
            now += 32;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerDown {
                    id: PointerId(9),
                    pos: Point::new(2, 220),
                }),
                true,
            )
            .unwrap();
            now += 20;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerMove {
                    id: PointerId(9),
                    pos: Point::new(92, 220),
                }),
                true,
            )
            .unwrap();
            let panel = rect(&app, 951);
            assert!(
                (panel.right64() as i32 - 90).abs() <= 4,
                "240x536 NavigationDrawer right edge ({}) must track +90px finger drag 1:1",
                panel.right64()
            );
            now += 16;
            app.step(
                InstantMs(now),
                Some(RawInput::PointerCancel { id: PointerId(9) }),
                true,
            )
            .unwrap();
        }

        // 3. On 800x480 landscape, verify shaped HarfBuzz TextField (`Key(745)`) resizes to full container width,
        //    receives tap caret placement via Free pointer_capture, and receives soft_keyboard / Clear input.
        #[cfg(feature = "enhanced")]
        if size.width == 800 {
            switch_tab(&mut app, &mut now, 15);
            tap(&mut app, &mut now, 701);
            let field_r = rect(&app, 745);
            let shaped_style = app
                .engine()
                .model()
                .shaped
                .as_ref()
                .expect("shaped TextField initialized")
                .style();
            assert_eq!(
                u32::from(shaped_style.width),
                field_r.w,
                "800x480 shaped TextField bitmap width must match laid-out Key(745) width"
            );
            assert!(
                app.engine()
                    .active_tree()
                    .node_by_key(Key(745))
                    .unwrap()
                    .props
                    .pointer_capture()
                    == PointerCaptureMode::Free
            );
            // Tap left edge of Key(745) -> focuses BiDi field and moves caret toward start.
            tap_pos(
                &mut app,
                &mut now,
                Point::new(field_r.x + 2, field_r.y + (field_r.h as i32) / 2),
            );
            assert!(app.engine().model().bidi_focused);
            let rev_before = app.engine().model().shaped.as_ref().unwrap().revision();
            // Switch keyboard to EnLower if Chinese and tap key "a" on Key(741).
            tap(&mut app, &mut now, 742);
            let kb_r = rect(&app, 741);
            let a_kr = app
                .engine()
                .model()
                .ime_ctrl
                .ime
                .key_rect(&liuli_widgets::DEFAULT_PINYIN_DICT, kb_r.size(), "a")
                .expect("En key 'a'");
            tap_pos(
                &mut app,
                &mut now,
                Point::new(
                    kb_r.x + a_kr.x + (a_kr.w as i32) / 2,
                    kb_r.y + a_kr.y + (a_kr.h as i32) / 2,
                ),
            );
            assert_ne!(
                app.engine().model().shaped.as_ref().unwrap().revision(),
                rev_before,
                "soft_keyboard tap after focusing Key(745) must edit shaped BiDi TextField"
            );
            assert!(
                app.engine()
                    .model()
                    .shaped
                    .as_ref()
                    .unwrap()
                    .editor()
                    .text()
                    .contains('a')
            );
            // Tapping Clear (Key(743)) clears the focused Key(745) field.
            tap(&mut app, &mut now, 743);
            assert!(
                app.engine()
                    .model()
                    .shaped
                    .as_ref()
                    .unwrap()
                    .editor()
                    .text()
                    .is_empty()
            );
        }
    }
}

#[cfg(feature = "enhanced")]
#[test]
fn shaped_keyboard_field_paints_the_caret_at_the_tapped_bidi_boundary() {
    use liuli::enhanced::{ShapingFont, shape_paragraph};
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    switch_tab(&mut app, &mut now, 15);
    let field = app.engine().model().shaped.as_ref().unwrap();
    let text = field.editor().text();
    let rtl_start = text.find('س').unwrap();
    let fonts = [
        &include_bytes!("../assets/example.ttf")[..],
        &include_bytes!("../assets/Arabic.ttf")[..],
        &include_bytes!("../assets/Devanagari.ttf")[..],
    ]
    .map(|bytes| ShapingFont::from_bytes(bytes, 0).unwrap());
    let mut pen = 0;
    let mut rtl_edge = None;
    shape_paragraph(text, &fonts, i32::from(field.style().px), |_, g| {
        pen += g.advance;
        if g.cluster == rtl_start {
            rtl_edge = Some(pen);
        }
    });
    let r = rect(&app, 745);
    let x = r.x + rtl_edge.unwrap();
    tap_pos(&mut app, &mut now, Point::new(x, r.y + r.h as i32 / 2));
    let fg = liuli::core::geometry::rgb565_to_u16(app.engine().model().theme().text);
    assert_eq!(
        app.engine()
            .model()
            .shaped
            .as_ref()
            .unwrap()
            .editor()
            .cursor(),
        rtl_start
    );
    for y in r.y + 2..r.bottom64() as i32 - 2 {
        assert_eq!(
            app.screen().pixel(x as u32, y as u32),
            fg,
            "caret at {x},{y}"
        );
    }
    now += 16;
    app.text(InstantMs(now), TextInput::Left, true).unwrap();
    now += 16;
    app.text(InstantMs(now), TextInput::Compose("َ"), true)
        .unwrap();
    let style = app.engine().model().shaped.as_ref().unwrap().style();
    let underline_y = r.y as u32 + (u32::from(style.height) + u32::from(style.px)) / 2;
    let underline = |app: &AppSession<'_, '_, ShowcaseApp>| {
        (r.x as u32..r.right64() as u32)
            .map(|px| app.screen().pixel(px, underline_y))
            .collect::<Vec<_>>()
    };
    let preedit = underline(&app);
    now += 16;
    app.text(InstantMs(now), TextInput::Commit("َ"), true)
        .unwrap();
    assert!(
        preedit
            .iter()
            .zip(underline(&app))
            .filter(|(before, after)| **before == fg && *after != fg)
            .count()
            > 2
    );
    let sample_y = (r.y + 2) as u32;
    let caret = (r.x as u32..r.right64() as u32)
        .find(|&px| app.screen().pixel(px, sample_y) == fg)
        .expect("committed text retains a visible caret");
    tap(&mut app, &mut now, 740);
    assert_ne!(app.engine().focus().focused_key(), Some(Key(745)));
    assert_ne!(app.screen().pixel(caret, sample_y), fg);
}

#[cfg(feature = "enhanced")]
#[test]
fn shaped_field_visual_arrows_move_in_screen_order_across_embedded_numbers() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    switch_tab(&mut app, &mut now, 15);
    let r = rect(&app, 745);
    let fg = liuli::core::geometry::rgb565_to_u16(app.engine().model().theme().text);
    tap_pos(
        &mut app,
        &mut now,
        Point::new(r.x + r.w as i32 - 2, r.y + r.h as i32 / 2),
    );
    for _ in 0..app
        .engine()
        .model()
        .shaped
        .as_ref()
        .unwrap()
        .editor()
        .text()
        .len()
    {
        now += 16;
        app.text(InstantMs(now), TextInput::Backspace, true)
            .unwrap();
    }
    assert_eq!(
        app.engine()
            .model()
            .shaped
            .as_ref()
            .unwrap()
            .editor()
            .text(),
        ""
    );
    let input = "A سلام 12 B\u{2067}س12\u{2069}C";
    now += 16;
    app.text(InstantMs(now), TextInput::Commit(input), true)
        .unwrap();
    tap_pos(&mut app, &mut now, Point::new(r.x, r.y + r.h as i32 / 2));
    let caret = |s: &AppSession<'_, '_, ShowcaseApp>| {
        (r.x as u32..r.right64() as u32)
            .find(|&x| s.screen().pixel(x, (r.y + 2) as u32) == fg)
            .expect("visible caret column")
    };
    let left = caret(&app);
    let mut previous = left;
    for _ in 0..input.len() {
        now += 16;
        app.text(InstantMs(now), TextInput::Right, true).unwrap();
        let x = caret(&app);
        assert!(
            x >= previous,
            "Right moved the caret backwards from {previous} to {x}"
        );
        previous = x;
    }
    assert!(previous > left + 20);
    for _ in 0..input.len() {
        now += 16;
        app.text(InstantMs(now), TextInput::Left, true).unwrap();
        let x = caret(&app);
        assert!(
            x <= previous,
            "Left moved the caret forwards from {previous} to {x}"
        );
        previous = x;
    }
    assert_eq!(previous, left);

    // This one editable grapheme is drawn by two glyphs with distinct cluster offsets.
    let conjunct = "क्क";
    let font =
        liuli::enhanced::ShapingFont::from_bytes(include_bytes!("../assets/Devanagari.ttf"), 0)
            .unwrap();
    let px = app.engine().model().shaped.as_ref().unwrap().style().px;
    let mut advance = 0;
    liuli::enhanced::shape_paragraph(conjunct, &[font], i32::from(px), |_, g| {
        advance += g.advance
    });
    now += 16;
    app.text(InstantMs(now), TextInput::Commit(conjunct), true)
        .unwrap();
    assert_eq!(caret(&app), left + advance as u32);
    tap_pos(
        &mut app,
        &mut now,
        Point::new(left as i32 + advance / 2 - 1, r.y + r.h as i32 / 2),
    );
    assert_eq!(caret(&app), left);
    now += 16;
    app.text(InstantMs(now), TextInput::Right, true).unwrap();
    assert_eq!(caret(&app), left + advance as u32);
}

#[cfg(feature = "enhanced")]
#[test]
fn shaped_preedit_tap_inserts_at_the_visible_boundary() {
    use liuli::enhanced::{ShapingFont, shape_paragraph};
    let fonts = [
        &include_bytes!("../assets/example.ttf")[..],
        &include_bytes!("../assets/Arabic.ttf")[..],
        &include_bytes!("../assets/Devanagari.ttf")[..],
    ]
    .map(|bytes| ShapingFont::from_bytes(bytes, 0).unwrap());
    for size in [Size::new(800, 480), Size::new(240, 536)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::for_size(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut now = 0;
        switch_tab(&mut app, &mut now, 15);
        tap(&mut app, &mut now, 745);
        tap(&mut app, &mut now, 743);
        tap(&mut app, &mut now, 745);
        for input in [
            TextInput::Commit("ABCD"),
            TextInput::Left,
            TextInput::Left,
            TextInput::Left,
            TextInput::Compose("12345"),
        ] {
            now += 16;
            app.text(InstantMs(now), input, true).unwrap();
        }
        let r = rect(&app, 745);
        let style = app.engine().model().shaped.as_ref().unwrap().style();
        let edge = |visible: &str, offset: usize| {
            let mut x = r.x;
            shape_paragraph(visible, &fonts, i32::from(style.px), |_, glyph| {
                if glyph.cluster < offset {
                    x += glyph.advance;
                }
            });
            x
        };
        let shown = edge("A12345BCD", 7);
        tap_pos(&mut app, &mut now, Point::new(shown, r.y + 10));
        let fg = liuli::core::geometry::rgb565_to_u16(app.engine().model().theme().text);
        assert_eq!(
            app.engine()
                .model()
                .shaped
                .as_ref()
                .unwrap()
                .editor()
                .cursor(),
            2
        );
        let committed = edge("ABCD", 2) as u32;
        for y in r.y + 2..r.bottom64() as i32 - 2 {
            assert_eq!(
                app.screen().pixel(committed, y as u32),
                fg,
                "{size:?}: caret after B"
            );
        }
        now += 16;
        app.text(InstantMs(now), TextInput::Commit("|"), true)
            .unwrap();
        assert_eq!(
            app.engine()
                .model()
                .shaped
                .as_ref()
                .unwrap()
                .editor()
                .text(),
            "AB|CD"
        );
    }
}

#[test]
fn dual_page_tab_transition_keeps_topbar_stationary_and_updates_overview_live() {
    let size = Size::new(800, 480);
    let mut storage = Storage::new();
    let mut app = AppSession::<ShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::for_size(size),
        showcase_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let crop = |app: &AppSession<'_, '_, ShowcaseApp>, r: Rect| -> Vec<u16> {
        let mut out = Vec::with_capacity((r.w * r.h) as usize);
        for y in r.y..r.y + r.h as i32 {
            for x in r.x..r.x + r.w as i32 {
                out.push(app.screen().pixel(x as u32, y as u32));
            }
        }
        out
    };
    let mut now = 16u64;
    let panel = rect(&app, 50);
    let dark_btn = rect(&app, 7);
    let overview_stage = crop(&app, panel);
    let chrome_before = crop(&app, dark_btn);

    // Tap Controls tab (Key(13)) via raw pointer input to trigger real dual-page PushLeft transition.
    tap(&mut app, &mut now, 13);
    assert_eq!(app.engine().model().tab, ShowcaseTab::Controls);
    assert!(app.engine().is_transitioning());

    // Step mid-flight (~64ms) with full-screen reference verification enabled!
    now += 64;
    app.step(InstantMs(now), None, true).unwrap();
    assert!(app.engine().is_transitioning());
    let mid_stage = crop(&app, panel);
    let chrome_mid = crop(&app, dark_btn);
    assert_ne!(mid_stage, overview_stage);
    assert_eq!(chrome_mid, chrome_before);

    // Advance past the 180ms transition until completely settled.
    for _ in 0..20 {
        now += 16;
        app.step(InstantMs(now), None, true).unwrap();
        if !app.engine().is_transitioning() {
            break;
        }
    }
    assert!(!app.engine().is_transitioning());
    let settled_stage = crop(&app, panel);
    let chrome_settled = crop(&app, dark_btn);
    assert_ne!(mid_stage, settled_stage);
    assert_eq!(chrome_settled, chrome_before);
    assert_eq!(app.engine().wakeup(InstantMs(now)), NextWakeup::OnEvent);
}
