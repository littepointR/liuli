use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_sim::session::AppSession;
#[cfg(feature = "mono-design-system")]
use liuli_widgets::{
    BottomSheet, CollapsingHeader, DrawerSide, NavigationDrawer, SwipeDirection, SwipeDismiss,
    SwipeMode,
};
use liuli_widgets::{
    DEFAULT_PINYIN_DICT, DonutSlice, FixedTextEditor, FormRowSpec, HexInputState, ImeController,
    ImeEvent, InputMode, Marquee, MarqueeMode, MultiLineState, PinInputState, QrCode, QrEcc,
    RollerState, SoftKeyLabels, Theme, ThemedUi, WaveformBuffer, WeekdayRepeatState, form_row,
    multi_line_editor, paint_donut_chart, paint_multi_line_editor, paint_qr_code,
    paint_soft_keyboard, paint_text_box, qr_code, soft_keyboard, soft_keyboard_on_action,
    soft_keyboard_on_nav, text_box, text_box_on_pointer_measured, wizard_steps,
    wizard_steps_on_action,
};

fn test_fonts() -> FontSet<'static> {
    FontSet::new(bold_8x13(), medium_6x10())
}

#[cfg(feature = "mono-design-system")]
fn step_settle<A: App>(session: &mut AppSession<'_, '_, A>, t: &mut u64, steps: u32) {
    for _ in 0..steps {
        *t += 16;
        session.step(InstantMs(*t), None, false).unwrap();
    }
}

#[cfg(feature = "mono-design-system")]
fn drag_line<A: App>(
    session: &mut AppSession<'_, '_, A>,
    t: &mut u64,
    id: PointerId,
    from: Point,
    to: Point,
    frames: i32,
) {
    *t += 16;
    session
        .step(
            InstantMs(*t),
            Some(RawInput::PointerDown { id, pos: from }),
            false,
        )
        .unwrap();
    for i in 1..=frames {
        *t += 16;
        let x = from.x + (to.x - from.x) * i / frames;
        let y = from.y + (to.y - from.y) * i / frames;
        session
            .step(
                InstantMs(*t),
                Some(RawInput::PointerMove {
                    id,
                    pos: Point::new(x, y),
                }),
                false,
            )
            .unwrap();
    }
    *t += 16;
    session
        .step(
            InstantMs(*t),
            Some(RawInput::PointerUp { id, pos: to }),
            false,
        )
        .unwrap();
}

// ============================================================================
// 1. SwipeDismiss: SwipeDirection::{Start, End}, RTL, and RevealActions
// ============================================================================

#[cfg(feature = "mono-design-system")]
#[derive(Clone, Copy)]
struct SwipeModel {
    swipe: SwipeDismiss,
}

#[cfg(feature = "mono-design-system")]
struct SwipeApp;

#[cfg(feature = "mono-design-system")]
#[derive(Clone, Copy)]
enum SwipeMsg {
    Action(UiAction),
    Ptr(PointerEvent),
}

#[cfg(feature = "mono-design-system")]
impl App for SwipeApp {
    type Model = SwipeModel;
    type Msg = SwipeMsg;

    fn view(m: &SwipeModel) -> impl Scene {
        let theme = Theme::MONO_DARK;
        let swipe = m.swipe;
        layout(
            Key(1),
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                    |col| {
                        swipe.view(
                            col,
                            Key(10),
                            NodeProps::new()
                                .size(Length::Px(200), Length::Px(48))
                                .bg(theme.surface)
                                .input(InputSpec::SWIPE_ITEM.with_focusable(true)),
                            |card| {
                                card.button(
                                    Key(11),
                                    NodeProps {
                                        text: TextRef::Static("Item"),
                                        ..theme.secondary_button()
                                    },
                                )
                            },
                        )
                    },
                )
            },
        )
    }

    fn animations(m: &mut SwipeModel, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(Key(10), &mut m.swipe);
    }

    fn on_pointer(_: &SwipeModel, key: Key, ev: PointerEvent) -> Option<SwipeMsg> {
        (key == Key(10)).then_some(SwipeMsg::Ptr(ev))
    }

    fn on_action(_: &SwipeModel, ev: UiAction) -> Option<SwipeMsg> {
        (ev.key == Key(10)).then_some(SwipeMsg::Action(ev))
    }

    fn update(m: &mut SwipeModel, msg: SwipeMsg, now: InstantMs) -> Change {
        match msg {
            SwipeMsg::Ptr(ev) => {
                let (_, ch) = m.swipe.handle_pointer(ev, now);
                ch
            }
            SwipeMsg::Action(act) => {
                let (_, ch) = m.swipe.handle_action(Key(10), act, now);
                ch
            }
        }
    }
}

