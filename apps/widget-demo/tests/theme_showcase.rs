#![cfg(all(feature = "desktop", feature = "enhanced"))]

use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_themes::{DesignSystem, ThemeVariant};
use liuli_widget_demo::theme_showcase::{
    KEY_BOTTOM_BAR, KEY_CHIP_CHECK, KEY_DETAIL_INNER_BTN, KEY_FAB, KEY_MAIN_SHELL,
    KEY_OPEN_DETAIL_BTN, KEY_OPEN_SHEET_BTN, KEY_OVERVIEW_CARD, KEY_PRIMARY_BTN, KEY_SECONDARY_BTN,
    KEY_SIDE_RAIL, KEY_SLIDER, KEY_SNACKBAR_BTN, KEY_TAB_FORMS, KEY_TAB_OVERVIEW, KEY_TEXT_FIELD,
    ShowcaseModel, ShowcaseMsg, ShowcasePage, ThemeShowcaseApp,
};

fn font_set() -> FontSet<'static> {
    liuli_widget_demo::showcase::showcase_fonts().unwrap()
}

fn rect_center(r: Rect) -> Point {
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

#[test]
fn native_and_part_painted_forms_match_full_scenes_during_direct_drag() {
    let size = Size::new(320, 480);
    for system in [DesignSystem::Md1, DesignSystem::Mono] {
        let mut model = ShowcaseModel::new(size, FontId::Body16);
        model.page = ShowcasePage::Forms;
        model.system = system;
        let mut storages = [Box::new(Storage::new()), Box::new(Storage::new())];
        let [a, b] = &mut storages;
        let new = |s| {
            AppSession::<ThemeShowcaseApp>::new(s, model, font_set(), size, InstantMs(0), true)
                .unwrap()
        };
        let mut routed = new(a);
        let mut full = new(b);
        let node = routed
            .engine()
            .active_tree()
            .node_by_key(KEY_SLIDER)
            .unwrap();
        let rect = node.visible_rect;
        assert!(!rect.is_empty());
        let point = |n| Point::new(rect.x + rect.w as i32 * n / 10, rect.y + rect.h as i32 / 2);
        let id = PointerId(1);
        let mut changed_locally = 0;
        for (t, event) in [
            (16, Some(RawInput::PointerDown { id, pos: point(3) })),
            (32, Some(RawInput::PointerMove { id, pos: point(5) })),
            (48, Some(RawInput::PointerMove { id, pos: point(8) })),
            (64, Some(RawInput::PointerUp { id, pos: point(8) })),
            (350, None),
        ] {
            let before = routed.engine().active_tree() as *const _;
            let old = routed.engine().model().slider_value;
            full.engine_mut().try_with_model(|_| ()).unwrap();
            routed.step(InstantMs(t), event, true).unwrap();
            full.step(InstantMs(t), event, true).unwrap();
            assert_eq!(
                routed.screen().words(),
                full.screen().words(),
                "{system:?} {t}"
            );
            assert_eq!(
                routed.engine().active_commands().as_slice(),
                full.engine().active_commands().as_slice(),
                "{system:?} {t}"
            );
            if old != routed.engine().model().slider_value
                && before == routed.engine().active_tree() as *const _
            {
                changed_locally += 1;
            }
        }
        assert!(routed.engine().model().slider_value >= 75);
        assert!(
            changed_locally >= 2,
            "{system:?} did not retain the page on drag"
        );
    }
}

fn tap_key(app: &mut AppSession<'_, '_, ThemeShowcaseApp>, t_ms: &mut u64, key: Key) {
    let mut now = InstantMs(*t_ms);
    app.tap_key(&mut now, key, true).unwrap();
    *t_ms = now.0;
}

fn tap(app: &mut AppSession<'_, '_, ThemeShowcaseApp>, t_ms: &mut u64, pos: Point) {
    *t_ms += 10;
    app.step(
        InstantMs(*t_ms),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
    *t_ms += 10;
    app.step(
        InstantMs(*t_ms),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
}

#[test]
fn all_five_themes_light_dark_and_responsive_viewports_verify_ref() {
    for viewport in [Size::new(240, 536), Size::new(800, 480)] {
        let mut storage = Storage::new();
        let fonts = font_set();
        let mut app = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::new(viewport, FontId::Body16),
            fonts,
            viewport,
            InstantMs(0),
            true,
        )
        .unwrap();
        app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();
        let mut t = 10u64;

        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            t += 20;
            app.message(InstantMs(t), ShowcaseMsg::SetVariant(variant), true)
                .unwrap();
            for sys in DesignSystem::ALL {
                t += 20;
                app.message(InstantMs(t), ShowcaseMsg::SelectSystem(sys), true)
                    .unwrap();
                let tree = app.engine().active_tree();
                let shell = tree.node_by_key(KEY_MAIN_SHELL).unwrap();
                assert_eq!(shell.layout_rect.size(), viewport);
                let has_rail = tree.node_by_key(KEY_SIDE_RAIL).is_some();
                assert_eq!(has_rail, viewport.width >= 520);
            }
        }
    }
}

#[test]
fn md1_raised_shadow_ripple_snackbar_dodge_and_underline_input() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(240, 536), FontId::Body16),
        font_set(),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();

    let fab_before = app
        .engine()
        .active_tree()
        .node_by_key(KEY_FAB)
        .unwrap()
        .layout_rect;

    // Press Primary button off-center to trigger quantum ink ripple & press shadow lift
    let p_btn = app
        .engine()
        .active_tree()
        .node_by_key(KEY_PRIMARY_BTN)
        .unwrap()
        .layout_rect;
    let before_fb = app.screen().words().to_vec();
    app.step(
        InstantMs(10),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: Point::new(p_btn.x + 12, p_btn.y + 18),
        }),
        true,
    )
    .unwrap();
    app.step(InstantMs(70), None, true).unwrap();
    assert_ne!(before_fb, app.screen().words());

    app.step(
        InstantMs(90),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: Point::new(p_btn.x + 12, p_btn.y + 18),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().primary_clicks, 1);

    // Toggle Snackbar -> FAB shifts upward
    let mut t = 100;
    tap_key(&mut app, &mut t, KEY_SNACKBAR_BTN);
    assert!(app.engine().model().snackbar_open);
    let fab_after = app
        .engine()
        .active_tree()
        .node_by_key(KEY_FAB)
        .unwrap()
        .layout_rect;
    assert!(fab_after.y < fab_before.y);

    // Forms page -> underline focus bar
    tap_key(&mut app, &mut t, KEY_TAB_FORMS);
    assert_eq!(app.engine().model().page, ShowcasePage::Forms);
    let field_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_TEXT_FIELD)
        .unwrap()
        .layout_rect;
    tap(&mut app, &mut t, rect_center(field_r));
    assert!(app.engine().model().form_focused);
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_TEXT_FIELD));
}

