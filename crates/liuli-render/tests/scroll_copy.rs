#![cfg(feature = "scroll-copy")]
use liuli_core::{
    damage::{DamageSet, PresentCost},
    geometry::{Point, Rect, Rgb565},
    paint::{CommandList, PaintCmd, SceneResources, TextId},
    view::Key,
};
use liuli_render::{
    DisplaySink, present_sink,
    scroll_copy::{ScrollCopyCost, ScrollHistory},
};
use liuli_text::{FontSet, Lf4Font};

const SCREEN: Rect = Rect::new(0, 0, 64, 48);
const VIEW: Rect = Rect::new(2, 2, 60, 44);
const FAST: ScrollCopyCost = ScrollCopyCost {
    redraw_pixel: 8,
    blend_pixel: 0,
    copy_pixel: 1,
    copy_row: 0,
    copy_setup: 0,
};
const FONT: [u8; 44] = {
    let mut font = [0; 44];
    font[0] = b'L';
    font[1] = b'L';
    font[2] = b'F';
    font[3] = b'4';
    font[4] = 1;
    font[6] = 1;
    font[8] = 1;
    font[16] = 24;
    font[20] = 44;
    font
};
struct Content {
    offset: Point,
    value: bool,
}
impl SceneResources for Content {
    fn text(&self, _: TextId) -> &str {
        ""
    }
    fn sparkline(&self, _: u8) -> &[i16] {
        &[]
    }
    fn visit_scrolls(&self, f: &mut dyn FnMut(Key, Rect, Point)) {
        f(Key(7), VIEW, self.offset);
    }
}
impl Content {
    fn commands(&self, cmds: &mut CommandList) {
        cmds.reset();
        cmds.screen = SCREEN;
        for i in 0..8 {
            let rect = Rect::new(4 + i * 6 - self.offset.x, 4 + i * 5 - self.offset.y, 30, 4);
            cmds.push(PaintCmd::FillRect {
                rect,
                clip: VIEW,
                color: Rgb565::new(i as u8, 41, 21),
            })
            .unwrap();
        }
        // An independently changing row and a fixed translucent overlay overlap the copy.
        cmds.push(PaintCmd::FillRect {
            rect: Rect::new(8, 18 - self.offset.y, 16, 3),
            clip: VIEW,
            color: Rgb565::new(if self.value { 30 } else { 3 }, 2, 1),
        })
        .unwrap();
        cmds.push(PaintCmd::Overlay {
            rect: Rect::new(8, 12, 40, 3),
            clip: VIEW,
            color: Rgb565::new(31, 12, 3),
            alpha: 9,
        })
        .unwrap();
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    Copy,
    Flush,
    Swap,
}
struct Buffer {
    history: Option<ScrollHistory>,
    present: PresentCost,
    front: Vec<u16>,
    next: Vec<u16>,
    fault: Fault,
    decline: bool,
    copies: Vec<(Rect, Rect)>,
    writes: u64,
}
impl Buffer {
    fn new(copy: bool) -> Self {
        Self {
            history: copy.then(|| ScrollHistory::new(FAST)),
            present: PresentCost {
                repair: liuli_core::damage::RepairCost::BoundingBox,
                ..Default::default()
            },
            front: vec![0; SCREEN.area64() as usize],
            next: vec![0; SCREEN.area64() as usize],
            fault: Fault::None,
            decline: false,
            copies: Vec::new(),
            writes: 0,
        }
    }
}
impl DisplaySink for Buffer {
    type Error = ();
    fn present_cost(&self) -> PresentCost {
        self.present
    }
    fn scroll_history(&mut self) -> Option<&mut ScrollHistory> {
        self.history.as_mut()
    }
    fn copy_from_committed(&mut self, from: Rect, to: Rect) -> Result<bool, ()> {
        if self.decline {
            return Ok(false);
        }
        self.copies.push((from, to));
        for y in 0..to.h as usize {
            let index = |r: Rect| (r.y as usize + y) * SCREEN.w as usize + r.x as usize;
            let (src, dst) = (index(from), index(to));
            self.next[dst..dst + to.w as usize]
                .copy_from_slice(&self.front[src..src + from.w as usize]);
            if self.fault == Fault::Copy {
                return Err(());
            }
        }
        Ok(true)
    }
    fn flush_rect(&mut self, r: Rect, pixels: &[u16]) -> Result<(), ()> {
        self.writes += r.area64();
        for (y, row) in pixels.chunks_exact(r.w as usize).enumerate() {
            let dst = (r.y as usize + y) * SCREEN.w as usize + r.x as usize;
            self.next[dst..dst + row.len()].copy_from_slice(row);
            if self.fault == Fault::Flush {
                return Err(());
            }
        }
        Ok(())
    }
    fn finish_frame(&mut self) -> Result<(), ()> {
        if self.fault == Fault::Swap {
            return Err(());
        }
        self.front.copy_from_slice(&self.next);
        Ok(())
    }
}

#[test]
fn framebuffer_compares_both_complete_plans_before_touching_pixels() {
    let fonts = FontSet::single(Lf4Font::from_bytes(&FONT).unwrap());
    for (profile, expected) in [
        (None, false),
        (
            Some(ScrollCopyCost {
                copy_pixel: 8,
                ..FAST
            }),
            false,
        ), // exact tie, including repair
        (
            Some(ScrollCopyCost {
                copy_row: 1000,
                ..FAST
            }),
            false,
        ),
        (
            Some(ScrollCopyCost {
                copy_setup: 100_000,
                ..FAST
            }),
            false,
        ),
        (Some(FAST), true),
    ] {
        let mut fb = Buffer::new(true);
        fb.history = Some(profile.map(ScrollHistory::new).unwrap_or_default());
        let mut state = Content {
            offset: Point::zero(),
            value: false,
        };
        let mut cmds = CommandList::new();
        let mut damage = DamageSet::new();
        for offset in [0, 5] {
            state.offset.y = offset;
            cmds.reset();
            cmds.push(PaintCmd::FillRect {
                rect: VIEW.translate(0, -offset),
                clip: VIEW,
                color: Rgb565::new(3, 4, 5),
            })
            .unwrap();
            damage.add(VIEW, SCREEN);
            present_sink(
                &mut fb,
                &mut [0; 64 * 3],
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
        }
        assert_eq!(!fb.copies.is_empty(), expected, "{profile:?}");
    }
}

#[test]
fn candidate_cost_uses_the_windows_that_will_actually_be_flushed() {
    let fonts = FontSet::single(Lf4Font::from_bytes(&FONT).unwrap());
    let mut cheap_windows = Buffer::new(true);
    let mut costly_windows = Buffer::new(true);
    costly_windows.present.band_overhead_pixels = 3000;
    for offset in [0, 5] {
        let state = Content {
            offset: Point::new(0, offset),
            value: false,
        };
        let mut cmds = CommandList::new();
        cmds.push(PaintCmd::FillRect {
            rect: VIEW.translate(0, -offset),
            clip: VIEW,
            color: Rgb565::new(8, 3, 5),
        })
        .unwrap();
        // Repaint the fixed marker and the exposed strip at opposite ends.
        cmds.push(PaintCmd::FillRect {
            rect: Rect::new(VIEW.x, VIEW.y, 2, 16),
            clip: VIEW,
            color: Rgb565::new(offset as u8, 9, 3),
        })
        .unwrap();
        for sink in [&mut cheap_windows, &mut costly_windows] {
            let mut damage = DamageSet::new();
            damage.add(VIEW, SCREEN);
            present_sink(
                sink,
                &mut [0; 64 * 48],
                SCREEN,
                48,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
        }
        assert_eq!(cheap_windows.front, costly_windows.front);
    }
    assert_eq!(cheap_windows.copies.len(), 1);
    assert!(
        costly_windows.copies.is_empty(),
        "merging the two bands would redraw the whole view"
    );
}

#[test]
fn smaller_blended_viewport_wins_over_a_larger_opaque_scroll() {
    const LARGE: Rect = Rect::new(0, 0, 36, 40);
    const SMALL: Rect = Rect::new(39, 0, 23, 32);
    struct Split(i32);
    impl SceneResources for Split {
        fn text(&self, _: TextId) -> &str {
            ""
        }
        fn sparkline(&self, _: u8) -> &[i16] {
            &[]
        }
        fn visit_scrolls(&self, visit: &mut dyn FnMut(Key, Rect, Point)) {
            for (key, viewport) in [(Key(1), LARGE), (Key(2), SMALL)] {
                visit(key, viewport, Point::new(0, self.0));
            }
        }
    }
    let fonts = FontSet::single(Lf4Font::from_bytes(&FONT).unwrap());
    let mut fb = Buffer::new(true);
    fb.history = Some(ScrollHistory::new(ScrollCopyCost {
        copy_pixel: 10,
        blend_pixel: 8,
        ..FAST
    }));
    let mut reference = Buffer::new(false);
    for offset in [0, 3] {
        let mut cmds = CommandList::new();
        for viewport in [LARGE, SMALL] {
            cmds.push(PaintCmd::FillRect {
                rect: viewport.translate(0, -offset),
                clip: viewport,
                color: Rgb565::new(8, 31, 7),
            })
            .unwrap();
        }
        cmds.push(PaintCmd::Overlay {
            rect: SMALL.translate(0, -offset),
            clip: SMALL,
            color: Rgb565::new(20, 30, 5),
            alpha: 6,
        })
        .unwrap();
        for sink in [&mut fb, &mut reference] {
            let mut damage = DamageSet::new();
            damage.add(LARGE, SCREEN);
            damage.add(SMALL, SCREEN);
            present_sink(
                sink,
                &mut [0; 64 * 3],
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &Split(offset),
                &fonts,
            )
            .unwrap();
        }
        assert_eq!(fb.front, reference.front);
    }
    assert_eq!(
        fb.copies,
        [(Rect::new(39, 3, 23, 29), Rect::new(39, 0, 23, 29))]
    );
}

#[test]
fn accumulated_scroll_uses_last_presented_frame_and_recovers_after_partial_failure() {
    let fonts = FontSet::single(Lf4Font::from_bytes(&FONT).unwrap());
    let mut cmds = CommandList::new();
    let mut scratch = [0; 64 * 3];
    for axis in [Point::new(0, 1), Point::new(1, 0)] {
        for fault in [Fault::None, Fault::Copy, Fault::Flush, Fault::Swap] {
            let mut fb = Buffer::new(true);
            let mut reference = Buffer::new(false);
            let mut state = Content {
                offset: Point::zero(),
                value: false,
            };
            state.commands(&mut cmds);
            let mut damage = DamageSet::new();
            damage.mark_full_screen(SCREEN);
            present_sink(
                &mut fb,
                &mut scratch,
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
            let last = fb.front.clone();
            for n in [2, 5] {
                state.offset = axis * n;
                state.value = true;
                state.commands(&mut cmds);
                damage.add(VIEW, SCREEN);
            }
            fb.writes = 0;
            fb.fault = fault;
            let result = present_sink(
                &mut fb,
                &mut scratch,
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            );
            let (src, dst) = fb.copies[0];
            assert_eq!(src.top_left() - dst.top_left(), axis * 5);
            if fault == Fault::None {
                result.unwrap();
                assert!(fb.writes < VIEW.area64());
            } else {
                assert!(result.is_err() && damage.is_full_screen());
                assert_eq!(last, fb.front);
                fb.fault = Fault::None;
                fb.writes = 0;
                present_sink(
                    &mut fb,
                    &mut scratch,
                    SCREEN,
                    3,
                    &cmds,
                    &mut damage,
                    &state,
                    &fonts,
                )
                .unwrap();
                assert_eq!(fb.writes, SCREEN.area64());
            }
            damage.mark_full_screen(SCREEN);
            present_sink(
                &mut reference,
                &mut scratch,
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
            assert_eq!(reference.front, fb.front);
            // Declining an otherwise eligible copy must preserve the original repaint request.
            fb.decline = true;
            state.offset = axis * 7;
            state.commands(&mut cmds);
            damage.add(VIEW, SCREEN);
            fb.writes = 0;
            present_sink(
                &mut fb,
                &mut scratch,
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
            assert_eq!(fb.writes, VIEW.area64());
            damage.mark_full_screen(SCREEN);
            present_sink(
                &mut reference,
                &mut scratch,
                SCREEN,
                3,
                &cmds,
                &mut damage,
                &state,
                &fonts,
            )
            .unwrap();
            assert_eq!(reference.front, fb.front);
        }
    }
}
