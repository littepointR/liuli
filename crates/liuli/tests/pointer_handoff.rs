#![cfg(feature = "widget-behaviors")]

use core::cell::Cell;
use liuli::prelude::*;

const CHILD: Key = Key(3);
const PARENT: Key = Key(2);
const FONT: &[u8] = include_bytes!("assets/body16.lf4");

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
    Child(PointerPhase),
    Parent(PointerPhase),
    ReplaceChild,
}

struct Model {
    role: InputSpec,
    geometry: Option<&'static WidgetGeometry>,
    input_change: Change,
    child_held: bool,
    events: Vec<Event>,
    fail_next_build: Cell<bool>,
    fail_paint: Cell<bool>,
}

struct Handoff;

impl App for Handoff {
    type Model = Model;
    type ViewState = ();
    type Msg = Event;

    fn view(model: &Model) -> impl Scene {
        let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        let mut child = fill.input(model.role);
        if model.role != InputSpec::TRIGGER
            && let Some(geometry) = model.geometry
        {
            child = child.geometry(geometry);
        }
        let parent = if model.role == InputSpec::TAP {
            InputSpec::PAN_X
        } else {
            InputSpec::READ_ONLY
        };
        layout(
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                if model.fail_next_build.replace(false) {
                    return Err(BuildError::InvalidRange);
                }
                root.container(PARENT, NodeKind::Column, fill.input(parent), |ui| {
                    ui.custom(CHILD, child)
                })
            },
        )
    }

    fn on_action(_: &Model, act: UiAction) -> Option<Event> {
        (act.key == CHILD).then_some(Event::Action(act.kind))
    }

    fn on_pointer(model: &Model, key: Key, event: PointerEvent) -> Option<Event> {
        if key == CHILD {
            return Some(Event::Child(event.phase));
        }
        if key == PARENT && (event.phase != PointerPhase::Down || !model.child_held) {
            return Some(Event::Parent(event.phase));
        }
        None
    }

    fn paint_model(
        m: &Model,
        _: Key,
        _: &StoredProps,
        _: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if m.fail_paint.get() {
            return Err(BuildError::InvalidRange);
        }
        Ok(())
    }

    fn update(model: &mut Model, event: Event, _: InstantMs) -> Change {
        model.events.push(event);
        match event {
            Event::Action(ActionKind::SetValue(value)) => model.child_held = value != 0,
            Event::Child(PointerPhase::Down) => model.child_held = true,
            Event::Child(PointerPhase::Cancel | PointerPhase::Up) => model.child_held = false,
            Event::ReplaceChild => model.role = InputSpec::TRIGGER,
            _ => {}
        }
        model.input_change
    }
}

