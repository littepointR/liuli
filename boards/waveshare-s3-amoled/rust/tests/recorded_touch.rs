use liuli::prelude::*;
use liuli_alarms::{AlarmApp, BODY_FONT, Model, Page};
use liuli_sim::preview::replay_trace;
use liuli_sim::session::AppSession;

#[test]
fn board_trace_opens_the_held_record_before_the_finger_lifts() {
    let trace = include_str!("../../traces/s3-long-press.trace");
    let mut storage = Storage::new();
    let mut app = AppSession::<AlarmApp<{ liuli_alarms::viewport_for(536) }>>::new(
        &mut storage,
        Model::new(536),
        FontSet::single(BODY_FONT),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )
    .unwrap();
    let (before_hold, tail) = trace.split_once("36717 kind=down").unwrap();
    replay_trace(&mut app, before_hold).unwrap();
    assert_eq!(app.engine().model().routes.current(), Page::List);
    // The recorded drags cover 415 pixels; free scrolling also advances after each lift.
    assert_eq!(app.engine().model().offset, 438);
    let (hold, release) = tail.split_once("37617 kind=up").unwrap();
    // The 900 ms hold has no move events. Only the captured time advances can open detail.
    replay_trace(&mut app, &format!("liuli-trace 1\n36717 kind=down{hold}")).unwrap();
    assert_eq!(app.engine().model().routes.current(), Page::Detail(24));
    replay_trace(&mut app, &format!("liuli-trace 1\n37617 kind=up{release}")).unwrap();
    assert_eq!(app.engine().model().routes.current(), Page::Detail(24));
}