#[test]
fn md2_chamfer_cut_corner_hit_test_and_notched_bar() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(240, 536), FontId::Body16),
        font_set(),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();
    app.message(
        InstantMs(10),
        ShowcaseMsg::SelectSystem(DesignSystem::Md2),
        true,
    )
    .unwrap();

    let btn = app
        .engine()
        .active_tree()
        .node_by_key(KEY_PRIMARY_BTN)
        .unwrap()
        .layout_rect;
    let mut t = 20;

    // Top-left (x+1, y+1) falls outside the 45-degree chamfer bevel -> hit_outline ignores tap
    tap(&mut app, &mut t, Point::new(btn.x + 1, btn.y + 1));
    assert_eq!(app.engine().model().primary_clicks, 0);

    // Center tap hits cleanly
    tap(&mut app, &mut t, rect_center(btn));
    assert_eq!(app.engine().model().primary_clicks, 1);

    // Notched BottomAppBar renders cleanly in both Light & Dark elevation overlays
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(KEY_BOTTOM_BAR)
            .is_some()
    );
    app.message(
        InstantMs(100),
        ShowcaseMsg::SetVariant(ThemeVariant::Dark),
        true,
    )
    .unwrap();
}

#[test]
fn md3_dynamic_seed_palette_and_corner_morph_animation() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(240, 536), FontId::Body16),
        font_set(),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();
    app.message(
        InstantMs(10),
        ShowcaseMsg::SelectSystem(DesignSystem::Md3),
        true,
    )
    .unwrap();

    let card_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_OVERVIEW_CARD)
        .unwrap()
        .layout_rect;
    let px_violet = app
        .screen()
        .pixel((card_r.x + 4) as u32, (card_r.y + 4) as u32);

    // Switch seed hue from Violet to Emerald -> surface container palette changes color
    app.message(InstantMs(20), ShowcaseMsg::CycleSeed, true)
        .unwrap();
    let px_emerald = app
        .screen()
        .pixel((card_r.x + 4) as u32, (card_r.y + 4) as u32);
    assert_ne!(px_violet, px_emerald);

    // Morph chip on Forms page (`radius 10 -> 20` on check)
    let mut t = 30;
    let forms_tab = app
        .engine()
        .active_tree()
        .node_by_key(KEY_TAB_FORMS)
        .unwrap()
        .layout_rect;
    tap(&mut app, &mut t, rect_center(forms_tab));
    let chip_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_CHIP_CHECK)
        .unwrap()
        .layout_rect;
    tap(&mut app, &mut t, rect_center(chip_r));
    assert!(app.engine().model().chip_checked);
    app.step(InstantMs(t + 60), None, true).unwrap();
    app.step(InstantMs(t + 200), None, true).unwrap();
}

