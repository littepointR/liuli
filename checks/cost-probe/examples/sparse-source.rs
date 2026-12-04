#[path = "../src/reading.rs"]
mod reading;

use liuli::core::capacity::{MAX_OUTPUT_SOURCES, output_source_slot};
use liuli::prelude::*;
use std::sync::atomic::Ordering;

fn main() {
    assert_eq!(MAX_OUTPUT_SOURCES, 1);
    assert_eq!(output_source_slot(0), None);
    assert_eq!(output_source_slot(29), Some(0));
    let mut storage = Storage::ZERO;
    let mut engine = Engine::<reading::Label>::new_in_place_with_provider(
        &mut storage,
        0,
        FontSet::single(liuli::text::misc_fixed::MEDIUM_6X10),
        Rect::new(0, 0, 64, 32),
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(reading::LAYOUT_CALLS.load(Ordering::Relaxed), 1);
    for (tick, expected) in ["01", "02", "03"].into_iter().enumerate() {
        engine
            .try_message((), InstantMs(tick as u64 + 1), false)
            .unwrap();
        let tree = engine.active_tree();
        assert_eq!(
            tree.text_str(tree.node_by_key(Key(2)).unwrap().props.text()),
            expected
        );
        assert_eq!(reading::LAYOUT_CALLS.load(Ordering::Relaxed), 1);
    }
}
