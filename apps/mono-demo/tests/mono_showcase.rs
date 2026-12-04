use core::convert::Infallible;
use liuli::prelude::*;
use liuli::render::drivers::{DisplayCmdBus, Ssd1306};
use liuli_mono_demo::{
    BANNER_BASE, KEY_CLK_CAL, KEY_CLK_DATE, KEY_CLK_DUR, KEY_CLK_MODE, KEY_CLK_REPEAT, KEY_CLK_SEG,
    KEY_CLK_TIME, KEY_CTL_BADGE_BTN, KEY_CTL_CURSOR, KEY_CTL_INV, KEY_CTL_KNOB, KEY_CTL_OUT,
    KEY_CTL_PRI, KEY_CTL_SLIDER, KEY_CTL_TICKED, KEY_CTL_TOGGLE, KEY_NAV_ACCORDION, KEY_NAV_MENU,
    KEY_NAV_MODE, KEY_NAV_OPEN_DRAWER, KEY_NAV_OPEN_SHEET, KEY_NAV_OPEN_TOAST, KEY_NAV_SHEET_CLOSE,
    KEY_NAV_TOAST_BTN, KEY_NAV_TREE, KEY_NAV_WIZARD, KEY_NUM_HEX, KEY_NUM_IPV4, KEY_NUM_KELVIN,
    KEY_NUM_MODE, KEY_NUM_PIN, KEY_NUM_RANGE, KEY_NUM_SEG, KEY_NUM_SPIN, KEY_SEL_CHECK,
    KEY_SEL_DROPDOWN_TRIG, KEY_SEL_RADIO_B, KEY_SEL_ROLLER, KEY_SEL_SCROLL, KEY_SEL_SWIPE,
    KEY_TAB_BAR, KEY_TXT_BOX, KEY_TXT_KBD, KEY_TXT_KBD_BTN, KEY_TXT_MULTI, KEY_TXT_RICH,
    KEY_VIS_MODE, KEY_VIS_PULSE, MonoDemoApp, MonoDemoModel, MonoPage, SEL_DROPDOWN_ITEM_BASE,
    VIS_TABLE_BASE, mono_fonts,
};
use liuli_sim::session::AppSession;
use liuli_themes::ThemeVariant;

#[derive(Default)]
struct SpyMonoBus {
    pixel_bytes: Vec<u8>,
}

impl DisplayCmdBus for SpyMonoBus {
    type Error = Infallible;
    fn write_command(&mut self, _cmd: u8, _data: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.pixel_bytes.extend_from_slice(bytes);
        Ok(())
    }
    fn delay_ms(&mut self, _ms: u32) {}
}

