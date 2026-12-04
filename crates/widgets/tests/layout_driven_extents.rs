#![cfg(feature = "design-system")]

use liuli::prelude::*;
use liuli_sim::session::AppSession;

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");
const SMALL12_LF4: &[u8] = include_bytes!("assets/small12.lf4");

fn app_fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("body")).with_slot(
        FontId::Small12,
        Lf4Font::from_bytes(SMALL12_LF4).expect("small"),
    )
}
use liuli_widgets::{
    BottomSheet, ButtonVariant, CalendarState, Control, DatePickerState, DialogKeys, DialogSpec,
    DurationPickerState, HeightCache, MultiLineState, NavigationDrawer, OverlayPresence,
    PaintDispatch, RangeSliderState, RollerState, SpringCursor, SwipeDismiss, Theme,
    TimePickerState, VirtualListState, calendar, color_temp_slider, date_picker, dialog,
    dialog_with_presence, duration_picker, duration_picker_sized, range_slider, roller,
    time_picker, toast, variable_virtual_list_fill,
};
use std::num::NonZeroU16;

const KEY_ROOT: Key = Key(1);
const KEY_LIST: Key = Key(2);
const KEY_SWIPE_A: Key = Key(10);
const KEY_SWIPE_A_LBL: Key = Key(11);
const KEY_ROW_B: Key = Key(20);
const KEY_CURSOR_ROW: Key = Key(30);
const KEY_CURSOR_T0: Key = Key(31);
const KEY_CURSOR_T1: Key = Key(32);
const KEY_CURSOR_T2: Key = Key(33);
const KEY_DRAWER_WRAP: Key = Key(40);
const KEY_DRAWER_OV: Key = Key(41);
const KEY_DRAWER_PANEL: Key = Key(42);
const KEY_DRAWER_BODY: Key = Key(43);
const KEY_SHEET_OV: Key = Key(50);
const KEY_SHEET_PANEL: Key = Key(51);
const KEY_SHEET_HANDLE: Key = Key(52);
const KEY_DLG_MODAL: Key = Key(60);
const KEY_DLG_PANEL: Key = Key(61);
const KEY_DLG_OK: Key = Key(62);
const KEY_DLG_CANCEL: Key = Key(63);
const KEY_TOAST_OV: Key = Key(70);
const KEY_TOAST: Key = Key(71);
const KEY_CTL_DATE: Key = Key(80);
const KEY_CTL_CAL: Key = Key(81);
const KEY_CTL_TIME: Key = Key(82);
const KEY_CTL_DUR: Key = Key(83);
const KEY_CTL_MULTI: Key = Key(84);

#[derive(Clone, Copy)]
struct ConsumerModel {
    swipe: SwipeDismiss,
    cursor: SpringCursor,
    cursor_idx: usize,
    drawer: NavigationDrawer,
    sheet: BottomSheet<3>,
    dlg_presence: OverlayPresence,
    show_confirm: bool,
    toast_presence: OverlayPresence,
    show_controls: bool,
    date_ctl: Control<DatePickerState>,
    cal_ctl: Control<CalendarState>,
    time_ctl: Control<TimePickerState>,
    dur_ctl: Control<DurationPickerState>,
    multi_ctl: Control<MultiLineState<128>>,
}

