use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    DEFAULT_PINYIN_DICT, FixedTextEditor, ImeEvent, ImeState, InputMode, MultiLineState, Theme,
    multi_line_editor, paint_multi_line_editor, soft_keyboard_nodes, soft_keyboard_nodes_on_action,
    wizard_steps_row, wizard_steps_row_action,
};

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");
const SMALL12_LF4: &[u8] = include_bytes!("assets/small12.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap())
        .with_slot(FontId::Small12, Lf4Font::from_bytes(SMALL12_LF4).unwrap())
}

const KB_BASE: Key = Key(100);

struct NodesKbModel {
    ime: ImeState,
    editor: FixedTextEditor<64>,
    done_count: u32,
}

enum NodesKbMsg {
    Action(UiAction),
}

struct NodesKbApp;

impl App for NodesKbApp {
    type Model = NodesKbModel;
    type ViewState = ();
    type Msg = NodesKbMsg;

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(NodesKbMsg::Action(action))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            NodesKbMsg::Action(action) => {
                if let Some(ev) =
                    soft_keyboard_nodes_on_action(KB_BASE, &mut m.ime, &DEFAULT_PINYIN_DICT, action)
                {
                    match ev {
                        ImeEvent::Done => m.done_count += 1,
                        ImeEvent::None => {}
                        other => {
                            let _ = m.editor.apply_ime(other);
                        }
                    }
                    return Change::View;
                }
                Change::Unchanged
            }
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let theme = Theme::LIGHT;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(theme.background),
            move |ui| {
                ui.column(
                    Key(2),
                    Props::new().size(Length::Fill(1), Length::Fill(1)),
                    |col| {
                        let txt = col.text_dyn(m.editor.text())?;
                        col.label(
                            Key(3),
                            Props::new().size(Length::Fill(1), Length::Px(24)).text(txt),
                        )?;
                        soft_keyboard_nodes(col, KB_BASE, &m.ime, &DEFAULT_PINYIN_DICT, 150, theme)
                    },
                )
            },
        )
    }
}

fn find_key_by_label(s: &AppSession<'_, 'static, NodesKbApp>, label: &str) -> Key {
    let tree = s.engine().active_tree();
    for offset in 0..64u32 {
        let k = KB_BASE.sub(16 + offset);
        if let Some(node) = tree.node_by_key(k) {
            if tree.text_str(node.props.text()) == label {
                return k;
            }
        }
    }
    panic!("keyboard child button {label:?} not found");
}

fn tap_rect_center(s: &mut AppSession<'_, 'static, NodesKbApp>, r: Rect, now: &mut InstantMs) {
    let pos = Point::new(r.x + (r.w as i32) / 2, r.y + (r.h as i32) / 2);
    for raw in [
        RawInput::PointerDown {
            id: PointerId(0),
            pos,
        },
        RawInput::PointerUp {
            id: PointerId(0),
            pos,
        },
    ] {
        now.0 += 16;
        s.step(*now, Some(raw), true).unwrap();
    }
}

