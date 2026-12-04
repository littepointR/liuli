use liuli::prelude::*;
use liuli_sim::session::AppSession;

struct GestureApp;
#[derive(Default)]
struct Model {
    modal: bool,
    removed: bool,
    page: u8,
    cancelled: usize,
    activated: usize,
    fail_after_cancel: bool,
}
#[derive(Debug, Clone, Copy)]
enum Msg {
    Modal,
    Remove,
    Navigate,
    Cancel,
    Activate,
    Recover,
}
impl App for GestureApp {
    type Model = Model;
    type ViewState = ();
    type Msg = Msg;
    fn page_id(m: &Model) -> u8 {
        m.page
    }
    fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
        match msg {
            Msg::Modal => m.modal = true,
            Msg::Remove => m.removed = true,
            Msg::Navigate => m.page += 1,
            Msg::Cancel => m.cancelled += 1,
            Msg::Activate => m.activated += 1,
            Msg::Recover => m.fail_after_cancel = false,
        }
        Change::View
    }
    fn view(m: &Model) -> impl Scene {
        let props = NodeProps {
            width: Length::Px(64),
            height: Length::Px(64),
            focusable: true,
            clickable: true,
            ..NodeProps::new()
        };
        layout(Key(1), Props::new(), move |ui| {
            if m.fail_after_cancel && m.cancelled > 0 {
                return Err(BuildError::ItemLimit);
            }
            if !m.removed && ui.viewport_size().width >= 64 {
                ui.leaf(Key(2), NodeKind::Button, props)?;
            }
            if m.modal {
                ui.modal(Key(3), props, |dialog| {
                    dialog.leaf(Key(4), NodeKind::Button, props)
                })?;
            }
            Ok(())
        })
    }
    fn accepts_transform(_: &Model, k: Key) -> bool {
        k == Key(2)
    }
    fn on_transform(_: &Model, key: Key, g: TransformGesture) -> Option<Msg> {
        assert_eq!(key, Key(2));
        (g.phase == GesturePhase::Cancel).then_some(Msg::Cancel)
    }
    fn on_action(_: &Model, a: UiAction) -> Option<Msg> {
        (a.kind == ActionKind::Activate).then_some(Msg::Activate)
    }
}

#[test]
fn resize_keeps_committed_screen_when_gesture_cancel_view_fails() {
    let mut storage = Storage::new();
    let font = Lf4Font::from_bytes(include_bytes!("assets/body16.lf4")).unwrap();
    let mut session = AppSession::<GestureApp>::new(
        &mut storage,
        Model {
            fail_after_cancel: true,
            ..Model::default()
        },
        FontSet::single(font),
        Size::new(64, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    for id in [1, 2] {
        session
            .step(
                InstantMs(id.into()),
                Some(RawInput::PointerDown {
                    id: PointerId(id),
                    pos: Point::new(10 * i32::from(id), 10),
                }),
                true,
            )
            .unwrap();
    }
    session.resize(InstantMs(3), 48, 64, true).unwrap();
    assert_eq!(session.screen().width(), 48);
    assert_eq!(session.engine().screen().w, 48);
    assert_eq!(session.engine().model().cancelled, 1);
    assert_eq!(
        session.engine().last_build_error(),
        Some(BuildError::ItemLimit)
    );
    assert!(session.engine().view_pending());
    session.message(InstantMs(4), Msg::Recover, true).unwrap();
    assert!(!session.engine().view_pending());
    assert!(session.engine().active_tree().node_by_key(Key(2)).is_none());
}
#[test]
fn view_commit_cancels_pair_before_next_input_and_drains_releases() {
    for mutation in [Msg::Modal, Msg::Remove, Msg::Navigate] {
        let mut storage = Storage::new();
        let font = Lf4Font::from_bytes(include_bytes!("assets/body16.lf4")).unwrap();
        let mut s = AppSession::<GestureApp>::new(
            &mut storage,
            Model::default(),
            FontSet::single(font),
            Size::new(64, 64),
            InstantMs(0),
            true,
        )
        .unwrap();
        for id in [2, 3] {
            s.step(
                InstantMs(id.into()),
                Some(RawInput::PointerDown {
                    id: PointerId(id),
                    pos: Point::new(5 * i32::from(id), 10),
                }),
                true,
            )
            .unwrap();
        }
        s.message(InstantMs(4), mutation, true).unwrap();
        assert_eq!(s.engine().model().cancelled, 1);
        for id in [3, 2] {
            s.step(
                InstantMs(6),
                Some(RawInput::PointerUp {
                    id: PointerId(id),
                    pos: Point::new(12, 10),
                }),
                true,
            )
            .unwrap();
        }
        assert_eq!(s.engine().model().activated, 0);
        assert_eq!(s.engine().model().cancelled, 1);
    }
}