#[cfg(feature = "mono-design-system")]
#[test]
fn swipe_dismiss_direction_rtl_and_reveal_actions() {
    // 1. SwipeDirection::End allows SwipeRight and ignores SwipeLeft in LTR (rubberband capped, never dismisses)
    let mut s = SwipeDismiss::new(60, 200).with_direction(SwipeDirection::End);
    assert_eq!(
        s.handle_action(
            Key(10),
            UiAction {
                key: Key(10),
                kind: ActionKind::SwipeLeft,
            },
            InstantMs(10),
        )
        .1,
        Change::Unchanged
    );
    let _ = s.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Move,
            rtl: false,
            local: Point::new(20, 20),
            delta: Point::new(-80, 0),
            size: Size::new(200, 48),
        },
        InstantMs(12),
    );
    assert!(
        s.current_permille().abs() <= 60,
        "End/Right direction in LTR must rubberband-clamp left drag (got {})",
        s.current_permille()
    );
    let (ltr_dismissed, _) = s.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Up,
            rtl: false,
            local: Point::new(20, 20),
            delta: Point::new(-80, 0),
            size: Size::new(200, 48),
        },
        InstantMs(20),
    );
    assert!(
        !ltr_dismissed && !s.dismissed,
        "Disallowed direction must never dismiss on release"
    );

    // 2. Under RTL, Start = Right and End = Left
    let mut s_rtl = SwipeDismiss::new(60, 200).with_direction(SwipeDirection::End);
    s_rtl.set_rtl(true);
    let _ = s_rtl.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Move,
            rtl: false,
            local: Point::new(20, 20),
            delta: Point::new(-80, 0),
            size: Size::new(200, 48),
        },
        InstantMs(14),
    );
    assert!(
        s_rtl.current_permille() < -200,
        "End direction in RTL must freely track left drag (got {})",
        s_rtl.current_permille()
    );
    let (rtl_dismissed, _) = s_rtl.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Up,
            rtl: false,
            local: Point::new(20, 20),
            delta: Point::new(-80, 0),
            size: Size::new(200, 48),
        },
        InstantMs(22),
    );
    assert!(
        rtl_dismissed && s_rtl.dismissed,
        "End direction in RTL must dismiss on left release"
    );

    // 3. Raw pointer swipe under SwipeMode::RevealActions settles at reveal detent without dismissing
    let m = SwipeModel {
        swipe: SwipeDismiss::new(60, 200)
            .with_direction(SwipeDirection::Left)
            .with_mode(SwipeMode::RevealActions { reveal_px: 48 }),
    };
    let mut storage = Storage::new();
    let mut app = AppSession::<SwipeApp>::new(
        &mut storage,
        m,
        test_fonts(),
        Size::new(240, 120),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 16u64;
    let rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let from = Point::new(rect.x + 150, rect.y + 24);
    let to = Point::new(rect.x + 70, rect.y + 24);
    drag_line(&mut app, &mut t, PointerId(1), from, to, 4);
    step_settle(&mut app, &mut t, 24);
    let model = app.engine().model();
    assert!(!model.swipe.dismissed, "RevealActions must not dismiss");
    assert!(
        model.swipe.is_revealed(),
        "RevealActions must settle revealed"
    );
    assert_eq!(model.swipe.revealed_direction(), -1);
}

// ============================================================================
// 2. BottomSheet (permille, sync_viewport, max_width, Modeless) & DrawerSide::End
// ============================================================================

#[cfg(feature = "mono-design-system")]
#[derive(Clone, Copy)]
struct OverlayPolicyModel {
    sheet: BottomSheet<3>,
    drawer: NavigationDrawer,
    selected: u8,
}

#[cfg(feature = "mono-design-system")]
struct OverlayPolicyApp;

#[cfg(feature = "mono-design-system")]
#[derive(Clone, Copy)]
enum OverlayPolicyMsg {
    Action(UiAction),
    Ptr(Key, PointerEvent),
}

#[cfg(feature = "mono-design-system")]
impl App for OverlayPolicyApp {
    type Model = OverlayPolicyModel;
    type Msg = OverlayPolicyMsg;

    const ADAPTIVE_LAYOUT: bool = true;

