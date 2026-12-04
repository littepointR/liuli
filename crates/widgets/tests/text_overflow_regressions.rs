#![cfg(all(feature = "design-system", feature = "menu", feature = "mono"))]

use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame};
use liuli_sim::session::AppSession;
use liuli_widgets::*;

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");
const SMALL12_LF4: &[u8] = include_bytes!("assets/small12.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("body")).with_slot(
        FontId::Small12,
        Lf4Font::from_bytes(SMALL12_LF4).expect("small"),
    )
}

// ---------------------------------------------------------------------------
// 1. Marquee consumer + narrow container regressions across 7 widgets
// ---------------------------------------------------------------------------

struct OverflowWidgetsModel {
    mq_focus: Marquee,
    mq_fit: Marquee,
    mle: MultiLineState<256>,
    tree_expanded: bool,
}

#[derive(Debug)]
enum OverflowWidgetsMsg {
    Action(UiAction),
}

const K_ROOT: Key = Key(1);
const K_MQ_FOCUS: Key = Key(10);
const K_MQ_FIT: Key = Key(11);
const K_ACC: Key = Key(20);
const K_BANNER: u32 = 30;
const K_TABLE: u32 = 40;
const K_TREE: Key = Key(200);
const K_ROLLER: Key = Key(210);
const K_MLE: Key = Key(220);
const K_CHART: Key = Key(230);
const K_RICH: Key = Key(240);

