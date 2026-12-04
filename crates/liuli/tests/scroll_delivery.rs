use core::cell::Cell;
use liuli::core::focus::ScrollPhase;
use liuli::prelude::*;

const VIEWPORT: Key = Key(2);
const FOOTER: Key = Key(4);
const FONT: &[u8] = include_bytes!("assets/body16.lf4");

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Event {
    Scroll(ScrollUpdate),
    Offset(i32),
    Transform(GesturePhase),
    ChildHeld(bool),
    Activate(Key),
    ParentBegin { child_held: bool },
}

#[derive(Clone, Copy)]
enum Child {
    Button,
    Tap,
    Behavior,
    Rows,
}

static PRESS: WidgetBehavior = WidgetBehavior {
    on_pointer: Some(|_, e| match e.phase {
        PointerPhase::Down => Some(ActionKind::SetValue(1)),
        PointerPhase::Cancel | PointerPhase::Up => Some(ActionKind::SetValue(0)),
        PointerPhase::Move => None,
    }),
    ..WidgetBehavior::EMPTY
};
static GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&PRESS);

struct Model {
    child: Child,
    child_held: bool,
    transform: bool,
    consume_scroll: bool,
    change: Change,
    fail_paint: Cell<bool>,
    bound: bool,
    controller: ScrollPhysics,
    events: Vec<Event>,
}

struct ScrollApp<const NESTED: bool>;
impl<const NESTED: bool> App for ScrollApp<NESTED> {
    type Model = Model;
    type ViewState = ();
    type Msg = Event;
    const NESTED_SCROLL: bool = NESTED;

