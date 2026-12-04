use liuli::prelude::*;
use sparse_range_product::*;

fn replay<const REVERSED: bool, const OTHER: bool>() {
    let mut live_storage = Box::new(Storage::new());
    let mut reference_storage = Box::new(Storage::new());
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let bounds = Rect::new(0, 0, 120, 64);
    let mut live = Engine::<Panel<REVERSED>>::new_in_place(
        &mut live_storage,
        [5, 5],
        font,
        bounds,
        InstantMs(0),
    )
    .unwrap();
    let mut reference = Engine::<Panel<REVERSED>>::new_in_place(
        &mut reference_storage,
        [5, 5],
        font,
        bounds,
        InstantMs(0),
    )
    .unwrap();
    reference.set_full_rebuilds(true);
    let mut other_storage = Box::new(Storage::new());
    let other = Engine::<Panel<OTHER>>::new_in_place(
        &mut other_storage,
        [5, 5],
        font,
        bounds,
        InstantMs(0),
    )
    .unwrap();
    assert_ne!(
        live.active_commands().as_slice(),
        other.active_commands().as_slice()
    );
    let ranges = if REVERSED {
        [SPEED, TEMPERATURE]
    } else {
        [TEMPERATURE, SPEED]
    };
    let mut time = 0;
    for (index, (key, range)) in [FIRST, SECOND].into_iter().zip(ranges).enumerate() {
        let tree = live.active_tree();
        let slot = usize::from(tree.find_slot_by_key(key).unwrap());
        let rect = tree.nodes[slot].layout_rect;
        assert_eq!(tree.numeric_range(slot), range);
        assert_ne!(other.active_tree().numeric_range(slot), range);
        let start = Point::new(rect.x, rect.y + rect.h as i32 / 2);
        let end = Point::new(rect.x + rect.w as i32 - 1, start.y);
        let id = PointerId(1);
        for (event, expected) in [
            (RawInput::PointerDown { id, pos: start }, range.min),
            (RawInput::PointerMove { id, pos: end }, range.max),
            (RawInput::PointerUp { id, pos: end }, range.max),
            (RawInput::Activate, range.max),
            (RawInput::Adjust(-1), range.max - range.step),
        ] {
            time += 16;
            for ui in [&mut live, &mut reference] {
                ui.try_dispatch(event, InstantMs(time), false).unwrap();
                assert_eq!(ui.model()[index], expected);
                assert_eq!(
                    ui.active_tree().node_by_key(key).unwrap().props.value,
                    expected
                );
            }
            assert_eq!(
                live.active_commands().as_slice(),
                reference.active_commands().as_slice()
            );
        }
    }
}

struct Frame {
    width: usize,
    pixels: Vec<u16>,
}
impl Frame {
    fn new(rect: Rect) -> Self {
        Self {
            width: rect.w as usize,
            pixels: vec![0; (rect.w * rect.h) as usize],
        }
    }
}
impl DisplaySink for Frame {
    type Error = ();
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), ()> {
        let width = rect.w as usize;
        for (dy, row) in pixels[..width * rect.h as usize]
            .chunks_exact(width)
            .enumerate()
        {
            let start = (rect.y as usize + dy) * self.width + rect.x as usize;
            self.pixels[start..start + width].copy_from_slice(row);
        }
        Ok(())
    }
}

fn switch_page_in_place() {
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let rect = Rect::new(0, 0, 120, 64);
    let values = [5, 5];
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<SwitchingPanel>::new_in_place(
        &mut storage,
        (false, values),
        font,
        rect,
        InstantMs(0),
    )
    .unwrap();
    let before = engine.active_commands().as_slice().to_vec();
    let slots = [FIRST, SECOND].map(|key| engine.active_tree().find_slot_by_key(key).unwrap());
    let mut back_storage = Box::new(Storage::new());
    let mut back =
        Engine::<Panel<true>>::new_in_place(&mut back_storage, values, font, rect, InstantMs(0))
            .unwrap();
    assert_ne!(before, back.active_commands().as_slice());
    let mut frame = Frame::new(rect);
    let mut back_frame = Frame::new(rect);
    let mut band = vec![0; rect.w as usize * 8];
    engine.present(&mut frame, &mut band).unwrap();
    let front_pixels = frame.pixels.clone();
    back.present(&mut back_frame, &mut band).unwrap();
    assert!(front_pixels != back_frame.pixels);
    for (time, reversed, ranges) in [
        (1, true, [SPEED, TEMPERATURE]),
        (2, false, [TEMPERATURE, SPEED]),
    ] {
        engine
            .try_message(reversed, InstantMs(time), false)
            .unwrap();
        assert_eq!(engine.model().1, values);
        for (index, key) in [FIRST, SECOND].into_iter().enumerate() {
            let tree = engine.active_tree();
            let slot = tree.find_slot_by_key(key).unwrap();
            assert_eq!(slot, slots[index]);
            assert_eq!(tree.nodes[usize::from(slot)].props.value, values[index]);
            assert_eq!(tree.numeric_range(usize::from(slot)), ranges[index]);
        }
        let expected = if reversed {
            back.active_commands().as_slice()
        } else {
            &before
        };
        assert_eq!(engine.active_commands().as_slice(), expected);
        engine.present(&mut frame, &mut band).unwrap();
        let pixels = if reversed {
            &back_frame.pixels
        } else {
            &front_pixels
        };
        assert!(
            frame.pixels == *pixels,
            "switch did not repaint the destination page"
        );
    }
}

