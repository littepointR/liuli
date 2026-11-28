#![cfg(feature = "design-system")]

use core::num::NonZeroU16;
use liuli::prelude::*;
use liuli_sim::screen::MemoryScreen;
use liuli_widgets::*;

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/liuli-settings/assets/settings.lf4");

struct WidgetModel {
    viewport: Size,
    header: CollapsingHeader,
    refresh: PullToRefresh,
    glow: OverscrollGlow,
    heights: HeightCache<16>,
    scroll_offset: i32,
    dropdown: DropdownState,
    sheet: BottomSheet<3>,
    drawer: NavigationDrawer,
    swipe: SwipeDismiss,
    font: FontId,
    clicks: u16,
    pre_scroll_calls: u32,
    overscroll_calls: u32,
    scroll_updates: u32,
}

impl WidgetModel {
    fn for_size(viewport: Size, font: FontId) -> Self {
        let mut heights = HeightCache::new(NonZeroU16::new(32).unwrap());
        heights.set_height(1, 56);
        heights.set_height(3, 48);
        Self {
            viewport,
            header: CollapsingHeader::new(36, 92),
            refresh: PullToRefresh::new(28, 64),
            glow: OverscrollGlow::new(),
            heights,
            scroll_offset: 0,
            dropdown: DropdownState::new(0),
            sheet: BottomSheet::new([0, 150, 300], OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(168, 480),
            swipe: SwipeDismiss::new(40, 180),
            font,
            clicks: 0,
            pre_scroll_calls: 0,
            overscroll_calls: 0,
            scroll_updates: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum WidgetMsg {
    RippleClick,
    FinishRefresh,
    OpenSheet(usize),
    CloseSheet,
    ToggleDrawer,
    Pointer(Key, PointerEvent),
    Action(UiAction),
}

const KEY_ROOT: Key = Key(1);
const KEY_NAV_WRAP: Key = Key(10);
const KEY_NAV_OVERLAY: Key = Key(11);
const KEY_NAV_PANEL: Key = Key(12);
const KEY_NAV_CONTENT: Key = Key(13);
const KEY_HEADER: Key = Key(20);
const KEY_RIPPLE_BTN: Key = Key(21);
const KEY_DD_TRIGGER: Key = Key(30);
const KEY_DD_PORTAL: Key = Key(31);
const KEY_DD_LIST: Key = Key(32);
const DD_ITEM_BASE: u32 = 40;
const KEY_SHEET_OV: Key = Key(60);
const KEY_SHEET_PANEL: Key = Key(61);
const KEY_SHEET_HANDLE: Key = Key(62);
const KEY_REFRESH_ROW: Key = Key(70);
const KEY_REFRESH_LBL: Key = Key(71);
const KEY_LIST: Key = Key(80);
const KEY_LIST_TOP: Key = Key(81);
const KEY_LIST_BOT: Key = Key(82);
const KEY_SWIPE_CARD: Key = Key(90);
const KEY_SWIPE_LBL: Key = Key(91);
const KEY_SHEET_BTN: Key = Key(92);

const NAV_ITEMS: &[(Key, TextRef, IconKind)] = &[
    (Key(101), TextRef::Static("Overview"), IconKind::Gauge),
    (Key(102), TextRef::Static("Inputs"), IconKind::Sliders),
    (Key(103), TextRef::Static("Alerts"), IconKind::Bell),
];

const DD_OPTIONS: &[TextRef] = &[
    TextRef::Static("Compact"),
    TextRef::Static("Regular"),
    TextRef::Static("Large Font"),
];

struct WidgetSuiteApp;

impl App for WidgetSuiteApp {
    type Model = WidgetModel;
    type Msg = WidgetMsg;

    const NESTED_SCROLL: bool = true;

    fn animations(model: &mut Self::Model, visit: &mut dyn FnMut(Key, &mut dyn Animation)) {
        visit(KEY_REFRESH_ROW, &mut model.refresh);
        visit(KEY_LIST, &mut model.glow);
        visit(KEY_SHEET_OV, &mut model.sheet);
        visit(KEY_NAV_OVERLAY, &mut model.drawer);
        visit(KEY_SWIPE_CARD, &mut model.swipe);
    }

    fn on_pre_scroll(
        model: &mut Self::Model,
        scroll_key: Key,
        delta: i32,
        _phase: ScrollPhase,
        _now: InstantMs,
    ) -> (i32, Change) {
        if scroll_key != KEY_LIST {
            return (0, Change::Unchanged);
        }
        model.pre_scroll_calls += 1;
        model.header.on_pre_scroll(delta, model.scroll_offset)
    }

    fn on_overscroll(
        model: &mut Self::Model,
        scroll_key: Key,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if scroll_key != KEY_LIST {
            return Change::Unchanged;
        }
        model.overscroll_calls += 1;
        let (triggered, c1) = model
            .refresh
            .on_overscroll(unconsumed_delta, at_end, phase, now);
        let c2 = model
            .glow
            .on_overscroll(unconsumed_delta, at_end, phase, now);
        if triggered || c1 == Change::View || c2 == Change::View {
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn on_scroll_update(model: &mut Self::Model, update: ScrollUpdate, _now: InstantMs) -> Change {
        if update.key == KEY_LIST {
            model.scroll_updates += 1;
            model.scroll_offset = update.offset;
        }
        Change::Unchanged
    }

    fn on_scroll(_model: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
        let _ = (key, offset);
        None
    }

    fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        if key == KEY_SWIPE_CARD || key == KEY_SHEET_HANDLE {
            Some(WidgetMsg::Pointer(key, ev))
        } else {
            None
        }
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        if event.key == KEY_RIPPLE_BTN && event.kind == ActionKind::Activate {
            return Some(WidgetMsg::RippleClick);
        }
        if event.key == KEY_SHEET_BTN && event.kind == ActionKind::Activate {
            return Some(WidgetMsg::OpenSheet(1));
        }
        Some(WidgetMsg::Action(event))
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            WidgetMsg::RippleClick => {
                model.clicks += 1;
                Change::View
            }
            WidgetMsg::FinishRefresh => {
                model.refresh.finish_refresh(now);
                Change::View
            }
            WidgetMsg::OpenSheet(d) => {
                model.sheet.open_detent(d, now);
                Change::View
            }
            WidgetMsg::CloseSheet => {
                model.sheet.close(now);
                Change::View
            }
            WidgetMsg::ToggleDrawer => {
                model.drawer.set_open(!model.drawer.open, now);
                Change::View
            }
            WidgetMsg::Pointer(key, ev) => match key {
                KEY_SWIPE_CARD => model.swipe.handle_pointer(ev, now).1,
                KEY_SHEET_HANDLE => model.sheet.handle_pointer(ev, now),
                _ => Change::Unchanged,
            },
            WidgetMsg::Action(act) => {
                if act.kind == ActionKind::Dismiss && model.drawer.open {
                    model.drawer.set_open(false, now);
                    return Change::View;
                }
                let (c_dd, _) = anchored_dropdown_action(
                    &mut model.dropdown,
                    act,
                    KEY_DD_TRIGGER,
                    KEY_DD_PORTAL,
                    DD_ITEM_BASE,
                    DD_OPTIONS.len(),
                );
                if c_dd == Change::View {
                    return Change::View;
                }
                if model
                    .sheet
                    .handle_action(KEY_SHEET_OV, KEY_SHEET_HANDLE, act, now)
                    == Change::View
                {
                    return Change::View;
                }
                if model
                    .drawer
                    .handle_action(KEY_NAV_OVERLAY, NAV_ITEMS, act, now)
                    == Change::View
                {
                    return Change::View;
                }
                model.swipe.handle_action(KEY_SWIPE_CARD, act, now).1
            }
        }
    }

    fn paint_model(
        model: &Self::Model,
        key: Key,
        _props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == KEY_LIST {
            let (top, bot) = model.glow.intensity();
            paint_overscroll_glow(canvas, canvas.size(), rgb8(32, 160, 250), top, bot)?;
        }
        Ok(())
    }

    fn view(model: &Self::Model) -> impl Scene {
        let mut theme = Theme::DARK;
        theme.typography.body = model.font;
        theme.font = model.font;
        let vw = model.viewport.width as u16;
        let list_vp = (model.viewport.height.saturating_sub(210)).clamp(100, 320) as u16;
        layout(
            KEY_ROOT,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                bg: Some(theme.background),
                ..NodeProps::new()
            },
            move |root| {
                model.drawer.view(
                    root,
                    [
                        KEY_NAV_WRAP,
                        KEY_NAV_OVERLAY,
                        KEY_NAV_PANEL,
                        KEY_NAV_CONTENT,
                    ],
                    NAV_ITEMS,
                    vw,
                    theme,
                    |content| {
                        model.header.view(
                            content,
                            KEY_HEADER,
                            NodeProps {
                                width: Length::Fill(1),
                                padding: EdgeInsets::all(6),
                                gap: 4,
                                bg: Some(theme.surface),
                                ..NodeProps::new()
                            },
                            |hdr, _collapse_p| {
                                let ripple_btn = with_ink_ripple(
                                    NodeProps {
                                        text: TextRef::Static("Ripple"),
                                        width: Length::Fill(1),
                                        height: Length::Px(32),
                                        ..theme.primary_button()
                                    },
                                    theme.on_accent,
                                    160,
                                );
                                hdr.button(KEY_RIPPLE_BTN, ripple_btn)
                            },
                        )?;

                        model.refresh.indicator_view(
                            content,
                            KEY_REFRESH_ROW,
                            KEY_REFRESH_LBL,
                            TextRef::Static("Pull"),
                            TextRef::Static("Loading"),
                            theme,
                        )?;

                        anchored_dropdown(
                            content,
                            [KEY_DD_TRIGGER, KEY_DD_PORTAL, KEY_DD_LIST],
                            DD_ITEM_BASE,
                            DD_OPTIONS,
                            model.dropdown,
                            vw,
                            theme,
                        )?;

                        content.button(
                            KEY_SHEET_BTN,
                            NodeProps {
                                text: TextRef::Static("Open Sheet"),
                                width: Length::Fill(1),
                                height: Length::Px(30),
                                ..theme.secondary_button()
                            },
                        )?;

                        model.swipe.view(
                            content,
                            KEY_SWIPE_CARD,
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Px(34),
                                padding: EdgeInsets::all(6),
                                bg: Some(theme.surface_alt),
                                radius: theme.radius,
                                focusable: true,
                                ..NodeProps::new()
                            },
                            |card| {
                                card.label(
                                    KEY_SWIPE_LBL,
                                    NodeProps {
                                        text: TextRef::Static("Swipe Item"),
                                        fg: theme.text,
                                        font: theme.font,
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )?;

                        variable_virtual_list(
                            content,
                            [KEY_LIST, KEY_LIST_TOP, KEY_LIST_BOT],
                            12,
                            &model.heights,
                            model.scroll_offset,
                            list_vp,
                            ScrollPolicy::FREE,
                            |list, idx, rh| {
                                list.button(
                                    Key(500 + idx),
                                    NodeProps {
                                        width: Length::Fill(1),
                                        height: Length::Px(u32::from(rh)),
                                        text: if idx % 2 == 0 {
                                            TextRef::Static("Item Row")
                                        } else {
                                            TextRef::Static("Tall Variable Row")
                                        },
                                        bg: Some(theme.surface),
                                        fg: theme.text,
                                        font: theme.font,
                                        focusable: true,
                                        clickable: true,
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )?;

                        model.sheet.view(
                            content,
                            [KEY_SHEET_OV, KEY_SHEET_PANEL, KEY_SHEET_HANDLE],
                            vw,
                            theme,
                            |sheet_body| {
                                sheet_body.label(
                                    Key(63),
                                    NodeProps {
                                        text: TextRef::Static("Sheet Content"),
                                        fg: theme.text,
                                        font: theme.font,
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )
                    },
                )
            },
        )
    }
}

fn rect_mid(r: Rect) -> Point {
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

#[test]
fn responsive_viewports_fonts_and_design_system_widgets_render_cleanly() {
    for (size, font, expected_wide) in [
        (Size::new(240, 536), FontId::Body16, false),
        (Size::new(800, 480), FontId::Title20, true),
    ] {
        let mut storage = Storage::new();
        let font_set = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
        let mut engine = Engine::<WidgetSuiteApp>::new_in_place_with_focus(
            &mut storage,
            WidgetModel::for_size(size, font),
            font_set,
            Rect::new(0, 0, size.width, size.height),
            InstantMs(0),
            InitialFocusRing::Visible,
        )
        .unwrap();

        let mut screen = MemoryScreen::new(size.width, size.height);
        let mut scratch = vec![0u16; size.width as usize * 8];
        engine.present(&mut screen, &mut scratch).unwrap();
        let before_words = screen.words().to_vec();

        // Check NavigationDrawer layout mode adapts to viewport width
        let tree = engine.active_tree();
        assert_eq!(
            tree.node_by_key(KEY_NAV_WRAP).unwrap().kind,
            if expected_wide {
                NodeKind::Row
            } else {
                NodeKind::Stack
            }
        );
        assert_eq!(tree.node_by_key(KEY_NAV_PANEL).is_some(), expected_wide);

        // Hover & press ripple button
        let btn_r = tree.node_by_key(KEY_RIPPLE_BTN).unwrap().layout_rect;
        engine
            .dispatch(
                RawInput::PointerHover {
                    id: PointerId(1),
                    pos: rect_mid(btn_r),
                },
                InstantMs(10),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(btn_r.x + 12, btn_r.y + 10),
                },
                InstantMs(20),
                false,
            )
            .unwrap();
        engine.try_advance(InstantMs(60), false).unwrap();
        engine.present(&mut screen, &mut scratch).unwrap();
        assert_ne!(screen.words(), &before_words[..]);

        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(1),
                    pos: rect_mid(btn_r),
                },
                InstantMs(70),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().clicks, 1);

        // Drag virtual list upward -> CollapsingHeader consumes first 56 px before scroll
        let list_r = engine
            .active_tree()
            .node_by_key(KEY_LIST)
            .unwrap()
            .layout_rect;
        let drag_x = list_r.x + (list_r.w / 2) as i32;
        let drag_y = list_r.y + (list_r.h / 2) as i32;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(2),
                    pos: Point::new(drag_x, drag_y),
                },
                InstantMs(100),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(2),
                    pos: Point::new(drag_x, drag_y - 70),
                },
                InstantMs(130),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(2),
                    pos: Point::new(drag_x, drag_y - 70),
                },
                InstantMs(150),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().header.current_height(), 36);
        assert!(engine.model().pre_scroll_calls > 0);
        assert!(engine.model().scroll_updates > 0);

        // Open anchored dropdown + test rotary Adjust + close via portal Dismiss
        let dd_r = engine
            .active_tree()
            .node_by_key(KEY_DD_TRIGGER)
            .unwrap()
            .layout_rect;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(3),
                    pos: rect_mid(dd_r),
                },
                InstantMs(200),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(3),
                    pos: rect_mid(dd_r),
                },
                InstantMs(220),
                false,
            )
            .unwrap();
        assert!(engine.model().dropdown.open);
        assert!(engine.active_tree().node_by_key(KEY_DD_PORTAL).is_some());

        // Select second option cleanly
        let opt1 = engine
            .active_tree()
            .node_by_key(Key(DD_ITEM_BASE + 1))
            .unwrap()
            .layout_rect;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(4),
                    pos: rect_mid(opt1),
                },
                InstantMs(240),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(4),
                    pos: rect_mid(opt1),
                },
                InstantMs(260),
                false,
            )
            .unwrap();
        assert!(!engine.model().dropdown.open);
        assert_eq!(engine.model().dropdown.selected, 1);