    fn view(model: &Model) -> impl Scene {
        let fill = Props::new().size(Length::Fill(1), Length::Fill(1));
        layout(
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                root.column(Key(8), fill, |ui| {
                    ui.scroll_y(
                        VIEWPORT,
                        NodeProps::new().size(Length::Px(100), Length::Px(60)),
                        |body| {
                            let row = NodeProps::new().size(Length::Px(95), Length::Px(60));
                            match model.child {
                                Child::Button => body.button(
                                    Key(3),
                                    Props::new()
                                        .input(InputSpec::READ_ONLY)
                                        .size(Length::Px(95), Length::Px(60)),
                                )?,
                                Child::Tap => body.custom(Key(3), row.input(InputSpec::TAP))?,
                                Child::Behavior => body.custom(
                                    Key(3),
                                    row.input(InputSpec::TAP).geometry(&GEOMETRY),
                                )?,
                                Child::Rows => {
                                    for i in 0..6 {
                                        body.custom(
                                            Key(100 + i),
                                            NodeProps::new()
                                                .size(Length::Px(95), Length::Px(20))
                                                .input(InputSpec::HOLD_CONFIRM),
                                        )?;
                                    }
                                }
                            }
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
            },
        )
    }

    fn on_action(_: &Model, action: UiAction) -> Option<Event> {
        match (action.key, action.kind) {
            (key @ Key(100..=105), ActionKind::Activate) => Some(Event::Activate(key)),
            (Key(3), ActionKind::SetValue(value)) => Some(Event::ChildHeld(value != 0)),
            _ => None,
        }
    }
    fn on_pointer(_: &Model, key: Key, event: PointerEvent) -> Option<Event> {
        match (key, event.phase) {
            (Key(3), PointerPhase::Down) => Some(Event::ChildHeld(true)),
            (Key(3), PointerPhase::Cancel | PointerPhase::Up) => Some(Event::ChildHeld(false)),
            _ => None,
        }
    }
    fn on_pre_scroll(
        m: &mut Model,
        _: Key,
        delta: i32,
        phase: ScrollPhase,
        _: InstantMs,
    ) -> (i32, Change) {
        if phase == ScrollPhase::Begin {
            m.events.push(Event::ParentBegin {
                child_held: m.child_held,
            });
        }
        (
            if m.consume_scroll || m.child_held {
                delta
            } else {
                0
            },
            Change::Unchanged,
        )
    }
    fn update(model: &mut Model, msg: Event, _: InstantMs) -> Change {
        if let Event::ChildHeld(held) = msg {
            model.child_held = held;
        }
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
    fn accepts_transform(model: &Model, key: Key) -> bool {
        model.transform && key == VIEWPORT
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
        if (100..=105).contains(&key.0) {
            return canvas.fill(
                Rect::new(0, 0, 95, 20),
                Rgb565::new((key.0 - 99) as u8, 20, 3),
            );
        }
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
            child: Child::Button,
            child_held: false,
            transform: true,
            consume_scroll: false,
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

#[test]
fn scrolling_starts_with_the_previous_recipient_released() {
    for child in [Child::Button, Child::Tap, Child::Behavior] {
        for bound in [false, true] {
            for consume in [false, true] {
                let mut storage = Storage::new();
                let mut e = engine::<true>(&mut storage, Change::View, bound);
                e.try_with_model(|m| {
                    m.child = child;
                    m.consume_scroll = consume;
                })
                .unwrap();
                e.commit_view(InstantMs(1)).unwrap();
                for (i, input) in [DOWN, BEGIN, RELEASE].into_iter().enumerate() {
                    e.handle_input(input, InstantMs(10 + i as u64)).unwrap();
                }
                let transitions: Vec<_> = e
                    .model()
                    .events
                    .iter()
                    .copied()
                    .filter(|event| {
                        matches!(event, Event::ChildHeld(_) | Event::ParentBegin { .. })
                    })
                    .collect();
                let parent = Event::ParentBegin { child_held: false };
                if matches!(child, Child::Button) {
                    assert_eq!(transitions, [parent]);
                } else {
                    assert_eq!(
                        transitions,
                        [Event::ChildHeld(true), Event::ChildHeld(false), parent]
                    );
                }
                assert_eq!(
                    e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y,
                    if consume { 0 } else { 36 }
                );
            }
        }
    }
}

#[test]
fn new_input_uses_the_offset_already_published_during_a_failed_frame() {
    let mut storage = Storage::new();
    let mut e = engine::<true>(&mut storage, Change::Unchanged, true);
    e.try_with_model(|m| {
        m.controller.set_offset(24);
        m.fail_paint.set(true);
    })
    .unwrap();
    assert!(e.commit_view(InstantMs(1)).is_err());
    let first = e.model().events.clone();
    assert_eq!(
        e.try_dispatch(WHEEL, InstantMs(2), true),
        Err(TransactionError::Busy(WHEEL))
    );
    assert_eq!(e.model().events, first);
    e.model().fail_paint.set(false);
    e.handle_input(WHEEL, InstantMs(3)).unwrap();
    let offsets: Vec<_> = e
        .model()
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Scroll(s) => Some((s.offset, s.delta)),
            _ => None,
        })
        .collect();
    assert_eq!(offsets, [(24, 24), (50, 26)]);
    assert_eq!(e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y, 50);
}

#[test]
fn persistent_frame_failure_still_allows_an_active_scroll_to_end() {
    for (terminal, expected) in [
        (RELEASE, ScrollPhase::Release),
        (CANCEL, ScrollPhase::Cancel),
        (RawInput::CancelAll, ScrollPhase::Cancel),
    ] {
        for programmatic in [false, true] {
            let mut storage = Storage::new();
            let mut e = engine::<true>(&mut storage, Change::View, true);
            e.handle_input(DOWN, InstantMs(1)).unwrap();
            e.model().fail_paint.set(true);
            assert!(e.handle_input(BEGIN, InstantMs(2)).is_err());
            if programmatic {
                e.try_with_model(|m| m.controller.set_offset(66)).unwrap();
                assert!(e.commit_view(InstantMs(3)).is_err());
            }
            let retained = e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y;
            assert_eq!(retained, 0);
            assert!(e.handle_input(terminal, InstantMs(4)).is_err());
            let after_end = e.model().events.clone();
            for event in [terminal, RawInput::CancelAll, DOWN, BEGIN, RELEASE] {
                assert!(e.handle_input(event, InstantMs(4)).is_err());
            }
            assert_eq!(e.model().events, after_end);
            assert_eq!(
                e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y,
                retained
            );
            e.model().fail_paint.set(false);
            e.commit_view(InstantMs(5)).unwrap();
            let updates: Vec<_> = e
                .model()
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Scroll(s) => Some(s),
                    _ => None,
                })
                .collect();
            let phases: Vec<_> = updates.iter().map(|s| s.phase).collect();
            if programmatic {
                assert_eq!(phases, [ScrollPhase::Begin, ScrollPhase::Move, expected]);
            } else {
                assert_eq!(phases, [ScrollPhase::Begin, expected]);
            }
            let mut offset = 0;
            for update in updates {
                assert_eq!(update.delta, update.offset - offset);
                offset = update.offset;
            }
            assert_eq!(
                e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y,
                offset
            );
        }
    }
}

#[test]
fn pending_scroll_frame_releases_only_existing_contacts_before_the_new_rows_are_interactive() {
    check_pending_row_inputs(true, false);
    check_pending_row_inputs(true, true);
    check_pending_row_inputs(false, true);
}

fn check_pending_row_inputs(bound: bool, wheel: bool) {
    struct Screen(Vec<u16>);
    impl DisplaySink for Screen {
        type Error = core::convert::Infallible;
        fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
            for (y, row) in pixels.chunks_exact(rect.w as usize).enumerate() {
                let i = (rect.y as usize + y) * 100 + rect.x as usize;
                self.0[i..i + row.len()].copy_from_slice(row);
            }
            Ok(())
        }
    }

    let pos = Point::new(10, 7);
    let down = RawInput::PointerDown { id: ID, pos };
    let up = RawInput::PointerUp { id: ID, pos };
    let key_down = RawInput::KeyDown(HoldKey::Activate);
    let key_up = RawInput::KeyUp(HoldKey::Activate);
    let key_cancel = RawInput::KeyCancel(HoldKey::Activate);
    for (start, terminal, expected) in [
        (None, RawInput::CancelAll, None),
        (Some(down), up, Some(Key(100))),
        (Some(down), RawInput::CancelAll, None),
        (Some(key_down), key_up, Some(Key(100))),
        (Some(key_down), key_cancel, None),
    ] {
        let mut storage = Storage::new();
        let mut e = engine::<true>(&mut storage, Change::View, bound);
        e.try_with_model(|m| m.child = Child::Rows).unwrap();
        e.commit_view(InstantMs(1)).unwrap();
        if e.focus().focused_key() != Some(Key(100)) {
            e.handle_input(RawInput::Nav(NavDir::Next), InstantMs(2))
                .unwrap();
        }
        assert_eq!(e.focus().focused_key(), Some(Key(100)));
        if let Some(input) = start {
            e.handle_input(input, InstantMs(3)).unwrap();
        }
        let mut screen = Screen(vec![0; 100 * 80]);
        let mut scratch = [0; 1600];
        e.present(&mut screen, &mut scratch).unwrap();
        let first = screen.0.clone();
        let version = e.scene_version();
        e.model().fail_paint.set(true);
        if wheel {
            let scroll = RawInput::PointerWheel {
                pos,
                delta: Point::new(0, 40),
            };
            assert_eq!(
                e.handle_input(scroll, InstantMs(4)),
                Err(TransactionError::Build(BuildError::InvalidRange))
            );
        } else {
            e.try_with_model(|m| m.controller.set_offset(40)).unwrap();
            assert!(e.commit_view(InstantMs(4)).is_err());
        }
        let hit = |e: &Engine<ScrollApp<true>>| {
            let tree = e.active_tree();
            let slot = liuli::core::focus::hit_test_interactive(tree, pos).unwrap();
            tree.nodes[usize::from(slot)].key
        };
        assert_eq!(hit(&e), Key(100));
        let reported = e.model().events.clone();
        let wrong_id = PointerId(9);
        for input in [
            RawInput::PointerCancel { id: wrong_id },
            RawInput::PointerUp { id: wrong_id, pos },
            RawInput::KeyCancel(HoldKey::AdjustPrev),
            RawInput::KeyUp(HoldKey::AdjustNext),
            RawInput::Activate,
            RawInput::Adjust(1),
            key_down,
        ] {
            assert!(e.handle_input(input, InstantMs(5)).is_err());
            assert_eq!(e.model().events, reported);
        }
        assert_eq!(
            e.try_dispatch(terminal, InstantMs(6), true),
            Err(TransactionError::Busy(terminal))
        );
        assert!(e.handle_input(terminal, InstantMs(7)).is_err());
        for input in [
            terminal,
            RawInput::CancelAll,
            RawInput::CancelAll,
            down,
            up,
            key_down,
            key_up,
        ] {
            assert!(e.handle_input(input, InstantMs(8)).is_err());
        }
        let activations = |model: &Model| {
            model
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Activate(key) => Some(*key),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            activations(e.model()),
            expected.into_iter().collect::<Vec<_>>()
        );
        assert_eq!(e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y, 0);
        assert_eq!(e.scene_version(), version);
        e.present(&mut screen, &mut scratch).unwrap();
        assert_eq!(screen.0, first);

        e.model().fail_paint.set(false);
        e.commit_view(InstantMs(9)).unwrap();
        assert_eq!(e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y, 40);
        e.present(&mut screen, &mut scratch).unwrap();
        assert_ne!(screen.0[710], first[710]);
        assert_eq!(hit(&e), Key(102));
        assert_eq!(
            screen.0[710],
            liuli::core::geometry::rgb565_to_u16(Rgb565::new(3, 20, 3))
        );
        e.handle_input(down, InstantMs(10)).unwrap();
        e.handle_input(up, InstantMs(11)).unwrap();
        let mut observed: Vec<_> = expected.into_iter().collect();
        observed.push(Key(102));
        assert_eq!(activations(e.model()), observed);
        assert_eq!(
            e.model()
                .events
                .iter()
                .filter(|event| matches!(event, Event::Scroll(_)))
                .count(),
            1
        );
    }
}

#[test]
fn ordinary_scroll_finishes_at_its_observed_offset_while_the_frame_is_pending() {
    for (terminal, final_offset) in [(RELEASE, 75), (CANCEL, 66), (RawInput::CancelAll, 66)] {
        let mut storage = Storage::new();
        let mut e = engine::<false>(&mut storage, Change::View, true);
        e.handle_input(DOWN, InstantMs(1)).unwrap();
        e.handle_input(BEGIN, InstantMs(2)).unwrap();
        e.try_with_model(|m| {
            m.controller.set_offset(66);
            m.fail_paint.set(true);
        })
        .unwrap();
        assert!(e.commit_view(InstantMs(3)).is_err());
        assert!(e.handle_input(terminal, InstantMs(4)).is_err());
        assert_eq!(e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y, 27);
        assert!(e.commit_view(InstantMs(5)).is_err());
        e.model().fail_paint.set(false);
        e.commit_view(InstantMs(6)).unwrap();
        assert_eq!(
            e.active_tree().node_by_key(VIEWPORT).unwrap().scroll_y,
            final_offset
        );
        let mut expected = vec![Event::Offset(27), Event::Offset(66)];
        if terminal == RELEASE {
            expected.push(Event::Offset(75));
        }
        assert_eq!(e.model().events, expected);
    }
}

#[cfg(feature = "input-trace")]
#[test]
fn raw_trace_receipts_distinguish_preflight_rollback_and_delivered_input() {
    let error = Err(TransactionError::Build(BuildError::InvalidRange));
    for (child, pending, keep) in [
        (Child::Button, true, false),
        (Child::Button, false, false),
        (Child::Tap, false, true),
    ] {
        let mut storage = Storage::new();
        let mut e = engine::<true>(&mut storage, Change::View, true);
        e.try_with_model(|m| {
            m.child = child;
            m.transform = false;
        })
        .unwrap();
        e.commit_view(InstantMs(1)).unwrap();
        let stray = RawInput::PointerUp {
            id: PointerId(99),
            pos: Point::new(50, 50),
        };
        assert_eq!(
            e.try_dispatch_with_receipt(stray, InstantMs(1), false),
            (Ok(false), true)
        );
        e.model().fail_paint.set(true);
        if pending {
            assert!(e.commit_view(InstantMs(2)).is_err());
        }
        assert_eq!(
            e.try_dispatch_with_receipt(DOWN, InstantMs(3), false),
            (error, keep)
        );
        assert_eq!(e.pointer().active_id().is_some(), keep);
        assert_eq!(e.model().child_held, keep);
        if pending {
            assert_eq!(
                e.try_dispatch_with_receipt(stray, InstantMs(4), false),
                (error, false)
            );
        }
        assert_eq!(
            e.try_dispatch_with_receipt(DOWN, InstantMs(5), true),
            (Err(TransactionError::Busy(DOWN)), false)
        );
        assert_eq!(
            e.try_dispatch_with_receipt(DOWN, InstantMs(0), false),
            (Err(TransactionError::WentBackwards), false)
        );
    }
}

#[cfg(all(feature = "input-trace", feature = "multitouch"))]
#[test]
fn failed_first_contact_is_recorded_when_the_transform_recognizer_keeps_it() {
    let mut storage = Storage::new();
    let mut e = engine::<true>(&mut storage, Change::View, true);
    e.model().fail_paint.set(true);
    assert_eq!(
        e.try_dispatch_with_receipt(DOWN, InstantMs(1), false),
        (Err(TransactionError::Build(BuildError::InvalidRange)), true)
    );
    assert!(e.pointer().active_id().is_none());
    e.model().fail_paint.set(false);
    e.handle_input(
        RawInput::PointerDown {
            id: PointerId(2),
            pos: Point::new(30, 20),
        },
        InstantMs(2),
    )
    .unwrap();
    assert_eq!(e.model().events, [Event::Transform(GesturePhase::Begin)]);
}