#[test]
fn routed_control_drag_matches_full_reconciliation_at_every_sample() {
    let size = Size::new(320, 240);
    let mut allocations = [Box::new(Storage::new()), Box::new(Storage::new())];
    let [candidate, reference] = &mut allocations;
    let new = |storage| {
        AppSession::<MonoDemoApp>::new(
            storage,
            MonoDemoModel::for_size(size),
            mono_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap()
    };
    let mut routed = new(candidate);
    let mut full = new(reference);
    let r = routed
        .engine()
        .active_tree()
        .node_by_key(KEY_CTL_SLIDER)
        .unwrap()
        .visible_rect;
    assert!(r.w > 20 && r.h > 0);
    let pos = |fraction| Point::new(r.x + r.w as i32 * fraction / 10, r.y + r.h as i32 / 2);
    let id = PointerId(1);
    let mut local_changes = 0;
    for (time, event) in [
        (20, Some(RawInput::PointerDown { id, pos: pos(3) })),
        (36, Some(RawInput::PointerMove { id, pos: pos(5) })),
        (52, Some(RawInput::PointerMove { id, pos: pos(8) })),
        (68, Some(RawInput::PointerUp { id, pos: pos(8) })),
        (350, None),
    ] {
        let before = routed.engine().active_tree() as *const _;
        let old = routed.engine().model().slider_val;
        full.engine_mut().try_with_model(|_| ()).unwrap();
        routed.step(InstantMs(time), event, true).unwrap();
        full.step(InstantMs(time), event, true).unwrap();
        assert_eq!(
            routed.screen().words(),
            full.screen().words(),
            "frame {time}"
        );
        assert_eq!(
            routed.engine().active_commands().as_slice(),
            full.engine().active_commands().as_slice(),
            "commands at {time}"
        );
        assert_eq!(
            routed.engine().model().slider_val,
            full.engine().model().slider_val
        );
        if routed.engine().model().slider_val != old
            && before == routed.engine().active_tree() as *const _
        {
            local_changes += 1;
        }
    }
    assert!(routed.engine().model().slider_val > 60);
    assert!(local_changes >= 2, "changed drag samples rebuilt the page");
}

fn assert_neutral_mono(app: &AppSession<'_, '_, MonoDemoApp>, ctx: &str) {
    assert!(
        app.engine().build_failure().is_none(),
        "build failure in {ctx}: {:?}",
        app.engine().build_failure()
    );
    if let Some((idx, &p)) = app
        .screen()
        .words()
        .iter()
        .enumerate()
        .find(|&(_, &p)| ((p >> 11) & 0x1F) != (p & 0x1F))
    {
        let w = (app.engine().screen().w as usize).max(1);
        panic!(
            "chromatic pixel detected in {ctx} at ({}, {}): {p:#06x} r={} g={} b={} page={:?}",
            idx % w,
            idx / w,
            (p >> 11) & 0x1F,
            (p >> 5) & 0x3F,
            p & 0x1F,
            app.engine().model().page
        );
    }
}

fn step_raw(app: &mut AppSession<'_, 'static, MonoDemoApp>, t: &mut u64, input: Option<RawInput>) {
    *t += 16;
    app.step(InstantMs(*t), input, true).unwrap();
    assert_neutral_mono(app, "step");
}

fn drag_raw(app: &mut AppSession<'_, 'static, MonoDemoApp>, t: &mut u64, from: Point, to: Point) {
    let mid = Point::new((from.x + to.x) / 2, (from.y + to.y) / 2);
    step_raw(
        app,
        t,
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: from,
        }),
    );
    step_raw(
        app,
        t,
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: mid,
        }),
    );
    step_raw(
        app,
        t,
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: to,
        }),
    );
    *t += 160;
    step_raw(
        app,
        t,
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: to,
        }),
    );
}

fn ensure_visible(app: &mut AppSession<'_, 'static, MonoDemoApp>, t: &mut u64, key: Key) -> Rect {
    for _ in 0..8 {
        let page = app.engine().model().page;
        let node = app
            .engine()
            .active_tree()
            .node_by_key(key)
            .unwrap_or_else(|| panic!("missing node {key:?} on {page:?}"));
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
                    return vr;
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
                drag_raw(app, t, Point::new(from_x, y), Point::new(to_x, y));
                settle_all(app, t);
                continue;
            }
        } else {
            let tree = app.engine().active_tree();
            let mut cur = tree
                .find_slot_by_key(key)
                .and_then(|s| tree.nodes[s as usize].parent.get_u16());
            let mut enclosing_scroll = None;
            while let Some(s) = cur {
                let n = &tree.nodes[s as usize];
                if n.kind == NodeKind::ScrollY {
                    enclosing_scroll = Some(n);
                    break;
                }
                if matches!(n.kind, NodeKind::Modal | NodeKind::Root) {
                    break;
                }
                cur = n.parent.get_u16();
            }
            if let Some(sv) = enclosing_scroll {
                let sc = sv.visible_rect;
                if vr.w > 0
                    && vr.h >= lr.h.min(sc.h)
                    && vr.y >= sc.y
                    && vr.bottom64() <= sc.bottom64()
                {
                    return vr;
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
                drag_raw(app, t, Point::new(x, from_y), Point::new(x, to_y));
                settle_all(app, t);
                continue;
            }
        }
        return if vr.w > 0 && vr.h > 0 { vr } else { lr };
    }
    let node = app.engine().active_tree().node_by_key(key).unwrap();
    if node.visible_rect.w > 0 && node.visible_rect.h > 0 {
        node.visible_rect
    } else {
        node.layout_rect
    }
}

fn tap_key(app: &mut AppSession<'_, 'static, MonoDemoApp>, t: &mut u64, key: Key) {
    ensure_visible(app, t, key);
    let mut now = InstantMs(*t);
    app.tap_key(&mut now, key, true).unwrap();
    *t = now.0;
    assert_neutral_mono(app, "tap_key");
}

fn settle_all(app: &mut AppSession<'_, 'static, MonoDemoApp>, t: &mut u64) {
    if app.engine().wakeup(InstantMs(*t)) == NextWakeup::OnEvent {
        return;
    }
    let mut now = InstantMs(*t);
    app.settle(&mut now, 16, 50, true)
        .unwrap_or_else(|e| panic!("{e} at t={}", now.0));
    *t = now.0;
    assert_neutral_mono(app, "settle");
}