impl ConsumerModel {
    fn new() -> Self {
        Self {
            swipe: SwipeDismiss::default_card(),
            cursor: SpringCursor::new(0, 24),
            cursor_idx: 0,
            drawer: NavigationDrawer::new(260, 1024),
            sheet: BottomSheet::new([0, 180, 320], OverlayPolicy::LightDismiss),
            dlg_presence: OverlayPresence::IDLE,
            show_confirm: false,
            toast_presence: OverlayPresence::IDLE,
            show_controls: false,
            date_ctl: Control::new(KEY_CTL_DATE, DatePickerState::default()),
            cal_ctl: Control::new(KEY_CTL_CAL, CalendarState::default()),
            time_ctl: Control::new(KEY_CTL_TIME, TimePickerState::default()),
            dur_ctl: Control::new(KEY_CTL_DUR, DurationPickerState::default()),
            multi_ctl: Control::new(
                KEY_CTL_MULTI,
                MultiLineState::from_text("第一行中文测试\nSecond line").with_font(FontId::Title20),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ConsumerMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    ResetSwipe,
    OpenSheetAndDialog,
    CloseSheetAndDialog,
    SetConfirm(bool),
    SetShowControls(bool),
}

struct ConsumerApp;

impl App for ConsumerApp {
    type Model = ConsumerModel;
    type ViewState = ();
    type Msg = ConsumerMsg;

    const ADAPTIVE_LAYOUT: bool = true;

    fn resolve_layout(model: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {
        let target = match model.cursor_idx {
            0 => KEY_CURSOR_T0,
            1 => KEY_CURSOR_T1,
            _ => KEY_CURSOR_T2,
        };
        model
            .cursor
            .resolve_target(target, KEY_CURSOR_ROW, true, cx, cx.now)
    }

    fn animations(model: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(KEY_SWIPE_A, &mut model.swipe);
        bind(KEY_CURSOR_ROW, &mut model.cursor);
        bind(KEY_DRAWER_WRAP, &mut model.drawer);
        bind(KEY_SHEET_OV, &mut model.sheet);
        bind(KEY_DLG_MODAL, &mut model.dlg_presence);
        bind(KEY_TOAST_OV, &mut model.toast_presence);
    }

    fn on_action(_: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        Some(ConsumerMsg::Action(event))
    }

    fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        Some(ConsumerMsg::Pointer(key, ev))
    }

    fn paint_model(
        model: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        PaintDispatch::new(key, props, canvas)
            .control(&model.date_ctl)?
            .control(&model.cal_ctl)?
            .control(&model.time_ctl)?
            .control(&model.dur_ctl)?
            .control(&model.multi_ctl)?;
        Ok(())
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            ConsumerMsg::Pointer(key, ev) => {
                if key == KEY_SWIPE_A {
                    return model.swipe.handle_pointer(ev, now).1;
                }
                if key == KEY_DRAWER_WRAP || key == KEY_DRAWER_PANEL {
                    return model.drawer.handle_pointer(ev, now);
                }
                if key == KEY_SHEET_PANEL || key == KEY_SHEET_HANDLE {
                    return model.sheet.handle_pointer(ev, now);
                }
                if key == KEY_CTL_MULTI && model.multi_ctl.state.on_pointer(ev.size, ev) {
                    return Change::View;
                }
                Change::Unchanged
            }
            ConsumerMsg::Action(act) => {
                let (_, ch) = model.swipe.handle_action(KEY_SWIPE_A, act, now);
                if ch == Change::View {
                    return Change::View;
                }
                Change::Unchanged
            }
            ConsumerMsg::ResetSwipe => {
                model.swipe.reset(now);
                Change::View
            }
            ConsumerMsg::OpenSheetAndDialog => {
                model.sheet.open_detent(2, now);
                model.dlg_presence.set_open(true, now);
                Change::View
            }
            ConsumerMsg::CloseSheetAndDialog => {
                model.dlg_presence.cancel(now);
                model.dlg_presence.set_open(false, now);
                model.sheet.close(now);
                Change::View
            }
            ConsumerMsg::SetConfirm(open) => {
                model.show_confirm = open;
                Change::View
            }
            ConsumerMsg::SetShowControls(show) => {
                model.show_controls = show;
                Change::View
            }
        }
    }

    fn view(model: &Self::Model) -> impl Scene {
        let t = Theme::DARK;
        let snap = *model;
        layout(
            KEY_ROOT,
            Props::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .bg(t.background),
            move |root| {
                snap.drawer.view(
                    root,
                    [
                        KEY_DRAWER_WRAP,
                        KEY_DRAWER_OV,
                        KEY_DRAWER_PANEL,
                        KEY_DRAWER_BODY,
                    ],
                    &[(Key(45), TextRef::Static("Nav"), IconKind::Sliders)],
                    0,
                    t,
                    |body| {
                        body.column(
                            KEY_LIST,
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Fill(1))
                                .padding(EdgeInsets::all(6))
                                .gap(8),
                            |col| {
                                snap.swipe.view(
                                    col,
                                    KEY_SWIPE_A,
                                    NodeProps::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Px(40))
                                        .bg(t.surface)
                                        .border(t.accent, 1)
                                        .focusable(true)
                                        .clickable(true),
                                    |card| {
                                        card.label(
                                            KEY_SWIPE_A_LBL,
                                            Props::new()
                                                .width(Length::Fill(1))
                                                .height(Length::Content)
                                                .fg(t.text)
                                                .text(TextRef::Static("Swipe Item A")),
                                        )
                                    },
                                )?;
                                col.label(
                                    KEY_ROW_B,
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Px(36))
                                        .bg(t.surface_alt)
                                        .fg(t.text)
                                        .text(TextRef::Static("Row B")),
                                )?;
                                col.row(
                                    KEY_CURSOR_ROW,
                                    NodeProps::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Px(24))
                                        .gap(6),
                                    |r| {
                                        for k in [KEY_CURSOR_T0, KEY_CURSOR_T1, KEY_CURSOR_T2] {
                                            r.label(
                                                k,
                                                Props::new()
                                                    .width(Length::Fill(1))
                                                    .height(Length::Fill(1))
                                                    .bg(t.surface)
                                                    .text(TextRef::Static("Tab")),
                                            )?;
                                        }
                                        Ok(())
                                    },
                                )?;
                                if col.optional(snap.show_controls) {
                                    snap.date_ctl.mount(col, Length::Fill(1), t)?;
                                    snap.cal_ctl.mount(col, Length::Fill(1), t)?;
                                    snap.time_ctl.mount(col, Length::Fill(1), t)?;
                                    snap.dur_ctl.mount(col, Length::Fill(1), t)?;
                                    snap.multi_ctl.mount(col, Length::Fill(1), t)?;
                                }
                                Ok(())
                            },
                        )?;
                        snap.sheet.view(
                            body,
                            [KEY_SHEET_OV, KEY_SHEET_PANEL, KEY_SHEET_HANDLE],
                            0,
                            t,
                            |panel| {
                                panel.label(
                                    Key(53),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(t.text)
                                        .text(TextRef::Static("Sheet")),
                                )
                            },
                        )?;
                        if body.optional(snap.dlg_presence.is_mounted()) {
                            dialog_with_presence(
                                body,
                                DialogKeys::new([
                                    KEY_DLG_MODAL,
                                    KEY_DLG_PANEL,
                                    KEY_DLG_OK,
                                    KEY_DLG_CANCEL,
                                ]),
                                DialogSpec::confirm("OK", "Cancel"),
                                &snap.dlg_presence,
                                t,
                            )?;
                        }
                        if body.optional(snap.show_confirm) {
                            dialog(
                                body,
                                DialogKeys::new([Key(64), Key(65), Key(66), Key(67)]),
                                DialogSpec::confirm("Yes", "No"),
                                t,
                            )?;
                        }
                        if body.optional(snap.toast_presence.is_mounted()) {
                            body.overlay(
                                KEY_TOAST_OV,
                                snap.toast_presence.policy(OverlayPolicy::Modeless),
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Fill(1))
                                    .stack_align(StackAlign::BottomCenter)
                                    .padding(EdgeInsets::all(8)),
                                |ov| {
                                    toast(ov, KEY_TOAST, TextRef::Static("Saved"), t)?;
                                    snap.toast_presence.apply_toast(ov, KEY_TOAST)
                                },
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
    }
}

#[test]
fn swipe_dismiss_clears_wide_and_narrow_viewports_and_collapses_siblings_with_zero_jump() {
    for screen_w in [140u32, 640u32] {
        let mut storage = Storage::new();
        let mut app = AppSession::<ConsumerApp>::new(
            &mut storage,
            ConsumerModel::new(),
            app_fonts(),
            Size::new(screen_w, 360),
            InstantMs(0),
            true,
        )
        .unwrap();

        let list_clip = app
            .engine()
            .active_tree()
            .node_by_key(KEY_LIST)
            .unwrap()
            .clip_rect;
        let card0 = app
            .engine()
            .active_tree()
            .node_by_key(KEY_SWIPE_A)
            .unwrap()
            .layout_rect;
        let row_b_y0 = app
            .engine()
            .active_tree()
            .node_by_key(KEY_ROW_B)
            .unwrap()
            .layout_rect
            .y;
        assert!(card0.w > screen_w - 30);

        // Left-swipe past 35% of card width (on 640px card, 250px > old hardcoded 150px!).
        let start = Point::new(card0.x + (card0.w * 3 / 4) as i32, card0.y + 18);
        let drag_dx = (card0.w * 2 / 5).max(48) as i32;
        app.step(
            InstantMs(10),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: start,
            }),
            true,
        )
        .unwrap();
        app.step(
            InstantMs(26),
            Some(RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(start.x - drag_dx / 2, start.y),
            }),
            true,
        )
        .unwrap();
        app.step(
            InstantMs(42),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(start.x - drag_dx, start.y),
            }),
            true,
        )
        .unwrap();
        assert!(app.engine().model().swipe.dismissed);

        let mut saw_fully_offscreen_before_unmount = false;
        let mut prev_b_y = row_b_y0;
        let mut unmount_jump = None;

        for step in 1..=60 {
            app.step(InstantMs(42 + step * 16), None, true).unwrap();
            let b_y = app
                .engine()
                .active_tree()
                .node_by_key(KEY_ROW_B)
                .unwrap()
                .layout_rect
                .y;
            let dy = (prev_b_y - b_y).abs();
            if let Some(card_node) = app.engine().active_tree().node_by_key(KEY_SWIPE_A) {
                if card_node.layout_rect.right64() <= i64::from(list_clip.x) {
                    saw_fully_offscreen_before_unmount = true;
                }
            } else if unmount_jump.is_none() {
                unmount_jump = Some(dy);
                break;
            }
            prev_b_y = b_y;
        }

        assert!(
            saw_fully_offscreen_before_unmount,
            "width={screen_w}: SwipeDismiss card must slide completely past parent left clip edge before unmounting"
        );
        assert!(
            app.engine().model().swipe.is_fully_dismissed(),
            "width={screen_w}: SwipeDismiss must settle and unmount"
        );
        let final_b_y = app
            .engine()
            .active_tree()
            .node_by_key(KEY_ROW_B)
            .unwrap()
            .layout_rect
            .y;
        assert_eq!(
            final_b_y, card0.y,
            "width={screen_w}: sibling Row B must land at Swipe Item A's original top slot"
        );
        assert!(
            unmount_jump.unwrap_or(0) <= 2,
            "width={screen_w}: unmounting after flow_collapse_y must not jump sibling Row B (got {:?}px)",
            unmount_jump
        );

        // Reset and verify keyboard/action SwipeLeft (with ZERO prior pointer events on the new gesture)
        // also slides 100% off the 640px/140px container!
        app.message(InstantMs(1200), ConsumerMsg::ResetSwipe, true)
            .unwrap();
        app.message(
            InstantMs(1220),
            ConsumerMsg::Action(UiAction {
                key: KEY_SWIPE_A,
                kind: ActionKind::SwipeLeft,
            }),
            true,
        )
        .unwrap();
        let mut saw_kbd_offscreen = false;
        for step in 1..=60 {
            app.step(InstantMs(1220 + step * 16), None, true).unwrap();
            if let Some(card_node) = app.engine().active_tree().node_by_key(KEY_SWIPE_A) {
                if card_node.layout_rect.right64() <= i64::from(list_clip.x) {
                    saw_kbd_offscreen = true;
                }
            } else {
                break;
            }
        }
        assert!(
            saw_kbd_offscreen && app.engine().model().swipe.is_fully_dismissed(),
            "width={screen_w}: ActionKind::SwipeLeft must slide 100% off container width even without pointer size"
        );
    }
}