    fn view(m: &OverlayPolicyModel) -> impl Scene {
        let theme = Theme::MONO_DARK;
        let sheet = m.sheet;
        let drawer = m.drawer;
        layout(
            Key(1),
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                let items = [
                    (Key(210), TextRef::Static("A"), IconKind::None),
                    (Key(211), TextRef::Static("B"), IconKind::None),
                ];
                drawer.view(
                    root,
                    [Key(200), Key(201), Key(202), Key(203)],
                    &items,
                    0,
                    theme,
                    |content| {
                        content.column(
                            Key(220),
                            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                            |col| {
                                col.button(
                                    Key(221),
                                    NodeProps {
                                        text: TextRef::Static("Main"),
                                        ..theme.primary_button()
                                    },
                                )
                            },
                        )
                    },
                )?;
                sheet.view(root, [Key(300), Key(301), Key(302)], 0, theme, |panel| {
                    panel.label(
                        Key(303),
                        NodeProps {
                            text: TextRef::Static("SheetBody"),
                            ..theme.caption()
                        },
                    )
                })
            },
        )
    }

    fn animations(m: &mut OverlayPolicyModel, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(Key(300), &mut m.sheet);
        bind(Key(201), &mut m.drawer);
    }

    fn on_pointer(_: &OverlayPolicyModel, key: Key, ev: PointerEvent) -> Option<OverlayPolicyMsg> {
        Some(OverlayPolicyMsg::Ptr(key, ev))
    }

    fn on_action(_: &OverlayPolicyModel, ev: UiAction) -> Option<OverlayPolicyMsg> {
        Some(OverlayPolicyMsg::Action(ev))
    }

    fn update(m: &mut OverlayPolicyModel, msg: OverlayPolicyMsg, now: InstantMs) -> Change {
        match msg {
            OverlayPolicyMsg::Ptr(key, ev) => match key {
                Key(302) => m.sheet.handle_pointer(ev, now),
                Key(200) | Key(202) => m.drawer.handle_pointer(ev, now),
                _ => Change::Unchanged,
            },
            OverlayPolicyMsg::Action(act) => {
                if act.key == Key(221) && act.kind == ActionKind::Activate {
                    m.drawer.set_open(true, now);
                    return Change::View;
                }
                let items = [
                    (Key(210), TextRef::Static("A"), IconKind::None),
                    (Key(211), TextRef::Static("B"), IconKind::None),
                ];
                let ch = m.drawer.handle_action(Key(201), &items, act, now);
                if ch != Change::Unchanged {
                    m.selected = m.drawer.selected as u8;
                    return ch;
                }
                m.sheet.handle_action(Key(300), Key(302), act, now)
            }
        }
    }
}

#[cfg(feature = "mono-design-system")]
#[test]
fn bottom_sheet_permille_modeless_and_drawer_end_policies() {
    let mut sheet = BottomSheet::<3>::from_permille([0, 500, 900], 200, OverlayPolicy::Modeless)
        .with_max_width(360);
    assert_eq!(sheet.spring.detents()[1], 100);
    assert_eq!(sheet.spring.detents()[2], 180);
    sheet.sync_viewport(300, InstantMs(10));
    assert_eq!(sheet.spring.detents()[1], 150);
    assert_eq!(sheet.spring.detents()[2], 270);
    sheet.open_detent(1, InstantMs(10));
    assert!(sheet.open);

    let dismiss_ch = sheet.handle_action(
        Key(300),
        Key(302),
        UiAction {
            key: Key(300),
            kind: ActionKind::Dismiss,
        },
        InstantMs(20),
    );
    assert_eq!(dismiss_ch, Change::Unchanged);
    assert!(sheet.open);

    let drawer = NavigationDrawer::new(120, 280)
        .with_side(DrawerSide::End)
        .with_dismiss_on_scrim(false)
        .with_close_on_select(false);

    let mut storage = Storage::new();
    let app = AppSession::<OverlayPolicyApp>::new(
        &mut storage,
        OverlayPolicyModel {
            sheet,
            drawer,
            selected: 0,
        },
        test_fonts(),
        Size::new(600, 240),
        InstantMs(0),
        true,
    )
    .unwrap();
    let panel_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(301))
        .unwrap()
        .layout_rect;
    assert_eq!(
        panel_rect.w, 360,
        "BottomSheet should honor with_max_width(360)"
    );

    let m_narrow = OverlayPolicyModel {
        sheet: BottomSheet::<3>::new([0, 80, 160], OverlayPolicy::Modal),
        drawer: NavigationDrawer::new(140, 280)
            .with_side(DrawerSide::End)
            .with_dismiss_on_scrim(false)
            .with_close_on_select(false),
        selected: 0,
    };
    let mut storage_n = Storage::new();
    let mut app_n = AppSession::<OverlayPolicyApp>::new(
        &mut storage_n,
        m_narrow,
        test_fonts(),
        Size::new(240, 200),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 16u64;
    // Open drawer by tapping Main button Key(221)
    let btn_r = app_n
        .engine()
        .active_tree()
        .node_by_key(Key(221))
        .unwrap()
        .layout_rect;
    let btn_pos = Point::new(btn_r.x + 8, btn_r.y + 8);
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: btn_pos,
            }),
            false,
        )
        .unwrap();
    t += 16;
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: btn_pos,
            }),
            false,
        )
        .unwrap();
    step_settle(&mut app_n, &mut t, 45);
    let end_rect = app_n
        .engine()
        .active_tree()
        .node_by_key(Key(202))
        .unwrap()
        .layout_rect;
    assert_eq!(
        end_rect.x + end_rect.w as i32,
        240,
        "DrawerSide::End must flush to right edge"
    );
    let item_r = app_n
        .engine()
        .active_tree()
        .node_by_key(Key(211))
        .unwrap()
        .layout_rect;
    let item_pos = Point::new(item_r.x + 12, item_r.y + item_r.h as i32 / 2);
    t += 16;
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: item_pos,
            }),
            false,
        )
        .unwrap();
    t += 16;
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: item_pos,
            }),
            false,
        )
        .unwrap();
    assert!(
        app_n.engine().model().drawer.open,
        "close_on_select=false must keep drawer open"
    );

    // Tapping scrim on left side must NOT close because dismiss_on_scrim=false
    t += 16;
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(16, 80),
            }),
            false,
        )
        .unwrap();
    t += 16;
    app_n
        .step(
            InstantMs(t),
            Some(RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(16, 80),
            }),
            false,
        )
        .unwrap();
    step_settle(&mut app_n, &mut t, 6);
    assert!(
        app_n.engine().model().drawer.open,
        "dismiss_on_scrim=false must keep drawer open when scrim tapped"
    );

    let drag_from = Point::new(end_rect.x + 16, end_rect.y + 80);
    let drag_to = Point::new(end_rect.x + 116, end_rect.y + 80);
    drag_line(&mut app_n, &mut t, PointerId(3), drag_from, drag_to, 4);
    step_settle(&mut app_n, &mut t, 45);
    assert!(
        !app_n.engine().model().drawer.open,
        "Dragging End drawer rightward must close it"
    );
}