        // Keyboard + rotary Adjust flow on anchored_dropdown: Nav -> Activate (open) -> Adjust (next item) -> Activate (pick option 2)
        for step in 0..24 {
            if engine.focus().focused_key() == Some(KEY_DD_TRIGGER) {
                break;
            }
            engine
                .dispatch(RawInput::Nav(NavDir::Next), InstantMs(270 + step), false)
                .unwrap();
        }
        assert_eq!(engine.focus().focused_key(), Some(KEY_DD_TRIGGER));
        engine
            .dispatch(RawInput::Activate, InstantMs(295), false)
            .unwrap();
        assert!(engine.model().dropdown.open);
        for step in 0..8 {
            if engine.focus().focused_key() == Some(Key(DD_ITEM_BASE + 2)) {
                break;
            }
            engine
                .dispatch(RawInput::Adjust(1), InstantMs(300 + step), false)
                .unwrap();
        }
        assert_eq!(engine.focus().focused_key(), Some(Key(DD_ITEM_BASE + 2)));
        engine
            .dispatch(RawInput::Activate, InstantMs(310), false)
            .unwrap();
        assert!(!engine.model().dropdown.open);
        assert_eq!(engine.model().dropdown.selected, 2);

        // Open BottomSheet detent 1 -> Nav focus handle -> Activate (edit) -> rotary Adjust to detent 2 -> Back dismisses
        engine
            .try_message(WidgetMsg::OpenSheet(1), InstantMs(320), false)
            .unwrap();
        assert!(engine.model().sheet.open);
        for t in (336..=600).step_by(16) {
            engine.try_advance(InstantMs(t), false).unwrap();
        }
        assert!(engine.active_tree().node_by_key(KEY_SHEET_PANEL).is_some());
        for step in 0..32 {
            if engine.focus().focused_key() == Some(KEY_SHEET_HANDLE) {
                break;
            }
            engine
                .dispatch(RawInput::Nav(NavDir::Next), InstantMs(605 + step), false)
                .unwrap();
        }
        assert_eq!(engine.focus().focused_key(), Some(KEY_SHEET_HANDLE));
        engine
            .dispatch(RawInput::Activate, InstantMs(638), false)
            .unwrap();
        engine
            .dispatch(RawInput::Adjust(1), InstantMs(639), false)
            .unwrap();
        assert_eq!(engine.model().sheet.spring.active_detent(), 2);
        engine
            .dispatch(RawInput::Back, InstantMs(640), false)
            .unwrap();
        engine
            .dispatch(RawInput::Back, InstantMs(642), false)
            .unwrap();
        assert!(!engine.model().sheet.open);

