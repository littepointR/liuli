use core::cell::Cell;
use liuli::core::focus::ScrollPhase;
use liuli::prelude::*;

const VIEWPORT: Key = Key(2);
const FOOTER: Key = Key(4);
const FONT: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Event {
    Scroll(ScrollUpdate),
    Offset(i32),
    Transform(GesturePhase),
}

struct Model {
    change: Change,
    fail_paint: Cell<bool>,
    bound: bool,
    controller: ScrollPhysics,
    events: Vec<Event>,
}

struct ScrollApp<const NESTED: bool>;
impl<const NESTED: bool> App for ScrollApp<NESTED> {
    type Model = Model;
    type Msg = Event;
    const NESTED_SCROLL: bool = NESTED;

    fn view(_: &Model) -> impl Scene {
        let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        layout(Key(1), fill, move |root| {
            root.column(Key(8), fill, |ui| {
                ui.scroll_y(
                    VIEWPORT,
                    NodeProps::new().size(Length::Px(100), Length::Px(60)),
                    |body| {
                        body.button(
                            Key(3),
                            NodeProps::new().size(Length::Px(95), Length::Px(60)),
                        )?;
                        body.custom(
                            Key(5),
                            NodeProps::new().size(Length::Px(95), Length::Px(145)),
                        )
                    },
                )?;
                ui.custom(
                    FOOTER,
                    NodeProps::new().size(Length::Px(95), Length::Px(18)),
                )
            })
        })
    }

    fn on_action(_: &Model, _: UiAction) -> Option<Event> {
        None
    }
    fn update(model: &mut Model, msg: Event, _: InstantMs) -> Change {
        model.events.push(msg);
        model.change
    }
    fn on_scroll(_: &Model, _: Key, offset: i32) -> Option<Event> {
        (!NESTED).then_some(Event::Offset(offset))
    }
    fn scroll_controller(model: &mut Model, key: Key) -> Option<&mut ScrollPhysics> {
        (model.bound && key == VIEWPORT).then_some(&mut model.controller)
    }
    fn on_scroll_update(model: &mut Model, update: ScrollUpdate, _: InstantMs) -> Change {
        model.events.push(Event::Scroll(update));
        model.change
    }
    fn accepts_transform(_: &Model, key: Key) -> bool {
        key == VIEWPORT
    }
    fn on_transform(_: &Model, _: Key, gesture: TransformGesture) -> Option<Event> {
        Some(Event::Transform(gesture.phase))
    }
    fn paint_model(
        model: &Model,
        key: Key,
        _: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == FOOTER && model.fail_paint.get() {
            return Err(BuildError::InvalidRange);
        }
        canvas.fill(Rect::new(0, 0, 5, 5), Rgb565::new(31, 0, 0))
    }
}

