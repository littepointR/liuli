#![cfg(feature = "design-system")]

use core::num::NonZeroU16;
use liuli::prelude::*;
use liuli_sim::screen::MemoryScreen;
use liuli_widgets::*;

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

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

#[test]
fn presence_dropdown_bottom_sheet_and_drawer_animate_close_without_blocking() {
    struct ExitModel {
        dropdown: DropdownState,
        dropdown_presence: OverlayPresence,
        sheet: BottomSheet<3>,
        drawer: NavigationDrawer,
        bg_hits: u32,
    }
    #[derive(Debug)]
    enum ExitMsg {
        Action(UiAction),
        BgHit,
        OpenSheet,
        CloseSheet,
        OpenDrawer,
        CloseDrawer,
    }
    const K_ROOT: Key = Key(1);
    const K_BG: Key = Key(2);
    const K_DD_TRIGGER: Key = Key(10);
    const K_DD_PORTAL: Key = Key(11);
    const K_DD_LIST: Key = Key(12);
    const K_SHEET_OV: Key = Key(20);
    const K_SHEET_PANEL: Key = Key(21);
    const K_SHEET_HANDLE: Key = Key(22);
    const K_DRAWER_HOST: Key = Key(30);
    const K_DRAWER_OV: Key = Key(31);
    const K_DRAWER_PANEL: Key = Key(32);
    const K_DRAWER_CONTENT: Key = Key(33);
    const K_NAV_0: Key = Key(40);
    const K_NAV_1: Key = Key(41);

    struct ExitApp;
    impl App for ExitApp {
        type Model = ExitModel;
        type Msg = ExitMsg;

        fn on_action(_: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
            match (ev.key.0, ev.kind) {
                (2, ActionKind::Activate) => Some(ExitMsg::BgHit),
                (50, ActionKind::Activate) => Some(ExitMsg::OpenSheet),
                (51, ActionKind::Activate) => Some(ExitMsg::CloseSheet),
                (52, ActionKind::Activate) => Some(ExitMsg::OpenDrawer),
                (53, ActionKind::Activate) => Some(ExitMsg::CloseDrawer),
                _ => Some(ExitMsg::Action(ev)),
            }
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                ExitMsg::BgHit => {
                    m.bg_hits += 1;
                    Change::View
                }
                ExitMsg::OpenSheet => {
                    m.sheet.open_detent(1, now);
                    Change::View
                }
                ExitMsg::CloseSheet => {
                    m.sheet.close(now);
                    Change::View
                }
                ExitMsg::OpenDrawer => {
                    m.drawer.set_open(true, now);
                    Change::View
                }
                ExitMsg::CloseDrawer => {
                    m.drawer.set_open(false, now);
                    Change::View
                }
                ExitMsg::Action(ev) => {
                    let (ch, _) = anchored_dropdown_action(
                        &mut m.dropdown,
                        ev,
                        K_DD_TRIGGER,
                        K_DD_PORTAL,
                        100,
                        3,
                    );
                    if matches!(ch, Change::View) {
                        m.dropdown_presence.set_open(m.dropdown.open, now);
                        return Change::View;
                    }
                    let items = [
                        (K_NAV_0, TextRef::Static("A"), IconKind::Gauge),
                        (K_NAV_1, TextRef::Static("B"), IconKind::Sliders),
                    ];
                    let ch_d = m.drawer.handle_action(K_DRAWER_OV, &items, ev, now);
                    if matches!(ch_d, Change::View) {
                        return Change::View;
                    }
                    m.sheet.handle_action(K_SHEET_OV, K_SHEET_HANDLE, ev, now)
                }
            }
        }

        fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
            bind(K_DD_PORTAL, &mut m.dropdown_presence);
            bind(K_SHEET_OV, &mut m.sheet);
            bind(K_DRAWER_OV, &mut m.drawer);
        }

        fn view(m: &Self::Model) -> impl Scene {
            let items = [
                (K_NAV_0, TextRef::Static("A"), IconKind::Gauge),
                (K_NAV_1, TextRef::Static("B"), IconKind::Sliders),
            ];
            let opts = [
                TextRef::Static("115200"),
                TextRef::Static("57600"),
                TextRef::Static("9600"),
            ];
            layout(
                K_ROOT,
                NodeProps::new()
                    .bg(Theme::DARK.background)
                    .size(Length::Fill(1), Length::Fill(1)),
                move |root| {
                    m.drawer.view(
                        root,
                        [K_DRAWER_HOST, K_DRAWER_OV, K_DRAWER_PANEL, K_DRAWER_CONTENT],
                        &items,
                        320,
                        Theme::DARK,
                        |content| {
                            content.button(
                                K_BG,
                                Theme::DARK.secondary_button().text(TextRef::Static("Bg")),
                            )?;
                            anchored_dropdown_with_presence(
                                content,
                                [K_DD_TRIGGER, K_DD_PORTAL, K_DD_LIST],
                                100,
                                &opts,
                                m.dropdown,
                                &m.dropdown_presence,
                                320,
                                Theme::DARK,
                            )?;
                            content.button(
                                Key(50),
                                Theme::DARK.primary_button().text(TextRef::Static("OpenS")),
                            )?;
                            content.button(
                                Key(51),
                                Theme::DARK
                                    .secondary_button()
                                    .text(TextRef::Static("CloseS")),
                            )?;
                            content.button(
                                Key(52),
                                Theme::DARK.primary_button().text(TextRef::Static("OpenD")),
                            )?;
                            content.button(
                                Key(53),
                                Theme::DARK
                                    .secondary_button()
                                    .text(TextRef::Static("CloseD")),
                            )
                        },
                    )?;
                    m.sheet.view(
                        root,
                        [K_SHEET_OV, K_SHEET_PANEL, K_SHEET_HANDLE],
                        320,
                        Theme::DARK,
                        |panel| {
                            panel.label(Key(60), Theme::DARK.caption().text(TextRef::Static("S")))
                        },
                    )
                },
            )
        }
    }

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<ExitApp>::new_in_place(
        &mut storage,
        ExitModel {
            dropdown: DropdownState::new(0),
            dropdown_presence: OverlayPresence::IDLE,
            sheet: BottomSheet::new([0, 120, 200], OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(168, 480),
            bg_hits: 0,
        },
        font,
        Rect::new(0, 0, 320, 240),
        InstantMs(0),
    )
    .unwrap();

    let mut ts = 16u64;
    let tap_pos = |eng: &mut Engine<'_, '_, ExitApp>, t: &mut u64, pos: Point| {
        *t += 16;
        eng.dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos,
            },
            InstantMs(*t),
            false,
        )
        .unwrap();
        *t += 16;
        eng.dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos,
            },
            InstantMs(*t),
            false,
        )
        .unwrap();
    };
    let mid = |r: Rect| Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);

    // 1. anchored_dropdown_with_presence opens, then reverses & unblocks bg on close
    let trig = mid(engine
        .active_tree()
        .node_by_key(K_DD_TRIGGER)
        .unwrap()
        .layout_rect);
    let bg = mid(engine.active_tree().node_by_key(K_BG).unwrap().layout_rect);
    tap_pos(&mut engine, &mut ts, trig);
    ts += 200;
    engine.try_advance(InstantMs(ts), false).unwrap();
    let dd_full_h = engine
        .active_tree()
        .node_by_key(K_DD_PORTAL)
        .unwrap()
        .layout_rect
        .h;
    let opt1 = mid(engine
        .active_tree()
        .node_by_key(Key(101))
        .unwrap()
        .layout_rect);
    tap_pos(&mut engine, &mut ts, opt1);
    assert!(!engine.model().dropdown.open);
    assert!(engine.model().dropdown_presence.is_closing());
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    let dd_closing = engine.active_tree().node_by_key(K_DD_PORTAL).unwrap();
    assert!(dd_closing.layout_rect.h < dd_full_h);
    assert_eq!(dd_closing.props.overlay_policy(), OverlayPolicy::Modeless);
    tap_pos(&mut engine, &mut ts, bg);
    assert_eq!(engine.model().bg_hits, 1);
    ts += 180;
    engine.try_advance(InstantMs(ts), false).unwrap();
    assert!(engine.active_tree().node_by_key(K_DD_PORTAL).is_none());

    // 2. BottomSheet fades scrim proportionally & slides off-screen smoothly
    engine
        .try_message(ExitMsg::OpenSheet, InstantMs(ts), false)
        .unwrap();
    for _ in 0..25 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    let sheet_alpha = engine
        .active_tree()
        .node_by_key(K_SHEET_OV)
        .unwrap()
        .props
        .overlay_alpha;
    assert!(sheet_alpha > 0);
    engine
        .try_message(ExitMsg::CloseSheet, InstantMs(ts), false)
        .unwrap();
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    let mid_ov = engine.active_tree().node_by_key(K_SHEET_OV).unwrap();
    let mid_panel = engine.active_tree().node_by_key(K_SHEET_PANEL).unwrap();
    assert!(mid_panel.layout_rect.h < 120);
    assert!(mid_ov.props.overlay_alpha > 0 && mid_ov.props.overlay_alpha < sheet_alpha);
    assert_eq!(mid_ov.props.overlay_policy(), OverlayPolicy::Modeless);
    for _ in 0..50 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert!(engine.active_tree().node_by_key(K_SHEET_OV).is_none());

    // 3. NavigationDrawer fades scrim proportionally & drops to Modeless on close
    engine
        .try_message(ExitMsg::OpenDrawer, InstantMs(ts), false)
        .unwrap();
    for _ in 0..50 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    let drw_alpha = engine
        .active_tree()
        .node_by_key(K_DRAWER_OV)
        .unwrap()
        .props
        .overlay_alpha;
    assert!(drw_alpha > 0);
    engine
        .try_message(ExitMsg::CloseDrawer, InstantMs(ts), false)
        .unwrap();
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    let drw_ov = engine.active_tree().node_by_key(K_DRAWER_OV).unwrap();
    let drw_panel = engine.active_tree().node_by_key(K_DRAWER_PANEL).unwrap();
    assert!(
        drw_panel.layout_rect.x < 0 && drw_panel.layout_rect.x > -168,
        "panel={:?} drw={:?} alpha={}",
        drw_panel.layout_rect,
        engine.model().drawer,
        drw_ov.props.overlay_alpha
    );
    assert!(drw_ov.props.overlay_alpha > 0 && drw_ov.props.overlay_alpha < drw_alpha);
    assert_eq!(drw_ov.props.overlay_policy(), OverlayPolicy::Modeless);
    for _ in 0..50 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert!(engine.active_tree().node_by_key(K_DRAWER_OV).is_none());
}

