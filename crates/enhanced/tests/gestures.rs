#![cfg(feature = "gestures")]

use liuli_core::{
    geometry::Point,
    input::{GesturePhase, PointerId, RawInput},
    node::NodeId,
};
use liuli_enhanced::gestures::{Delivery, TouchPair};
#[test]
fn two_contacts_rotate_scale_and_cancel_without_a_leftover_tap() {
    let mut pair = TouchPair::default();
    let a = PointerId(23);
    let b = PointerId(2);
    let owner = Some(NodeId::new(3, 1));
    assert!(matches!(
        pair.feed(
            RawInput::PointerDown {
                id: a,
                pos: Point::zero()
            },
            owner
        ),
        Delivery::Pass
    ));
    assert!(
        matches!(pair.feed(RawInput::PointerDown{id:b,pos:Point::new(10,0)},owner),Delivery::Gesture(_,g) if g.phase==GesturePhase::Begin)
    );
    let Delivery::Gesture(_, g) = pair.feed(
        RawInput::PointerMove {
            id: b,
            pos: Point::new(0, 20),
        },
        None,
    ) else {
        panic!("missing update")
    };
    assert_eq!(g.scale, 2.);
    assert!((g.radians - core::f32::consts::FRAC_PI_2).abs() < 0.001);
    assert_eq!(g.translation, Point::new(-5, 10));
    assert!(
        matches!(pair.feed(RawInput::PointerCancel{id:a},None),Delivery::Gesture(_,g) if g.phase==GesturePhase::Cancel)
    );
    assert!(matches!(
        pair.feed(
            RawInput::PointerUp {
                id: b,
                pos: Point::new(0, 20)
            },
            None
        ),
        Delivery::Consume
    ));
    assert_eq!(pair.owner(), None);
}

#[test]
fn draining_swallows_new_contact_until_all_release_and_respects_slop_and_min_baseline() {
    let mut pair = TouchPair::default();
    let a = PointerId(1);
    let b = PointerId(2);
    let c = PointerId(3);
    let owner = Some(NodeId::new(4, 1));
    assert!(matches!(
        pair.feed(
            RawInput::PointerDown {
                id: a,
                pos: Point::zero()
            },
            owner
        ),
        Delivery::Pass
    ));
    assert!(matches!(
        pair.feed(RawInput::PointerDown { id: b, pos: Point::new(10, 0) }, owner),
        Delivery::Gesture(_, g) if g.phase == GesturePhase::Begin
    ));
    assert!(matches!(
        pair.cancel(),
        Delivery::Gesture(_, g) if g.phase == GesturePhase::Cancel
    ));
    // While a & b are draining, a third finger C down/move/up must all be swallowed (Consume).
    assert!(matches!(
        pair.feed(
            RawInput::PointerDown {
                id: c,
                pos: Point::new(5, 5)
            },
            owner
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        pair.feed(
            RawInput::PointerMove {
                id: c,
                pos: Point::new(6, 6)
            },
            owner
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        pair.feed(
            RawInput::PointerUp {
                id: a,
                pos: Point::zero()
            },
            None
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        pair.feed(
            RawInput::PointerUp {
                id: b,
                pos: Point::new(10, 0)
            },
            None
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        pair.feed(
            RawInput::PointerUp {
                id: c,
                pos: Point::new(6, 6)
            },
            None
        ),
        Delivery::Consume
    ));
    // Now all draining contacts are released, a fresh contact passes normally.
    assert!(matches!(
        pair.feed(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: Point::new(1, 1)
            },
            owner
        ),
        Delivery::Pass
    ));

    // Slop threshold buffers second contact until motion >= slop_px, and 1px baseline clamps scale denominator to 4px.
    let mut slop_pair = TouchPair::default().with_slop(8);
    assert!(matches!(
        slop_pair.feed(
            RawInput::PointerDown {
                id: a,
                pos: Point::new(10, 10)
            },
            owner
        ),
        Delivery::Pass
    ));
    assert!(matches!(
        slop_pair.feed(
            RawInput::PointerDown {
                id: b,
                pos: Point::new(11, 10)
            },
            owner
        ),
        Delivery::Consume
    ));
    // Move within slop -> still Consume
    assert!(matches!(
        slop_pair.feed(
            RawInput::PointerMove {
                id: b,
                pos: Point::new(14, 10)
            },
            None
        ),
        Delivery::Consume
    ));
    // Cross slop -> Begin
    assert!(matches!(
        slop_pair.feed(RawInput::PointerMove { id: b, pos: Point::new(19, 10) }, None),
        Delivery::Gesture(_, g) if g.phase == GesturePhase::Begin
    ));
    // 1px initial baseline clamped to 4.0px: expanding from 9px to 41px gives scale <= 41/4 = 10.25 (not 41x).
    let Delivery::Gesture(_, g) = slop_pair.feed(
        RawInput::PointerMove {
            id: b,
            pos: Point::new(50, 10),
        },
        None,
    ) else {
        panic!("expected Update")
    };
    assert!(g.scale <= 11.0, "expected baseline clamp, got {}", g.scale);

    // 3rd finger arriving while 2nd is active must enter draining and remain consumed after 2nd lifts.
    let c = PointerId(3);
    let mut three = TouchPair::default();
    assert!(matches!(
        three.feed(
            RawInput::PointerDown {
                id: a,
                pos: Point::new(0, 0)
            },
            owner
        ),
        Delivery::Pass
    ));
    assert!(matches!(
        three.feed(RawInput::PointerDown { id: b, pos: Point::new(10, 0) }, owner),
        Delivery::Gesture(_, g) if g.phase == GesturePhase::Begin
    ));
    assert!(matches!(
        three.feed(
            RawInput::PointerDown {
                id: c,
                pos: Point::new(20, 0)
            },
            owner
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        three.feed(RawInput::PointerUp { id: b, pos: Point::new(10, 0) }, owner),
        Delivery::Gesture(_, g) if g.phase == GesturePhase::End
    ));
    // Residual moves/up from 1st and 3rd contacts must still be swallowed, not leaked as stale moves/taps.
    assert!(matches!(
        three.feed(
            RawInput::PointerMove {
                id: c,
                pos: Point::new(22, 0)
            },
            owner
        ),
        Delivery::Consume
    ));
    assert!(matches!(
        three.feed(
            RawInput::PointerUp {
                id: c,
                pos: Point::new(22, 0)
            },
            owner
        ),
        Delivery::Consume
    ));
}

#[test]
fn single_finger_tap_passes_and_five_contacts_drain_without_eviction() {
    let owner = Some(NodeId::new(1, 1));
    let mut single = TouchPair::default();
    assert!(matches!(
        single.feed(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(10, 10)
            },
            owner
        ),
        Delivery::Pass
    ));
    assert!(matches!(
        single.feed(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: Point::new(10, 10)
            },
            None
        ),
        Delivery::Pass
    ));
    assert_eq!(single.owner(), None);

    let mut five = TouchPair::default();
    for id in 0..5 {
        let _ = five.feed(
            RawInput::PointerDown {
                id: PointerId(id),
                pos: Point::new(i32::from(id) * 10, 0),
            },
            owner,
        );
    }
    let _ = five.cancel();
    for id in 0..5 {
        assert!(matches!(
            five.feed(
                RawInput::PointerUp {
                    id: PointerId(id),
                    pos: Point::zero()
                },
                None
            ),
            Delivery::Consume
        ));
    }
    assert!(matches!(
        five.feed(
            RawInput::PointerDown {
                id: PointerId(9),
                pos: Point::new(4, 4)
            },
            owner
        ),
        Delivery::Pass
    ));
}
