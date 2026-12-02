use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli_lvgl_widgets::{Model, Page, WidgetsApp, fonts};

const ANALYTICS_TAB: Key = Key(11);
const PALETTE: Key = Key(13);
const REVENUE: Key = Key(220);
const VISITORS: Key = Key(221);
const FINGER: PointerId = PointerId(0);
const STOCK_COMMANDS: usize = 256;

struct Replay<'s> {
    engine: Engine<'s, 'static, WidgetsApp>,
    now: InstantMs,
    peak: usize,
}

impl Replay<'_> {
    fn send(&mut self, input: RawInput) {
        self.now.0 += 8;
        self.engine.dispatch(input, self.now, false).unwrap();
        assert_eq!(self.engine.build_failure(), None, "{input:?}");
        let count = self.engine.active_commands().as_slice().len();
        self.peak = self.peak.max(count);
        assert!(count <= STOCK_COMMANDS, "{count} commands after {input:?}");
    }

    fn rect(&self, key: Key) -> Rect {
        self.engine
            .active_tree()
            .node_by_key(key)
            .unwrap()
            .layout_rect
    }

    fn tap(&mut self, pos: Point) {
        self.send(RawInput::PointerDown { id: FINGER, pos });
        self.send(RawInput::PointerUp { id: FINGER, pos });
    }

    fn tap_control(&mut self, key: Key) {
        let r = self.rect(key);
        self.tap(Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32));
    }

    fn month_is_visible(&self, month: &str) -> bool {
        let chart = self.rect(VISITORS);
        self.engine
            .active_commands()
            .as_slice()
            .iter()
            .any(|command| {
                matches!(command, PaintCmd::InlineText { bytes, len, pos, .. }
                if chart.contains_point(*pos) && &bytes[..usize::from(*len)] == month.as_bytes())
            })
    }

    fn readouts(&self, key: Key) -> usize {
        let chart = self.rect(key);
        self.engine
            .active_commands()
            .as_slice()
            .iter()
            .filter(|command| {
                matches!(command, PaintCmd::InlineText { bytes, len, clip, .. }
                if clip.y == chart.y && chart.intersects(*clip) && *len > 0
                && bytes[0].is_ascii_digit())
            })
            .count()
    }

    fn sweep(&mut self, sign: i32) {
        let r = self.rect(VISITORS);
        let start = Point::new(r.x + r.w as i32 - 20, r.y + r.h as i32 / 2);
        self.send(RawInput::PointerDown {
            id: FINGER,
            pos: start,
        });
        let pos = |distance| Point::new(start.x - sign * distance, start.y);
        // Claim the horizontal drag, then sample every pixel including offsets
        // smaller than the threshold. Both released readouts stay active.
        self.send(RawInput::PointerMove {
            id: FINGER,
            pos: pos(8),
        });
        for distance in 0..=r.w as i32 {
            self.send(RawInput::PointerMove {
                id: FINGER,
                pos: pos(distance),
            });
        }
        self.send(RawInput::PointerUp {
            id: FINGER,
            pos: pos(r.w as i32),
        });
    }
}

#[test]
fn desktop_analytics_full_pan_and_palette_fit_the_stock_command_budget() {
    let screen = Rect::new(0, 0, 800, 480);
    let mut storage = Box::new(Storage::new());
    let engine = Engine::<WidgetsApp>::new_in_place_with_fonts(
        &mut storage,
        Model::new(screen.size()),
        fonts(),
        screen,
        InstantMs(0),
    )
    .unwrap();
    let mut replay = Replay {
        engine,
        now: InstantMs(0),
        peak: 0,
    };
    replay.tap_control(ANALYTICS_TAB);
    assert_eq!(replay.engine.model().page, Page::Analytics);
    assert!(
        replay
            .engine
            .active_commands()
            .as_slice()
            .iter()
            .any(|c| matches!(c, PaintCmd::GradientArea { .. }))
    );
    for palette_open in [false, true] {
        if palette_open {
            replay.tap_control(PALETTE);
            assert!(replay.engine.active_tree().node_by_key(Key(81)).is_some());
        }
        for key in [REVENUE, VISITORS] {
            let r = replay.rect(key);
            replay.tap(Point::new(r.x + r.w as i32 - 20, r.y + r.h as i32 / 2));
        }
        assert_eq!(replay.readouts(REVENUE), 2);
        assert_eq!(replay.readouts(VISITORS), 1);
        assert!(replay.month_is_visible("Jan"));
        replay.sweep(1);
        assert!(replay.month_is_visible("Dec") && !replay.month_is_visible("Jan"));
        replay.sweep(-1);
        assert!(replay.month_is_visible("Jan") && !replay.month_is_visible("Dec"));
    }
    eprintln!(
        "800x480 Analytics peak: {} / {STOCK_COMMANDS} commands",
        replay.peak
    );
}