#[test]
fn micro_overlays_drawer_1to1_tracking_spring_cursor_and_cjk_multiline_hit_test() {
    let mut storage = Storage::new();
    let mut app = AppSession::<ConsumerApp>::new(
        &mut storage,
        ConsumerModel::new(),
        app_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();

    // 1. SpringCursor::resolve_target tracks laid-out flex children automatically across resizes
    let t0 = app
        .engine()
        .active_tree()
        .node_by_key(KEY_CURSOR_T0)
        .unwrap()
        .layout_rect;
    let row_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_CURSOR_ROW)
        .unwrap()
        .layout_rect;
    assert_eq!(
        app.engine().model().cursor.span().0,
        (t0.x - row_r.x) as i16
    );
    assert_eq!(app.engine().model().cursor.span().1, t0.w as u16);

    // 2. BottomSheet([0, 180, 320]) + centered_confirm_dialog + confirm_dialog clamp cleanly inside 128x64!
    app.message(InstantMs(10), ConsumerMsg::OpenSheetAndDialog, true)
        .unwrap();
    for s in 1..=25 {
        app.step(InstantMs(10 + s * 16), None, true).unwrap();
    }
    let sheet_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_SHEET_PANEL)
        .unwrap()
        .layout_rect;
    assert!(
        sheet_r.h <= 64 && sheet_r.w <= 128,
        "BottomSheet with 320px detent must clamp to 128x64 viewport: got {sheet_r:?}"
    );
    let dlg_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_DLG_PANEL)
        .unwrap()
        .layout_rect;
    assert!(
        dlg_r.w <= 128 && dlg_r.x >= 0 && dlg_r.right64() <= 128,
        "dialog_with_presence must not overflow 128px viewport: got {dlg_r:?}"
    );
    app.message(InstantMs(420), ConsumerMsg::CloseSheetAndDialog, true)
        .unwrap();
    for s in 1..=30 {
        app.step(InstantMs(420 + s * 16), None, true).unwrap();
    }
    app.message(InstantMs(950), ConsumerMsg::SetConfirm(true), true)
        .unwrap();
    let confirm_r = app
        .engine()
        .active_tree()
        .node_by_key(Key(64))
        .unwrap()
        .layout_rect;
    let confirm_panel_r = app
        .engine()
        .active_tree()
        .node_by_key(Key(65))
        .unwrap()
        .layout_rect;
    assert!(
        confirm_r.w <= 128 && confirm_panel_r.w <= 128,
        "dialog must clamp to 128px viewport: got modal={confirm_r:?}, panel={confirm_panel_r:?}"
    );
    app.message(InstantMs(960), ConsumerMsg::SetConfirm(false), true)
        .unwrap();

    // 3. NavigationDrawer(260) on 128x64 clamps modal width leaving scrim AND tracks finger 1:1!
    app.step(
        InstantMs(1000),
        Some(RawInput::PointerDown {
            id: PointerId(4),
            pos: Point::new(2, 32),
        }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(1020),
        Some(RawInput::PointerMove {
            id: PointerId(4),
            pos: Point::new(42, 32),
        }),
        true,
    )
    .unwrap();
    let panel_r = app
        .engine()
        .active_tree()
        .node_by_key(KEY_DRAWER_PANEL)
        .unwrap()
        .layout_rect;
    assert!(
        panel_r.w <= 112,
        "drawer on 128px screen must leave tappable scrim: got w={}",
        panel_r.w
    );
    let visible_right = panel_r.right64() as i32;
    assert!(
        (visible_right - 40).abs() <= 4,
        "drawer right edge ({visible_right}) must track +40px finger drag 1:1 instead of lagging by 260px ratio"
    );
    app.step(
        InstantMs(1040),
        Some(RawInput::PointerCancel { id: PointerId(4) }),
        true,
    )
    .unwrap();

    // 4. Control<S> (`WidgetControl`) mounts compactly inside 128x64, and MultiLineState CJK Title20 hit-tests UTF-8 chars accurately
    app.message(InstantMs(1060), ConsumerMsg::SetShowControls(true), true)
        .unwrap();
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(KEY_CTL_CAL)
            .unwrap()
            .layout_rect
            .h
            <= 64
    );

    let mut multi =
        MultiLineState::<128>::from_text("第一行中文测试\nSecond").with_font(FontId::Title20);
    let changed = multi.on_pointer(
        Size::new(240, 80),
        PointerEvent::new(
            PointerPhase::Down,
            Point::new(46, 12),
            Point::zero(),
            Size::new(240, 80),
        ),
    );
    assert!(changed);
    assert_eq!(
        multi.cursor(),
        "第一".len(),
        "CJK Title20 tap at x=46 must land after 2nd CJK char (6 UTF-8 bytes), not ASCII byte 5"
    );
    let changed2 = multi.on_pointer(
        Size::new(240, 80),
        PointerEvent::new(
            PointerPhase::Down,
            Point::new(36, 34),
            Point::zero(),
            Size::new(240, 80),
        ),
    );
    assert!(changed2);
    assert_eq!(multi.cursor(), "第一行中文测试\nSec".len());
}

