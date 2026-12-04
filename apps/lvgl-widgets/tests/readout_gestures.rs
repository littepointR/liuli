use liuli::{core::paint::PaintCmd, prelude::*};
use liuli_lvgl_widgets::{Model, WidgetsApp, fonts};
use liuli_sim::session::AppSession;

const VISITORS: Key = Key(221);
const SLIDER: Key = Key(67);
const SPEED: Key = Key(232);
type Session<'a> = AppSession<'a, 'static, WidgetsApp>;
fn rect(s: &Session<'_>, key: Key) -> Rect {
    s.engine()
        .active_tree()
        .node_by_key(key)
        .unwrap()
        .layout_rect
}
fn input(s: &mut Session<'_>, t: &mut InstantMs, event: RawInput) {
    t.0 += 16;
    s.step(*t, Some(event), true).unwrap();
}
fn reveal(s: &mut Session<'_>, t: &mut InstantMs, key: Key) {
    for _ in 0..70 {
        let n = s.engine().active_tree().node_by_key(key).unwrap();
        if n.clip_rect.intersect(n.layout_rect) == n.layout_rect {
            return;
        }
        let viewport = s.engine().screen();
        let delta = if n.layout_rect.y < 0 { -48 } else { 48 };
        input(
            s,
            t,
            RawInput::PointerWheel {
                pos: Point::new(viewport.w as i32 / 2, viewport.h as i32 - 12),
                delta: Point::new(0, delta),
            },
        );
    }
    panic!("could not reveal {key:?}");
}
fn region(s: &Session<'_>, r: Rect) -> Vec<u16> {
    (r.y as u32..r.bottom64() as u32)
        .flat_map(|y| (r.x as u32..r.right64() as u32).map(move |x| s.screen().pixel(x, y)))
        .collect()
}
fn reading(s: &Session<'_>, bounds: Rect) -> String {
    s.engine()
        .active_commands()
        .as_slice()
        .iter()
        .find_map(|cmd| match cmd {
            PaintCmd::InlineText {
                bytes, len, clip, ..
            } if bounds.intersects(*clip) => {
                let st = std::str::from_utf8(&bytes[..usize::from(*len)]).unwrap();
                (st.ends_with(" visits") || st.ends_with('%')).then(|| st.to_owned())
            }
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn profile_skill_switch_replays_the_same_frames_as_full_reconciliation() {
    let size = Size::new(320, 840);
    let mut allocations = [Box::new(Storage::new()), Box::new(Storage::new())];
    let [candidate, reference] = &mut allocations;
    let new = |storage| {
        AppSession::<WidgetsApp>::new(storage, Model::new(size), fonts(), size, InstantMs(0), true)
            .unwrap()
    };
    let mut routed = new(candidate);
    let mut full = new(reference);
    let key = Key(68);
    let node = routed.engine().active_tree().node_by_key(key).unwrap();
    let r = node.visible_rect;
    assert!(!r.is_empty());
    let pos = Point::new(r.x + r.w as i32 / 2, r.y + r.h as i32 / 2);
    let id = PointerId(1);
    let mut local_changes = 0;
    for (time, event) in [
        (20, Some(RawInput::PointerDown { id, pos })),
        (50, Some(RawInput::PointerUp { id, pos })),
        (120, None),
        (240, None),
        (260, Some(RawInput::Activate)),
        (500, None),
        (520, Some(RawInput::Activate)),
        (760, None),
    ] {
        let before = routed.engine().active_tree() as *const _;
        let old_checked = routed
            .engine()
            .active_tree()
            .node_by_key(key)
            .unwrap()
            .props
            .checked();
        full.engine_mut().try_with_model(|_| ()).unwrap();
        routed.step(InstantMs(time), event, true).unwrap();
        full.step(InstantMs(time), event, true).unwrap();
        assert_eq!(
            routed.screen().words(),
            full.screen().words(),
            "frame {time}"
        );
        assert_eq!(
            routed.engine().active_commands().as_slice(),
            full.engine().active_commands().as_slice(),
            "commands at {time}"
        );
        let checked = routed
            .engine()
            .active_tree()
            .node_by_key(key)
            .unwrap()
            .props
            .checked();
        if matches!(time, 50 | 260 | 520) {
            assert_ne!(old_checked, checked, "input at {time} did not toggle");
            local_changes += usize::from(before == routed.engine().active_tree() as *const _);
        }
    }
    if liuli::core::capacity::MAX_ANIMATIONS == 0 {
        assert!(local_changes > 0, "all switch changes rebuilt the page");
    }
}

#[test]
fn profile_experience_bubble_tracks_touch_leaving_the_card_and_disappears_on_cancel() {
    let size = Size::new(320, 240);
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let mut s = AppSession::new(&mut storage, Model::new(size), fonts(), size, t, true).unwrap();
    reveal(&mut s, &mut t, SLIDER);
    let r = rect(&s, SLIDER);
    let y = r.y + (r.h / 2) as i32;
    let id = PointerId(2);
    input(
        &mut s,
        &mut t,
        RawInput::PointerDown {
            id,
            pos: Point::new(r.x + r.w as i32 / 2, y),
        },
    );
    for x in [r.right64() as i32 + 50, r.x - 50] {
        input(
            &mut s,
            &mut t,
            RawInput::PointerMove {
                id,
                pos: Point::new(x, y),
            },
        );
        let val = if x > r.x { 100 } else { 0 };
        assert_eq!(s.engine().model().experience, val);
        assert_eq!(reading(&s, r), format!("{val}%"));
    }
    input(&mut s, &mut t, RawInput::PointerCancel { id });
    assert!(reading(&s, r).is_empty());
}
fn replay_dynamic_analytics(band: u32) -> (Vec<u16>, Vec<u16>, Vec<u16>) {
    let size = Size::new(800, 480);
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let mut s = AppSession::new(&mut storage, Model::new(size), fonts(), size, t, true).unwrap();
    s.engine_mut().set_band_height(band);
    // Resize also provisions the simulator's strip buffer for the chosen band height.
    s.resize(t, size.width + 1, size.height, true).unwrap();
    s.resize(t, size.width, size.height, true).unwrap();
    s.tap_key(&mut t, Key(11), true).unwrap();
    let r = rect(&s, VISITORS);
    let y = r.y + (r.h / 2) as i32;
    let id = PointerId(1);
    let last = Point::new(r.right64() as i32 - 5, y);
    input(&mut s, &mut t, RawInput::PointerDown { id, pos: last });
    input(
        &mut s,
        &mut t,
        RawInput::PointerMove {
            id,
            pos: Point::new(r.x - 24, y),
        },
    );
    input(
        &mut s,
        &mut t,
        RawInput::PointerUp {
            id,
            pos: Point::new(r.x - 24, y),
        },
    );
    input(&mut s, &mut t, RawInput::PointerDown { id, pos: last });
    input(&mut s, &mut t, RawInput::PointerUp { id, pos: last });
    assert_eq!(reading(&s, r), "85 visits");
    let old = region(&s, r);
    t.0 = 1100;
    s.step(t, None, true).unwrap();
    let visitor_cost = (
        s.snapshot().pixels_sent,
        s.snapshot().bands,
        s.snapshot().commands_replayed,
    );
    assert_eq!(reading(&s, r), "86 visits");
    let new = region(&s, r);
    assert_ne!(old, new);
    reveal(&mut s, &mut t, SPEED);
    let dial = rect(&s, SPEED);
    let first = region(&s, dial);
    t.0 += 700;
    s.step(t, None, true).unwrap();
    eprintln!(
        "{band}px strips, RGB565 buffer {} bytes; visitor update (pixels, bands, commands) {visitor_cost:?}, needle update ({}, {}, {})",
        size.width * band * 2,
        s.snapshot().pixels_sent,
        s.snapshot().bands,
        s.snapshot().commands_replayed
    );
    let second = region(&s, dial);
    assert_ne!(first, second);
    (old, new, second)
}
#[test]
fn live_chart_and_rotated_speed_needle_match_across_render_band_heights() {
    let reference = replay_dynamic_analytics(1);
    for band in [3, 8, 17] {
        let frame = replay_dynamic_analytics(band);
        assert!(
            reference == frame,
            "chart or needle differs at strip height {band}"
        );
    }
}

#[cfg(feature = "international")]
#[test]
fn localized_chart_months_and_series_match_whole_shaped_strings_in_the_actual_page() {
    use liuli::core::paint::{CommandList, SliceSceneResources, TextId};
    use liuli_lvgl_widgets::{Locale, Presentation};
    use liuli_sim::screen::render_reference_fullscreen_with_provider;
    for (locale, large) in [
        (Locale::LongEnglish, true),
        (Locale::Chinese, true),
        (Locale::Arabic, false),
    ] {
        let p = Presentation {
            locale,
            large_text: large,
            dark: false,
        };
        let font = p.shaped_fonts();
        let h = FontProvider::line_height(&font, FontId::Small12);
        let mut storage = Box::new(Storage::new());
        let mut t = InstantMs(0);
        // The long English legend needs 184px per series at this text scale.
        let size = Size::new(
            if locale == Locale::LongEnglish {
                960
            } else {
                800
            },
            480,
        );
        let mut s = AppSession::<WidgetsApp, _>::new(
            &mut storage,
            Model::with_presentation(size, p),
            p.shaped_fonts(),
            size,
            t,
            true,
        )
        .unwrap();
        s.tap_key(&mut t, Key(11), true).unwrap();
        let chart = s.engine().active_tree().node_by_key(Key(220)).unwrap();
        let r = chart.layout_rect;
        let bg = chart.props.bg().unwrap();
        let raw_bg = liuli::core::geometry::rgb565_to_u16(bg);
        let fg = chart.props.fg;
        for (label, roi) in [
            (
                locale.months()[0],
                Rect::new(r.x, r.bottom64() as i32 - h as i32 - 2, r.w, h + 2),
            ),
            (locale.text("Retail"), Rect::new(r.x, r.y, r.w, h + 2)),
        ] {
            // A retained label shapes the entire UTF-8 string in one run and is
            // independent of the chart's selection, clipping and drawing commands.
            let mut commands = CommandList::new();
            commands.screen = Rect::new(0, 0, 256, h + 32);
            commands.root_bg = bg;
            commands
                .push(PaintCmd::text(
                    Point::new(8, 8),
                    commands.screen,
                    TextId(0),
                    fg,
                    240,
                    1,
                    false,
                    FontId::Small12,
                    TextAlign::Start,
                ))
                .unwrap();
            let reference = render_reference_fullscreen_with_provider(
                &commands,
                &SliceSceneResources {
                    texts: &[label],
                    sparklines: &[],
                },
                &font,
            )
            .unwrap();
            let mut ink = Rect::ZERO;
            for y in 0..reference.height() {
                for x in 0..reference.width() {
                    if reference.pixel(x, y) != raw_bg {
                        ink = ink.union(Rect::new(x as i32, y as i32, 1, 1));
                    }
                }
            }
            assert!(!ink.is_empty(), "empty {label}");
            let fits = (roi.y..=roi.bottom64() as i32 - ink.h as i32).any(|y| {
                (roi.x..=roi.right64() as i32 - ink.w as i32).any(|x| {
                    (0..ink.h).all(|dy| {
                        (0..ink.w).all(|dx| {
                            s.screen().pixel(x as u32 + dx, y as u32 + dy)
                                == reference.pixel(ink.x as u32 + dx, ink.y as u32 + dy)
                        })
                    })
                })
            });
            assert!(
                fits,
                "{label:?} ({locale:?}, large={large}, {ink:?}) missing in {roi:?}"
            );
        }
    }
}