#[test]
fn tabs_press_rounds_corners_and_sheet_handle_taps_vs_drags_without_panel_scrim_leak() {
    use liuli::core::part_style::{
        IndicatorLayout, IndicatorMotion, IndicatorShape, IndicatorSpan, WidgetPartStyle,
    };
    use liuli_widgets::Theme;
    use liuli_widgets::overlays::BottomSheet;
    use liuli_widgets::tabs::tabs_in_columns;
    use liuli_widgets::tokens::ComponentParts;

    #[derive(Clone, Copy)]
    struct ConsumerModel {
        tab: Key,
        underline_tab: Key,
        sheet: BottomSheet<3>,
    }

    #[derive(Debug)]
    enum ConsumerMsg {
        Action(UiAction),
        Pointer(Key, PointerEvent),
        OpenSheet,
    }

    struct ConsumerApp;
    impl App for ConsumerApp {
        type Model = ConsumerModel;
        type Msg = ConsumerMsg;

        fn animations(model: &mut Self::Model, visit: &mut dyn FnMut(Key, &mut dyn Animation)) {
            visit(KEY_SHEET_OV, &mut model.sheet);
        }

        fn on_action(_model: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(ConsumerMsg::Action(action))
        }

        fn on_pointer(model: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
            (model.sheet.open && key == KEY_SHEET_HANDLE)
                .then_some(ConsumerMsg::Pointer(key, event))
        }

        fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                ConsumerMsg::OpenSheet => {
                    model.sheet.open_detent(1, now);
                    Change::View
                }
                ConsumerMsg::Pointer(key, ev) if key == KEY_SHEET_HANDLE => {
                    model.sheet.handle_pointer(ev, now)
                }
                ConsumerMsg::Pointer(..) => Change::Unchanged,
                ConsumerMsg::Action(ev) => {
                    if let Change::View =
                        model
                            .sheet
                            .handle_action(KEY_SHEET_OV, KEY_SHEET_HANDLE, ev, now)
                    {
                        return Change::View;
                    }
                    if ev.kind == ActionKind::Activate {
                        if matches!(ev.key.0, 101 | 102) {
                            model.tab = ev.key;
                            return Change::View;
                        }
                        if matches!(ev.key.0, 111 | 112) {
                            model.underline_tab = ev.key;
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
            }
        }

        fn view(model: &Self::Model) -> impl Scene {
            let mut pill_theme = Theme::DARK;
            pill_theme.radius = 10;
            pill_theme.parts = ComponentParts {
                tab: WidgetPartStyle::new()
                    .with_indicator_layout(IndicatorLayout {
                        shape: IndicatorShape::Fill,
                        span: IndicatorSpan::Control,
                        thickness: 0,
                        edge_offset: 3,
                    })
                    .with_indicator_inset(4)
                    .with_indicator_radius(10)
                    .with_indicator_motion(IndicatorMotion::Slide)
                    .with_track_size(0),
                ..ComponentParts::DEFAULT
            };
            let mut line_theme = Theme::DARK;
            line_theme.radius = 10;
            let m = *model;

            layout(
                KEY_ROOT,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    padding: EdgeInsets::all(8),
                    gap: 8,
                    bg: Some(pill_theme.background),
                    ..NodeProps::new()
                },
                move |root| {
                    root.column(
                        Key(2),
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            gap: 8,
                            ..NodeProps::new()
                        },
                        move |col| {
                            tabs_in_columns(
                                col,
                                Key(100),
                                &[
                                    (Key(101), TextRef::Static("Alpha")),
                                    (Key(102), TextRef::Static("Beta")),
                                ],
                                m.tab,
                                2,
                                pill_theme,
                            )?;
                            tabs_in_columns(
                                col,
                                Key(110),
                                &[
                                    (Key(111), TextRef::Static("Left")),
                                    (Key(112), TextRef::Static("Right")),
                                ],
                                m.underline_tab,
                                2,
                                line_theme,
                            )
                        },
                    )?;
                    m.sheet.view(
                        root,
                        [KEY_SHEET_OV, KEY_SHEET_PANEL, KEY_SHEET_HANDLE],
                        240,
                        pill_theme,
                        |panel| {
                            panel.label(
                                Key(63),
                                NodeProps {
                                    width: Length::Fill(1),
                                    height: Length::Px(36),
                                    text: TextRef::Static("Sheet Body"),
                                    fg: pill_theme.text,
                                    font: pill_theme.font,
                                    ..NodeProps::new()
                                },
                            )
                        },
                    )
                },
            )
        }
    }

    let size = Size::new(240, 280);
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<ConsumerApp>::new_in_place(
        &mut storage,
        ConsumerModel {
            tab: Key(101),
            underline_tab: Key(111),
            sheet: BottomSheet::new([0, 120, 200], OverlayPolicy::LightDismiss),
        },
        font,
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
    )
    .unwrap();

    let mut screen = MemoryScreen::new(size.width, size.height);
    let mut scratch = vec![0u16; size.width as usize * 8];
    engine.present(&mut screen, &mut scratch).unwrap();
    let base_words = screen.words().to_vec();

    // 1. Hold PointerDown on unselected pill tab Key(102): corners stay un-tinted while interior pill tints.
    let pill_tab_r = engine
        .active_tree()
        .node_by_key(Key(102))
        .unwrap()
        .layout_rect;
    let pill_corner = Point::new(pill_tab_r.x + 1, pill_tab_r.y + 1);
    let pill_inner = Point::new(pill_tab_r.x + pill_tab_r.w as i32 / 2, pill_tab_r.y + 5);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: pill_inner,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine.present(&mut screen, &mut scratch).unwrap();
    let px = |words: &[u16], p: Point| words[p.y as usize * size.width as usize + p.x as usize];
    assert_eq!(
        px(screen.words(), pill_corner),
        px(&base_words, pill_corner),
        "pressed pill tab outer corner must remain un-tinted"
    );
    assert_ne!(
        px(screen.words(), pill_inner),
        px(&base_words, pill_inner),
        "pressed pill tab interior must show press feedback"
    );
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: pill_inner,
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().tab, Key(102));

    // 2. Hold PointerDown on unselected underline tab Key(112): outer 0,0 corner keeps rounded corner cutout.
    for step in 0..25u64 {
        engine
            .try_advance(InstantMs(36 + step * 16), false)
            .unwrap();
    }
    engine.present(&mut screen, &mut scratch).unwrap();
    let line_base = screen.words().to_vec();
    let line_tab_r = engine
        .active_tree()
        .node_by_key(Key(112))
        .unwrap()
        .layout_rect;
    let line_corner = Point::new(line_tab_r.x, line_tab_r.y);
    let line_inner = Point::new(line_tab_r.x + line_tab_r.w as i32 / 2, line_tab_r.y + 6);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: line_inner,
            },
            InstantMs(450),
            false,
        )
        .unwrap();
    engine.present(&mut screen, &mut scratch).unwrap();
    assert_eq!(
        px(screen.words(), line_corner),
        px(&line_base, line_corner),
        "pressed underline tab corner (0,0) must respect rounded radius"
    );
    assert_ne!(
        px(screen.words(), line_inner),
        px(&line_base, line_inner),
        "pressed underline tab interior must show press feedback"
    );
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: line_inner,
            },
            InstantMs(460),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().underline_tab, Key(112));

    // 3. Open BottomSheet (detent 1), tap inert panel text without dismissing, tap handle to cycle 1 -> 2,
    //    then drag handle downward to close and verify scrim tap also dismisses.
    let mut ts = 480u64;
    engine
        .try_message(ConsumerMsg::OpenSheet, InstantMs(ts), false)
        .unwrap();
    for _ in 0..40 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert!(engine.model().sheet.open);
    assert_eq!(engine.model().sheet.spring.active_detent(), 1);

    let inert_r = engine
        .active_tree()
        .node_by_key(Key(63))
        .unwrap()
        .layout_rect;
    let inert_pos = rect_mid(inert_r);
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: inert_pos,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: inert_pos,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        engine.model().sheet.open,
        "inert panel tap must not leak ScrimDismiss"
    );

    let handle_r = engine
        .active_tree()
        .node_by_key(KEY_SHEET_HANDLE)
        .unwrap()
        .layout_rect;
    let handle_mid = rect_mid(handle_r);
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: handle_mid,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(handle_mid.x, handle_mid.y + 2),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(handle_mid.x, handle_mid.y + 2),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(engine.model().sheet.open);
    assert_eq!(engine.model().sheet.spring.active_detent(), 2);

    for _ in 0..40 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    let handle2 = rect_mid(
        engine
            .active_tree()
            .node_by_key(KEY_SHEET_HANDLE)
            .unwrap()
            .layout_rect,
    );
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: handle2,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for dy in [20, 60, 120, 160] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(3),
                    pos: Point::new(handle2.x, handle2.y + dy),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: Point::new(handle2.x, handle2.y + 160),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        !engine.model().sheet.open,
        "dragging handle down must close sheet"
    );

    // Reopen and verify outer scrim tap still dismisses.
    ts += 20;
    engine
        .try_message(ConsumerMsg::OpenSheet, InstantMs(ts), false)
        .unwrap();
    for _ in 0..40 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert!(engine.model().sheet.open);
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: Point::new(20, 20),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 20;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(4),
                pos: Point::new(20, 20),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        !engine.model().sheet.open,
        "outer scrim tap must dismiss sheet"
    );
}