#[test]
fn oled_month_scroll_keeps_the_second_day_readable_and_selectable() {
    let size = Size::new(128, 64);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    // Recorded at 128×64: tap CLK, switch Pickers to Month, scroll to the last week.
    liuli_sim::preview::replay_trace(
        &mut app,
        "liuli-trace 1\n\
        16 kind=down&v=1&x=89&y=8\n48 kind=up&v=1&x=89&y=8\n\
        448 tick\n464 kind=down&v=1&x=29&y=22\n496 kind=up&v=1&x=29&y=22\n\
        528 kind=wheel&x=65&y=54&dx=0&dy=32\n928 tick\n",
    )
    .unwrap();
    let cal = app
        .engine()
        .active_tree()
        .node_by_key(KEY_CLK_CAL)
        .unwrap()
        .layout_rect;
    // The first Monday is the 2nd. The bottom stroke used to disappear even after scrolling.
    let x = cal.x + 9;
    let y = cal.y + 20;
    let pixels = app.screen().words();
    let ink = liuli::core::geometry::rgb565_to_u16(app.engine().model().active_theme().text);
    for (dy, line) in ["111", "001", "111", "100", "111"].iter().enumerate() {
        for (dx, bit) in line.bytes().enumerate() {
            let index = (y as usize + dy) * 128 + x as usize + dx;
            assert_eq!(
                pixels[index] == ink,
                bit == b'1',
                "date 2 pixel ({dx}, {dy})"
            );
        }
    }
    let pos = Point::new(x + 1, y + 2);
    app.step(
        InstantMs(944),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(960),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos,
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().cal.selected.day, 2);
}