#[test]
fn soft_keyboard_nodes_handle_touch_keyboard_and_encoder_natively() {
    let mut storage = Box::new(Storage::new());
    let mut now = InstantMs(0);
    let mut app = AppSession::<NodesKbApp>::with_profile(
        &mut storage,
        NodesKbModel {
            ime: ImeState::new(InputMode::EnLower),
            editor: FixedTextEditor::new(),
            done_count: 0,
        },
        fonts(),
        Size::new(320, 200),
        now,
        InputProfile::HYBRID,
        true,
    )
    .unwrap();

    // 1. Touch: tap real Button nodes 'h' and 'i', plus Space.
    for lbl in ["h", "i", "Space"] {
        let k = find_key_by_label(&app, lbl);
        let r = app
            .engine()
            .active_tree()
            .node_by_key(k)
            .unwrap()
            .layout_rect;
        tap_rect_center(&mut app, r, &mut now);
    }
    assert_eq!(app.engine().model().editor.text(), "hi ");

    // 2. Touch Pinyin mode tab -> compose "ni" -> tap first Chinese candidate!
    let pin_k = find_key_by_label(&app, "Pin");
    let pin_r = app
        .engine()
        .active_tree()
        .node_by_key(pin_k)
        .unwrap()
        .layout_rect;
    tap_rect_center(&mut app, pin_r, &mut now);
    assert_eq!(app.engine().model().ime.mode(), InputMode::ZhPinyin);

    for lbl in ["n", "i"] {
        let k = find_key_by_label(&app, lbl);
        let r = app
            .engine()
            .active_tree()
            .node_by_key(k)
            .unwrap()
            .layout_rect;
        tap_rect_center(&mut app, r, &mut now);
    }
    assert_eq!(app.engine().model().ime.code(), "ni");
    // Candidate 0 is at slot index 2 (ClearCode=0, Prev=1, Cand0=2).
    let cand0_k = KB_BASE.sub(16 + 2);
    let cand0_r = app
        .engine()
        .active_tree()
        .node_by_key(cand0_k)
        .unwrap()
        .layout_rect;
    tap_rect_center(&mut app, cand0_r, &mut now);
    assert!(app.engine().model().ime.code().is_empty());
    assert!(app.engine().model().editor.text().starts_with("hi "));
    assert!(app.engine().model().editor.text().len() > 3);

    // 3. Keyboard 2D navigation + Activate on native Button nodes.
    let en_k = find_key_by_label(&app, "En");
    let en_r = app
        .engine()
        .active_tree()
        .node_by_key(en_k)
        .unwrap()
        .layout_rect;
    tap_rect_center(&mut app, en_r, &mut now);
    assert_eq!(app.engine().model().ime.mode(), InputMode::EnLower);

    now.0 += 16;
    app.engine_mut()
        .try_set_input_profile(InputProfile::KEYPAD, now)
        .unwrap();
    // Move down into row 1 ('q' row) and right, then Activate.
    let before_text = app.engine().model().editor.text().to_owned();
    for inp in [
        RawInput::Nav(NavDir::Down),
        RawInput::Nav(NavDir::Right),
        RawInput::Activate,
    ] {
        now.0 += 16;
        app.step(now, Some(inp), true).unwrap();
    }
    assert_ne!(
        app.engine().model().editor.text(),
        before_text,
        "keyboard 2D nav + Activate must trigger a native key button"
    );

    // 4. Encoder navigation (Adjust + Activate) across native Button nodes.
    now.0 += 16;
    app.engine_mut()
        .try_set_input_profile(InputProfile::ENCODER, now)
        .unwrap();
    let focused_before = app.engine().focus().focused_key();
    now.0 += 16;
    app.step(now, Some(RawInput::Adjust(3)), true).unwrap();
    let focused_after = app.engine().focus().focused_key();
    assert_ne!(
        focused_before, focused_after,
        "encoder Adjust must move native focus between soft_keyboard_nodes buttons"
    );
    let text_before_enc = app.engine().model().editor.text().to_owned();
    now.0 += 16;
    app.step(now, Some(RawInput::Activate), true).unwrap();
    assert!(
        app.engine().model().editor.text() != text_before_enc
            || app.engine().model().ime.mode() != InputMode::EnLower
            || app.engine().model().done_count > 0,
        "encoder Activate must press the focused native button"
    );
}