const TABLE_COLS: &[TableColumn] = &[
    TableColumn::new("设备名称", Length::Fill(1), TextAlign::Start),
    TableColumn::new("温度状态详情说明", Length::Fill(1), TextAlign::End),
];
const TABLE_ROWS: &[&[&'static str]] = &[
    &["温度传感器A通道", "正常工作参数正常状态"],
    &["提示音监测模块B", "关闭静默模式启用中"],
];
const ROLLER_OPTS: &[&'static str] = &[
    "设备设置屏幕亮度调节选项",
    "实时监测设备温度采样模式",
    "恢复出厂默认配置状态确认",
];
const CHART_DATA: &[ChartSeries<'static>] = &[
    ChartSeries {
        name: "设备温度实时监测通道A",
        color: rgb8(64, 160, 255),
        values: &[10, 40, 25, 80, 55],
    },
    ChartSeries {
        name: "系统负载信号历史B",
        color: rgb8(64, 200, 120),
        values: &[30, 20, 60, 45, 70],
    },
];
const RICH_SPANS: &[TextSpan<'static>] = &[
    TextSpan::new("设备温度 "),
    TextSpan::new("查看详情").with_link(77).with_underline(true),
];

struct OverflowWidgetsApp;

impl App for OverflowWidgetsApp {
    type Model = OverflowWidgetsModel;
    type ViewState = ();
    type Msg = OverflowWidgetsMsg;

    const ADAPTIVE_LAYOUT: bool = true;

    fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(K_MQ_FOCUS, &mut m.mq_focus);
        bind(K_MQ_FIT, &mut m.mq_fit);
    }

    fn animation_paints_only(key: Key) -> bool {
        matches!(key, K_MQ_FOCUS | K_MQ_FIT)
    }

    fn resolve_layout(m: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {
        m.mq_focus.sync_layout(
            K_MQ_FOCUS,
            "设备设置屏幕亮度提示音实时监测长标签",
            FontId::Small12,
            4,
            cx,
        );
        m.mq_fit
            .sync_layout(K_MQ_FIT, "短标题", FontId::Small12, 4, cx);
        false
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            OverflowWidgetsMsg::Action(act) if act.key == K_MLE => {
                m.mle.insert_str("A");
                Change::View
            }
            OverflowWidgetsMsg::Action(_) => Change::View,
        }
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(OverflowWidgetsMsg::Action(action))
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let state = PaintState::default();
        if key == K_MQ_FOCUS {
            return paint_marquee_label(&m.mq_focus, props, state, canvas);
        }
        if key == K_MQ_FIT {
            return paint_marquee_label(&m.mq_fit, props, state, canvas);
        }
        if key == K_TREE {
            return paint_tree_row(
                TreeNodeSpec::new(props.text(), 4).with_children(true, m.tree_expanded),
                props,
                state,
                canvas,
            );
        }
        if key == K_ROLLER {
            return paint_roller(RollerState::new(ROLLER_OPTS, 0, true), props, state, canvas);
        }
        if key == K_MLE {
            // Focus state true on active line so horizontal cursor scrolling engages.
            let mut active = state;
            active.focused = canvas.is_focused();
            return paint_multi_line_editor(&m.mle, props, active, canvas);
        }
        if key == K_CHART {
            let axis = ChartAxisSpec::DEFAULT
                .with_x_labels(&["00:00:00", "01:00:00", "02:00:00", "03:00:00", "04:00:00"]);
            return paint_telemetry_chart(
                CHART_DATA,
                axis,
                None,
                ChartCursor::default(),
                props,
                canvas,
            );
        }
        if key == K_RICH {
            let opts = RichTextOptions::DEFAULT
                .with_max_lines(1, true)
                .with_align(TextAlign::Center);
            return paint_rich_text_with(RICH_SPANS, opts, props, canvas);
        }
        Ok(())
    }

    fn view(m: &Self::Model) -> impl Scene {
        let mut t = Theme::DARK.with_typography(Typography::STANDARD.with_body(FontId::Small12));
        t.typography.caption = FontId::Small12;
        layout(
            K_ROOT,
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background)
                .padding(EdgeInsets::all(4)),
            move |ui| {
                ui.column(
                    Key(2),
                    Props::new().size(Length::Fill(1), Length::Fill(1)).gap(3),
                    |c| {
                        c.leaf(
                            Key(9),
                            NodeKind::Button,
                            t.control()
                                .size(Length::Px(48), Length::Px(14))
                                .text(TextRef::Static("Init")),
                        )?;
                        marquee_label(
                            c,
                            K_MQ_FOCUS,
                            t.caption()
                                .width(Length::Px(96))
                                .padding(EdgeInsets::symmetric(4, 0))
                                .focusable(true)
                                .text(TextRef::Static("设备设置屏幕亮度提示音实时监测长标签")),
                            &m.mq_focus,
                        )?;
                        marquee_label(
                            c,
                            K_MQ_FIT,
                            t.caption()
                                .width(Length::Px(96))
                                .padding(EdgeInsets::symmetric(4, 0))
                                .focusable(true)
                                .text(TextRef::Static("短标题")),
                            &m.mq_fit,
                        )?;
                        accordion_header(
                            c,
                            K_ACC,
                            TextRef::Static("设备设置标题"),
                            Some(TextRef::Static("正常设备温度提示音参数非常长状态说明")),
                            false,
                            t,
                        )?;
                        banner(
                            c,
                            K_BANNER,
                            BannerKind::Warning,
                            TextRef::Static("设备温度异常监测"),
                            Some(TextRef::Static("恢复默认设置参数确认")),
                            t,
                        )?;
                        data_table(c, K_TABLE, TABLE_COLS, TABLE_ROWS, None, 18, t)?;
                        tree_row(
                            c,
                            K_TREE,
                            TreeNodeSpec::new(
                                TextRef::Static("设备设置屏幕亮度提示音实时监测树节点"),
                                4,
                            )
                            .with_children(true, m.tree_expanded),
                            t,
                        )?;
                        roller(
                            c,
                            K_ROLLER,
                            Length::Px(120),
                            42,
                            RollerState::new(ROLLER_OPTS, 0, true),
                            t,
                        )?;
                        multi_line_editor(c, K_MLE, Length::Px(100), 36, &m.mle, t)?;
                        c.custom(
                            K_CHART,
                            NodeProps::new()
                                .size(Length::Px(150), Length::Px(84))
                                .bg(t.surface)
                                .fg(t.text),
                        )?;
                        rich_text(c, K_RICH, Length::Px(90), 20, t)
                    },
                )
            },
        )
    }
}