#[test]
fn mono_demo_all_pages_widgets_b1_press_and_ssd1306_verify() {
    let size = Size::new(128, 64);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    assert_neutral_mono(&app, "initial");
    assert_eq!(app.engine().wakeup(InstantMs(0)), NextWakeup::OnEvent);

    let mut t = 16u64;

    // 1. Hardware B1 live hold squeeze on focused button -> release -> Navigate & Activate
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_CTL_PRI));
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    let focused = app.engine().focus().focused_key().unwrap();
    assert_eq!(focused, KEY_CTL_OUT);
    let idle_pixels = app.screen().words().to_vec();
    app.engine_mut().set_focused_pressed(true, InstantMs(t));
    for _ in 0..4 {
        step_raw(&mut app, &mut t, None);
    }
    assert_ne!(
        idle_pixels,
        app.screen().words(),
        "B1 hold must show squeeze feedback"
    );
    app.engine_mut().set_focused_pressed(false, InstantMs(t));
    step_raw(&mut app, &mut t, Some(RawInput::Activate));
    assert_eq!(app.engine().model().taps, 1);

    // Trigger badge button, toggle, slider, ticked slider, knob, SpringCursor, polarity Inv
    tap_key(&mut app, &mut t, KEY_CTL_TOGGLE);
    assert!(!app.engine().model().toggle_on);
    let sl_r = ensure_visible(&mut app, &mut t, KEY_CTL_SLIDER);
    let sl_pt = Point::new(
        sl_r.x + (sl_r.w as i32 * 4 / 5),
        sl_r.y + (sl_r.h as i32 / 2),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: sl_pt,
        }),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: sl_pt,
        }),
    );
    assert!(app.engine().model().slider_val > 60);

    tap_key(&mut app, &mut t, KEY_CTL_CURSOR);
    assert_eq!(app.engine().model().cursor_idx, 1);
    settle_all(&mut app, &mut t);

    // Jump into remaining CTL items via B1 Next so ScrollY auto-reveals them cleanly
    for _ in 0..5 {
        step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    }
    tap_key(&mut app, &mut t, KEY_CTL_BADGE_BTN);
    assert_eq!(app.engine().model().badge_hits, 2);
    let tk_r = ensure_visible(&mut app, &mut t, KEY_CTL_TICKED);
    let tk_pt = Point::new(tk_r.x + (tk_r.w as i32 / 5), tk_r.y + (tk_r.h as i32 / 2));
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: tk_pt,
        }),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: tk_pt,
        }),
    );
    assert!(app.engine().model().ticked_val < 50);

    let kn_r = ensure_visible(&mut app, &mut t, KEY_CTL_KNOB);
    let kn_pt = Point::new(
        kn_r.x + (kn_r.w as i32 * 3 / 4),
        kn_r.y + (kn_r.h as i32 / 2),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: kn_pt,
        }),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: kn_pt,
        }),
    );
    settle_all(&mut app, &mut t);

    // 2. Test Back-to-tab jumping & Tab sliding
    step_raw(&mut app, &mut t, Some(RawInput::Back));
    assert_eq!(
        app.engine().focus().focused_key(),
        Some(MonoPage::Ctl.tab_key())
    );
    // Flip polarity then restore Dark
    tap_key(&mut app, &mut t, KEY_CTL_INV);
    assert_eq!(app.engine().model().variant, ThemeVariant::Light);
    tap_key(&mut app, &mut t, KEY_CTL_INV);
    assert_eq!(app.engine().model().variant, ThemeVariant::Dark);

    // 3. SEL page: checkbox, radio, dropdown, roller, swipe dismiss & overscroll
    tap_key(&mut app, &mut t, MonoPage::Sel.tab_key());
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().page, MonoPage::Sel);
    tap_key(&mut app, &mut t, KEY_SEL_CHECK);
    assert!(!app.engine().model().checked);
    tap_key(&mut app, &mut t, KEY_SEL_RADIO_B);
    assert_eq!(app.engine().model().radio_idx, 1);
    tap_key(&mut app, &mut t, KEY_SEL_DROPDOWN_TRIG);
    assert!(app.engine().model().dropdown.open);
    tap_key(&mut app, &mut t, Key(SEL_DROPDOWN_ITEM_BASE + 1));
    assert!(!app.engine().model().dropdown.open);
    assert_eq!(app.engine().model().dropdown.selected, 1);

    // Reveal Roller & SwipeDismiss card via Nav
    for _ in 0..4 {
        step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    }
    tap_key(&mut app, &mut t, KEY_SEL_ROLLER);
    settle_all(&mut app, &mut t);
    let sw_r = ensure_visible(&mut app, &mut t, KEY_SEL_SWIPE);
    let sw_start = Point::new(sw_r.x + 12, sw_r.y + (sw_r.h / 2) as i32);
    let sw_end = Point::new(sw_start.x + 56, sw_start.y);
    drag_raw(&mut app, &mut t, sw_start, sw_end);
    settle_all(&mut app, &mut t);
    assert!(
        app.engine().model().swipe.dismissed,
        "horizontal drag across child button must dismiss SwipeDismiss card"
    );
    let _ = ensure_visible(&mut app, &mut t, liuli_mono_demo::KEY_SEL_SWIPE_RESET);
    tap_key(&mut app, &mut t, liuli_mono_demo::KEY_SEL_SWIPE_RESET);
    assert!(!app.engine().model().swipe.dismissed);

    // Overscroll top pull-to-refresh on SEL ScrollY (scroll back to top first)
    let _ = ensure_visible(&mut app, &mut t, KEY_SEL_CHECK);
    let sc_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_SEL_SCROLL)
        .unwrap()
        .visible_rect;
    let sc_top = Point::new(sc_r.x, sc_r.y + 4);
    drag_raw(
        &mut app,
        &mut t,
        sc_top,
        Point::new(sc_top.x, (sc_top.y + 32).min(sc_r.bottom64() as i32 - 2)),
    );
    settle_all(&mut app, &mut t);

    // 4. NUM page (both sub-modes)
    tap_key(&mut app, &mut t, MonoPage::Num.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, KEY_NUM_SPIN);
    tap_key(&mut app, &mut t, KEY_NUM_RANGE);
    tap_key(&mut app, &mut t, KEY_NUM_KELVIN);
    tap_key(&mut app, &mut t, KEY_NUM_MODE);
    assert_eq!(app.engine().model().num_sub, 1);
    tap_key(&mut app, &mut t, KEY_NUM_SEG);
    tap_key(&mut app, &mut t, KEY_NUM_PIN);
    tap_key(&mut app, &mut t, KEY_NUM_IPV4);
    tap_key(&mut app, &mut t, KEY_NUM_HEX);
    settle_all(&mut app, &mut t);

    // 5. CLK page (both sub-modes)
    tap_key(&mut app, &mut t, MonoPage::Clk.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, KEY_CLK_SEG);
    tap_key(&mut app, &mut t, KEY_CLK_DATE);
    tap_key(&mut app, &mut t, KEY_CLK_TIME);
    for _ in 0..3 {
        step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    }
    tap_key(&mut app, &mut t, KEY_CLK_DUR);
    tap_key(&mut app, &mut t, KEY_CLK_REPEAT);
    tap_key(&mut app, &mut t, KEY_CLK_MODE);
    assert_eq!(app.engine().model().clk_sub, 1);
    tap_key(&mut app, &mut t, KEY_CLK_CAL);
    settle_all(&mut app, &mut t);

    // 6. TXT page: text_box + soft_keyboard + multi_line_editor + rich_text
    tap_key(&mut app, &mut t, MonoPage::Txt.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, KEY_TXT_KBD_BTN);
    assert!(app.engine().model().kbd_open);
    tap_key(&mut app, &mut t, KEY_TXT_KBD);
    tap_key(&mut app, &mut t, KEY_TXT_KBD_BTN);
    assert!(!app.engine().model().kbd_open);
    let len_before = app.engine().model().ime_ctrl.editor.text().len();
    tap_key(&mut app, &mut t, KEY_TXT_KBD_BTN);
    assert!(app.engine().model().kbd_open);
    app.step(InstantMs(t + 16), Some(RawInput::Nav(NavDir::Right)), true)
        .unwrap();
    t += 16;
    app.message(
        InstantMs(t + 16),
        liuli_mono_demo::MonoMsg::Action(UiAction {
            key: KEY_TXT_KBD,
            kind: ActionKind::Adjust(1),
        }),
        true,
    )
    .unwrap();
    t += 16;
    app.message(
        InstantMs(t + 16),
        liuli_mono_demo::MonoMsg::Action(UiAction {
            key: KEY_TXT_KBD,
            kind: ActionKind::Activate,
        }),
        true,
    )
    .unwrap();
    t += 16;
    assert!(
        app.engine().model().ime_ctrl.editor.text().len() > len_before,
        "encoder/button action on SoftKeyboard must append a character"
    );
    tap_key(&mut app, &mut t, KEY_TXT_KBD_BTN);
    assert!(!app.engine().model().kbd_open);
    tap_key(&mut app, &mut t, KEY_TXT_BOX);
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    tap_key(&mut app, &mut t, KEY_TXT_MULTI);
    tap_key(&mut app, &mut t, KEY_TXT_RICH);
    settle_all(&mut app, &mut t);

    // 7. VIS page: cycle all 6 chart/table/QR modes
    tap_key(&mut app, &mut t, MonoPage::Vis.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, KEY_VIS_PULSE);
    assert_eq!(app.engine().model().vis_tick, 1);
    for expected_mode in 1..6u8 {
        tap_key(&mut app, &mut t, KEY_VIS_MODE);
        assert_eq!(app.engine().model().vis_mode, expected_mode);
        if expected_mode == 4 {
            tap_key(&mut app, &mut t, Key(VIS_TABLE_BASE + 116));
            assert_eq!(app.engine().model().table_sel, Some(1));
        }
        settle_all(&mut app, &mut t);
    }

    // 8. NAV page: Menu SlideLeft / Back SlideRight + Sheet + Drawer + Toast + HMI rows
    tap_key(&mut app, &mut t, MonoPage::Nav.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, Key(KEY_NAV_MENU.0 + 16));
    assert_eq!(app.engine().model().menu.depth(), 1);
    settle_all(&mut app, &mut t);
    step_raw(&mut app, &mut t, Some(RawInput::Back));
    assert_eq!(app.engine().model().menu.depth(), 0);
    settle_all(&mut app, &mut t);

    // Move focus to the next root menu item after popping, then trigger an unrelated UI rebuild.
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    let expected_second_item = Key(KEY_NAV_MENU.0 + 24);
    assert_eq!(
        app.engine().focus().focused_key(),
        Some(expected_second_item)
    );
    app.message(
        InstantMs(t + 16),
        liuli_mono_demo::MonoMsg::Action(UiAction {
            key: liuli_mono_demo::KEY_CTL_INV,
            kind: ActionKind::Activate,
        }),
        true,
    )
    .unwrap();
    t += 16;
    assert_eq!(
        app.engine().focus().focused_key(),
        Some(expected_second_item)
    );
    assert_eq!(app.engine().model().menu.selected(), Some(2));

    tap_key(&mut app, &mut t, KEY_NAV_OPEN_SHEET);
    settle_all(&mut app, &mut t);
    assert!(app.engine().model().sheet.open);
    tap_key(&mut app, &mut t, KEY_NAV_SHEET_CLOSE);
    settle_all(&mut app, &mut t);
    assert!(!app.engine().model().sheet.open);

    tap_key(&mut app, &mut t, KEY_NAV_OPEN_DRAWER);
    settle_all(&mut app, &mut t);
    assert!(app.engine().model().drawer.open);
    step_raw(&mut app, &mut t, Some(RawInput::Back));
    settle_all(&mut app, &mut t);
    assert!(!app.engine().model().drawer.open);

    tap_key(&mut app, &mut t, KEY_NAV_OPEN_TOAST);
    settle_all(&mut app, &mut t);
    assert!(app.engine().model().toast.is_open());
    tap_key(&mut app, &mut t, KEY_NAV_TOAST_BTN);
    settle_all(&mut app, &mut t);
    assert!(!app.engine().model().toast.is_open());

    tap_key(&mut app, &mut t, KEY_NAV_MODE);
    assert_eq!(app.engine().model().nav_sub, 1);
    tap_key(&mut app, &mut t, Key(BANNER_BASE + 3));
    tap_key(&mut app, &mut t, KEY_NAV_ACCORDION);
    tap_key(&mut app, &mut t, KEY_NAV_TREE);
    tap_key(&mut app, &mut t, KEY_NAV_WIZARD);
    settle_all(&mut app, &mut t);

    // 9. Verify SSD1306 1-bit page hardware flush
    let mut ssd = Ssd1306::new(SpyMonoBus::default(), 128, 64);
    ssd.init().unwrap();
    let mut page_buf = [0u8; 128];
    for band_y in (0..64).step_by(8) {
        let off = band_y * 128;
        ssd.flush_rgb565_band(
            Rect::new(0, band_y as i32, 128, 8),
            &app.screen().words()[off..off + 128 * 8],
            &mut page_buf,
            128,
        )
        .unwrap();
    }
    assert!(ssd.into_bus().pixel_bytes.iter().any(|&b| b != 0));
}