#[test]
fn sheet_drawer_swipe_and_pull_support_midflight_grab_child_drag_arbitration_and_cancel() {
    use liuli_widgets::{BottomSheet, NavigationDrawer, PullToRefresh, SwipeDismiss, Theme};

    const K_DRAWER_WRAP: Key = Key(10);
    const K_DRAWER_OV: Key = Key(11);
    const K_DRAWER_PANEL: Key = Key(12);
    const K_DRAWER_BODY: Key = Key(13);
    const K_SCROLL: Key = Key(20);
    const K_PULL: Key = Key(21);
    const K_SWIPE: Key = Key(30);
    const K_SWIPE_BTN: Key = Key(31);
    const K_OPEN_SHEET: Key = Key(40);
    const K_SHEET_OV: Key = Key(50);
    const K_SHEET_PANEL: Key = Key(51);
    const K_SHEET_HANDLE: Key = Key(52);
    const K_SHEET_BTN: Key = Key(53);
    const K_NAV_A: Key = Key(60);
    const K_NAV_B: Key = Key(61);

    #[derive(Clone, Copy)]
    struct GestureModel {
        sheet: BottomSheet<3>,
        drawer: NavigationDrawer,
        swipe: SwipeDismiss,
        pull: PullToRefresh,
        swipe_btn_taps: u16,
        sheet_btn_taps: u16,
        refreshes: u16,
    }

    #[derive(Debug)]
    enum GestureMsg {
        Action(UiAction),
        Pointer(Key, PointerEvent),
        CloseSheet,
        CloseDrawer,
    }

    struct GestureApp;
    impl App for GestureApp {
        type Model = GestureModel;
        type Msg = GestureMsg;
        const NESTED_SCROLL: bool = true;

        fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
            bind(K_SHEET_OV, &mut m.sheet);
            bind(K_DRAWER_OV, &mut m.drawer);
            bind(K_SWIPE, &mut m.swipe);
            bind(K_SCROLL, &mut m.pull);
        }

        fn on_action(_m: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(GestureMsg::Action(action))
        }

        fn on_pointer(m: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
            let wants = (m.sheet.is_visible() && matches!(key, K_SHEET_PANEL | K_SHEET_HANDLE))
                || matches!(key, K_DRAWER_WRAP | K_DRAWER_PANEL | K_SWIPE);
            wants.then_some(GestureMsg::Pointer(key, ev))
        }

        fn on_pre_scroll(
            m: &mut Self::Model,
            key: Key,
            delta: i32,
            _phase: ScrollPhase,
            now: InstantMs,
        ) -> (i32, Change) {
            if key == K_SCROLL {
                m.pull.on_pre_scroll(delta, now)
            } else {
                (0, Change::Unchanged)
            }
        }

        fn on_overscroll(
            m: &mut Self::Model,
            key: Key,
            unconsumed: i32,
            at_end: bool,
            phase: ScrollPhase,
            now: InstantMs,
        ) -> Change {
            if key == K_SCROLL {
                let (trig, ch) = m.pull.on_overscroll(unconsumed, at_end, phase, now);
                if trig {
                    m.refreshes += 1;
                }
                ch
            } else {
                Change::Unchanged
            }
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                GestureMsg::CloseSheet => {
                    m.sheet.close(now);
                    Change::View
                }
                GestureMsg::CloseDrawer => {
                    m.drawer.set_open(false, now);
                    Change::View
                }
                GestureMsg::Pointer(k, ev) => match k {
                    K_SHEET_PANEL | K_SHEET_HANDLE => m.sheet.handle_pointer(ev, now),
                    K_DRAWER_WRAP | K_DRAWER_PANEL => m.drawer.handle_pointer(ev, now),
                    K_SWIPE => m.swipe.handle_pointer(ev, now).1,
                    _ => Change::Unchanged,
                },
                GestureMsg::Action(ev) => {
                    if m.sheet.is_visible() {
                        if ev.key == K_SHEET_BTN && ev.kind == ActionKind::Activate {
                            m.sheet_btn_taps += 1;
                            return Change::View;
                        }
                        let ch = m.sheet.handle_action(K_SHEET_OV, K_SHEET_HANDLE, ev, now);
                        if ch == Change::View {
                            return Change::View;
                        }
                    }
                    let items = [
                        (K_NAV_A, TextRef::Static("Home"), IconKind::Gauge),
                        (K_NAV_B, TextRef::Static("Logs"), IconKind::Sliders),
                    ];
                    if m.drawer.is_visible() {
                        let ch = m.drawer.handle_action(K_DRAWER_OV, &items, ev, now);
                        if ch == Change::View {
                            return Change::View;
                        }
                    }
                    if ev.kind == ActionKind::Activate {
                        if ev.key == K_OPEN_SHEET {
                            m.sheet.open_detent(1, now);
                            return Change::View;
                        }
                        if ev.key == K_SWIPE_BTN {
                            m.swipe_btn_taps += 1;
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let items = [
                (K_NAV_A, TextRef::Static("Home"), IconKind::Gauge),
                (K_NAV_B, TextRef::Static("Logs"), IconKind::Sliders),
            ];
            let snap = *m;
            layout(
                KEY_ROOT,
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(Theme::DARK.background),
                move |root| {
                    snap.drawer.view(
                        root,
                        [K_DRAWER_WRAP, K_DRAWER_OV, K_DRAWER_PANEL, K_DRAWER_BODY],
                        &items,
                        280,
                        Theme::DARK,
                        |body| {
                            body.button(
                                K_OPEN_SHEET,
                                Theme::DARK.primary_button().text(TextRef::Static("Open")),
                            )?;
                            body.scroll_y(
                                K_SCROLL,
                                NodeProps::new()
                                    .size(Length::Fill(1), Length::Fill(1))
                                    .padding(EdgeInsets::all(8))
                                    .gap(8),
                                |sc| {
                                    snap.pull.indicator_view(
                                        sc,
                                        K_PULL,
                                        Key(22),
                                        TextRef::Static("Pull"),
                                        TextRef::Static("Sync"),
                                        Theme::DARK,
                                    )?;
                                    snap.swipe.view(
                                        sc,
                                        K_SWIPE,
                                        NodeProps::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Px(44))
                                            .padding(EdgeInsets::all(6))
                                            .bg(Theme::DARK.surface),
                                        |card| {
                                            card.button(
                                                K_SWIPE_BTN,
                                                Theme::DARK
                                                    .secondary_button()
                                                    .width(Length::Fill(1))
                                                    .text(TextRef::Static("Card Action")),
                                            )
                                        },
                                    )?;
                                    for i in 0..8u32 {
                                        sc.label(
                                            Key(200 + i),
                                            Theme::DARK
                                                .caption()
                                                .height(Length::Px(32))
                                                .text(TextRef::Static("Item")),
                                        )?;
                                    }
                                    Ok(())
                                },
                            )
                        },
                    )?;
                    snap.sheet.view(
                        root,
                        [K_SHEET_OV, K_SHEET_PANEL, K_SHEET_HANDLE],
                        280,
                        Theme::DARK,
                        |panel| {
                            panel.label(
                                Key(54),
                                Theme::DARK.caption().text(TextRef::Static("Sheet Body")),
                            )?;
                            panel.button(
                                K_SHEET_BTN,
                                Theme::DARK
                                    .primary_button()
                                    .width(Length::Fill(1))
                                    .text(TextRef::Static("Inner Action")),
                            )
                        },
                    )
                },
            )
        }
    }

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<GestureApp>::new_in_place(
        &mut storage,
        GestureModel {
            sheet: BottomSheet::new([0, 120, 210], OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(160, 480),
            swipe: SwipeDismiss::new(48, 220),
            pull: PullToRefresh::new(36, 72),
            swipe_btn_taps: 0,
            sheet_btn_taps: 0,
            refreshes: 0,
        },
        font,
        Rect::new(0, 0, 280, 320),
        InstantMs(0),
    )
    .unwrap();

    let center = |r: Rect| Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
    let mut ts = 16u64;

    // 1. SwipeDismiss with child Button: tap activates child; Cancel keeps card; horizontal drag dismisses!
    let swipe_btn_pt = center(
        engine
            .active_tree()
            .node_by_key(K_SWIPE_BTN)
            .unwrap()
            .layout_rect,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: swipe_btn_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: swipe_btn_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().swipe_btn_taps, 1);
    assert!(!engine.model().swipe.dismissed);

    // Drag partway on child button, then PointerCancel -> card stays mounted (`dismissed == false`)
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: swipe_btn_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(swipe_btn_pt.x + 30, swipe_btn_pt.y),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(engine.model().swipe.current_offset() > 0);
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerCancel { id: PointerId(2) },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(!engine.model().swipe.dismissed);
    assert_eq!(engine.model().swipe_btn_taps, 1);
    for _ in 0..25 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }

    // Horizontal drag starting directly on child button promotes LockX SwipeDismiss and dismisses
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: swipe_btn_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for dx in [16, 48, 84] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(3),
                    pos: Point::new(swipe_btn_pt.x + dx, swipe_btn_pt.y),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: Point::new(swipe_btn_pt.x + 84, swipe_btn_pt.y),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(engine.model().swipe.dismissed);
    assert_eq!(
        engine.model().swipe_btn_taps,
        1,
        "child button must not activate when LockX container wins drag"
    );

    // 2. PullToRefresh: pull down partially at scroll_y == 0, then push back up -> retracts without refreshing
    let sc_pt = Point::new(140, 120);
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: sc_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: Point::new(sc_pt.x, sc_pt.y + 44),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(engine.model().pull.pull_px() > 0);
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: Point::new(sc_pt.x, sc_pt.y - 20),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().pull.pull_px(),
        0,
        "pushing back upward must retract un-triggered pull-to-refresh"
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(4),
                pos: Point::new(sc_pt.x, sc_pt.y - 20),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().refreshes, 0);

    // 3. BottomSheet: immediate PointerDown freeze, child-button vertical drag, rubber-band + hold decay, mid-close grab
    let open_pt = center(
        engine
            .active_tree()
            .node_by_key(K_OPEN_SHEET)
            .unwrap()
            .layout_rect,
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(5),
                pos: open_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(5),
                pos: open_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    let mid_open_h = engine.model().sheet.current_height();
    assert!(mid_open_h > 0 && mid_open_h < 120);

    // Touching the moving sheet panel immediately freezes the spring on PointerDown!
    let panel_pt = center(
        engine
            .active_tree()
            .node_by_key(K_SHEET_PANEL)
            .unwrap()
            .visible_rect,
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(6),
                pos: panel_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    let frozen_h = engine.model().sheet.current_height();
    for _ in 0..5 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert_eq!(
        engine.model().sheet.current_height(),
        frozen_h,
        "holding finger on moving sheet must freeze spring immediately"
    );
    // Releasing without dragging resumes settle to detent 1 (120)
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(6),
                pos: panel_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for _ in 0..45 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert_eq!(engine.model().sheet.current_height(), 120);

    // Drag upward starting on inner K_SHEET_BTN past max_detent (210) -> rubber-band > 210, hold 150ms -> settles at 210 (not closed, no tap!)
    let inner_btn_pt = center(
        engine
            .active_tree()
            .node_by_key(K_SHEET_BTN)
            .unwrap()
            .layout_rect,
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(7),
                pos: inner_btn_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for dy in [-20, -80, -140] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(7),
                    pos: Point::new(inner_btn_pt.x, inner_btn_pt.y + dy),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    let rubber_h = engine.model().sheet.current_height();
    assert!(
        rubber_h > 210 && rubber_h <= 252,
        "sheet must rubber-band gently above max detent (got {rubber_h})"
    );
    // Drag down near mid detent (120) quickly, then hold stationary for 150ms (> 100ms) -> velocity decays to 0 so it settles at detent 1 instead of flinging closed!
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(7),
                pos: Point::new(inner_btn_pt.x, inner_btn_pt.y + 4),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    ts += 150;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(7),
                pos: Point::new(inner_btn_pt.x, inner_btn_pt.y + 4),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().sheet_btn_taps,
        0,
        "dragging from inner button must not fire button click"
    );
    assert!(
        engine.model().sheet.open && engine.model().sheet.spring.active_detent() == 1,
        "stationary hold before release must decay fling velocity so sheet stays at detent 1"
    );
    for _ in 0..25 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }

    // Close sheet, then catch mid-close and drag back up to reopen!
    engine
        .try_message(GestureMsg::CloseSheet, InstantMs(ts), false)
        .unwrap();
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    assert!(!engine.model().sheet.open && engine.model().sheet.is_visible());
    let closing_panel_pt = center(
        engine
            .active_tree()
            .node_by_key(K_SHEET_PANEL)
            .unwrap()
            .visible_rect,
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(8),
                pos: closing_panel_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for dy in [-20, -70, -110] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(8),
                    pos: Point::new(closing_panel_pt.x, closing_panel_pt.y + dy),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(8),
                pos: Point::new(closing_panel_pt.x, closing_panel_pt.y - 110),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        engine.model().sheet.open && engine.model().sheet.spring.active_detent() >= 1,
        "catching a closing sheet and dragging up must reopen it"
    );
    // Close completely before testing drawer
    engine
        .try_message(GestureMsg::CloseSheet, InstantMs(ts), false)
        .unwrap();
    for _ in 0..55 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }
    assert!(!engine.model().sheet.is_visible());

    // 4. NavigationDrawer: left-edge bezel drag pulls drawer open across modal transition, then mid-close catch reopens
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(9),
                pos: Point::new(3, 160),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for x in [24, 72, 130] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(9),
                    pos: Point::new(x, 160),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    assert!(engine.model().drawer.current_open_px() >= 110);
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(9),
                pos: Point::new(130, 160),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        engine.model().drawer.open,
        "pulling from left bezel must open NavigationDrawer without losing capture when modal mounts"
    );
    for _ in 0..25 {
        ts += 16;
        engine.try_advance(InstantMs(ts), false).unwrap();
    }

    // Close drawer, catch mid-close, and pull back right to keep open
    engine
        .try_message(GestureMsg::CloseDrawer, InstantMs(ts), false)
        .unwrap();
    ts += 32;
    engine.try_advance(InstantMs(ts), false).unwrap();
    assert!(!engine.model().drawer.open && engine.model().drawer.is_visible());
    let drw_pt = center(
        engine
            .active_tree()
            .node_by_key(K_DRAWER_PANEL)
            .unwrap()
            .visible_rect,
    );
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(10),
                pos: drw_pt,
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    for dx in [20, 64, 96] {
        ts += 16;
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(10),
                    pos: Point::new(drw_pt.x + dx, drw_pt.y),
                },
                InstantMs(ts),
                false,
            )
            .unwrap();
    }
    ts += 16;
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(10),
                pos: Point::new(drw_pt.x + 96, drw_pt.y),
            },
            InstantMs(ts),
            false,
        )
        .unwrap();
    assert!(
        engine.model().drawer.open,
        "catching closing drawer panel and dragging right must reopen it"
    );
}
