extern crate std;

use super::*;
use core::cell::{Cell, RefCell};
use liuli_sim::{screen::MemoryScreen, trace::format_raw_input};
use std::vec;

std::thread_local! {
    static BUILDS: Cell<usize> = const { Cell::new(0) };
    static LIVE: RefCell<Storage> = const { RefCell::new(Storage::ZERO) };
    static FULL: RefCell<Storage> = const { RefCell::new(Storage::ZERO) };
}

pub(super) fn count_build() {
    BUILDS.set(BUILDS.get() + 1);
}

fn screen_hash(screen: &MemoryScreen) -> u64 {
    screen.words().iter().fold(0xcbf29ce484222325, |h, pixel| {
        (h ^ u64::from(*pixel)).wrapping_mul(0x100000001b3)
    })
}

fn replay<A: App>(
    scenario: &'static str,
    model: impl Fn() -> A::Model,
    fonts: FontSet<'static>,
    size: Size,
    key: Key,
    slider: bool,
    value: impl Fn(&Engine<'_, '_, A>) -> i32,
) -> usize {
    let bounds = Rect::new(0, 0, size.width, size.height);
    LIVE.with_borrow_mut(|live_storage| {
        FULL.with_borrow_mut(|full_storage| {
            let make_engine = |storage| {
                Engine::<A>::new_in_place_with_profile(
                    storage,
                    model(),
                    fonts,
                    bounds,
                    InstantMs(0),
                    InputProfile::HYBRID,
                )
                .unwrap()
            };
            let mut live = make_engine(live_storage);
            let mut full = make_engine(full_storage);
            let mut frame = MemoryScreen::new(bounds.w, bounds.h);
            let mut expected = MemoryScreen::new(bounds.w, bounds.h);
            let mut scratch = vec![0; bounds.w as usize * 8];
            live.present(&mut frame, &mut scratch).unwrap();
            full.present(&mut expected, &mut scratch).unwrap();
            assert_eq!(frame.diff_first_mismatch(&expected), None);
            let slot = full.active_tree().find_slot_by_key(key).unwrap();
            let rect = full.active_tree().screen_visible_rect(slot);
            assert!(!rect.is_empty(), "{key:?} must be visible");
            let y = rect.y + rect.h as i32 / 2;
            let id = PointerId(1);
            let mut time = 0;
            let mut stable_changes = 0;
            let mut changed = 0;
            for sequence in 0..4 {
                let x = rect.x + rect.w as i32 / 2;
                let pos = Point::new(x, y);
                let next = Point::new(x + rect.w as i32 / (7 + sequence), y);
                let events = [
                    Some((500, None)), // Let the preceding pointer feedback settle.
                    Some((5, Some(RawInput::PointerDown { id, pos }))),
                    slider.then_some((5, Some(RawInput::PointerMove { id, pos: next }))),
                    Some((5, Some(RawInput::PointerUp {
                        id,
                        pos: if slider { next } else { pos },
                    }))),
                    (!slider).then_some((240, None)),
                    (!slider).then_some((5, Some(RawInput::Activate))),
                    (!slider).then_some((240, None)),
                    (!slider).then_some((5, Some(RawInput::Activate))),
                ];
                for (elapsed, event) in events.into_iter().flatten() {
                    time += elapsed;
                    let now = InstantMs(time);
                    let previous = value(&live);
                    BUILDS.set(0);
                    match event {
                        Some(raw) => {
                            if raw == RawInput::Activate {
                                assert_eq!(live.focus().focused_key(), Some(key));
                            }
                            assert!(live.try_dispatch(raw, now, false).is_ok());
                        }
                        None => {
                            live.try_advance(now, false).unwrap();
                        }
                    }
                    let builds = BUILDS.get();
                    live.present(&mut frame, &mut scratch).unwrap();
                    match event {
                        Some(raw) => {
                            assert!(full.try_dispatch(raw, now, false).is_ok());
                        }
                        None => {
                            full.try_advance(now, false).unwrap();
                        }
                    }
                    // Rebuild unconditionally from the committed business model, including
                    // custom painters. Keep the pointer/animation state of the reference.
                    full.commit_view(now).unwrap();
                    full.invalidate_screen().unwrap();
                    full.present(&mut expected, &mut scratch).unwrap();
                    assert_eq!(value(&live), value(&full));
                    assert_eq!(
                        frame.diff_first_mismatch(&expected),
                        None,
                        "{key:?} {event:?}"
                    );
                    let current = value(&live);
                    let input = event.map_or_else(|| "tick".into(), format_raw_input);
                    std::println!(
                        "widget-frame,{scenario},{},{},{},{time},{input},{previous},{current},{builds},{},{},{:016x},{:016x}",
                        liuli::core::capacity::MAX_ANIMATIONS,
                        size.width,
                        size.height,
                        live.active_commands().count,
                        full.active_commands().count,
                        screen_hash(&frame),
                        screen_hash(&expected),
                    );
                    if previous != current {
                        changed += 1;
                        stable_changes += usize::from(builds == 0);
                    }
                }
            }
            assert!(changed > 0, "raw input did not reach the reducer");
            stable_changes
        })
    })
}