fn main() {
    #[cfg(not(feature = "many-ranges"))]
    assert_eq!(liuli::core::capacity::MAX_NODES, NODES);
    #[cfg(feature = "many-ranges")]
    check_wide_page();
    assert!(liuli::core::capacity::FIXED_RANGES);
    let mut storage = Box::new(Storage::new());
    let meter = Engine::<Meter>::new_in_place(
        &mut storage,
        (),
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 32),
        InstantMs(0),
    )
    .unwrap();
    let tree = meter.active_tree();
    let slot = usize::from(tree.find_slot_by_key(FIRST).unwrap());
    assert_eq!(tree.numeric_range(slot), TEMPERATURE);
    let button = usize::from(tree.find_slot_by_key(RANGED_BUTTON).unwrap());
    assert!(tree.nodes[button].props.ranged_value());
    // When reconciling, the candidate may carry a different interaction policy.
    // Its static range still belongs to this key in the page declaration.
    let plain_candidate = &tree.node_by_key(Key(1)).unwrap().props;
    assert!(!plain_candidate.ranged_value());
    assert_eq!(tree.candidate_range(button, plain_candidate), SPEED);
    assert_eq!(tree.numeric_range(button), SPEED);
    assert_eq!(
        tree.with_props(button, |props| props.numeric_range()),
        SPEED
    );
    let fill = meter
        .active_commands()
        .as_slice()
        .iter()
        .find_map(|cmd| match cmd {
            liuli::core::paint::PaintCmd::FillRoundedRect { rect, color, .. }
                if *color == INDICATOR =>
            {
                Some(rect.w)
            }
            _ => None,
        });
    assert_eq!(
        fill,
        Some(50),
        "30 is the midpoint of the fixed progress range -20..80"
    );
    assert!(meter.active_commands().as_slice().iter().any(|cmd| matches!(
        cmd, liuli::core::paint::PaintCmd::Circle { fill: Some(color), .. } if *color == CUSTOM_INK
    )));
    replay::<false, true>();
    replay::<true, false>();
    switch_page_in_place();
}

#[cfg(feature = "many-ranges")]
fn check_wide_page() {
    use sparse_range_product::wide::*;
    assert_eq!(liuli::core::capacity::MAX_NODES, WIDE_NODES);
    assert!(liuli::core::capacity::FIXED_RANGES);
    assert!(liuli::core::capacity::FIXED_NUMERIC_RANGES.is_empty());
    let mut storage = Box::new(Storage::new());
    let mut ui = Engine::<Wide>::new_in_place(
        &mut storage,
        [5, 5],
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 120, 64),
        InstantMs(0),
    )
    .unwrap();
    let tree = ui.active_tree();
    let slot = usize::from(tree.find_slot_by_key(LABEL).unwrap());
    assert_eq!(
        tree.numeric_range(slot),
        liuli::core::view::NumericRange::DEFAULT
    );
    for index in 0..COUNT {
        let slot = usize::from(tree.find_slot_by_key(key(index)).unwrap());
        assert_eq!(tree.numeric_range(slot), bounds(index));
    }
    let mut time = 0;
    for (model_index, wide_index) in [0, COUNT - 1].into_iter().enumerate() {
        let rect = ui
            .active_tree()
            .node_by_key(key(wide_index))
            .unwrap()
            .layout_rect;
        let pos = Point::new(rect.x + rect.w as i32 - 1, rect.y + rect.h as i32 / 2);
        let id = PointerId(1);
        let range = bounds(wide_index);
        for (event, expected) in [
            (RawInput::PointerDown { id, pos }, range.max),
            (RawInput::PointerUp { id, pos }, range.max),
            (RawInput::Activate, range.max),
            (RawInput::Adjust(-1), range.max - range.step),
        ] {
            time += 1;
            ui.try_dispatch(event, InstantMs(time), false).unwrap();
            assert_eq!(ui.model()[model_index], expected);
        }
    }
}
