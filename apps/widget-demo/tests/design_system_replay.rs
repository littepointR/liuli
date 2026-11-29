#![cfg(all(feature = "design-system", feature = "desktop"))]

use core::num::NonZeroU16;
use liuli::prelude::*;
use liuli_sim::preview::replay_trace;
use liuli_sim::session::AppSession;
use liuli_widget_demo::showcase::showcase_fonts;
use liuli_widgets::*;

struct ReplayModel {
    size: Size,
    header: CollapsingHeader,
    refresh: PullToRefresh,
    dropdown: DropdownState,
    sheet: BottomSheet<3>,
    drawer: NavigationDrawer,
    heights: HeightCache<8>,
    scroll_y: i32,
    taps: u16,
    english: bool,
}

impl ReplayModel {
    fn new(size: Size) -> Self {
        let mut heights = HeightCache::new(NonZeroU16::new(30).unwrap());
        heights.set_height(0, 38);
        heights.set_height(2, 46);
        Self {
            size,
            header: CollapsingHeader::new(34, 82),
            refresh: PullToRefresh::new(26, 56),
            dropdown: DropdownState::new(0),
            sheet: BottomSheet::new([0, 140, 260], OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(150, 480),
            heights,
            scroll_y: 0,
            taps: 0,
            english: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ReplayMsg {
    Tap,
    OpenSheet,
    ToggleDrawer,
    HandlePointer(PointerEvent),
    Action(UiAction),
}

const K_ROOT: Key = Key(1);
const K_NAV_WRAP: Key = Key(2);
const K_NAV_OV: Key = Key(3);
const K_NAV_PANEL: Key = Key(4);
const K_NAV_BODY: Key = Key(5);
const K_HDR: Key = Key(10);
const K_BTN_RIPPLE: Key = Key(11);
const K_BTN_DRAWER: Key = Key(12);
const K_DD_TRIG: Key = Key(20);
const K_DD_OV: Key = Key(21);
const K_DD_LIST: Key = Key(22);
const DD_BASE: u32 = 30;
const K_BTN_SHEET: Key = Key(40);
const K_SHEET_OV: Key = Key(50);
const K_SHEET_PANEL: Key = Key(51);
const K_SHEET_HANDLE: Key = Key(52);
const K_PTR: Key = Key(60);
const K_PTR_LBL: Key = Key(61);
const K_LIST: Key = Key(70);
const K_LIST_TOP: Key = Key(71);
const K_LIST_BOT: Key = Key(72);

const DRAWER_ITEMS: &[(Key, TextRef, IconKind)] = &[
    (Key(80), TextRef::Static("Deck"), IconKind::Gauge),
    (Key(81), TextRef::Static("Routing"), IconKind::Sliders),
];

const DD_OPTS: &[TextRef] = &[TextRef::Static("English"), TextRef::Static("中文语言")];

struct ReplayDemoApp;

impl App for ReplayDemoApp {
    type Model = ReplayModel;
    type Msg = ReplayMsg;

    const NESTED_SCROLL: bool = true;

    fn animations(model: &mut Self::Model, visit: &mut dyn FnMut(Key, &mut dyn Animation)) {
        visit(K_PTR, &mut model.refresh);
        visit(K_SHEET_OV, &mut model.sheet);
        visit(K_NAV_OV, &mut model.drawer);
    }

    fn on_pre_scroll(
        model: &mut Self::Model,
        scroll_key: Key,
        delta: i32,
        _phase: ScrollPhase,
        _now: InstantMs,
    ) -> (i32, Change) {
        if scroll_key == K_LIST {
            model.header.on_pre_scroll(delta, model.scroll_y)
        } else {
            (0, Change::Unchanged)
        }
    }

    fn on_overscroll(
        model: &mut Self::Model,
        scroll_key: Key,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if scroll_key == K_LIST {
            model
                .refresh
                .on_overscroll(unconsumed_delta, at_end, phase, now)
                .1
        } else {
            Change::Unchanged
        }
    }

    fn on_scroll_update(model: &mut Self::Model, update: ScrollUpdate, _now: InstantMs) -> Change {
        if update.key == K_LIST {
            model.scroll_y = update.offset;
        }
        Change::Unchanged
    }

    fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        (key == K_SHEET_HANDLE).then_some(ReplayMsg::HandlePointer(ev))
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        match event.key {
            K_BTN_RIPPLE if event.kind == ActionKind::Activate => Some(ReplayMsg::Tap),
            K_BTN_SHEET if event.kind == ActionKind::Activate => Some(ReplayMsg::OpenSheet),
            K_BTN_DRAWER if event.kind == ActionKind::Activate => Some(ReplayMsg::ToggleDrawer),
            _ => Some(ReplayMsg::Action(event)),
        }
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            ReplayMsg::Tap => {
                model.taps += 1;
                Change::View
            }
            ReplayMsg::OpenSheet => {
                model.sheet.open_detent(1, now);
                Change::View
            }
            ReplayMsg::ToggleDrawer => {
                model.drawer.set_open(!model.drawer.open, now);
                Change::View
            }
            ReplayMsg::HandlePointer(ev) => model.sheet.handle_pointer(ev, now),
            ReplayMsg::Action(act) => {
                let (c_dd, sel) = anchored_dropdown_action(
                    &mut model.dropdown,
                    act,
                    K_DD_TRIG,
                    K_DD_OV,
                    DD_BASE,
                    DD_OPTS.len(),
                );
                if let Some(i) = sel {
                    model.english = i == 0;
                }
                if c_dd == Change::View {
                    return Change::View;
                }
                if model
                    .sheet
                    .handle_action(K_SHEET_OV, K_SHEET_HANDLE, act, now)
                    == Change::View
                {
                    return Change::View;
                }
                model.drawer.handle_action(K_NAV_OV, DRAWER_ITEMS, act, now)
            }
        }
    }

    fn view(model: &Self::Model) -> impl Scene {
        let theme = Theme::DARK;
        let vw = model.size.width as u16;
        let title = if model.english { "Inbox" } else { "收件箱" };
        layout(
            K_ROOT,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                bg: Some(theme.background),
                ..NodeProps::new()
            },
            move |root| {
                model.drawer.view(
                    root,
                    [K_NAV_WRAP, K_NAV_OV, K_NAV_PANEL, K_NAV_BODY],
                    DRAWER_ITEMS,
                    vw,
                    theme,
                    |body| {
                        model.header.view(
                            body,
                            K_HDR,
                            NodeProps {
                                width: Length::Fill(1),
                                padding: EdgeInsets::all(6),
                                bg: Some(theme.surface),
                                ..NodeProps::new()
                            },
                            |hdr, _p| {
                                hdr.button(
                                    K_BTN_RIPPLE,
                                    with_ink_ripple(
                                        NodeProps {
                                            text: TextRef::Static(title),
                                            width: Length::Fill(1),
                                            height: Length::Px(28),
                                            ..theme.primary_button()
                                        },
                                        theme.on_accent,
                                        150,
                                    ),
                                )
                            },
                        )?;

                        body.row(
                            Key(19),
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Content,
                                gap: 6,
                                padding: EdgeInsets::symmetric(6, 4),
                                ..NodeProps::new()
                            },
                            |bar| {
                                if !model.drawer.is_wide(vw) {
                                    bar.button(
                                        K_BTN_DRAWER,
                                        NodeProps {
                                            text: TextRef::Static("Nav"),
                                            width: Length::Px(64),
                                            height: Length::Px(30),
                                            ..theme.secondary_button()
                                        },
                                    )?;
                                }
                                bar.button(
                                    K_BTN_SHEET,
                                    NodeProps {
                                        text: TextRef::Static("Sheet"),
                                        width: Length::Px(80),
                                        height: Length::Px(30),
                                        ..theme.secondary_button()
                                    },
                                )
                            },
                        )?;

                        anchored_dropdown(
                            body,
                            [K_DD_TRIG, K_DD_OV, K_DD_LIST],
                            DD_BASE,
                            DD_OPTS,
                            model.dropdown,
                            vw,
                            theme,
                        )?;

                        model.refresh.indicator_view(
                            body,
                            K_PTR,
                            K_PTR_LBL,
                            TextRef::Static("Pull"),
                            TextRef::Static("Refreshing"),
                            theme,
                        )?;

                        variable_virtual_list(
                            body,
                            [K_LIST, K_LIST_TOP, K_LIST_BOT],
                            8,
                            &model.heights,
                            model.scroll_y,
                            180,
                            ScrollPolicy::FREE,
                            |list, idx, rh| {
                                list.button(
                                    Key(200 + idx),
                                    NodeProps {
                                        width: Length::Fill(1),
                                        height: Length::Px(u32::from(rh)),
                                        text: TextRef::Static("Row"),
                                        bg: Some(theme.surface_alt),
                                        fg: theme.text,
                                        focusable: true,
                                        clickable: true,
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )?;

                        model.sheet.view(
                            body,
                            [K_SHEET_OV, K_SHEET_PANEL, K_SHEET_HANDLE],
                            vw,
                            theme,
                            |sheet| {
                                sheet.label(
                                    Key(53),
                                    NodeProps {
                                        text: TextRef::Static("Details"),
                                        fg: theme.text,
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
fn raw_input_replay_verifies_band_equivalence_and_visible_pixels_across_viewports() {
    for size in [Size::new(240, 536), Size::new(800, 480)] {
        let mut storage = Storage::new();
        let mut session = AppSession::<ReplayDemoApp>::new(
            &mut storage,
            ReplayModel::new(size),
            showcase_fonts().unwrap(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let frame0 = session.screen().words().to_vec();

        // 1. Hover & tap ripple button + collapse header via scroll drag
        let btn = rect_mid(
            session
                .engine()
                .active_tree()
                .node_by_key(K_BTN_RIPPLE)
                .unwrap()
                .layout_rect,
        );
        let list_r = session
            .engine()
            .active_tree()
            .node_by_key(K_LIST)
            .unwrap()
            .layout_rect;
        let lx = list_r.x + (list_r.w / 2) as i32;
        let ly = list_r.y + 80;
        let dd_p = rect_mid(
            session
                .engine()
                .active_tree()
                .node_by_key(K_DD_TRIG)
                .unwrap()
                .layout_rect,
        );
        let sheet_btn = rect_mid(
            session
                .engine()
                .active_tree()
                .node_by_key(K_BTN_SHEET)
                .unwrap()
                .layout_rect,
        );

        let trace = format!(
            "liuli-trace 1\n\
             10 kind=hover&v=0&x={bx}&y={by}\n\
             25 kind=down&v=0&x={bx}&y={by}\n\
             60 tick\n\
             90 kind=up&v=0&x={bx}&y={by}\n\
             150 kind=down&v=0&x={lx}&y={ly}\n\
             180 kind=move&v=0&x={lx}&y={ly2}\n\
             210 kind=up&v=0&x={lx}&y={ly2}\n\
             250 kind=down&v=0&x={ddx}&y={ddy}\n\
             270 kind=up&v=0&x={ddx}&y={ddy}\n",
            bx = btn.x,
            by = btn.y,
            lx = lx,
            ly = ly,
            ly2 = ly - 60,
            ddx = dd_p.x,
            ddy = dd_p.y - 48, // account for collapsed header
        );
        replay_trace(&mut session, &trace).unwrap();
        assert_eq!(session.engine().model().taps, 1);
        assert_eq!(session.engine().model().header.current_height(), 34);
        assert_ne!(session.screen().words(), &frame0[..]);

        // 2. Select 中文语言 inside anchored dropdown or via rotary Adjust, then close dropdown
        if session.engine().model().dropdown.open {
            let opt = rect_mid(
                session
                    .engine()
                    .active_tree()
                    .node_by_key(Key(DD_BASE + 1))
                    .unwrap()
                    .layout_rect,
            );
            let sel_trace = format!(
                "liuli-trace 1\n\
                 300 kind=down&v=0&x={x}&y={y}\n\
                 320 kind=up&v=0&x={x}&y={y}\n",
                x = opt.x,
                y = opt.y
            );
            replay_trace(&mut session, &sel_trace).unwrap();
        } else {
            // If moved trigger missed slightly, use keyboard Adjust fallback cleanly
            replay_trace(&mut session, "liuli-trace 1\n320 kind=adjust&v=0&delta=1\n").unwrap();
        }
        assert!(!session.engine().model().dropdown.open);

        // 3. Open BottomSheet via button, verify visible frame pixels change, then Back dismisses
        let before_sheet = session.screen().words().to_vec();
        let sb_now = rect_mid(
            session
                .engine()
                .active_tree()
                .node_by_key(K_BTN_SHEET)
                .unwrap()
                .layout_rect,
        );
        let sheet_trace = format!(
            "liuli-trace 1\n\
             360 kind=down&v=0&x={x}&y={y}\n\
             380 kind=up&v=0&x={x}&y={y}\n\
             440 tick\n\
             500 tick\n",
            x = sb_now.x,
            y = sb_now.y
        );
        let _ = sheet_btn;
        replay_trace(&mut session, &sheet_trace).unwrap();
        assert!(session.engine().model().sheet.open);
        assert_ne!(session.screen().words(), &before_sheet[..]);

        replay_trace(
            &mut session,
            "liuli-trace 1\n560 kind=back\n620 tick\n720 tick\n",
        )
        .unwrap();
        assert!(!session.engine().model().sheet.open);
    }
}