#[test]
fn catalog_mixer_drag_matches_full_render_and_skips_page_construction() {
    let size = Size::new(800, 480);
    let fonts = studio_fonts(Lf4Font::from_bytes(FONT).unwrap()).unwrap();
    let model = || {
        let mut m = Model::for_size(size);
        m.page = Page::Inputs;
        m
    };
    let drags = replay::<Catalog>("catalog-gain", model, fonts, size, Key(32), true, |e| {
        let tree = e.active_tree();
        let gain = e.model().value;
        assert_eq!(tree.node_by_key(Key(32)).unwrap().props.value, gain);
        assert_eq!(
            tree.text_str(tree.node_by_key(Key(20)).unwrap().props.text()),
            std::format!("Mic gain   {gain}%")
        );
        gain.into()
    });
    let cues = replay::<Catalog>("catalog-cue", model, fonts, size, Key(30), false, |e| {
        let tree = e.active_tree();
        let count = e.model().count;
        assert_eq!(
            tree.text_str(tree.node_by_key(Key(21)).unwrap().props.text()),
            std::format!("Start   /   {count} cues")
        );
        count.into()
    });
    assert!(cues > 0, "dropping a cue always rebuilt the mixer");
    assert_eq!(drags, 3, "stable captured gain updates must skip the mixer");
}

#[test]
fn showcase_control_taps_match_full_render_and_skip_page_construction() {
    use crate::showcase::*;
    let size = Size::new(800, 480);
    let stable = replay::<ShowcaseApp>(
        "showcase-status",
        || {
            let mut m = ShowcaseModel::for_size(size);
            m.tab = ShowcaseTab::Controls;
            m
        },
        showcase_fonts().unwrap(),
        size,
        Key(304),
        false,
        |e| {
            let tree = e.active_tree();
            let hits = e.model().button_hits;
            assert_eq!(
                tree.text_str(tree.node_by_key(Key(302)).unwrap().props.text()),
                std::format!("最近操作: Primary (#{hits})")
            );
            hits.into()
        },
    );
    assert!(stable > 0, "control status always rebuilt the Showcase");
}

#[test]
fn showcase_kelvin_drag_matches_full_painted_custom_leaf() {
    use crate::showcase::*;
    let size = Size::new(800, 600);
    let stable = replay::<ShowcaseApp>(
        "showcase-kelvin",
        || {
            let mut m = ShowcaseModel::for_size(size);
            m.tab = ShowcaseTab::Inputs;
            m.input_sub = InputSub::Structured;
            m
        },
        showcase_fonts().unwrap(),
        size,
        Key(780),
        true,
        |e| {
            let kelvin = e.model().kelvin;
            assert_eq!(
                e.active_tree().node_by_key(Key(780)).unwrap().props.value,
                kelvin
            );
            kelvin.into()
        },
    );
    assert!(
        stable >= 4,
        "captured color temperature samples must update the custom leaf"
    );
}

#[test]
fn both_showcase_radio_leaves_follow_a_single_selection() {
    use crate::showcase::*;
    let size = Size::new(800, 480);
    replay::<ShowcaseApp>(
        "showcase-radio",
        || {
            let mut m = ShowcaseModel::for_size(size);
            m.tab = ShowcaseTab::Controls;
            m
        },
        showcase_fonts().unwrap(),
        size,
        Key(333),
        false,
        |e| {
            let active = e.model().radio_idx;
            for (index, key) in [Key(332), Key(333)].into_iter().enumerate() {
                assert_eq!(
                    e.active_tree().node_by_key(key).unwrap().props.checked(),
                    usize::from(active) == index
                );
            }
            active.into()
        },
    );
}