struct TabPeekConsumerApp;

struct TabPeekModel {
    selected: u8,
}

impl App for TabPeekConsumerApp {
    type Model = TabPeekModel;
    type ViewState = ();
    type Msg = UiAction;

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(action)
    }

    fn update(m: &mut Self::Model, act: Self::Msg, _: InstantMs) -> Change {
        if act.kind == ActionKind::Activate && (100..107).contains(&act.key.0) {
            let idx = (act.key.0 - 100) as u8;
            if m.selected != idx {
                m.selected = idx;
                return Change::View;
            }
        }
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        const ITEMS: &[(Key, TextRef)] = &[
            (Key(100), TextRef::Static("仪表盘")),
            (Key(101), TextRef::Static("设置")),
            (Key(102), TextRef::Static("诊断")),
            (Key(103), TextRef::Static("提示音")),
            (Key(104), TextRef::Static("刷新")),
            (Key(105), TextRef::Static("取消")),
            (Key(106), TextRef::Static("恢复")),
        ];
        let t = Theme::DARK;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background),
            move |root| {
                liuli_widgets::tabs::tab_strip(
                    root,
                    Key(10),
                    ITEMS,
                    Key(100 + u32::from(m.selected)),
                    liuli_widgets::TabLayout::Scroll,
                    t,
                )
            },
        )
    }
}

#[test]
fn tab_bar_preserves_offset_for_visible_tabs_and_peeks_neighbors_at_edges() {
    let mut storage = Storage::new();
    let mut app = AppSession::<TabPeekConsumerApp>::new(
        &mut storage,
        TabPeekModel { selected: 0 },
        app_fonts(),
        Size::new(210, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 16u64;

    let tap_pt = |app: &mut AppSession<'_, '_, TabPeekConsumerApp>, t: &mut u64, pos: Point| {
        *t += 16;
        app.step(
            InstantMs(*t),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos,
            }),
            true,
        )
        .unwrap();
        *t += 16;
        app.step(
            InstantMs(*t),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos,
            }),
            true,
        )
        .unwrap();
    };

    // 1. Selecting an already comfortable rightward tab (`Key(101)`) from `offset = 0` keeps `scroll_y == 0`!
    let r1 = app
        .engine()
        .active_tree()
        .node_by_key(Key(101))
        .unwrap()
        .layout_rect;
    tap_pt(
        &mut app,
        &mut now,
        Point::new(r1.x + r1.w as i32 / 2, r1.y + r1.h as i32 / 2),
    );
    assert_eq!(app.engine().model().selected, 1);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .scroll_y,
        0
    );

    // 2. Selecting a rightward tab near/beyond the right edge (`Key(103)`) reveals `Key(103)` WITH right peek
    //    on `Key(104)` instead of pinning `Key(103)` flush to the rightmost pixel!
    let vis3 = app
        .engine()
        .active_tree()
        .node_by_key(Key(103))
        .unwrap()
        .visible_rect;
    assert!(vis3.w > 0);
    tap_pt(
        &mut app,
        &mut now,
        Point::new(vis3.x + vis3.w as i32 / 2, vis3.y + vis3.h as i32 / 2),
    );
    assert_eq!(app.engine().model().selected, 3);
    let tree = app.engine().active_tree();
    let bar_clip = tree.node_by_key(Key(103)).unwrap().clip_rect;
    let tab3 = tree.node_by_key(Key(103)).unwrap();
    let tab4 = tree.node_by_key(Key(104)).unwrap();
    assert_eq!(tab3.visible_rect, tab3.layout_rect);
    assert!(
        tab3.layout_rect.right64() < bar_clip.right64(),
        "selected rightward tab must leave peek margin instead of slamming to right edge: tab3={:?} clip={bar_clip:?}",
        tab3.layout_rect
    );
    assert!(
        tab4.visible_rect.w >= tab4.layout_rect.w / 3,
        "next tab Key(104) must peek visibly on the right: vis={:?} full={:?}",
        tab4.visible_rect,
        tab4.layout_rect
    );

    // 3. Manually scroll all the way to the right end, then click an already-centered rightward tab:
    //    `scroll_y` MUST stay completely stationary (never resetting to `-1 -> 0` and snapping right!).
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: Point::new(185, 16),
        }),
        true,
    )
    .unwrap();
    now += 16;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: Point::new(5, 16),
        }),
        true,
    )
    .unwrap();
    now += 200;
    app.step(
        InstantMs(now),
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: Point::new(5, 16),
        }),
        true,
    )
    .unwrap();

    let scrolled_end = app
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .scroll_y;
    let tab4_before = app
        .engine()
        .active_tree()
        .node_by_key(Key(104))
        .unwrap()
        .layout_rect;
    assert!(
        tab4_before.x >= bar_clip.x + 20 && tab4_before.right64() <= bar_clip.right64() - 20,
        "Key(104) should sit comfortably inside viewport after scrolling to end: {tab4_before:?}"
    );
    tap_pt(
        &mut app,
        &mut now,
        Point::new(
            tab4_before.x + tab4_before.w as i32 / 2,
            tab4_before.y + tab4_before.h as i32 / 2,
        ),
    );
    assert_eq!(app.engine().model().selected, 4);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .scroll_y,
        scrolled_end,
        "clicking an already-comfortable rightward tab must keep TabBar stationary"
    );
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(104))
            .unwrap()
            .layout_rect,
        tab4_before
    );

    // 4. Keyboard Left navigation back toward `Key(101)` reveals a left neighbor peek (`Key(100)`),
    //    and reaching `Key(100)` returns cleanly to `scroll_y == 0`.
    for _ in 0..3 {
        now += 16;
        app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Left)), true)
            .unwrap();
    }
    assert_eq!(app.engine().model().selected, 1);
    let tree = app.engine().active_tree();
    let tab1 = tree.node_by_key(Key(101)).unwrap();
    let tab0 = tree.node_by_key(Key(100)).unwrap();
    assert!(tab1.layout_rect.x > bar_clip.x);
    assert!(tab0.visible_rect.w >= tab0.layout_rect.w / 3);

    now += 16;
    app.step(InstantMs(now), Some(RawInput::Nav(NavDir::Left)), true)
        .unwrap();
    assert_eq!(app.engine().model().selected, 0);
    assert_eq!(
        app.engine()
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .scroll_y,
        0
    );
}