fn engine(storage: &mut Storage, role: InputSpec) -> Engine<'_, 'static, Handoff> {
    Engine::new_in_place_with_profile(
        storage,
        Model {
            role,
            geometry: Some(&GEOMETRY),
            input_change: Change::View,
            child_held: false,
            events: vec![],
            fail_next_build: Cell::new(false),
            fail_paint: Cell::new(false),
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

#[test]
fn same_key_and_role_keep_only_the_original_pointer_handler() {
    static RESTYLED: WidgetBehavior = WidgetBehavior {
        paint: Some(|_, _, _| Ok(PaintOverride::Default)),
        ..BEHAVIOR
    };
    static REPLACED: WidgetBehavior = WidgetBehavior {
        on_pointer: Some(|_, ev| {
            Some(ActionKind::Adjust(i16::from(
                ev.phase == PointerPhase::Down,
            )))
        }),
        ..WidgetBehavior::EMPTY
    };
    static RESTYLED_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&RESTYLED);
    static REPLACED_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&REPLACED);
    let tap_up = RawInput::PointerUp {
        id: ID,
        pos: Point::new(10, 12),
    };
    for (role, original, replacement, keeps_contact) in [
        (
            InputSpec::TAP,
            Some(&GEOMETRY),
            Some(&RESTYLED_GEOMETRY),
            true,
        ),
        (
            InputSpec::TAP,
            Some(&GEOMETRY),
            Some(&REPLACED_GEOMETRY),
            false,
        ),
        (InputSpec::TAP, Some(&GEOMETRY), None, false),
        (InputSpec::PAN_X, Some(&GEOMETRY), None, false),
        (InputSpec::POINTER_FREE, None, Some(&GEOMETRY), false),
    ] {
        let mut storage = Storage::new();
        let mut engine = engine(&mut storage, role);
        engine.try_with_model(|m| m.geometry = original).unwrap();
        engine.commit_view(InstantMs(1)).unwrap();
        engine.handle_input(DOWN, InstantMs(2)).unwrap();
        engine.try_with_model(|m| m.geometry = replacement).unwrap();
        engine.model().fail_next_build.set(true);
        assert!(engine.commit_view(InstantMs(3)).is_err());
        assert!(engine.model().child_held);
        engine.commit_view(InstantMs(4)).unwrap();
        assert_eq!(engine.model().child_held, keeps_contact);
        engine.handle_input(tap_up, InstantMs(5)).unwrap();
        let expected = if original.is_some() {
            [
                Event::Action(ActionKind::SetValue(1)),
                Event::Action(ActionKind::SetValue(0)),
            ]
        } else {
            [
                Event::Child(PointerPhase::Down),
                Event::Child(PointerPhase::Cancel),
            ]
        };
        assert_eq!(engine.model().events, expected);
        assert!(!engine.model().child_held);
        engine.handle_input(DOWN, InstantMs(6)).unwrap();
        engine.handle_input(tap_up, InstantMs(7)).unwrap();
        let next = match replacement {
            Some(g) if g == &REPLACED_GEOMETRY => [
                Event::Action(ActionKind::Adjust(1)),
                Event::Action(ActionKind::Adjust(0)),
            ],
            Some(_) => [
                Event::Action(ActionKind::SetValue(1)),
                Event::Action(ActionKind::SetValue(0)),
            ],
            None => [
                Event::Child(PointerPhase::Down),
                Event::Child(PointerPhase::Up),
            ],
        };
        assert_eq!(engine.model().events[2..], next);
    }
}

#[test]
fn repaint_failure_keeps_the_handoff_already_delivered_to_the_model() {
    for geometry in [None, Some(&GEOMETRY)] {
        for change in [Change::Unchanged, Change::View] {
            let mut storage = Storage::new();
            let mut engine = engine(&mut storage, InputSpec::TAP);
            engine
                .try_with_model(|m| {
                    m.geometry = geometry;
                    m.input_change = change;
                })
                .unwrap();
            engine.commit_view(InstantMs(0)).unwrap();
            engine.handle_input(DOWN, InstantMs(1)).unwrap();
            engine.model().fail_paint.set(true);
            assert_eq!(
                engine.handle_input(MOVE, InstantMs(2)),
                Err(TransactionError::Build(BuildError::InvalidRange))
            );
            assert!(engine.view_pending());
            let version = engine.scene_version();
            let child = if geometry.is_some() {
                [
                    Event::Action(ActionKind::SetValue(1)),
                    Event::Action(ActionKind::SetValue(0)),
                ]
            } else {
                [
                    Event::Child(PointerPhase::Down),
                    Event::Child(PointerPhase::Cancel),
                ]
            };
            assert_eq!(
                engine.model().events,
                [child[0], child[1], Event::Parent(PointerPhase::Down)]
            );
            assert!(engine.commit_view(InstantMs(3)).is_err());
            assert_eq!(engine.scene_version(), version);
            engine.model().fail_paint.set(false);
            engine.commit_view(InstantMs(4)).unwrap();
            assert!(engine.scene_version() > version);
            assert!(!engine.view_pending());
            engine.handle_input(UP, InstantMs(5)).unwrap();
            assert_eq!(
                engine.model().events,
                [
                    child[0],
                    child[1],
                    Event::Parent(PointerPhase::Down),
                    Event::Parent(PointerPhase::Up)
                ]
            );
        }
    }
}