// ============================================================================
// 3. ImeController, SoftKeyLabels, soft_keyboard_on_nav/action, text_box_on_pointer_measured
// ============================================================================

#[derive(Clone)]
struct ImeAppModel {
    ctl: ImeController<64>,
    done_count: u8,
}

struct ImeApp;

#[derive(Clone, Copy)]
enum ImeAppMsg {
    Ptr(Key, PointerEvent),
    Act(UiAction),
}

impl App for ImeApp {
    type Model = ImeAppModel;
    type Msg = ImeAppMsg;

    fn view(m: &ImeAppModel) -> impl Scene {
        let theme = Theme::MONO_DARK;
        let ctl = m.ctl.clone();
        layout(
            Key(1),
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(4),
                    |col| {
                        text_box(col, Key(410), &ctl.editor, "Input", theme)?;
                        soft_keyboard(col, Key(411), &ctl.ime, 136, theme)
                    },
                )
            },
        )
    }

    fn paint_model(
        m: &ImeAppModel,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        match key {
            Key(410) => paint_text_box(&m.ctl.editor, props, canvas.state, canvas),
            Key(411) => paint_soft_keyboard(&m.ctl.ime, &DEFAULT_PINYIN_DICT, props, canvas),
            _ => Ok(()),
        }
    }

    fn on_pointer(_: &ImeAppModel, key: Key, ev: PointerEvent) -> Option<ImeAppMsg> {
        Some(ImeAppMsg::Ptr(key, ev))
    }

    fn on_action(_: &ImeAppModel, ev: UiAction) -> Option<ImeAppMsg> {
        Some(ImeAppMsg::Act(ev))
    }

    fn update(m: &mut ImeAppModel, msg: ImeAppMsg, _: InstantMs) -> Change {
        match msg {
            ImeAppMsg::Ptr(Key(411), ev) => {
                let (_ch, done) = m.ctl.on_keyboard_pointer(&DEFAULT_PINYIN_DICT, ev);
                if done {
                    m.done_count += 1;
                }
                Change::View
            }
            ImeAppMsg::Act(act) if act.key == Key(411) => {
                let (_ch, done) = m.ctl.on_keyboard_action(&DEFAULT_PINYIN_DICT, act.kind);
                if done {
                    m.done_count += 1;
                }
                Change::View
            }
            _ => Change::Unchanged,
        }
    }
}