fn engine<const NESTED: bool>(
    s: &mut Storage,
    change: Change,
    bound: bool,
) -> Engine<'_, 'static, ScrollApp<NESTED>> {
    Engine::new_in_place_with_profile(
        s,
        Model {
            change,
            bound,
            controller: ScrollPhysics::ZERO,
            fail_paint: Cell::new(false),
            events: vec![],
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
    pos: Point::new(20, 45),
};
const BEGIN: RawInput = RawInput::PointerMove {
    id: ID,
    pos: Point::new(20, 18),
};
const MOVE: RawInput = RawInput::PointerMove {
    id: ID,
    pos: Point::new(20, 9),
};
const RELEASE: RawInput = RawInput::PointerUp {
    id: ID,
    pos: Point::new(20, 9),
};
const CANCEL: RawInput = RawInput::PointerCancel { id: ID };
const WHEEL: RawInput = RawInput::PointerWheel {
    pos: Point::new(20, 35),
    delta: Point::new(0, 26),
};

fn replay<const NESTED: bool>(
    inputs: &[RawInput],
    fault: Option<usize>,
    change: Change,
) -> (Vec<Event>, i32) {
    let mut storage = Storage::new();
    let mut e = engine::<NESTED>(&mut storage, change, false);
    for (i, &input) in inputs.iter().enumerate() {
        let t = 10 + i as u64 * 10;
        e.model().fail_paint.set(fault == Some(i));
        let result = e.handle_input(input, InstantMs(t));
        if fault == Some(i) {
            assert_eq!(
                result,
                Err(TransactionError::Build(BuildError::InvalidRange))
            );
            let delivered = e.model().events.clone();
            assert!(e.view_pending());
            assert!(e.commit_view(InstantMs(t + 1)).is_err());
            e.model().fail_paint.set(false);
            e.commit_view(InstantMs(t + 2)).unwrap();
            assert_eq!(e.model().events, delivered);
        } else {
            result.unwrap();
        }
    }
    (
        e.model().events.clone(),
        e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y,
    )
}

#[test]
fn nested_touch_and_wheel_retain_the_offsets_and_phases_already_delivered() {
    for change in [Change::Unchanged, Change::View] {
        for terminal in [RELEASE, CANCEL, RawInput::CancelAll] {
            let inputs = [DOWN, BEGIN, MOVE, terminal];
            let control = replay::<true>(&inputs, None, change);
            assert!(control.1 > 0);
            let phases: Vec<_> = control
                .0
                .iter()
                .filter_map(|e| {
                    if let Event::Scroll(s) = e {
                        Some(s.phase)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                phases,
                [
                    ScrollPhase::Begin,
                    ScrollPhase::Move,
                    if terminal == RELEASE {
                        ScrollPhase::Release
                    } else {
                        ScrollPhase::Cancel
                    }
                ]
            );
            for fault in 1..=if change == Change::View { 3 } else { 2 } {
                assert_eq!(replay::<true>(&inputs, Some(fault), change), control);
            }
        }
        let wheel = replay::<true>(&[WHEEL], None, change);
        assert!(wheel.1 > 0);
        assert_eq!(replay::<true>(&[WHEEL], Some(0), change), wheel);
        let ordinary = replay::<false>(&[WHEEL], None, change);
        assert_eq!(ordinary.0, [Event::Offset(ordinary.1)]);
        assert_eq!(replay::<false>(&[WHEEL], Some(0), change), ordinary);
    }
}

#[test]
fn commands_and_kinetic_steps_deliver_only_new_offsets_during_frame_retries() {
    for kinetic in [false, true] {
        let mut storage = Storage::new();
        let mut e = engine::<true>(&mut storage, Change::Unchanged, true);
        e.try_with_model(|m| {
            m.controller.set_offset(24);
            if kinetic {
                m.controller.release_with_velocity(500, InstantMs(0));
            }
            m.fail_paint.set(true);
        })
        .unwrap();
        let request = if kinetic {
            e.tick(InstantMs(16)).map(|_| ())
        } else {
            e.commit_view(InstantMs(16))
        };
        assert!(request.is_err());
        let first = e.model().events.clone();
        assert_eq!(first.len(), 1);
        assert!(e.commit_view(InstantMs(17)).is_err());
        assert_eq!(e.model().events, first);
        // A command during recovery is measured against the last offset the app observed.
        e.try_with_model(|m| m.controller.set_offset(64)).unwrap();
        assert!(e.commit_view(InstantMs(18)).is_err());
        e.model().fail_paint.set(false);
        e.commit_view(InstantMs(19)).unwrap();
        let [Event::Scroll(a), Event::Scroll(b)] = e.model().events[..] else {
            panic!("unexpected offsets {:?}", e.model().events)
        };
        assert_eq!((a.delta, b.offset, b.delta), (a.offset, 64, 64 - a.offset));
        assert_eq!(e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y, 64);
    }
}

#[cfg(feature = "multitouch")]
#[test]
fn second_contact_finishes_the_scroll_before_its_transform_even_when_paint_fails() {
    let second = RawInput::PointerDown {
        id: PointerId(2),
        pos: Point::new(30, 18),
    };
    let inputs = [
        DOWN,
        BEGIN,
        second,
        RELEASE,
        RawInput::PointerUp {
            id: PointerId(2),
            pos: Point::new(30, 18),
        },
    ];
    for change in [Change::Unchanged, Change::View] {
        let control = replay::<true>(&inputs, None, change);
        assert!(
            control
                .0
                .iter()
                .any(|e| matches!(e, Event::Transform(GesturePhase::Begin)))
        );
        assert!(
            control
                .0
                .iter()
                .any(|e| matches!(e, Event::Transform(GesturePhase::End)))
        );
        assert!(
            control
                .0
                .iter()
                .any(|e| matches!(e,Event::Scroll(s) if s.phase==ScrollPhase::Cancel))
        );
        assert_eq!(replay::<true>(&inputs, Some(2), change), control);
    }
}