#[test]
fn mono_demo_adapts_cleanly_to_wider_viewport_240x160() {
    let size = Size::new(240, 160);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 16u64;
    for &page in &MonoPage::ALL {
        tap_key(&mut app, &mut t, page.tab_key());
        settle_all(&mut app, &mut t);
        assert_eq!(app.engine().model().page, page);
    }

    // Verify SEL page 1-bit roller vertical drag switches selection & animates without scrolling outer ScrollY
    tap_key(&mut app, &mut t, MonoPage::Sel.tab_key());
    settle_all(&mut app, &mut t);
    let r_rect = ensure_visible(&mut app, &mut t, KEY_SEL_ROLLER);
    let scroll_before = app
        .engine()
        .active_tree()
        .node_by_key(KEY_SEL_SCROLL)
        .unwrap()
        .scroll_y;
    let sel_before = app.engine().model().roller.selected;
    let start = Point::new(
        r_rect.x + r_rect.w as i32 / 2,
        r_rect.y + r_rect.h as i32 - 4,
    );
    let end = Point::new(start.x, r_rect.y + 4);
    drag_raw(&mut app, &mut t, start, end);
    assert_ne!(app.engine().model().roller.selected, sel_before);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(KEY_SEL_SCROLL)
            .unwrap()
            .scroll_y,
        scroll_before
    );
    settle_all(&mut app, &mut t);

    // Verify SwipeDismiss on 240x160 (`~230px` wide card > old 120px cap) slides 100% off-screen before unmounting
    let sw_rect = ensure_visible(&mut app, &mut t, KEY_SEL_SWIPE);
    let sc_clip = app
        .engine()
        .active_tree()
        .node_by_key(KEY_SEL_SCROLL)
        .unwrap()
        .clip_rect;
    assert!(sw_rect.w > 200);
    let sw_start = Point::new(
        sw_rect.x + (sw_rect.w * 3 / 4) as i32,
        sw_rect.y + sw_rect.h as i32 / 2,
    );
    drag_raw(
        &mut app,
        &mut t,
        sw_start,
        Point::new(sw_start.x - 100, sw_start.y),
    );
    assert!(app.engine().model().swipe.dismissed);
    let mut cleared_left = false;
    for _ in 0..45 {
        t += 16;
        app.step(InstantMs(t), None, true).unwrap();
        if let Some(node) = app.engine().active_tree().node_by_key(KEY_SEL_SWIPE) {
            if node.layout_rect.right64() <= i64::from(sc_clip.x) {
                cleared_left = true;
            }
        } else {
            break;
        }
    }
    assert!(
        cleared_left && app.engine().model().swipe.is_fully_dismissed(),
        "240x160 SwipeDismiss card must slide completely past left edge before unmounting"
    );

    // Verify CTL SpringCursor aims at 240x160 column 2 (`DMA`) rather than hardcoded 128x64 x=80
    tap_key(&mut app, &mut t, MonoPage::Ctl.tab_key());
    settle_all(&mut app, &mut t);
    let cur_box = ensure_visible(&mut app, &mut t, KEY_CTL_CURSOR);
    tap_key(&mut app, &mut t, KEY_CTL_CURSOR);
    tap_key(&mut app, &mut t, KEY_CTL_CURSOR);
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().cursor_idx, 2);
    let (cur_x, cur_w) = app.engine().model().cursor.span();
    assert!(
        i32::from(cur_x) >= (cur_box.w as i32 * 2 / 3) - 2 && cur_w >= (cur_box.w as u16 / 3) - 8,
        "240x160 SpringCursor on index 2 must highlight third column (`DMA`), got ({cur_x}, {cur_w}) in box {:?}",
        cur_box
    );

    // Verify NAV BottomSheet on 240x160 fits Close Sheet button inside panel without clipping
    tap_key(&mut app, &mut t, MonoPage::Nav.tab_key());
    settle_all(&mut app, &mut t);
    tap_key(&mut app, &mut t, KEY_NAV_OPEN_SHEET);
    settle_all(&mut app, &mut t);
    let sh_panel = app
        .engine()
        .active_tree()
        .node_by_key(liuli_mono_demo::KEY_NAV_SHEET_PANEL)
        .unwrap()
        .layout_rect;
    let sh_close = app
        .engine()
        .active_tree()
        .node_by_key(KEY_NAV_SHEET_CLOSE)
        .unwrap()
        .layout_rect;
    assert!(
        sh_close.bottom64() <= sh_panel.bottom64(),
        "240x160 BottomSheet half detent must not clip Close Sheet button ({sh_close:?} vs {sh_panel:?})"
    );
}