#[test]
fn ios_sheet_scale_920_and_left_edge_swipe_back_vs_inner_tap() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(240, 536), FontId::Body16),
        font_set(),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();
    app.message(
        InstantMs(10),
        ShowcaseMsg::SelectSystem(DesignSystem::Ios),
        true,
    )
    .unwrap();

    // Navigate to Detail page and test left-edge inner tap vs edge swipe-back preemption
    let mut t = 20;
    let detail_btn = app
        .engine()
        .active_tree()
        .node_by_key(KEY_OPEN_DETAIL_BTN)
        .unwrap()
        .layout_rect;
    tap(&mut app, &mut t, rect_center(detail_btn));
    assert_eq!(app.engine().model().page, ShowcasePage::Detail);

    let inner_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_DETAIL_INNER_BTN)
        .unwrap()
        .layout_rect;
    let left_edge_pt = Point::new(inner_r.x + 6, inner_r.y + 18);

    // Quick tap inside left 24px edge bezel activates inner button cleanly
    tap(&mut app, &mut t, left_edge_pt);
    assert_eq!(app.engine().model().detail_inner_taps, 1);
    assert_eq!(app.engine().model().page, ShowcasePage::Detail);

    // Incomplete rightward swipe (< 44px) springs back smoothly instead of snapping in 0ms
    t += 10;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerDown {
            id: PointerId(10),
            pos: left_edge_pt,
        }),
        true,
    )
    .unwrap();
    t += 15;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerMove {
            id: PointerId(10),
            pos: Point::new(left_edge_pt.x + 28, left_edge_pt.y),
        }),
        true,
    )
    .unwrap();
    t += 15;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerUp {
            id: PointerId(10),
            pos: Point::new(left_edge_pt.x + 28, left_edge_pt.y),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().page, ShowcasePage::Detail);
    let after_release_x = app
        .engine()
        .active_tree()
        .node_by_key(liuli_widget_demo::theme_showcase::KEY_DETAIL_CONTAINER)
        .unwrap()
        .layout_rect
        .x;
    assert!(
        after_release_x > 0,
        "incomplete detail swipe-back must animate rebound rather than snapping to 0 immediately"
    );
    for _ in 0..25 {
        t += 16;
        app.step(InstantMs(t), None, true).unwrap();
    }

    // Rightward drag from the same point preempts inner button and pops Detail
    t += 10;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: left_edge_pt,
        }),
        true,
    )
    .unwrap();
    t += 15;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: Point::new(left_edge_pt.x + 24, left_edge_pt.y),
        }),
        true,
    )
    .unwrap();
    assert!(app.engine().model().detail_drag_x >= 20);
    t += 15;
    app.step(
        InstantMs(t),
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: Point::new(left_edge_pt.x + 64, left_edge_pt.y),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().detail_inner_taps, 1);
    assert_eq!(app.engine().model().page, ShowcasePage::Overview);
    assert_eq!(app.engine().model().detail_edge_pops, 1);

    // Open iOS sheet -> background root scales to 920‰ revealing pure black corners
    let sheet_btn = app
        .engine()
        .active_tree()
        .node_by_key(KEY_OPEN_SHEET_BTN)
        .unwrap()
        .layout_rect;
    tap(&mut app, &mut t, rect_center(sheet_btn));
    assert!(app.engine().model().ios_sheet_open);
    assert_eq!(app.screen().pixel(1, 1), 0);
}