#[test]
fn ime_controller_nav_rotary_labels_and_measured_textbox() {
    let custom = SoftKeyLabels {
        done: "确定",
        space: "空格",
        ..SoftKeyLabels::DEFAULT
    };
    let mut ctl = ImeController::<64>::new(InputMode::ZhPinyin);
    ctl.ime.set_labels(custom);
    assert!(
        ctl.ime
            .key_rect(&DEFAULT_PINYIN_DICT, Size::new(240, 136), "确定")
            .is_some()
    );
    assert!(
        ctl.ime
            .key_rect(&DEFAULT_PINYIN_DICT, Size::new(240, 136), "OK")
            .is_none()
    );

    let q_rect = ctl
        .ime
        .key_rect(&DEFAULT_PINYIN_DICT, Size::new(240, 136), "n")
        .unwrap();
    let q_mid = Point::new(
        q_rect.x + q_rect.w as i32 / 2,
        q_rect.y + q_rect.h as i32 / 2,
    );
    let _ = ctl.on_keyboard_pointer(
        &DEFAULT_PINYIN_DICT,
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: q_mid,
            delta: Point::zero(),
            size: Size::new(240, 136),
        },
    );
    let _ = ctl.on_keyboard_pointer(
        &DEFAULT_PINYIN_DICT,
        PointerEvent {
            phase: PointerPhase::Up,
            rtl: false,
            local: q_mid,
            delta: Point::zero(),
            size: Size::new(240, 136),
        },
    );
    assert_eq!(ctl.ime.code(), "n");
    assert_eq!(ctl.editor.preedit(), "n");
    assert!(ctl.on_textbox_pointer(
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(4, 10),
            delta: Point::zero(),
            size: Size::new(200, 24),
        },
        None,
    ));
    assert!(
        ctl.ime.code().is_empty(),
        "TextBox tap must clear ImeState code"
    );
    assert!(
        ctl.editor.preedit().is_empty(),
        "TextBox tap must clear editor preedit"
    );

    let mut ime = ctl.ime.clone();
    ime.set_mode(InputMode::EnLower);
    assert_eq!(ime.cursor_idx(), 0);
    assert!(soft_keyboard_on_nav(
        &mut ime,
        &DEFAULT_PINYIN_DICT,
        NavDir::Down
    ));
    let row1_idx = ime.cursor_idx();
    assert!(row1_idx > 0);
    assert!(soft_keyboard_on_nav(
        &mut ime,
        &DEFAULT_PINYIN_DICT,
        NavDir::Right
    ));
    assert_eq!(ime.cursor_idx(), row1_idx + 1);
    let ev = soft_keyboard_on_action(&mut ime, &DEFAULT_PINYIN_DICT, ActionKind::Adjust(2));
    assert_eq!(ev, ImeEvent::None);
    assert_eq!(ime.cursor_idx(), row1_idx + 3);
    assert!(!ime.pointer_activated());
    let ev_press = soft_keyboard_on_action(&mut ime, &DEFAULT_PINYIN_DICT, ActionKind::Activate);
    assert!(matches!(ev_press, ImeEvent::Text(TextInput::Commit(_))));

    let fonts = test_fonts();
    let mut ed = FixedTextEditor::<64>::from_text("hello world");
    let full_w = fonts
        .measure_text(
            FontId::Body16,
            "hello ",
            u32::MAX / 4,
            1,
            false,
            TextAlign::Start,
        )
        .size
        .width as i32;
    assert!(text_box_on_pointer_measured(
        &mut ed,
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(8 + full_w, 12),
            delta: Point::zero(),
            size: Size::new(240, 28),
        },
        FontId::Body16,
        &fonts,
    ));
    assert_eq!(ed.cursor(), 6);

    let mut storage = Storage::new();
    let mut app = AppSession::<ImeApp>::new(
        &mut storage,
        ImeAppModel {
            ctl: ImeController::new(InputMode::EnLower),
            done_count: 0,
        },
        fonts,
        Size::new(240, 180),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 16u64;
    let kb_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(411))
        .unwrap()
        .layout_rect;
    assert!(kb_rect.h >= 120);
    app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(app.engine().focus().focused_key(), Some(Key(411)));
    t += 16;
    app.step(InstantMs(t), Some(RawInput::Activate), false)
        .unwrap();
    t += 16;
    app.step(InstantMs(t), Some(RawInput::Adjust(6)), false)
        .unwrap();
    assert_eq!(app.engine().model().ctl.ime.cursor_idx(), 6);
    t += 16;
    app.step(InstantMs(t), Some(RawInput::Activate), false)
        .unwrap();
    t += 16;
    app.step(InstantMs(t), Some(RawInput::Adjust(1)), false)
        .unwrap();
    assert_eq!(app.engine().model().ctl.ime.cursor_idx(), 7);
    t += 16;
    app.step(InstantMs(t), Some(RawInput::Activate), false)
        .unwrap();
    assert_eq!(app.engine().model().ctl.editor.text(), "qw");
}