#[test]
fn controls_dial_and_slider_publish_one_level_to_four_readers() {
    use crate::showcase::*;
    let size = Size::new(800, 480);
    let bounds = Rect::new(0, 0, size.width, size.height);
    LIVE.with_borrow_mut(|live_storage| FULL.with_borrow_mut(|full_storage| {
        let make = |storage| {
            let mut model = ShowcaseModel::for_size(size);
            model.tab = ShowcaseTab::Controls;
            Engine::<ShowcaseApp>::new_in_place_with_profile(
                storage, model, showcase_fonts().unwrap(), bounds, InstantMs(0), InputProfile::HYBRID
            ).unwrap()
        };
        let mut live = make(live_storage);
        let mut full = make(full_storage);
        let mut screen = MemoryScreen::new(size.width, size.height);
        let mut expected = MemoryScreen::new(size.width, size.height);
        let mut scratch = vec![0; size.width as usize * 8];
        live.present(&mut screen, &mut scratch).unwrap();
        full.present(&mut expected, &mut scratch).unwrap();
        let dial = live.active_tree().node_by_key(Key(710)).unwrap().layout_rect;
        let mut seen = [false; 3];
        for y in dial.top64()..dial.bottom64() {
            for x in dial.left64()..dial.right64() {
                let px = screen.pixel(x as u32, y as u32);
                let (r, g, b) = (px >> 11, (px >> 6) & 31, px & 31);
                seen[0] |= r > 24 && g < 8 && b < 8;
                seen[1] |= g > 24 && r < 8 && b < 8;
                seen[2] |= b > 24 && r < 8 && g < 8;
            }
        }
        assert_eq!(seen, [true; 3], "the dial must display the whole spectrum");
        let id = PointerId(1);
        let mut local = [0; 2];
        let mut time = 0;
        for (index, key) in [Key(710), Key(712)].into_iter().enumerate() {
            let rect = live.active_tree().node_by_key(key).unwrap().layout_rect;
            let pos = |x, y| Point::new(rect.x + rect.w as i32 * x / 100, rect.y + rect.h as i32 * y / 100);
            let down = RawInput::PointerDown { id, pos: pos(25, 50) };
            let first = RawInput::PointerMove { id, pos: pos(35, 18) };
            let second = RawInput::PointerMove { id, pos: pos(60, 12) };
            let third = RawInput::PointerMove { id, pos: pos(78, 32) };
            let up = RawInput::PointerUp { id, pos: pos(78, 32) };
            for events in [&[down][..], &[first, second][..], &[third][..], &[up][..]] {
                let previous = live.model().level;
                BUILDS.set(0);
                for &input in events {
                    time += 5;
                    live.try_dispatch(input, InstantMs(time), false).unwrap();
                }
                let builds = BUILDS.get();
                let now = InstantMs(time);
                live.present(&mut screen, &mut scratch).unwrap();
                for (i, &input) in events.iter().enumerate() {
                    let input_time = time - 5 * (events.len() - i - 1) as u64;
                    full.try_dispatch(input, InstantMs(input_time), false).unwrap();
                }
                full.commit_view(now).unwrap();
                full.invalidate_screen().unwrap();
                full.present(&mut expected, &mut scratch).unwrap();
                let level = live.model().level;
                assert_eq!(level, full.model().level);
                let tree = live.active_tree();
                for key in [710, 712, 713, 319] {
                    assert_eq!(tree.node_by_key(Key(key)).unwrap().props.value, level, "level reader {key}");
                }
                assert_eq!(tree.text_str(tree.node_by_key(Key(710)).unwrap().props.text()), std::format!("{level}"));
                assert_eq!(screen.diff_first_mismatch(&expected), None);
                assert_eq!(live.active_commands().as_slice(), full.active_commands().as_slice());
                if key == Key(710) {
                    let gold_handle = live.active_commands().as_slice().iter().any(|command| matches!(command,
                        liuli::core::paint::PaintCmd::FillRoundedRect { rect, color, .. }
                        if rect.w == 10 && rect.h == 10 && *color == liuli_widgets::rgb8(255,190,56)));
                    assert_eq!(gold_handle, !matches!(events[0], RawInput::PointerUp { .. }));
                }
                let is_move = matches!(events[0], RawInput::PointerMove { .. });
                if is_move && level != previous && builds == 0 { local[index] += 1; }
                let raw: std::vec::Vec<_> = events.iter().copied().map(format_raw_input).collect();
                std::println!("level-frame,{},{},{time},{},{previous},{level},{builds},{},{:016x},{:016x}",
                    liuli::core::capacity::MAX_ANIMATIONS, key.0, raw.join("|"),
                    live.active_commands().count, screen_hash(&screen), screen_hash(&expected));
            }
        }
        assert_eq!(local, [2, 2], "four captured move frames must skip complete Controls construction");
    }));
}