#[test]
fn virtual_list_fill_adapts_window_to_parent_height_and_scrolls_smoothly() {
    use core::num::NonZeroU16;
    use liuli_widgets::{ButtonVariant, Theme, VirtualListState, virtual_list_fill};

    const V_ROOT: Key = Key(9000);
    const V_BOX: Key = Key(9001);
    const V_LIST: Key = Key(9002);
    const V_TOP: Key = Key(9003);
    const V_BOT: Key = Key(9004);
    const ROW_BASE: u32 = 10_000;
    const ROW_H: u16 = 36;

    #[derive(Clone, Copy)]
    struct VModel {
        parent_h: u32,
        list: VirtualListState,
    }

    #[derive(Clone, Copy, Debug)]
    enum VMsg {
        Scroll(i32),
        SetParentHeight(u32),
    }

    struct VApp;
    impl App for VApp {
        type Model = VModel;
        type ViewState = ();
        type Msg = VMsg;

        const ADAPTIVE_LAYOUT: bool = true;

        fn resolve_layout(m: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
            m.list.sync_layout(layout, V_LIST)
        }

        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }

        fn on_scroll(_: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
            (key == V_LIST).then_some(VMsg::Scroll(offset))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            match msg {
                VMsg::Scroll(off) => {
                    if m.list.on_scroll(off) {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                VMsg::SetParentHeight(h) => {
                    m.parent_h = h;
                    Change::View
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let parent_h = m.parent_h;
            let list_state = m.list;
            layout(
                V_ROOT,
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(Theme::LIGHT.background),
                move |ui| {
                    ui.column(
                        V_BOX,
                        Props::new().size(Length::Fill(1), Length::Px(parent_h)),
                        move |col| {
                            virtual_list_fill(
                                col,
                                [V_LIST, V_TOP, V_BOT],
                                1000,
                                NonZeroU16::new(ROW_H).unwrap(),
                                &list_state,
                                ScrollPolicy::FREE,
                                |list, idx| {
                                    let props = Theme::LIGHT
                                        .button(ButtonVariant::Ghost)
                                        .width(Length::Fill(1))
                                        .height(Length::Px(u32::from(ROW_H)))
                                        .text(TextRef::Static("Row"));
                                    list.button(Key(ROW_BASE + idx), props)
                                },
                            )
                        },
                    )
                },
            )
        }
    }

    let materialized_rows = |app: &AppSession<'_, '_, VApp>| -> Vec<u32> {
        let mut rows: Vec<u32> = app
            .engine()
            .active_tree()
            .nodes
            .iter()
            .filter(|n| n.occupied && (ROW_BASE..ROW_BASE + 1000).contains(&n.key.0))
            .map(|n| n.key.0 - ROW_BASE)
            .collect();
        rows.sort_unstable();
        rows
    };

    // 1. Mount inside 180px parent container without passing any pixel viewport.
    let mut storage_180 = Box::new(Storage::new());
    let mut app_180 = AppSession::<VApp>::with_profile(
        &mut storage_180,
        VModel {
            parent_h: 180,
            list: VirtualListState::new(),
        },
        app_fonts(),
        Size::new(320, 480),
        InstantMs(0),
        InputProfile::HYBRID,
        true,
    )
    .unwrap();
    assert_eq!(app_180.engine().model().list.viewport_height(), 180);
    let rows_180 = materialized_rows(&app_180);
    assert_eq!(rows_180, vec![0, 1, 2, 3, 4, 5]);

    // 2. Mount inside 440px parent container: layout alone expands materialized window.
    let mut storage_440 = Box::new(Storage::new());
    let app_440 = AppSession::<VApp>::with_profile(
        &mut storage_440,
        VModel {
            parent_h: 440,
            list: VirtualListState::new(),
        },
        app_fonts(),
        Size::new(320, 480),
        InstantMs(0),
        InputProfile::HYBRID,
        true,
    )
    .unwrap();
    assert_eq!(app_440.engine().model().list.viewport_height(), 440);
    let rows_440 = materialized_rows(&app_440);
    assert_eq!(rows_440, (0..14).collect::<Vec<u32>>());

    // Dynamically changing parent container height updates the materialized window too.
    app_180
        .message(InstantMs(16), VMsg::SetParentHeight(440), true)
        .unwrap();
    assert_eq!(app_180.engine().model().list.viewport_height(), 440);
    assert_eq!(materialized_rows(&app_180), (0..14).collect::<Vec<u32>>());
    app_180
        .message(InstantMs(32), VMsg::SetParentHeight(180), true)
        .unwrap();
    assert_eq!(app_180.engine().model().list.viewport_height(), 180);
    assert_eq!(materialized_rows(&app_180), vec![0, 1, 2, 3, 4, 5]);

    // 3. Keyboard focus navigation scrolls smoothly row by row through the 180px viewport.
    let mut now = 48u64;
    let mut prev_offset = 0i32;
    assert_eq!(app_180.engine().focus().focused_key(), Some(Key(ROW_BASE)));
    for expected_idx in 1..=8u32 {
        now += 16;
        app_180
            .step(InstantMs(now), Some(RawInput::Nav(NavDir::Down)), true)
            .unwrap();
        assert_eq!(
            app_180.engine().focus().focused_key(),
            Some(Key(ROW_BASE + expected_idx)),
            "keyboard Nav::Down must step sequentially to row {expected_idx}"
        );
        let cur_offset = app_180.engine().model().list.offset;
        assert!(
            cur_offset >= prev_offset,
            "offset must move monotonically during downward nav: prev={prev_offset}, cur={cur_offset}"
        );
        prev_offset = cur_offset;
        let focused_node = app_180
            .engine()
            .active_tree()
            .node_by_key(Key(ROW_BASE + expected_idx))
            .unwrap();
        assert_eq!(
            focused_node.visible_rect, focused_node.layout_rect,
            "focused row {expected_idx} must remain fully visible inside 180px viewport"
        );
    }
    assert!(
        prev_offset > 0,
        "navigating down past 180px viewport must scroll list smoothly"
    );

    // 4. Wheel scrolling updates materialized rows cleanly.
    let list_rect = app_180
        .engine()
        .active_tree()
        .node_by_key(V_LIST)
        .unwrap()
        .visible_rect;
    let mid = Point::new(
        list_rect.x + list_rect.w as i32 / 2,
        list_rect.y + list_rect.h as i32 / 2,
    );
    now += 16;
    app_180
        .step(
            InstantMs(now),
            Some(RawInput::PointerWheel {
                pos: mid,
                delta: Point::new(0, 180 - prev_offset),
            }),
            true,
        )
        .unwrap();
    assert_eq!(app_180.engine().model().list.offset, 180);
    let rows_after_wheel = materialized_rows(&app_180);
    assert_eq!(rows_after_wheel, vec![4, 5, 6, 7, 8, 9, 10]);
}

fn synthetic_lf4(ascent: i16, descent: u16) -> Vec<u8> {
    let entries = [(' ', 8u16), ('0', 10), ('□', 10)];
    let count = entries.len() as u16;
    let fallback_idx = 2u16;
    let table_offset = 24u32;
    let bitmap_offset = 24u32 + u32::from(count) * 20;
    let mut table = Vec::new();
    let mut bitmaps = Vec::new();
    for &(ch, adv) in &entries {
        let off = bitmaps.len() as u32;
        bitmaps.push(0xFF);
        table.extend_from_slice(&(ch as u32).to_le_bytes());
        table.extend_from_slice(&adv.to_le_bytes());
        table.extend_from_slice(&0i16.to_le_bytes());
        table.extend_from_slice(&ascent.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&0u16.to_le_bytes());
        table.extend_from_slice(&off.to_le_bytes());
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"LLF4");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&ascent.to_le_bytes());
    out.extend_from_slice(&descent.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&fallback_idx.to_le_bytes());
    out.extend_from_slice(&table_offset.to_le_bytes());
    out.extend_from_slice(&bitmap_offset.to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    out
}

struct SelfMeasureApp;

impl App for SelfMeasureApp {
    type Model = FontId;
    type ViewState = ();
    type Msg = ();

    const ADAPTIVE_LAYOUT: bool = true;

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(font: &Self::Model) -> impl Scene {
        let theme = Theme::LIGHT.with_font(*font).with_control_height(0);
        layout(
            Key(500),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            move |ui| {
                ui.column(
                    Key(509),
                    Props::new().size(Length::Fill(1), Length::Content).gap(4),
                    move |col| {
                        calendar(
                            col,
                            Key(501),
                            CalendarState::default(),
                            Length::Fill(1),
                            0,
                            theme,
                        )?;
                        date_picker(
                            col,
                            Key(502),
                            DatePickerState::default(),
                            Length::Fill(1),
                            0,
                            theme,
                        )?;
                        time_picker(
                            col,
                            Key(503),
                            TimePickerState::default(),
                            Length::Fill(1),
                            0,
                            theme,
                        )?;
                        duration_picker(
                            col,
                            Key(504),
                            DurationPickerState::default(),
                            Length::Fill(1),
                            theme,
                        )?;
                        duration_picker_sized(
                            col,
                            Key(505),
                            DurationPickerState::default(),
                            Length::Fill(1),
                            0,
                            theme,
                        )?;
                        roller(
                            col,
                            Key(506),
                            Length::Fill(1),
                            0,
                            RollerState::new(&["A", "B", "C"], 1, true),
                            theme,
                        )?;
                        range_slider(
                            col,
                            Key(507),
                            RangeSliderState::default(),
                            Length::Fill(1),
                            theme,
                        )?;
                        color_temp_slider(col, Key(508), 4000, 2700, 6500, theme)?;
                        Ok(())
                    },
                )
            },
        )
    }
}

fn measure_controls_for(font: FontId) -> [u32; 8] {
    let display_bytes = synthetic_lf4(28, 6);
    let fonts = app_fonts().with_slot(
        FontId::Display28,
        Lf4Font::from_bytes(&display_bytes).expect("display28"),
    );
    let mut storage = Box::new(Storage::new());
    let session = AppSession::<SelfMeasureApp>::with_profile(
        &mut storage,
        font,
        fonts,
        Size::new(320, 1200),
        InstantMs(0),
        InputProfile::HYBRID,
        true,
    )
    .expect("session");
    let tree = session.engine().active_tree();
    [501u32, 502, 503, 504, 505, 506, 507, 508]
        .map(|id| tree.node_by_key(Key(id)).expect("node").layout_rect.h)
}

#[test]
fn self_measured_controls_scale_across_small12_and_display28() {
    let small = measure_controls_for(FontId::Small12);
    let display = measure_controls_for(FontId::Display28);
    let names = [
        "calendar",
        "date_picker",
        "time_picker",
        "duration_picker",
        "duration_picker_sized",
        "roller",
        "range_slider",
        "color_temp_slider",
    ];
    for i in 0..small.len() {
        assert!(
            small[i] > 0,
            "{} must self-measure to non-zero height at Small12, got {}",
            names[i],
            small[i]
        );
        assert!(
            display[i] > small[i],
            "{} must scale up from Small12 ({}) to Display28 ({})",
            names[i],
            small[i],
            display[i]
        );
    }
}

#[derive(Clone, Copy)]
struct VarVModel {
    parent_h: u32,
    list: VirtualListState,
    heights: HeightCache<24>,
}

#[derive(Clone, Copy, Debug)]
enum VarVMsg {
    Scroll(i32),
    SetParentHeight(u32),
}

struct VarVApp;

impl App for VarVApp {
    type Model = VarVModel;
    type ViewState = ();
    type Msg = VarVMsg;

    const ADAPTIVE_LAYOUT: bool = true;

    fn resolve_layout(m: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        m.list.sync_layout(layout, Key(601))
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn on_scroll(_: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
        (key == Key(601)).then_some(VarVMsg::Scroll(offset))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            VarVMsg::Scroll(off) => {
                if m.list.on_scroll(off) {
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
            VarVMsg::SetParentHeight(h) => {
                m.parent_h = h;
                Change::View
            }
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let parent_h = m.parent_h;
        let list_state = m.list;
        let heights = m.heights;
        layout(
            Key(600),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Theme::LIGHT.background),
            move |ui| {
                ui.column(
                    Key(604),
                    Props::new().size(Length::Fill(1), Length::Px(parent_h)),
                    move |col| {
                        variable_virtual_list_fill(
                            col,
                            [Key(601), Key(602), Key(603)],
                            24,
                            &heights,
                            &list_state,
                            ScrollPolicy::FREE,
                            |row_ui, idx, h| {
                                let props = Theme::LIGHT
                                    .button(ButtonVariant::Ghost)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(u32::from(h)))
                                    .text(TextRef::Static("Row"));
                                row_ui.button(Key(610 + idx), props)
                            },
                        )
                    },
                )
            },
        )
    }
}

fn var_materialized_rows(session: &AppSession<'_, '_, VarVApp>) -> Vec<u32> {
    (0..24u32)
        .filter(|i| {
            session
                .engine()
                .active_tree()
                .node_by_key(Key(610 + *i))
                .is_some()
        })
        .collect()
}

#[test]
fn variable_virtual_list_fill_adapts_window_to_parent_height() {
    let mut heights = HeightCache::<24>::new(NonZeroU16::new(32).unwrap());
    for i in 0..24u32 {
        heights.set_height(i as usize, 24 + ((i % 4) as u16) * 12);
    }
    let mut storage = Box::new(Storage::new());
    let mut app = AppSession::<VarVApp>::with_profile(
        &mut storage,
        VarVModel {
            parent_h: 120,
            list: VirtualListState::new(),
            heights,
        },
        app_fonts(),
        Size::new(320, 480),
        InstantMs(0),
        InputProfile::HYBRID,
        true,
    )
    .expect("session");
    assert_eq!(app.engine().model().list.viewport_height(), 120);
    let rows_120 = var_materialized_rows(&app);
    assert!(!rows_120.is_empty() && rows_120.len() <= 6);

    app.message(InstantMs(16), VarVMsg::SetParentHeight(360), true)
        .unwrap();
    assert_eq!(app.engine().model().list.viewport_height(), 360);
    let rows_360 = var_materialized_rows(&app);
    assert!(rows_360.len() > rows_120.len());

    let rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(601))
        .unwrap()
        .visible_rect;
    let mid = Point::new(rect.x + rect.w as i32 / 2, rect.y + rect.h as i32 / 2);
    app.step(
        InstantMs(32),
        Some(RawInput::PointerWheel {
            pos: mid,
            delta: Point::new(0, 200),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().list.offset, 200);
    let rows_scrolled = var_materialized_rows(&app);
    assert!(rows_scrolled[0] > 0);
}

#[test]
fn w5_localisation_responsive_overlays_and_auto_compact_form_rows() {
    use liuli::core::paint::PaintCmd;
    use liuli_widgets::{
        CalendarDate, CalendarLabels, CalendarState, CalendarTitleOrder, DateOrder,
        DatePickerState, FormRowSpec, ImeState, InputMode, SoftKeyLabels, Theme, form_row,
        paint_calendar, paint_date_picker,
    };

    // 1. CalendarLabels + CalendarTitleOrder
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let cal_labels = CalendarLabels::DEFAULT
        .with_month_names(&MONTHS)
        .with_title_order(CalendarTitleOrder::MonthYear);
    let cal = CalendarState::new(CalendarDate::new(2026, 3, 15)).with_labels(cal_labels);

    struct CalApp(CalendarState);
    impl App for CalApp {
        type Model = Self;
        type ViewState = ();
        type Msg = ();
        fn view(_: &Self) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                calendar(
                    ui,
                    Key(2),
                    CalendarState::default(),
                    Length::Fill(1),
                    160,
                    Theme::LIGHT,
                )
            })
        }
        fn paint_model(
            m: &Self,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                paint_calendar(m.0, props, canvas.state, canvas)?;
            }
            Ok(())
        }
        fn on_action(_: &Self, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Self, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let mut store = Box::new(Storage::new());
    let s = AppSession::<CalApp>::new(
        &mut store,
        CalApp(cal),
        app_fonts(),
        Size::new(240, 200),
        InstantMs(0),
        true,
    )
    .unwrap();
    let header_texts: Vec<&str> = s
        .engine()
        .active_commands()
        .as_slice()
        .iter()
        .filter_map(|cmd| {
            if let PaintCmd::InlineText { bytes, len, .. } = cmd {
                std::str::from_utf8(&bytes[..usize::from(*len)]).ok()
            } else {
                None
            }
        })
        .collect();
    assert!(
        header_texts.contains(&"Mar 2026"),
        "expected localized 'Mar 2026', got {header_texts:?}"
    );

    // 2. DateOrder (Dmy: col 0=Day, col 1=Month, col 2=Year)
    let mut dp = DatePickerState::new(CalendarDate::new(2026, 5, 19)).with_order(DateOrder::Dmy);
    assert_eq!(dp.order(), DateOrder::Dmy);
    dp.select_field(0);
    assert!(dp.step_field(1));
    assert_eq!(dp.date, CalendarDate::new(2026, 5, 20));
    dp.select_field(2);
    assert!(dp.step_field(1));
    assert_eq!(dp.date, CalendarDate::new(2027, 5, 20));

    struct DpApp(DatePickerState);
    impl App for DpApp {
        type Model = Self;
        type ViewState = ();
        type Msg = ();
        fn view(m: &Self) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                date_picker(ui, Key(2), m.0, Length::Fill(1), 120, Theme::LIGHT)
            })
        }
        fn paint_model(
            m: &Self,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                paint_date_picker(m.0, props, canvas.state, canvas)?;
            }
            Ok(())
        }
        fn on_action(_: &Self, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Self, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let mut dp_store = Box::new(Storage::new());
    let dp_s = AppSession::<DpApp>::new(
        &mut dp_store,
        DpApp(dp),
        app_fonts(),
        Size::new(220, 140),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut year_x = None;
    let mut day_x = None;
    for cmd in dp_s.engine().active_commands().as_slice() {
        if let PaintCmd::InlineText {
            bytes, len, pos, ..
        } = cmd
        {
            match &bytes[..usize::from(*len)] {
                b"2027" => year_x = Some(pos.x),
                b"20" => day_x = Some(pos.x),
                _ => {}
            }
        }
    }
    assert!(
        day_x.unwrap() < year_x.unwrap(),
        "Dmy must place Day ({day_x:?}) left of Year ({year_x:?})"
    );

    // 3. SoftKeyLabels mode labels
    let custom_labels = SoftKeyLabels {
        mode_pinyin: "拼音",
        mode_t9: "九键",
        mode_en: "英",
        mode_num: "数",
        mode_sym: "符",
        ..SoftKeyLabels::DEFAULT
    };
    assert_eq!(custom_labels.mode_label(InputMode::ZhPinyin), "拼音");
    assert_eq!(custom_labels.mode_label(InputMode::EnUpper), "英");
    let ime = ImeState::new(InputMode::Numeric).with_labels(custom_labels);
    assert_eq!(ime.mode_label(), "数");
    assert_eq!(SoftKeyLabels::DEFAULT.mode_label(InputMode::EnUpper), "EN");

    // 4. BottomSheet::with_relative_detents + view_responsive + NavigationDrawer + PullToRefresh
    let mut sheet = BottomSheet::new([0, 0, 0], OverlayPolicy::Modal).with_relative_detents(
        [0, 40, 80],
        90,
        260,
    );
    sheet.open_detent(1, InstantMs(0));
    sheet.advance(InstantMs(2000));
    struct SheetApp(BottomSheet<3>);
    impl App for SheetApp {
        type Model = Self;
        type ViewState = ();
        type Msg = ();
        fn view(m: &Self) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                form_row(
                    ui,
                    10,
                    FormRowSpec::new(TextRef::Static("Baud"))
                        .with_subtitle(TextRef::Static("Serial"))
                        .auto_compact(),
                    Theme::LIGHT,
                    |r| r.label(Key(19), Props::new().text("115200")),
                )?;
                m.0.view_responsive(ui, [Key(20), Key(21), Key(22)], Theme::LIGHT, |s| {
                    s.label(Key(23), Props::new().text("Sheet"))
                })
            })
        }
        fn on_action(_: &Self, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Self, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let mut sh_store = Box::new(Storage::new());
    let sh_narrow = AppSession::<SheetApp>::new(
        &mut sh_store,
        SheetApp(sheet),
        app_fonts(),
        Size::new(200, 300),
        InstantMs(0),
        false,
    )
    .unwrap();
    // 40% of 300 = 120px (within [90, 260]).
    assert_eq!(
        sh_narrow
            .engine()
            .active_tree()
            .node_by_key(Key(21))
            .unwrap()
            .layout_rect
            .h,
        120
    );
    // FormRow auto_compact on 200px viewport omits subtitle (Key(15)) and places trailing row at Key(14).
    assert!(
        sh_narrow
            .engine()
            .active_tree()
            .node_by_key(Key(15))
            .is_none()
    );

    let mut sh_store_wide = Box::new(Storage::new());
    let sh_wide = AppSession::<SheetApp>::new(
        &mut sh_store_wide,
        SheetApp(sheet),
        app_fonts(),
        Size::new(400, 300),
        InstantMs(0),
        false,
    )
    .unwrap();
    assert!(
        sh_wide
            .engine()
            .active_tree()
            .node_by_key(Key(15))
            .is_some()
    );

    let drawer_narrow = liuli_widgets::NavigationDrawer::for_viewport(240, &Theme::LIGHT);
    let drawer_wide = liuli_widgets::NavigationDrawer::for_viewport(800, &Theme::LIGHT);
    assert!(!drawer_narrow.is_wide(240));
    assert!(drawer_wide.is_wide(800));
    assert!(drawer_wide.drawer_w > drawer_narrow.drawer_w);

    let ptr_compact = liuli_widgets::PullToRefresh::for_theme(&Theme::DARK);
    let mut big_theme = Theme::DARK;
    big_theme.density.control_height = 44;
    big_theme.density.pad_y = 10;
    let ptr_big = liuli_widgets::PullToRefresh::for_theme(&big_theme);
    assert!(ptr_big.threshold_px() > ptr_compact.threshold_px());
}