#[test]
fn mono_demo_encoder_and_keypad_edit_segmented_controls_without_helper_buttons() {
    let size = Size::new(128, 64);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::with_profile(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        InputProfile::ENCODER,
        true,
    )
    .unwrap();
    assert_neutral_mono(&app, "encoder-boot");
    let mut t = 16u64;

    // Navigate tabs via Back -> Tab bar -> Adjust(2) to NUM -> Activate!
    step_raw(&mut app, &mut t, Some(RawInput::Back));
    step_raw(&mut app, &mut t, Some(RawInput::Activate));
    step_raw(&mut app, &mut t, Some(RawInput::Adjust(2)));
    step_raw(&mut app, &mut t, Some(RawInput::Activate));
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().page, MonoPage::Num);

    // The 0..=500 SpinBox offers three places; the helper cycles back to units.
    for _ in 0..24 {
        if app.engine().focus().focused_key() == Some(KEY_NUM_SEG) {
            break;
        }
        step_raw(&mut app, &mut t, Some(RawInput::Adjust(1)));
    }
    assert_eq!(app.engine().focus().focused_key(), Some(KEY_NUM_SEG));
    for digit in [2, 1, 0] {
        step_raw(&mut app, &mut t, Some(RawInput::Activate));
        assert_eq!(app.engine().model().spin.cursor_digit, Some(digit));
    }

    // Focus NUM Mode button -> switch to Net sub-mode (`num_sub = 1`: PinInput, Ipv4Input, HexInput)
    while app.engine().focus().focused_key() != Some(KEY_NUM_MODE) {
        step_raw(&mut app, &mut t, Some(RawInput::Adjust(1)));
    }
    step_raw(&mut app, &mut t, Some(RawInput::Activate));
    assert_eq!(app.engine().model().num_sub, 1);

    // Move directly to KEY_NUM_IPV4 (skipping KEY_NUM_SEG!) and edit all 4 octets via pure rotary!
    while app.engine().focus().focused_key() != Some(KEY_NUM_IPV4) {
        step_raw(&mut app, &mut t, Some(RawInput::Adjust(1)));
    }
    let orig_ip = app.engine().model().ipv4.octets;
    step_raw(&mut app, &mut t, Some(RawInput::Activate)); // enter edit (octet 0)
    for delta in [1i16, 2, 3, 4] {
        step_raw(&mut app, &mut t, Some(RawInput::Adjust(delta)));
        step_raw(&mut app, &mut t, Some(RawInput::Activate)); // advance octet, exits on 4th!
    }
    assert!(!app.engine().focus().editing);
    assert_eq!(
        app.engine().model().ipv4.octets,
        [
            orig_ip[0].wrapping_add(1),
            orig_ip[1].wrapping_add(2),
            orig_ip[2].wrapping_add(3),
            orig_ip[3].wrapping_add(4),
        ]
    );

    // Switch to KEYPAD profile and jump to CLK page -> edit DatePicker (Year/Month/Day) via Left/Right/Up/Down!
    app.engine_mut().set_input_profile(InputProfile::KEYPAD);
    step_raw(&mut app, &mut t, Some(RawInput::Back));
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Right)));
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().page, MonoPage::Clk);

    while app.engine().focus().focused_key() != Some(KEY_CLK_DATE) {
        step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Next)));
    }
    let orig_date = app.engine().model().date.date;
    step_raw(&mut app, &mut t, Some(RawInput::Activate)); // enter edit
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Up))); // Year + 1
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Right))); // Month
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Up))); // Month + 1
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Right))); // Day
    step_raw(&mut app, &mut t, Some(RawInput::Nav(NavDir::Down))); // Day - 1
    step_raw(&mut app, &mut t, Some(RawInput::Activate)); // exit edit on final segment!
    settle_all(&mut app, &mut t);
    assert!(!app.engine().focus().editing);
    assert_eq!(app.engine().model().date.date.year, orig_date.year + 1);
}

