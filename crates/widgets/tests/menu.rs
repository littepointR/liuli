#![cfg(feature = "menu")]
//! An SDK consumer using public interfaces and the same input path as a BSP.
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    Density, Menu, MenuItem, MenuOutcome, MenuPresentation, MenuState, Motion, Theme,
};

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
    type Msg = Msg;
    const ADAPTIVE_LAYOUT: bool = true;
    fn view(m: &Model) -> impl Scene {
        layout(Key(1), NodeProps::new(), move |root| {
            root.column(
                Key(2),
                NodeProps::new().size(m.width, Length::Fill(1)),
                |ui| ui.show(menu(&m.items, m.policy).component(&m.nav, theme())),
            )?;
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
    let n = app.engine().active_tree().node_by_key(key).unwrap();
    let r = n.layout_rect.intersect(n.clip_rect);
    assert!(!r.is_empty(), "missing hit area for {key:?}");
    let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
    let id = PointerId(0);
    step(app, now, RawInput::PointerDown { id, pos });
    step(app, now, RawInput::PointerUp { id, pos });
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
            liuli_settings::app_fonts(),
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
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        m,
        liuli_settings::app_fonts(),
        size,
        InstantMs(0),
        true,
    )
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
        liuli_settings::app_fonts(),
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
        liuli_settings::app_fonts(),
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
        liuli_settings::app_fonts(),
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