#[test]
fn fluent_acrylic_reveal_proximity_and_top_lit_gradient_border() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(800, 480), FontId::Body16),
        font_set(),
        Size::new(800, 480),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();
    app.message(
        InstantMs(10),
        ShowcaseMsg::SelectSystem(DesignSystem::Fluent),
        true,
    )
    .unwrap();

    let tree = app.engine().active_tree();
    let p_btn = tree.node_by_key(KEY_PRIMARY_BTN).unwrap().layout_rect;
    let s_btn = tree.node_by_key(KEY_SECONDARY_BTN).unwrap().layout_rect;
    let rail = tree.node_by_key(KEY_SIDE_RAIL).unwrap().layout_rect;
    let card = tree.node_by_key(KEY_OVERVIEW_CARD).unwrap().layout_rect;

    // Acrylic side rail has procedural grain (spatial variation across adjacent empty pixels)
    let a0 = app
        .screen()
        .pixel((rail.x + 8) as u32, (rail.bottom64() as i32 - 20) as u32);
    let a1 = app
        .screen()
        .pixel((rail.x + 11) as u32, (rail.bottom64() as i32 - 17) as u32);
    assert_ne!(a0, a1);

    // Fluent 2 top-lit gradient border differs top rim vs bottom rim on card
    let card_mid_x = (card.x + card.w as i32 / 2) as u32;
    let card_top = app.screen().pixel(card_mid_x, card.y as u32);
    let card_bot = app
        .screen()
        .pixel(card_mid_x, (card.y + card.h as i32 - 1) as u32);
    assert_ne!(card_top, card_bot);

    // Capture baseline border pixels on BOTH sibling buttons, then hover in the 12px gap between them
    let right_edge_p = ((p_btn.x + p_btn.w as i32 - 1) as u32, (p_btn.y + 18) as u32);
    let left_edge_s = (s_btn.x as u32, (s_btn.y + 18) as u32);
    let base_p = app.screen().pixel(right_edge_p.0, right_edge_p.1);
    let base_s = app.screen().pixel(left_edge_s.0, left_edge_s.1);

    let gap_mid = Point::new((p_btn.x + p_btn.w as i32 + s_btn.x) / 2, p_btn.y + 18);
    app.step(
        InstantMs(30),
        Some(RawInput::PointerHover {
            id: PointerId(9),
            pos: gap_mid,
        }),
        true,
    )
    .unwrap();
    let glow_p = app.screen().pixel(right_edge_p.0, right_edge_p.1);
    let glow_s = app.screen().pixel(left_edge_s.0, left_edge_s.1);
    assert_ne!(glow_p, base_p);
    assert_ne!(glow_s, base_s);
}