        // SwipeDismiss horizontal drag + settle unmount
        let sw_r = engine
            .active_tree()
            .node_by_key(KEY_SWIPE_CARD)
            .unwrap()
            .layout_rect;
        let sc = rect_mid(sw_r);
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(5),
                    pos: sc,
                },
                InstantMs(700),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(5),
                    pos: Point::new(sc.x + 65, sc.y),
                },
                InstantMs(720),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(5),
                    pos: Point::new(sc.x + 65, sc.y),
                },
                InstantMs(740),
                false,
            )
            .unwrap();
        assert!(engine.model().swipe.dismissed);
        for t in (756..=1500).step_by(16) {
            engine.try_advance(InstantMs(t), false).unwrap();
        }
        assert!(engine.model().swipe.is_fully_dismissed());
        assert!(engine.active_tree().node_by_key(KEY_SWIPE_CARD).is_none());

        // Narrow mode NavigationDrawer opens as overlay modal cleanly
        if !expected_wide {
            engine
                .try_message(WidgetMsg::ToggleDrawer, InstantMs(1520), false)
                .unwrap();
            assert!(engine.model().drawer.open);
            assert!(engine.active_tree().node_by_key(KEY_NAV_PANEL).is_some());
            engine
                .dispatch(RawInput::Back, InstantMs(1540), false)
                .unwrap();
            assert!(!engine.model().drawer.open);
        }

        let _ = WidgetMsg::FinishRefresh;
        let _ = WidgetMsg::CloseSheet;
    }
}

