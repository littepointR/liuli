#![cfg(feature = "widget-behaviors")]

use core::cell::Cell;
use liuli::prelude::*;

const CHILD: Key = Key(3);
const PARENT: Key = Key(2);
const FONT: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

static BEHAVIOR: WidgetBehavior = WidgetBehavior {
    on_pointer: Some(|_, event| match event.phase {
        PointerPhase::Down => Some(ActionKind::SetValue(1)),
        PointerPhase::Cancel | PointerPhase::Up => Some(ActionKind::SetValue(0)),
        PointerPhase::Move => None,
    }),
    ..WidgetBehavior::EMPTY
};
static GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&BEHAVIOR);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Event {
    Action(ActionKind),
    Parent(PointerPhase),
    ReplaceChild,
}

struct Model {
    role: InputSpec,
    child_held: bool,
    events: Vec<Event>,
    fail_next_build: Cell<bool>,
}

struct Handoff;

impl App for Handoff {
    type Model = Model;
    type Msg = Event;

    fn view(model: &Model) -> impl Scene {
        let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        let mut child = fill.input(model.role);
        if model.role != InputSpec::TRIGGER {
            child = child.geometry(&GEOMETRY);
        }
        let parent = if model.role == InputSpec::TAP {
            InputSpec::PAN_X
        } else {
            InputSpec::READ_ONLY
        };
        layout(Key(1), fill, move |root| {
            if model.fail_next_build.replace(false) {
                return Err(BuildError::InvalidRange);
            }
            root.column(PARENT, fill.input(parent), |ui| ui.custom(CHILD, child))
        })
    }

    fn on_action(_: &Model, act: UiAction) -> Option<Event> {
        (act.key == CHILD).then_some(Event::Action(act.kind))
    }

    fn on_pointer(model: &Model, key: Key, event: PointerEvent) -> Option<Event> {
        if key == PARENT && (event.phase != PointerPhase::Down || !model.child_held) {
            return Some(Event::Parent(event.phase));
        }
        None
    }

    fn update(model: &mut Model, event: Event, _: InstantMs) -> Change {
        model.events.push(event);
        match event {
            Event::Action(ActionKind::SetValue(value)) => model.child_held = value != 0,
            Event::ReplaceChild => model.role = InputSpec::TRIGGER,
            _ => {}
        }
        Change::View
    }
}

fn engine(storage: &mut Storage, role: InputSpec) -> Engine<'_, 'static, Handoff> {
    Engine::new_in_place_with_profile(
        storage,
        Model {
            role,
            child_held: false,
            events: vec![],
            fail_next_build: Cell::new(false),
        },
        FontSet::single(Lf4Font::from_bytes(FONT).unwrap()),
        Rect::new(0, 0, 100, 80),
        InstantMs(0),
        InputProfile::HYBRID,
    )
    .unwrap()
}

const ID: PointerId = PointerId(1);
const DOWN: RawInput = RawInput::PointerDown {
    id: ID,
    pos: Point::new(10, 12),
};
const MOVE: RawInput = RawInput::PointerMove {
    id: ID,
    pos: Point::new(55, 12),
};
const UP: RawInput = RawInput::PointerUp {
    id: ID,
    pos: Point::new(55, 12),
};

#[test]
fn parent_starts_after_child_behavior_releases_even_if_frame_needs_retry() {
    for fail in [false, true] {
        let mut storage = Storage::new();
        let mut engine = engine(&mut storage, InputSpec::TAP);
        engine.handle_input(DOWN, InstantMs(1)).unwrap();
        assert_eq!(
            engine.try_dispatch(MOVE, InstantMs(2), true),
            Err(TransactionError::Busy(MOVE))
        );
        assert_eq!(
            engine.model().events,
            [Event::Action(ActionKind::SetValue(1))]
        );
        engine.model().fail_next_build.set(fail);
        let transfer = engine.handle_input(MOVE, InstantMs(2));
        if fail {
            assert_eq!(
                transfer,
                Err(TransactionError::Build(BuildError::InvalidRange))
            );
            assert!(engine.view_pending());
            engine.advance(InstantMs(3), false).unwrap();
        } else {
            transfer.unwrap();
        }
        engine.handle_input(UP, InstantMs(4)).unwrap();
        assert_eq!(
            engine.model().events,
            [
                Event::Action(ActionKind::SetValue(1)),
                Event::Action(ActionKind::SetValue(0)),
                Event::Parent(PointerPhase::Down),
                Event::Parent(PointerPhase::Up),
            ]
        );
        assert!(!engine.model().child_held);
        assert!(!engine.view_pending());
    }
}

#[test]
fn capture_replacement_uses_the_removed_behavior_after_successful_commit() {
    let mut storage = Storage::new();
    let mut engine = engine(&mut storage, InputSpec::TAP);
    engine.handle_input(DOWN, InstantMs(1)).unwrap();
    engine.model().fail_next_build.set(true);
    assert!(engine.send(Event::ReplaceChild, InstantMs(2)).is_err());
    assert!(engine.model().child_held);
    engine.advance(InstantMs(3), false).unwrap();
    engine.handle_input(UP, InstantMs(4)).unwrap();
    assert_eq!(
        engine.model().events,
        [
            Event::Action(ActionKind::SetValue(1)),
            Event::ReplaceChild,
            Event::Action(ActionKind::SetValue(0)),
        ]
    );
    assert!(!engine.model().child_held);
}

#[test]
fn recognized_swipe_and_hold_cancel_behavior_before_delivering_action() {
    for (input, winner) in [
        (InputSpec::SWIPE_ITEM, ActionKind::SwipeRight),
        (InputSpec::HOLD_CONFIRM, ActionKind::LongPress),
    ] {
        let mut storage = Storage::new();
        let mut engine = engine(
            &mut storage,
            input.with_pointer_capture(PointerCaptureMode::Tap),
        );
        engine.handle_input(DOWN, InstantMs(1)).unwrap();
        if winner == ActionKind::LongPress {
            engine.tick(InstantMs(1500)).unwrap();
        } else {
            engine.handle_input(MOVE, InstantMs(2)).unwrap();
        }
        engine.handle_input(UP, InstantMs(1501)).unwrap();
        assert_eq!(
            engine.model().events,
            [
                Event::Action(ActionKind::SetValue(1)),
                Event::Action(ActionKind::SetValue(0)),
                Event::Action(winner),
            ]
        );
        assert!(!engine.model().child_held);
    }
}