#[test]
fn wizard_steps_row_supports_more_than_six_steps_and_long_cjk_labels() {
    const LONG_STEPS: &[&str] = &[
        "第一步：系统上电与硬件自检初始化确认",
        "第二步：连接无线局域网并同步校时",
        "第三步：读取传感器校准参数表",
        "第四步：执行零点与满量程多点标定",
        "第五步：验证告警阈值与联动策略",
        "第六步：写入非易失性配置存储区",
        "第七步：生成出厂质检追溯报告",
        "第八步：完成部署并进入运行监控",
    ];
    const WIZ_BASE: Key = Key(500);

    struct WizModel {
        current: u8,
    }
    enum WizMsg {
        Action(UiAction),
    }
    struct WizApp;
    impl App for WizApp {
        type Model = WizModel;
        type ViewState = ();
        type Msg = WizMsg;

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(WizMsg::Action(action))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            match msg {
                WizMsg::Action(act) => {
                    if let Some(idx) = wizard_steps_row_action(WIZ_BASE, LONG_STEPS.len(), act) {
                        m.current = idx as u8;
                        return Change::View;
                    }
                    Change::Unchanged
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let cur = m.current;
            layout(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                move |ui| {
                    wizard_steps_row(ui, WIZ_BASE, LONG_STEPS, cur, 0b0000_0100, Theme::LIGHT)
                },
            )
        }
    }

    let mut storage = Box::new(Storage::new());
    let mut now = InstantMs(0);
    let mut app = AppSession::<WizApp>::new(
        &mut storage,
        WizModel { current: 1 },
        fonts(),
        Size::new(640, 80),
        now,
        true,
    )
    .unwrap();

    // Verify all 8 steps exist with zero 128-byte truncation.
    {
        let tree = app.engine().active_tree();
        for (i, &expected) in LONG_STEPS.iter().enumerate() {
            let node = tree
                .node_by_key(WIZ_BASE.sub(1 + i as u32))
                .expect("step button mounted");
            assert_eq!(tree.text_str(node.props.text()), expected);
            assert!(node.layout_rect.w > 0 && node.layout_rect.h > 0);
        }
    }

    // Tap step 7 (8th step, index > 6!) and verify action decoding updates `current` to 7.
    let step7_rect = app
        .engine()
        .active_tree()
        .node_by_key(WIZ_BASE.sub(8))
        .unwrap()
        .layout_rect;
    let pos = Point::new(
        step7_rect.x + (step7_rect.w as i32) / 2,
        step7_rect.y + (step7_rect.h as i32) / 2,
    );
    for raw in [
        RawInput::PointerDown {
            id: PointerId(0),
            pos,
        },
        RawInput::PointerUp {
            id: PointerId(0),
            pos,
        },
    ] {
        now.0 += 16;
        app.step(now, Some(raw), true).unwrap();
    }
    assert_eq!(app.engine().model().current, 7);
}

#[test]
fn multiline_respects_explicit_height_and_measures_content_with_widget_behaviors() {
    let f = fonts();
    let t = Theme::LIGHT;
    let small_ctl = t.min_control_height_measured(&f, FontId::Small12);
    let body_ctl = t.min_control_height_measured(&f, FontId::Body16);
    assert!(body_ctl >= small_ctl);
    assert!(
        t.row_height_measured(&f, FontId::Body16) >= t.row_height_measured(&f, FontId::Small12)
    );
    assert!(
        t.min_control_height_measured(&f, FontId::Body16)
            >= TextMeasurer::line_height(&f, FontId::Body16) as u16
    );

    struct MleModel {
        state: MultiLineState<64>,
        height: u16,
    }
    struct MleApp;
    impl App for MleApp {
        type Model = MleModel;
        type ViewState = ();
        type Msg = ();

        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }

        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }

        fn view(m: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                move |ui| {
                    multi_line_editor(
                        ui,
                        Key(2),
                        Length::Fill(1),
                        m.height,
                        &m.state,
                        Theme::LIGHT,
                    )
                },
            )
        }

        fn paint_model(
            m: &Self::Model,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                paint_multi_line_editor(&m.state, props, canvas.state, canvas)?;
            }
            Ok(())
        }
    }

    let measure_mle = |txt: &str, font: FontId, height: u16| -> u32 {
        let mut storage = Box::new(Storage::new());
        let state = MultiLineState::<64>::from_text(txt).with_font(font);
        let mut app = AppSession::<MleApp>::new(
            &mut storage,
            MleModel { state, height },
            fonts(),
            Size::new(200, 200),
            InstantMs(0),
            true,
        )
        .unwrap();
        app.step(InstantMs(16), None, true).unwrap();
        app.engine()
            .active_tree()
            .node_by_key(Key(2))
            .unwrap()
            .layout_rect
            .h
    };

    assert_eq!(measure_mle("one\ntwo\nthree", FontId::Small12, 36), 36);
    #[cfg(feature = "widget-behaviors")]
    {
        let h1 = measure_mle("one", FontId::Small12, 0);
        let h3 = measure_mle("one\ntwo\nthree", FontId::Small12, 0);
        let h1_body = measure_mle("one", FontId::Body16, 0);
        assert!(h3 > h1);
        assert!(h1_body >= h1);
    }
}
