#![cfg(feature = "menu")]
//! An SDK consumer using public interfaces and the same input path as a BSP.
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    Density, Menu, MenuItem, MenuOutcome, MenuPresentation, MenuState, Motion, Theme,
};

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");

fn menu_fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("body"))
}

type Item = MenuItem<'static, u16>;
const CHILDREN: &[Item] = &[
    Item {
        enabled: false,
        ..Item::action(2000, "Unavailable", 0)
    },
    Item::branch(2001, "More", &[Item::action(2002, "Apply", 42)]),
];
fn menu(items: &[Item], policy: MenuPresentation) -> Menu<'_, u16, 1000> {
    Menu {
        presentation: policy,
        ..Menu::new(Key(32), items, "Back")
    }
}
fn theme() -> Theme {
    Theme::LIGHT
        .with_motion(Motion::REDUCED)
        .with_density(Density {
            control_height: 16,
            pad_y: 0,
            ..Density::COMPACT
        })
}
struct Model {
    items: Vec<Item>,
    nav: MenuState<3>,
    width: Length,
    policy: MenuPresentation,
    last: Option<u16>,
    backs: usize,
    modal: bool,
}
#[derive(Debug)]
enum Msg {
    Action(UiAction),
    Scroll(Key, i32),
    RootBack,
    Remove,
    Reorder,
    Modal(bool),
}
struct Consumer;
impl App for Consumer {
    type Model = Model;
    type ViewState = ();
    type Msg = Msg;
    const ADAPTIVE_LAYOUT: bool = true;
    fn view(m: &Model) -> impl Scene {
        layout(Key(1), Props::new(), move |root| {
            root.column(Key(2), Props::new().size(m.width, Length::Fill(1)), |ui| {
                ui.show(menu(&m.items, m.policy).component(&m.nav, theme()))
            })?;
            if m.modal {
                root.modal(Key(8), NodeProps::new(), |ui| {
                    ui.button(Key(9), theme().primary_button())
                })?;
            }
            Ok(())
        })
    }
    fn resolve_layout(m: &mut Model, cx: &mut LayoutContext<'_>) -> bool {
        menu(&m.items, m.policy).resolve_layout(&mut m.nav, theme(), cx)
    }
    fn layout_committed(m: &mut Model) {
        m.nav.layout_committed();
    }
    fn local_back(m: &Model, focus: Option<Key>) -> Option<Msg> {
        let menu = menu(&m.items, m.policy);
        menu.can_back(&m.nav, focus)
            .then_some(Msg::Action(UiAction {
                key: menu.back_key(),
                kind: ActionKind::Dismiss,
            }))
    }
    fn on_scroll(_: &Model, key: Key, y: i32) -> Option<Msg> {
        Some(Msg::Scroll(key, y))
    }
    fn on_action(_: &Model, e: UiAction) -> Option<Msg> {
        if e.key == Key(8) && e.kind == ActionKind::Dismiss {
            return Some(Msg::Modal(false));
        }
        Some(if e.key == Key(1) && e.kind == ActionKind::Dismiss {
            Msg::RootBack
        } else {
            Msg::Action(e)
        })
    }
    fn update(m: &mut Model, msg: Msg, now: InstantMs) -> Change {
        match msg {
            Msg::Scroll(k, y) => return menu(&m.items, m.policy).scroll(&mut m.nav, k, y),
            Msg::Action(e) => match menu(&m.items, m.policy).handle(&mut m.nav, e, theme(), now) {
                MenuOutcome::Ignored => return Change::Unchanged,
                MenuOutcome::Action(a) => m.last = Some(a),
                MenuOutcome::Navigated => (),
                MenuOutcome::DepthLimit => panic!("unexpected depth limit"),
            },
            Msg::RootBack => m.backs += 1,
            Msg::Remove => {
                m.items.remove(0);
            }
            Msg::Reorder => m.items.swap(0, 2),
            Msg::Modal(open) => m.modal = open,
        }
        Change::View
    }
}
fn model(width: Length, policy: MenuPresentation) -> Model {
    const OTHER: &[Item] = &[Item::action(2003, "Save", 17)];
    Model {
        items: vec![
            Item::branch(1, "设备设置", CHILDREN),
            Item::branch(2, "Other", OTHER),
            Item::action(3, "Local", 15),
        ],
        nav: MenuState::default(),
        width,
        policy,
        last: None,
        backs: 0,
        modal: false,
    }
}
fn key(id: u16) -> Key {
    menu(&[], MenuPresentation::Auto).item_key(id)
}
fn step(app: &mut AppSession<'_, '_, Consumer>, now: &mut u64, input: RawInput) {
    *now += 16;
    app.step(InstantMs(*now), Some(input), true).unwrap();
}
fn tap(app: &mut AppSession<'_, '_, Consumer>, now: &mut u64, key: Key) {
    let mut t = InstantMs(*now);
    app.tap_key(&mut t, key, true).unwrap();
    *now = t.0;
}
#[test]
fn same_navigation_uses_the_allocated_container() {
    for (size, width, policy, split) in [
        (
            Size::new(128, 64),
            Length::Fill(1),
            MenuPresentation::Auto,
            false,
        ),
        (
            Size::new(240, 536),
            Length::Fill(1),
            MenuPresentation::Auto,
            false,
        ),
        (
            Size::new(800, 480),
            Length::Fill(1),
            MenuPresentation::Auto,
            true,
        ),
        (
            Size::new(800, 480),
            Length::Px(128),
            MenuPresentation::Auto,
            false,
        ),
        (
            Size::new(800, 480),
            Length::Fill(1),
            MenuPresentation::SinglePane,
            false,
        ),
        (
            Size::new(240, 536),
            Length::Fill(1),
            MenuPresentation::SplitPane,
            true,
        ),
    ] {
        let mut storage = Storage::new();
        let mut app = AppSession::<Consumer>::new(
            &mut storage,
            model(width, policy),
            menu_fonts(),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut now = 0;
        tap(&mut app, &mut now, key(1));
        assert_eq!(app.engine().model().nav.is_split(), split, "{size:?}");
        assert_eq!(
            app.engine().active_tree().node_by_key(key(2)).is_some(),
            split
        );
        if split {
            let tree = app.engine().active_tree();
            let a = tree.node_by_key(key(1)).unwrap().layout_rect;
            let b = tree.node_by_key(key(2001)).unwrap().layout_rect;
            assert!(a.right64() <= b.left64());
            tap(&mut app, &mut now, key(2));
            tap(&mut app, &mut now, key(2003));
            assert_eq!(app.engine().model().last, Some(17));
            tap(&mut app, &mut now, key(1));
        }
        assert_eq!(
            app.engine().focus().focused_key(),
            Some(key(2001)),
            "disabled first row"
        );
        step(&mut app, &mut now, RawInput::Activate);
        step(&mut app, &mut now, RawInput::Activate);
        assert_eq!(app.engine().model().last, Some(42));
        step(&mut app, &mut now, RawInput::Back);
        assert_eq!(app.engine().focus().focused_key(), Some(key(2001)));
        step(&mut app, &mut now, RawInput::Back);
        assert_eq!(app.engine().focus().focused_key(), Some(key(1)));
        assert_eq!(app.engine().model().backs, 0);
        step(&mut app, &mut now, RawInput::Back);
        assert_eq!(app.engine().model().backs, 1);
    }
}

#[test]
fn virtual_rows_follow_encoder_and_restore_after_back() {
    let size = Size::new(128, 64);
    let mut m = model(Length::Fill(1), MenuPresentation::Auto);
    m.items = (0..1000)
        .map(|id| Item::branch(id, "Program", CHILDREN))
        .collect();
    let mut storage = Storage::new();
    let mut app =
        AppSession::<Consumer>::new(&mut storage, m, menu_fonts(), size, InstantMs(0), true)
            .unwrap();
    let mut now = 0;
    for _ in 0..24 {
        step(&mut app, &mut now, RawInput::Adjust(1));
        assert!(app.engine().active_tree().active_count <= 14);
    }
    let id = app.engine().focus().focused_key().unwrap();
    let offset = app.engine().model().nav.offset();
    assert_eq!(id, key(24));
    assert!(offset > 0);
    step(&mut app, &mut now, RawInput::Activate);
    step(&mut app, &mut now, RawInput::Back);
    assert_eq!(app.engine().focus().focused_key(), Some(id));
    assert_eq!(app.engine().model().nav.offset(), offset);
}

#[test]
fn reorder_and_remove_use_item_identity() {
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        model(Length::Fill(1), MenuPresentation::Auto),
        menu_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    tap(&mut app, &mut now, key(1));
    app.engine_mut().send(Msg::Reorder, InstantMs(now)).unwrap();
    step(&mut app, &mut now, RawInput::Back);
    assert_eq!(app.engine().focus().focused_key(), Some(key(1)));
    app.engine_mut().send(Msg::Reorder, InstantMs(now)).unwrap();
    tap(&mut app, &mut now, key(1));
    app.engine_mut().send(Msg::Remove, InstantMs(now)).unwrap();
    assert_eq!(app.engine().model().nav.depth(), 0);
    assert_eq!(app.engine().focus().focused_key(), Some(key(2)));
}

#[test]
fn modal_and_empty_branch_return_to_their_own_trigger() {
    let mut m = model(Length::Fill(1), MenuPresentation::Auto);
    m.items = vec![Item::branch(10, "Empty", &[])];
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        m,
        menu_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    step(&mut app, &mut now, RawInput::Activate);
    let back = menu(&[], MenuPresentation::Auto).back_key();
    assert_eq!(app.engine().focus().focused_key(), Some(back));
    app.message(InstantMs(now), Msg::Modal(true), true).unwrap();
    step(&mut app, &mut now, RawInput::Back);
    assert!(!app.engine().model().modal);
    assert_eq!(app.engine().model().nav.depth(), 1);
    assert_eq!(app.engine().focus().focused_key(), Some(back));
    step(&mut app, &mut now, RawInput::Back);
    assert_eq!(app.engine().focus().focused_key(), Some(key(10)));
}

#[test]
fn a_depth_limit_keeps_the_current_level_usable() {
    let m = model(Length::Fill(1), MenuPresentation::SinglePane);
    let menu = menu(&m.items, m.policy);
    let mut nav = MenuState::<2>::default();
    let activate = |id| UiAction {
        key: menu.item_key(id),
        kind: ActionKind::Activate,
    };
    assert_eq!(
        menu.handle(&mut nav, activate(1), theme(), InstantMs(0)),
        MenuOutcome::Navigated
    );
    assert_eq!(
        menu.handle(&mut nav, activate(2001), theme(), InstantMs(1)),
        MenuOutcome::DepthLimit
    );
    assert_eq!(nav.depth(), 1);
    assert_eq!(
        menu.handle(&mut nav, activate(2000), theme(), InstantMs(2)),
        MenuOutcome::Ignored
    );
    let back = UiAction {
        key: menu.back_key(),
        kind: ActionKind::Activate,
    };
    assert_eq!(
        menu.handle(&mut nav, back, theme(), InstantMs(3)),
        MenuOutcome::Navigated
    );
    assert_eq!(nav.depth(), 0);
}

#[test]
fn bottom_of_a_nested_list_keeps_its_offset_while_its_child_is_open() {
    const BANK: [Item; 12] = {
        let mut items = [Item::branch(0, "Bank", CHILDREN); 12];
        let mut i = 0;
        while i < items.len() {
            items[i].id = i as u16;
            i += 1;
        }
        items
    };
    let mut m = model(Length::Fill(1), MenuPresentation::Auto);
    m.items = vec![Item::branch(100, "Programs", &BANK)];
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        m,
        menu_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    step(&mut app, &mut now, RawInput::Activate);
    for _ in 0..11 {
        step(&mut app, &mut now, RawInput::Adjust(1));
    }
    assert_eq!(app.engine().focus().focused_key(), Some(key(11)));
    let offset = app.engine().model().nav.offset();
    step(&mut app, &mut now, RawInput::Activate);
    assert_eq!(app.engine().model().nav.depth(), 2);
    step(&mut app, &mut now, RawInput::Back);
    assert_eq!(app.engine().model().nav.offset(), offset);
    assert_eq!(app.engine().focus().focused_key(), Some(key(11)));
}

#[test]
fn default_menu_virtualizes_in_a_tall_container() {
    let mut m = model(Length::Fill(1), MenuPresentation::SinglePane);
    m.items = (0..100).map(|id| Item::action(id, "A", id)).collect();
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        m,
        FontSet::single(liuli::text::misc_fixed::medium_6x10()),
        Size::new(160, 624),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut now = 0;
    tap(&mut app, &mut now, key(36));
    assert_eq!(app.engine().model().last, Some(36));
    assert!(app.engine().active_tree().node_by_key(key(99)).is_none());
}

#[cfg(feature = "scene-planner")]
#[test]
fn a_thousand_item_menu_plans_only_rows_that_fit_the_viewport() {
    let mut m = model(Length::Fill(1), MenuPresentation::Auto);
    const LONG: &str = "网络设备校准和认证的详细信息";
    const VALUE: &str = "长选项值";
    m.items = (0..1000)
        .map(|id| Item {
            value: (id >= 30).then_some(VALUE),
            ..Item::action(id, if id < 30 { "A" } else { LONG }, id)
        })
        .collect();
    let plan =
        |height| liuli::scene::capacity_full_for::<Consumer>(&m, Size::new(160, height)).unwrap();
    let short = plan(64);
    let tall = plan(624);
    struct Typed;
    impl App for Typed {
        type Model = Model;
        type Msg = ();
        type ViewState = ();
        fn update(_: &mut Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Model, _: UiAction) -> Option<()> {
            None
        }
        fn view(m: &Model) -> impl Scene {
            let children = (
                Some(menu(&m.items, m.policy).component(&m.nav, theme())),
                liuli::component::text_leaf(Key(6), NodeKind::Label, |text| {
                    Ok(NodeProps::new().text(text.copy("其他实时文字")?))
                }),
            );
            scene(
                Key(1),
                Props::new(),
                liuli::component::container(Key(2), NodeKind::Column, NodeProps::new, children),
            )
        }
    }
    let typed = liuli::scene::capacity_full_for::<Typed>(&m, Size::new(160, 624)).unwrap();
    assert_eq!(typed.tree.nodes, tall.tree.nodes + 1);
    assert_eq!(
        typed.aux.text_bytes,
        tall.aux.text_bytes + "其他实时文字".len()
    );
    assert!(
        short.tree.nodes < tall.tree.nodes && tall.tree.nodes < 110,
        "{tall:?}"
    );
    let item_bytes = LONG.len() + 2 + VALUE.len();
    assert_eq!(short.aux.text_bytes, 7 * item_bytes);
    assert_eq!(tall.aux.text_bytes, 42 * item_bytes);
    for kind in [NodeKind::Button, NodeKind::Label, NodeKind::ScrollY] {
        assert_ne!(tall.aux.node_kinds_mask & (1 << kind as u8), 0);
    }
}

#[cfg(feature = "scene-planner")]
#[test]
fn split_menu_plans_both_panes_headers_and_optional_values() {
    use liuli::component::{Component, with_text_budget};
    const LEAVES: &[Item] = &[Item {
        value: Some("密钥✅"),
        ..Item::action(30, "服务器🔒", 30)
    }];
    const PARENT: &[Item] = &[Item::branch(20, "无线网络", LEAVES)];
    const ROOT: &[Item] = &[Item::branch(10, "系统", PARENT)];
    let menu = Menu::<_, 3>::new(Key(32), ROOT, "返回上级");
    let state = MenuState::<3>::default();
    let size = Size::new(800, 480);
    let make_view = || menu.component(&state, theme());
    let expected =
        "系统".len() + "无线网络".len() + "返回上级 无线网络".len() + "服务器🔒  密钥✅".len();
    assert_eq!(make_view().planned_text_bytes(size), Ok(expected));
    let single = Menu {
        presentation: MenuPresentation::SinglePane,
        ..menu
    };
    assert_eq!(
        single.component(&state, theme()).planned_text_bytes(size),
        Ok("返回上级 无线网络".len() + "服务器🔒  密钥✅".len())
    );

    let hidden = false.then(make_view);
    assert_eq!(
        hidden.planned_text_bytes(size),
        Err(BuildError::TextBudgetRequired)
    );
    let bounded = || with_text_budget::<128, _>(make_view());
    assert_eq!(false.then(bounded).planned_text_bytes(size), Ok(128));
    assert_eq!(bounded().planned_text_bytes(size), Ok(128));
    assert_eq!(
        with_text_budget::<12, _>(make_view()).planned_text_bytes(size),
        Err(BuildError::TextBytes)
    );
}

#[test]
fn a_product_text_budget_rejects_changed_menu_data_before_the_frame_commits() {
    struct Budgeted;
    impl App for Budgeted {
        type Model = bool;
        type Msg = ();
        type ViewState = ();
        fn update(long: &mut bool, _: (), _: InstantMs) -> Change {
            *long = true;
            Change::View
        }
        fn on_action(_: &bool, _: UiAction) -> Option<()> {
            None
        }
        fn view(long: &bool) -> impl Scene {
            layout(Key(1), Props::new(), move |ui| {
                let items = [Item::action(
                    1,
                    if *long {
                        "这个中文标题超过预算"
                    } else {
                        "OK"
                    },
                    1,
                )];
                let menu = Menu::<_, 1>::new(Key(32), &items, "返回");
                let state = MenuState::<1>::default();
                ui.show(liuli::component::with_text_budget::<8, _>(
                    menu.component(&state, theme()),
                ))
            })
        }
    }
    let mut storage = Storage::new();
    let mut app = AppSession::<Budgeted>::new(
        &mut storage,
        false,
        menu_fonts(),
        Size::new(160, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let pixels = app.screen().words().to_vec();
    let err = app.message(InstantMs(16), (), true).unwrap_err();
    assert!(err.contains("TextBytes"), "{err}");
    assert_eq!(app.screen().words(), pixels);
}