// ============================================================================
// 4. RollerState, MultiLineState, Cell Hit-Testing, Marquee, Waveform, Donut, QR, HMI, CollapsingHeader
// ============================================================================

#[test]
fn roller_multiline_and_exact_cell_hit_testing() {
    let mut roller = RollerState::new(&["A", "B", "C"], 0, true);
    assert!(!roller.handle_action(ActionKind::Activate));
    assert_eq!(roller.selected, 0);
    assert!(roller.handle_action(ActionKind::Adjust(1)));
    assert_eq!(roller.selected, 1);

    let mut mle = MultiLineState::<64>::from_text("ab");
    assert!(mle.apply_text(TextInput::Compose("ni")));
    assert_eq!(mle.text(), "abni");
    assert_eq!(mle.preedit_range(), Some((2, 4)));
    assert!(!mle.on_action(UiAction {
        key: Key(1),
        kind: ActionKind::Dismiss,
    }));
    assert_eq!(
        mle.text(),
        "abni",
        "Dismiss must not delete committed/composing text"
    );
    assert!(mle.apply_text(TextInput::Cancel));
    assert_eq!(mle.text(), "ab");
    assert_eq!(mle.preedit_range(), None);

    let fonts = test_fonts();
    let w_a = fonts
        .measure_text(
            FontId::Body16,
            "a",
            u32::MAX / 4,
            1,
            false,
            TextAlign::Start,
        )
        .size
        .width as i32;
    assert!(mle.on_pointer_measured(
        Size::new(180, 60),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(6 + w_a, 10),
            delta: Point::zero(),
            size: Size::new(180, 60),
        },
        FontId::Body16,
        &fonts,
    ));
    assert_eq!(mle.cursor(), 1);

    let mut pin = PinInputState::<4>::new(false);
    // Width 120 => gap = 6, cell_w = 25, stride = 31 => x=27 is inside gap
    assert!(
        !pin.on_pointer(
            Size::new(120, 28),
            PointerEvent {
                phase: PointerPhase::Down,
                rtl: false,
                local: Point::new(27, 14),
                delta: Point::zero(),
                size: Size::new(120, 28),
            }
        ),
        "PinInput click in inter-cell gap must be ignored"
    );
    assert!(pin.on_pointer(
        Size::new(120, 28),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(10, 14),
            delta: Point::zero(),
            size: Size::new(120, 28),
        }
    ));
    assert_eq!(pin.len(), 1);

    let mut hex = HexInputState::new(0x1234, 4);
    assert!(
        !hex.on_pointer(
            Size::new(120, 28),
            PointerEvent {
                phase: PointerPhase::Down,
                rtl: false,
                local: Point::new(8, 14),
                delta: Point::zero(),
                size: Size::new(120, 28),
            }
        ),
        "HexInput click on 0x prefix must be ignored"
    );
    // width=120 => pad=6, cell_w=(120-12)/6=18, x0=6 => nib_x0=42, nibble 1=[60..78)
    assert!(hex.on_pointer(
        Size::new(120, 28),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(65, 14),
            delta: Point::zero(),
            size: Size::new(120, 28),
        }
    ));
    assert_eq!(hex.active_nibble, 1);

    let mut rep = WeekdayRepeatState::new(Default::default());
    // width=140 => gap=3, cell_w=(140-18)/7=17, stride=20 => x=18 is inside gap
    assert!(
        !rep.on_pointer(
            Size::new(140, 24),
            PointerEvent {
                phase: PointerPhase::Down,
                rtl: false,
                local: Point::new(18, 12),
                delta: Point::zero(),
                size: Size::new(140, 24),
            }
        ),
        "WeekdayRepeat click in inter-cell gap must be ignored"
    );
    assert!(rep.on_pointer(
        Size::new(140, 24),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(25, 12),
            delta: Point::zero(),
            size: Size::new(140, 24),
        }
    ));
    assert!(rep.mask.has(1));
}

#[derive(Clone, Copy)]
struct MiscWidgetsModel {
    marquee: Marquee,
    mle: MultiLineState<64>,
    wizard_step: u8,
}

struct MiscWidgetsApp;

impl App for MiscWidgetsApp {
    type Model = MiscWidgetsModel;
    type Msg = ();

    fn on_action(_: &MiscWidgetsModel, _: UiAction) -> Option<()> {
        None
    }