#[test]
fn catalog_artwork_updates_both_bitmaps_and_the_scale_readout() {
    let size = Size::new(800, 600);
    let fonts = studio_fonts(Lf4Font::from_bytes(FONT).unwrap()).unwrap();
    let local = replay::<Catalog>(
        "catalog-artwork",
        || {
            let mut model = Model::for_size(size);
            model.page = Page::Image;
            model
        },
        fonts,
        size,
        Key(74),
        true,
        |engine| {
            let tree = engine.active_tree();
            let scale = engine.model().scale;
            assert_eq!(tree.node_by_key(Key(74)).unwrap().props.value, scale);
            assert_eq!(
                tree.text_str(tree.node_by_key(Key(21)).unwrap().props.text()),
                std::format!("Scale   /   {scale}%")
            );
            // The edit pane and the loaded-tape sidebar are both mounted in landscape.
            assert!(tree.node_by_key(Key(71)).is_some() && tree.node_by_key(Key(450)).is_some());
            scale.into()
        },
    );
    assert!(local > 0, "captured scale samples rebuilt the whole studio");
}

#[test]
fn structured_range_preserves_thumb_and_model_painted_pixels() {
    use crate::showcase::*;
    let size = Size::new(800, 600);
    let local = replay::<ShowcaseApp>(
        "showcase-range",
        || {
            let mut model = ShowcaseModel::for_size(size);
            model.tab = ShowcaseTab::Inputs;
            model.input_sub = InputSub::Structured;
            model
        },
        showcase_fonts().unwrap(),
        size,
        Key(779),
        true,
        |engine| {
            let range = &engine.model().range_slider;
            let props = &engine.active_tree().node_by_key(Key(779)).unwrap().props;
            assert_eq!(props.active_segment(), Some(range.active_segment()));
            i32::from(range.low) * 1000 + i32::from(range.high)
        },
    );
    assert!(
        local > 0,
        "captured thumb changes rebuilt the entire input page"
    );
}

#[test]
fn overview_spinner_and_telemetry_use_their_own_deadlines() {
    use crate::showcase::*;
    let size = Size::new(800, 480);
    let mut stable = 0;
    LIVE.with_borrow_mut(|s| FULL.with_borrow_mut(|f| {
        let make = |storage| Engine::<ShowcaseApp>::new_in_place_with_profile(
            storage, ShowcaseModel::for_size(size), showcase_fonts().unwrap(), Rect::new(0,0,size.width,size.height),
            InstantMs(0), InputProfile::HYBRID
        ).unwrap();
        let mut live = make(s);
        let mut full = make(f);
        let mut screen = MemoryScreen::new(size.width,size.height);
        let mut expected = MemoryScreen::new(size.width,size.height);
        let mut scratch = vec![0;size.width as usize * 8];
        live.present(&mut screen,&mut scratch).unwrap();
        full.present(&mut expected,&mut scratch).unwrap();
        for time in [32,64,96,128,160,192,224,256,288,320] {
            let now = InstantMs(time);
            let before = live.model().sample_rev;
            BUILDS.set(0);
            live.try_advance(now,false).unwrap();
            let builds = BUILDS.get();
            live.present(&mut screen,&mut scratch).unwrap();
            full.try_advance(now,false).unwrap();
            full.commit_view(now).unwrap();
            full.invalidate_screen().unwrap();
            full.present(&mut expected,&mut scratch).unwrap();
            assert_eq!(screen.diff_first_mismatch(&expected),None);
            assert_eq!(live.active_commands().as_slice(),full.active_commands().as_slice());
            let sample = live.model().sample_rev;
            assert_eq!(sample!=before,time==320);
            if sample==before && builds==0 {stable+=1;}
            std::println!("widget-frame,showcase-spinner,{},{},{},{time},tick,{before},{sample},{builds},{},{},{:016x},{:016x}",
                liuli::core::capacity::MAX_ANIMATIONS,size.width,size.height,
                live.active_commands().count,full.active_commands().count,screen_hash(&screen),screen_hash(&expected));
        }
    }));
    assert_eq!(stable, 9, "spinner-only ticks rebuilt the entire overview");
}