#[test]
fn pull_to_refresh_and_overscroll_glow_trigger_and_decay() {
    let mut ptr = PullToRefresh::new(24, 60);
    let mut glow = OverscrollGlow::new();

    let (trig1, _) = ptr.on_overscroll(-14, false, ScrollPhase::Move, InstantMs(10));
    assert!(!trig1);
    assert_eq!(ptr.pull_px(), 14);
    glow.on_overscroll(-14, false, ScrollPhase::Move, InstantMs(10));
    assert!(glow.intensity().0 > 0);

    let (trig2, _) = ptr.on_overscroll(-20, false, ScrollPhase::Move, InstantMs(20));
    assert!(!trig2);
    assert!(ptr.pull_px() >= 24);

    let (triggered, _) = ptr.on_overscroll(0, false, ScrollPhase::Release, InstantMs(30));
    assert!(triggered);
    assert!(ptr.is_refreshing());
    glow.on_overscroll(0, false, ScrollPhase::Release, InstantMs(30));

    for t in (46..=320).step_by(16) {
        ptr.advance(InstantMs(t));
        glow.advance(InstantMs(t));
    }
    assert_eq!(ptr.pull_px(), 24);
    assert_eq!(glow.intensity(), (0, 0));

    ptr.finish_refresh(InstantMs(340));
    for t in (356..=620).step_by(16) {
        ptr.advance(InstantMs(t));
    }
    assert!(!ptr.is_refreshing());
    assert_eq!(ptr.pull_px(), 0);
}