    fn update(_: &mut MiscWidgetsModel, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &MiscWidgetsModel) -> impl Scene {
        let mut theme = Theme::MONO_DARK;
        theme.motion.reduced = true;
        let marquee = m.marquee;
        let mle = m.mle;
        let wizard_step = m.wizard_step;
        layout(
            Key(1),
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(4),
                    |col| {
                        liuli_widgets::marquee_label(
                            col,
                            Key(500),
                            NodeProps {
                                text: TextRef::Static("Hi"),
                                font: FontId::Small12,
                                width: Length::Content,
                                height: Length::Content,
                                ..theme.caption()
                            },
                            &marquee,
                        )?;
                        ThemedUi::new(col, theme).marquee_label(
                            Key(501),
                            TextRef::Static(
                                "Very long overflowing marquee line that should stay static",
                            ),
                            &marquee,
                        )?;
                        form_row(
                            col,
                            510,
                            FormRowSpec::new(TextRef::Static("Baud"))
                                .with_value_text("115200")
                                .with_compact(true),
                            theme,
                            |_| Ok(()),
                        )?;
                        wizard_steps(col, Key(520), &["A", "B", "C"], wizard_step, 24, theme)?;
                        multi_line_editor(col, Key(530), Length::Fill(1), 40, &mle, theme)?;
                        let qr = QrCode::encode_bytes(b"LIULI", QrEcc::Low).unwrap();
                        qr_code(col, Key(540), &qr, 40, theme)?;
                        col.custom(
                            Key(550),
                            NodeProps::new()
                                .size(Length::Px(160), Length::Px(80))
                                .bg(theme.surface)
                                .fg(theme.text)
                                .accent(theme.accent),
                        )
                    },
                )
            },
        )
    }

    fn paint_model(
        m: &MiscWidgetsModel,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        match key {
            Key(530) => paint_multi_line_editor(
                &m.mle,
                props,
                PaintState {
                    focused: true,
                    ..PaintState::default()
                },
                canvas,
            ),
            Key(540) => {
                let qr = QrCode::encode_bytes(b"LIULI", QrEcc::Low).unwrap();
                paint_qr_code(&qr, 2, props, canvas)
            }
            Key(550) => paint_donut_chart(
                &[
                    DonutSlice {
                        label: "CPU",
                        value: 70,
                        color: props.accent,
                    },
                    DonutSlice {
                        label: "MEM",
                        value: 30,
                        color: props.fg,
                    },
                ],
                55,
                "70%",
                props,
                canvas,
            ),
            _ => Ok(()),
        }
    }
}

#[test]
fn marquee_charts_qr_formrow_wizard_and_collapsing_header() {
    let mut marquee = Marquee::new().with_mode(MarqueeMode::Always);
    marquee.set_focused(true, InstantMs(0));
    marquee.set_overflow(80, InstantMs(0));

    let mut mle = MultiLineState::from_text("hi");
    mle.apply_text(TextInput::Compose("xy"));

    let mut storage = Storage::new();
    let app = AppSession::<MiscWidgetsApp>::new(
        &mut storage,
        MiscWidgetsModel {
            marquee,
            mle,
            wizard_step: 1,
        },
        test_fonts(),
        Size::new(240, 260),
        InstantMs(0),
        true,
    )
    .unwrap();
    let tree = app.engine().active_tree();
    let mq_short = tree.node_by_key(Key(500)).unwrap().layout_rect;
    assert!(
        mq_short.w < 40,
        "Marquee Length::Content static text should measure intrinsically (got {})",
        mq_short.w
    );
    assert!(
        tree.node_by_key(Key(501)).unwrap().props.reduced_motion(),
        "ThemedUi::marquee_label should propagate reduced motion flag"
    );
    assert!(
        tree.node_by_key(Key(517)).is_some(),
        "FormRowSpec::value_text must mount at base_key + 7"
    );
    let donut_rect = tree.node_by_key(Key(550)).unwrap().layout_rect;
    let bg_px = app
        .screen()
        .pixel((donut_rect.x + 150) as u32, (donut_rect.y + 70) as u32);
    let mut legend_ink = false;
    for y in (donut_rect.y + 2)..(donut_rect.y + 42) {
        for x in (donut_rect.x + 88)..(donut_rect.x + 152) {
            if app.screen().pixel(x as u32, y as u32) != bg_px {
                legend_ink = true;
                break;
            }
        }
    }
    assert!(
        legend_ink,
        "Donut chart wide layout should render non-empty DonutSlice labels in legend"
    );

    let mut wave = WaveformBuffer::<16>::new();
    wave.push(40);
    let r0 = wave.revision();
    wave.decay_peak(5);
    assert_ne!(wave.revision(), r0);
    assert_eq!(wave.peak_hold, 35);

    let mut step = 0u8;
    assert!(wizard_steps_on_action(
        UiAction {
            key: Key(520),
            kind: ActionKind::Adjust(2)
        },
        3,
        &mut step
    ));
    assert_eq!(step, 2);
    assert!(wizard_steps_on_action(
        UiAction {
            key: Key(520),
            kind: ActionKind::SetValue(1)
        },
        3,
        &mut step
    ));
    assert_eq!(step, 1);

    #[cfg(feature = "mono-design-system")]
    {
        let mut hdr = CollapsingHeader::new(24, 48);
        assert!(hdr.handle_action(ActionKind::Activate));
        assert_eq!(hdr.current_height(), 24);
        assert!(hdr.handle_action(ActionKind::Adjust(-1)));
        assert_eq!(hdr.current_height(), 32);
    }
}