#[test]
fn keyboard_nav_and_rotary_adjust_operate_without_touch() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        ShowcaseModel::new(Size::new(240, 536), FontId::Body16),
        font_set(),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();

    // Rotary Adjust steps focus from initial MD1 pill -> MD2 pill, then Activate selects DesignSystem::Md2
    let mut t = 10u64;
    app.step(InstantMs(t), Some(RawInput::Adjust(1)), true)
        .unwrap();
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Activate), true)
        .unwrap();
    assert_eq!(app.engine().model().system, DesignSystem::Md2);

    // Keyboard Nav jumps to active Overview tab, then Nav(Right) switches directly to Forms view
    for _ in 0..8 {
        t += 10;
        app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Next)), true)
            .unwrap();
        if app.engine().focus().focused_key() == Some(KEY_TAB_OVERVIEW) {
            break;
        }
    }
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_TAB_OVERVIEW));
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Right)), true)
        .unwrap();
    assert_eq!(app.engine().model().page, ShowcasePage::Forms);

    // Move focus to Slider, Activate edit mode, and rotate Adjust(+2)
    for _ in 0..8 {
        t += 10;
        app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Next)), true)
            .unwrap();
        if app.engine().focus().focused_key() == Some(KEY_SLIDER) {
            break;
        }
    }
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_SLIDER));
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Activate), true)
        .unwrap();
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Adjust(2)), true)
        .unwrap();
    assert!(app.engine().model().slider_value > 60);

    // Exit Slider edit mode with Back, step back to Forms tab, Nav(Right) -> Detail, then Back -> Overview
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Back), true).unwrap();
    for _ in 0..8 {
        t += 10;
        app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Prev)), true)
            .unwrap();
        if app.engine().focus().focused_key() == Some(KEY_TAB_FORMS) {
            break;
        }
    }
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_TAB_FORMS));
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Right)), true)
        .unwrap();
    assert_eq!(app.engine().model().page, ShowcasePage::Detail);
    t += 10;
    app.step(InstantMs(t), Some(RawInput::Back), true).unwrap();
    assert_eq!(app.engine().model().page, ShowcasePage::Overview);
}

#[test]
fn mono_design_system_xor_tabs_spring_controls_and_1bit_contrast() {
    for viewport in [Size::new(240, 536), Size::new(800, 480)] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            ShowcaseModel::new(viewport, FontId::Body16),
            font_set(),
            viewport,
            InstantMs(0),
            true,
        )
        .unwrap();
        app.engine_mut().set_layer_budget(2 * 1024 * 1024).unwrap();

        let mut t = 10u64;
        for variant in [ThemeVariant::Dark, ThemeVariant::Light] {
            t += 20;
            app.message(InstantMs(t), ShowcaseMsg::SetVariant(variant), true)
                .unwrap();
            t += 20;
            app.message(
                InstantMs(t),
                ShowcaseMsg::SelectSystem(DesignSystem::Mono),
                true,
            )
            .unwrap();

            assert!(
                app.screen()
                    .words()
                    .iter()
                    .all(|&p| ((p >> 11) & 0x1F) == (p & 0x1F)),
                "Mono {variant:?} at {viewport:?} must render zero chroma pixels"
            );

            // Press Primary button -> XOR spring squeeze alters pixels mid-press, release increments click
            let p_btn = app
                .engine()
                .active_tree()
                .node_by_key(KEY_PRIMARY_BTN)
                .unwrap()
                .layout_rect;
            let before_press = app.screen().words().to_vec();
            let before_clicks = app.engine().model().primary_clicks;
            t += 16;
            app.step(
                InstantMs(t),
                Some(RawInput::PointerDown {
                    id: PointerId(1),
                    pos: rect_center(p_btn),
                }),
                true,
            )
            .unwrap();
            t += 48;
            app.step(InstantMs(t), None, true).unwrap();
            assert_ne!(before_press, app.screen().words());
            t += 16;
            app.step(
                InstantMs(t),
                Some(RawInput::PointerUp {
                    id: PointerId(1),
                    pos: rect_center(p_btn),
                }),
                true,
            )
            .unwrap();
            assert_eq!(app.engine().model().primary_clicks, before_clicks + 1);
            t += 240;
            app.step(InstantMs(t), None, true).unwrap();

            // Switch Overview -> Forms: IndicatorShape::Invert slides across tab labels smoothly
            tap_key(&mut app, &mut t, KEY_TAB_FORMS);
            assert_eq!(app.engine().model().page, ShowcasePage::Forms);
            t += 48;
            app.step(InstantMs(t), None, true).unwrap();
            let mid_slide = app.screen().words().to_vec();
            t += 240;
            app.step(InstantMs(t), None, true).unwrap();
            assert_ne!(mid_slide, app.screen().words());

            // Focus Slider via keyboard and step with Adjust; verify spring motion + OnEvent settle
            let sl_r = app
                .engine()
                .active_tree()
                .node_by_key(KEY_SLIDER)
                .unwrap()
                .layout_rect;
            let frac = if variant.is_dark() { 4 } else { 1 };
            let sl_target = Point::new(sl_r.x + (sl_r.w as i32 * frac / 5), rect_center(sl_r).y);
            let old_val = app.engine().model().slider_value;
            tap(&mut app, &mut t, sl_target);
            assert_ne!(app.engine().model().slider_value, old_val);
            t += 260;
            app.step(InstantMs(t), None, true).unwrap();
            assert_eq!(app.engine().wakeup(InstantMs(t)), NextWakeup::OnEvent);

            // Switch back to Overview for clean variant loop
            tap_key(&mut app, &mut t, KEY_TAB_OVERVIEW);
            t += 260;
            app.step(InstantMs(t), None, true).unwrap();
            assert_eq!(app.engine().wakeup(InstantMs(t)), NextWakeup::OnEvent);
        }
    }
}