#[test]
fn marquee_focus_sleep_wakeup_and_narrow_widget_overflows() {
    let mut storage = Storage::new();
    let mut mle =
        MultiLineState::from_text("设备设置屏幕亮度提示音实时监测\n第二行超长提示音监测状态文字");
    mle.move_vertical(false); // keep cursor on line 0 at col 0
    while mle.move_horizontal(true) {} // move to end of line 0

    let model = OverflowWidgetsModel {
        mq_focus: Marquee::new().with_pause_ms(400).with_speed(40),
        mq_fit: Marquee::new().with_pause_ms(400).with_speed(40),
        mle,
        tree_expanded: true,
    };

    let mut session = AppSession::<OverflowWidgetsApp>::new(
        &mut storage,
        model,
        fonts(),
        Size::new(180, 480),
        InstantMs(0),
        false,
    )
    .unwrap();

    let focused_key = |s: &AppSession<'_, '_, OverflowWidgetsApp>| {
        let tree = s.engine().active_tree();
        s.engine()
            .focus()
            .focused_slot(tree)
            .and_then(|slot| tree.nodes.get(slot as usize).map(|n| n.key))
    };

    // 1. Marquee sleeps with OnEvent while unfocused.
    assert_eq!(
        session.engine().next_wakeup(InstantMs(0), false),
        NextWakeup::OnEvent
    );

    // Move focus to K_MQ_FOCUS via pure RawInput::Nav(Next): sync_animations detects focus and starts pause timer.
    session
        .step(InstantMs(10), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(focused_key(&session), Some(K_MQ_FOCUS));
    assert_eq!(
        session.engine().next_wakeup(InstantMs(10), false),
        NextWakeup::At(InstantMs(410))
    );
    // Still paused at 200ms -> offset == 0.
    session.step(InstantMs(200), None, false).unwrap();
    assert_eq!(session.engine().model().mq_focus.offset_px(), 0);
    // Past pause at 700ms -> offset > 0 and active commands emit negative-shifted SubText.
    session.step(InstantMs(700), None, false).unwrap();
    assert!(session.engine().model().mq_focus.offset_px() > 0);
    let mq_x = session
        .engine()
        .active_commands()
        .as_slice()
        .iter()
        .find_map(|c| match *c {
            PaintCmd::SubText {
                pos, wrap_width, ..
            } if wrap_width > 96 => Some(pos.x),
            _ => None,
        });
    assert!(
        mq_x.is_some(),
        "expected scrolled SubText for focused marquee"
    );

    // Focus short non-overflowing K_MQ_FIT -> sleeps with NextWakeup::OnEvent!
    session
        .step(InstantMs(720), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(focused_key(&session), Some(K_MQ_FIT));
    assert_eq!(
        session.engine().next_wakeup(InstantMs(720), false),
        NextWakeup::OnEvent
    );

    // 2. Accordion title & Banner message were not crushed to 0px by Content siblings.
    let acc_title = session
        .engine()
        .active_tree()
        .node_by_key(Key(K_ACC.0 + 2))
        .unwrap()
        .layout_rect;
    assert!(acc_title.w >= 40, "accordion title starved: {acc_title:?}");
    let ban_msg = session
        .engine()
        .active_tree()
        .node_by_key(Key(K_BANNER + 2))
        .unwrap()
        .layout_rect;
    assert!(ban_msg.w >= 48, "banner message starved: {ban_msg:?}");

    // 3. Data table header/cells and tree_row use max_lines = 1.
    let tbl_hdr_node = session
        .engine()
        .active_tree()
        .node_by_key(Key(K_TABLE + 10))
        .unwrap();
    assert_eq!(tbl_hdr_node.props.max_lines, 1);
    let tbl_cell_node = session
        .engine()
        .active_tree()
        .node_by_key(Key(K_TABLE + 101))
        .unwrap();
    assert_eq!(tbl_cell_node.props.max_lines, 1);
    let tree_node = session.engine().active_tree().node_by_key(K_TREE).unwrap();
    assert_eq!(tree_node.props.max_lines, 1);

    // 4. Chart X-axis collision skipping: 5 labels across ~110px plot should skip colliding middle ticks.
    let chart = session
        .engine()
        .active_tree()
        .node_by_key(K_CHART)
        .unwrap()
        .layout_rect;
    let caption_height = fonts().line_height(FontId::Small12);
    let axis = ChartAxisSpec::DEFAULT
        .with_x_labels(&["00:00:00", "01:00:00", "02:00:00", "03:00:00", "04:00:00"]);
    let plot = telemetry_plot_rect_with_line_height(
        Size::new(chart.w, chart.h),
        &axis,
        CHART_DATA.len(),
        caption_height,
    );
    let mut axis_labels = Vec::new();
    for cmd in session.engine().active_commands().as_slice() {
        if let PaintCmd::InlineText {
            pos,
            clip,
            bytes,
            len,
            ..
        } = cmd
            && chart.contains_point(*pos)
            && axis
                .x_labels
                .contains(&core::str::from_utf8(&bytes[..usize::from(*len)]).unwrap())
        {
            assert!(clip.y >= chart.y + plot.y + plot.h as i32);
            assert_eq!(clip.h, caption_height);
            axis_labels.push(*clip);
        }
    }
    assert!(
        (2..axis.x_labels.len()).contains(&axis_labels.len()),
        "{axis_labels:?}"
    );
    assert!(
        axis_labels
            .windows(2)
            .all(|pair| pair[0].right64() < i64::from(pair[1].x))
    );

    // 5. RichText hit_test_rich_text honors TextAlign::Center alignment.
    let centered_opts = RichTextOptions::DEFAULT.with_align(TextAlign::Center);
    let measured = measure_rich_text(
        Some(&fonts()),
        RICH_SPANS,
        FontId::Small12,
        200,
        centered_opts,
    );
    // With max_width=200 and measured.width < 120, link is shifted right near x=100+ rather than x=50.
    assert!(measured.width < 120);
    assert_eq!(
        hit_test_rich_text(
            Some(&fonts()),
            RICH_SPANS,
            FontId::Small12,
            Size::new(200, 32),
            centered_opts,
            Point::new(2, 4),
        ),
        None
    );
    let right_edge_of_text = (200 - measured.width) / 2 + measured.width - 4;
    assert_eq!(
        hit_test_rich_text(
            Some(&fonts()),
            RICH_SPANS,
            FontId::Small12,
            Size::new(200, 32),
            centered_opts,
            Point::new(right_edge_of_text as i32, 4),
        ),
        Some(77)
    );
}

#[test]
fn mono_menu_preserves_right_value_and_retained_menu_uses_middle_ellipsis() {
    // 1. Direct 1-bit MenuPainter + MonoCanvas::text_truncated on 128x64 OLED.
    let face = MonoFont::new(liuli::text::misc_fixed::medium_6x10()).unwrap();
    let mut frame = MonoFrame::<128, 8>::new();
    let screen = frame.bounds();
    let mut c = frame.canvas(screen);
    let pen = c.text_truncated(0, 0, 48, "LongMenuSettingLabel", face);
    assert!(pen <= 48, "truncated text exceeded max_width: {pen}");
    let full_pen = frame
        .canvas(screen)
        .text_truncated(0, 12, 128, "Short", face);
    assert_eq!(full_pen as u32, face.width("Short"));

    // Check ink pixels actually lit inside truncated bounds and clean outside.
    let lit = (0..10usize)
        .flat_map(|y| (0..48usize).map(move |x| (x, y)))
        .filter(|&(x, y)| (frame.0[y / 8][x] & (1 << (y % 8))) != 0)
        .count();
    assert!(
        lit > 10,
        "expected lit pixels from truncated MonoCanvas text"
    );

    // 2. Retained Menu item with value sets EllipsisMode::Middle so suffix value survives.
    const ITEMS: &[MenuItem<'static, ()>] = &[MenuItem {
        value: Some("30s"),
        checked: true,
        ..MenuItem::action(1, "Very Long Screen Timeout Setting", ())
    }];
    let menu = Menu::<(), 2, 40, 18>::new(Key(10), ITEMS, "<");
    struct MenuModel(MenuState<2>);
    struct MenuApp;
    impl App for MenuApp {
        type Model = MenuModel;
        type ViewState = ();
        type Msg = UiAction;
        fn update(_: &mut MenuModel, _: UiAction, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &MenuModel, a: UiAction) -> Option<UiAction> {
            Some(a)
        }
        fn view(m: &MenuModel) -> impl Scene {
            let menu = Menu::<(), 2, 40, 18>::new(Key(10), ITEMS, "<");
            layout(Key(1), Props::new(), move |ui| {
                ui.show(menu.component(&m.0, Theme::DARK))
            })
        }
    }
    let _ = menu;
    let mut storage = Storage::new();
    let sess = AppSession::<MenuApp>::new(
        &mut storage,
        MenuModel(MenuState::default()),
        fonts(),
        Size::new(128, 64),
        InstantMs(0),
        false,
    )
    .unwrap();
    let item_node = sess
        .engine()
        .active_tree()
        .node_by_key(menu.item_key(1))
        .unwrap();
    assert_eq!(item_node.props.ellipsis(), EllipsisMode::Middle);
}

#[test]
fn chart_scrubbing_keeps_stock_geometry_and_reserves_space_for_large_captions() {
    let size = Size::new(320, 120);
    let axis = ChartAxisSpec::DEFAULT.with_x_labels(&["0", "10"]);
    let stock = telemetry_plot_rect(size, &axis, 2, 16);
    assert_eq!(stock, Rect::new(32, 22, 282, 78));
    for height in [10, 12, 16] {
        assert_eq!(
            telemetry_plot_rect_with_line_height(size, &axis, 2, height),
            stock
        );
    }
    let large = telemetry_plot_rect_with_line_height(size, &axis, 2, 24);
    assert!(large.x > stock.x && large.y > stock.y && large.bottom64() < stock.bottom64());
    assert_eq!(chart_index_from_x(large, 10, large.x), Some(0));
    assert_eq!(
        chart_index_from_x(large, 10, large.right64() as i32 - 1),
        Some(9)
    );
    assert_eq!(
        telemetry_plot_rect_with_line_height(size, &axis, 2, u32::MAX),
        Rect::new(6, 6, 308, 108)
    );
}