#[cfg(feature = "interactive-overlays")]
#[test]
fn r2_themed_ui_proximity_hover_and_wizard_steps_keypad_actions() {
    use core::sync::atomic::{AtomicBool, Ordering};
    use liuli_widgets::{ButtonVariant, ComponentParts, InteractionStyle};

    static SAW_PROXIMITY_HOVER: AtomicBool = AtomicBool::new(false);
    SAW_PROXIMITY_HOVER.store(false, Ordering::SeqCst);

    fn paint_prox(
        _: PaintPart,
        _: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        if canvas.hover_origin().is_some() {
            SAW_PROXIMITY_HOVER.store(true, Ordering::SeqCst);
        }
        Ok(PaintOverride::Default)
    }
    static PROX_PAINTER: PartPainter = PartPainter(paint_prox);

    struct ProxApp;
    impl App for ProxApp {
        type Model = u8;
        type Msg = UiAction;
        fn update(step: &mut u8, msg: UiAction, _: InstantMs) -> Change {
            if msg.key == Key(20) && wizard_steps_on_action(msg, 4, step) {
                Change::View
            } else {
                Change::Unchanged
            }
        }
        fn on_action(_: &u8, action: UiAction) -> Option<UiAction> {
            Some(action)
        }
        fn view(step: &u8) -> impl Scene {
            let theme = Theme::DARK
                .with_interaction(InteractionStyle::DARK.with_proximity_radius(60))
                .with_parts(
                    ComponentParts::DEFAULT
                        .with_button(WidgetPartStyle::new().with_painter(Some(&PROX_PAINTER))),
                );
            let s = *step;
            layout(
                Key(1),
                NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                move |ui| {
                    ui.column(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(8),
                        move |col| {
                            let mut tui = ThemedUi::new(col, &theme);
                            tui.button(Key(10), "Prox", IconKind::None, ButtonVariant::Secondary)?;
                            wizard_steps(col, Key(20), &["A", "B", "C", "D"], s, 28, &theme)
                        },
                    )
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut app = AppSession::<ProxApp>::new(
        &mut storage,
        1,
        test_fonts(),
        Size::new(240, 160),
        InstantMs(0),
        true,
    )
    .unwrap();
    let btn_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    app.step(
        InstantMs(16),
        Some(RawInput::PointerHover {
            id: PointerId(1),
            pos: Point::new(btn_rect.x + 8, btn_rect.y + btn_rect.h as i32 + 18),
        }),
        false,
    )
    .unwrap();
    assert!(
        SAW_PROXIMITY_HOVER.load(Ordering::SeqCst),
        "ThemedUi proximity hover must register with interactive-overlays without mono-design-system"
    );

    // Tab to wizard_steps (Key(20)) in KEYPAD profile, activate edit mode, and step Right/Left.
    app.engine_mut().set_input_profile(InputProfile::KEYPAD);
    for _ in 0..4 {
        app.step(InstantMs(32), Some(RawInput::Nav(NavDir::Next)), false)
            .unwrap();
        if app.engine().focus().focused_key() == Some(Key(20)) {
            break;
        }
    }
    assert_eq!(app.engine().focus().focused_key(), Some(Key(20)));
    app.step(InstantMs(48), Some(RawInput::Activate), false)
        .unwrap();
    assert!(app.engine().focus().editing);
    app.step(InstantMs(64), Some(RawInput::Nav(NavDir::Right)), false)
        .unwrap();
    assert_eq!(*app.engine().model(), 2);
    app.step(InstantMs(80), Some(RawInput::Nav(NavDir::Left)), false)
        .unwrap();
    assert_eq!(*app.engine().model(), 1);
}