#[test]
fn mono_demo_tab_bar_keeps_visible_tabs_stationary_and_peeks_next_tab() {
    let size = Size::new(128, 64);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 16u64;

    // 1. Clicking SEL (right of CTL, comfortably visible) keeps TabBar stationary (`scroll_y == 0`)
    let sel_r = app
        .engine()
        .active_tree()
        .node_by_key(MonoPage::Sel.tab_key())
        .unwrap()
        .visible_rect;
    let pt = Point::new(sel_r.x + sel_r.w as i32 / 2, sel_r.y + sel_r.h as i32 / 2);
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: pt,
        }),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: pt,
        }),
    );
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().page, MonoPage::Sel);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(KEY_TAB_BAR)
            .unwrap()
            .scroll_y,
        0
    );

    // 2. Drag TabBar all the way right, then tap VIS (to the right of SEL and comfortably visible):
    //    `scroll_y` must NOT jump back to pin VIS against the right edge!
    drag_raw(&mut app, &mut t, Point::new(120, 6), Point::new(4, 6));
    settle_all(&mut app, &mut t);
    let bar_scroll_before = app
        .engine()
        .active_tree()
        .node_by_key(KEY_TAB_BAR)
        .unwrap()
        .scroll_y;
    let vis_before = app
        .engine()
        .active_tree()
        .node_by_key(MonoPage::Vis.tab_key())
        .unwrap()
        .layout_rect;
    let vis_pt = Point::new(
        vis_before.x + vis_before.w as i32 / 2,
        vis_before.y + vis_before.h as i32 / 2,
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: vis_pt,
        }),
    );
    step_raw(
        &mut app,
        &mut t,
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: vis_pt,
        }),
    );
    settle_all(&mut app, &mut t);
    assert_eq!(app.engine().model().page, MonoPage::Vis);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(KEY_TAB_BAR)
            .unwrap()
            .scroll_y,
        bar_scroll_before,
        "tapping an already-comfortable rightward tab on 128x64 must keep TabBar stationary"
    );
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(MonoPage::Vis.tab_key())
            .unwrap()
            .layout_rect,
        vis_before
    );
}

#[test]
fn mono_demo_headless_cycles_all_pages_without_build_failure() {
    let size = Size::new(128, 64);
    let mut storage = Storage::new();
    let mut app = AppSession::<MonoDemoApp>::new(
        &mut storage,
        MonoDemoModel::for_size(size),
        mono_fonts().unwrap(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = InstantMs(0);
    for &page in &MonoPage::ALL {
        if app.visible_center(page.tab_key()).is_none() {
            now = InstantMs(now.0 + 16);
            app.step(now, Some(RawInput::Back), true).unwrap();
            for _ in 0..MonoPage::ALL.len() {
                if app.visible_center(page.tab_key()).is_some() {
                    break;
                }
                now = InstantMs(now.0 + 16);
                app.step(now, Some(RawInput::Nav(NavDir::Next)), true)
                    .unwrap();
            }
        }
        assert!(app.node_text(page.tab_key()).is_some());
        app.tap_key(&mut now, page.tab_key(), true).unwrap();
        if app.engine().wakeup(now) != NextWakeup::OnEvent {
            app.settle(&mut now, 20, 40, true).unwrap();
        }
        assert_eq!(app.engine().model().page, page);
        assert!(app.engine().build_failure().is_none());
    }
}