#[test]
fn detail_scene_capacity_and_theme_specific_controls() {
    use liuli_widget_demo::theme_showcase::{
        KEY_HEADER, KEY_OPEN_SHEET_BTN, KEY_PRIMARY_BTN, KEY_SEED_BTN, KEY_SLIDER,
        KEY_SNACKBAR_CLOSE, KEY_SUB_BAR, ShowcaseModel, ShowcasePage, ThemeShowcaseApp,
    };
    use liuli_widgets::{contrast_ratio_x10, rgb8};

    let mut m = ShowcaseModel::new(Size::new(800, 480), FontId::Display28);
    m.page = ShowcasePage::Detail;
    liuli::scene::capacity_full_with_fonts::<ThemeShowcaseApp>(&m, m.viewport, &font_set())
        .expect("ShowcasePage::Detail capacity must never fail with DuplicateKey");

    let mut storage = Storage::new();
    let mut mono_m = ShowcaseModel::new(Size::new(800, 480), FontId::Body16);
    mono_m.system = DesignSystem::Mono;
    mono_m.variant = ThemeVariant::Dark;
    mono_m.snackbar_open = true;
    let mono_s = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        mono_m,
        font_set(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let ok_fg = mono_s
        .engine()
        .active_tree()
        .node_by_key(KEY_SNACKBAR_CLOSE)
        .unwrap()
        .props
        .fg;
    assert!(
        contrast_ratio_x10(ok_fg, rgb8(50, 50, 52)) >= 45,
        "Mono Dark snackbar OK contrast {} < 45",
        contrast_ratio_x10(ok_fg, rgb8(50, 50, 52))
    );

    let mut d28_m = ShowcaseModel::new(Size::new(800, 480), FontId::Display28);
    d28_m.system = DesignSystem::Md3;
    let d28_s = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        d28_m,
        font_set(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let tree = d28_s.engine().active_tree();
    for k in [KEY_HEADER, KEY_SUB_BAR, KEY_SEED_BTN, KEY_OPEN_SHEET_BTN] {
        let h = tree.node_by_key(k).unwrap().layout_rect.h;
        assert!(h >= 34, "Display28 node {:?} too short: h={h}", k);
    }

    let mut md2_m = ShowcaseModel::new(Size::new(800, 480), FontId::Body16);
    md2_m.system = DesignSystem::Md2;
    md2_m.page = ShowcasePage::Forms;
    let md2_forms = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        md2_m,
        font_set(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let sl_props = &md2_forms
        .engine()
        .active_tree()
        .node_by_key(KEY_SLIDER)
        .unwrap()
        .props;
    assert!(sl_props.geometry.is_some());
    assert!(!sl_props.input_spec().repeatable);

    md2_m.page = ShowcasePage::Overview;
    let md2_over = AppSession::<ThemeShowcaseApp>::new(
        &mut storage,
        md2_m,
        font_set(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let pri_key = md2_over
        .engine()
        .active_tree()
        .node_by_key(KEY_PRIMARY_BTN)
        .unwrap()
        .key;
    assert!(
        md2_over
            .engine()
            .active_tree()
            .part_style(pri_key)
            .has_painter()
    );
}
