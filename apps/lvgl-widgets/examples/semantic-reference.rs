//! Generate panel-ready physical input and independent full-frame RGB565 checkpoints.
use liuli::core::{layout::TextMeasurer, paint::PaintCmd};
use liuli::prelude::*;
use liuli::text::FontProvider;
use liuli_lvgl_widgets::{BIRTHDAY, Model, PROFILE_NAME, Page, WidgetsApp, fonts};
use liuli_sim::{session::AppSession, trace::Trace};
use std::{fmt::Write, fs, path::PathBuf};

struct Replay<'s, F: FontProvider + TextMeasurer> {
    app: AppSession<'s, 'static, WidgetsApp, F>,
    trace: Trace,
    states: String,
    metrics: String,
    observations: String,
    input_steps: u32,
    presentations_with_pixels: u32,
    interval_pixels: u64,
    now: InstantMs,
    out: PathBuf,
    size: Size,
}

impl<F: FontProvider + TextMeasurer> Replay<'_, F> {
    fn raw(&mut self, input: RawInput) {
        self.now.0 += 32;
        self.trace.record_raw(self.now, input);
        let snap = self.app.step(self.now, Some(input), true).unwrap();
        self.input_steps += 1;
        self.presentations_with_pixels += u32::from(snap.pixels_sent != 0);
        self.interval_pixels += u64::from(snap.pixels_sent);
    }
    fn shot(&mut self, name: &str, intent: &str) {
        self.now.0 += 32;
        self.app.step(self.now, None, true).unwrap();
        self.trace.record_shot(self.now, name);
        let snap = self.app.snapshot();
        self.presentations_with_pixels += u32::from(snap.pixels_sent != 0);
        self.interval_pixels += u64::from(snap.pixels_sent);
        writeln!(
            self.metrics,
            "{name}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.now.0,
            snap.status,
            self.app.engine().active_tree().active_count,
            self.app.engine().active_commands().as_slice().len(),
            snap.measured_nodes,
            snap.commands_replayed,
            snap.bands,
            snap.pixels_sent,
            self.input_steps,
            self.presentations_with_pixels,
            self.interval_pixels
        )
        .unwrap();
        self.input_steps = 0;
        self.presentations_with_pixels = 0;
        self.interval_pixels = 0;
        let model = self.app.engine().model();
        let date = model.birthday.value();
        let sample = model
            .revenue
            .display_cursor()
            .sample_index
            .map(|i| i.to_string())
            .unwrap_or_default();
        writeln!(
            self.observations,
            "{name}\t{:?}\t{}-{:02}-{:02}\t{}\t{}\t{}",
            model.page,
            date.year,
            date.month,
            date.day,
            model.birthday.is_open(),
            model.revenue.scroll_x,
            sample
        )
        .unwrap();
        let screen = self.app.screen();
        let words: Vec<_> = screen
            .words()
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        fs::write(self.out.join(format!("{name}.rgb565")), words).unwrap();
        fs::write(self.out.join(format!("{name}.png")), screen.to_png()).unwrap();
        writeln!(self.states, "{name}\t{intent}\t{}", self.now.0).unwrap();
    }
    fn bounds(&self, key: Key) -> (Rect, Rect) {
        let n = self.app.engine().active_tree().node_by_key(key).unwrap();
        (n.layout_rect, n.layout_rect.intersect(n.clip_rect))
    }
    fn reveal(&mut self, key: Key) -> Rect {
        for _ in 0..64 {
            let (r, visible) = self.bounds(key);
            if visible.w > 0 && visible.h > 0 && visible.h >= r.h.min(80) {
                return visible;
            }
            let step = (self.size.height as i32 / 4).clamp(30, 100);
            let pos = Point::new(self.size.width as i32 / 2, self.size.height as i32 - 18);
            let dy = if r.y < 35 { -step } else { step };
            self.raw(RawInput::PointerWheel {
                pos,
                delta: Point::new(0, dy),
            });
        }
        panic!(
            "cannot reveal {key:?} at {:?} on {:?}",
            self.bounds(key),
            self.size
        );
    }
    fn touch(&mut self, pos: Point, down: bool) {
        self.raw(if down {
            RawInput::PointerDown {
                id: PointerId(0),
                pos,
            }
        } else {
            RawInput::PointerUp {
                id: PointerId(0),
                pos,
            }
        });
    }
    fn tap_at(&mut self, pos: Point) {
        self.touch(pos, true);
        self.touch(pos, false);
    }
    fn tap(&mut self, key: Key) {
        let r = self.reveal(key);
        self.tap_at(Point::new(r.x + r.w as i32 / 2, r.y + r.h as i32 / 2));
    }
    fn tap_label(&mut self, label: &str) {
        let cell = self
            .app
            .engine()
            .active_commands()
            .as_slice()
            .iter()
            .find_map(|cmd| match *cmd {
                PaintCmd::InlineText {
                    pos,
                    clip,
                    bytes,
                    len,
                    ..
                } if &bytes[..usize::from(len)] == label.as_bytes() && clip.contains_point(pos) => {
                    Some(clip)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("label {label:?} must be visible"));
        self.tap_at(Point::new(
            cell.x + cell.w as i32 / 2,
            cell.y + cell.h as i32 / 2,
        ));
    }
    #[cfg(feature = "international")]
    fn adversarial(&mut self) {
        let config = self.app.engine().model().presentation;
        assert!(config.large_text);
        let profile = self.bounds(Key(10)).1;
        let shop = self.bounds(Key(12)).1;
        assert_eq!(
            profile.x > shop.x,
            config.locale.direction() == LayoutDir::Rtl
        );
        self.shot("profile", "localized.profile");
        self.tap(PROFILE_NAME);
        let name = self.bounds(PROFILE_NAME).1;
        let keyboard = self.bounds(Key(70)).1;
        assert!(name.h > 0 && name.bottom64() <= i64::from(keyboard.y));
        self.shot("keyboard", "localized.keyboard-visible");
        self.raw(RawInput::Back);
        self.tap(BIRTHDAY);
        assert!(self.app.engine().model().birthday.is_open());
        self.shot("birthday", "localized.date-open");
        self.raw(RawInput::Back);
        self.tap(Key(11));
        assert_eq!(self.app.engine().model().page, Page::Analytics);
        let chart = self.reveal(Key(220));
        let p = Point::new(chart.x + chart.w as i32 / 2, chart.y + chart.h as i32 / 2);
        self.touch(p, true);
        assert!(
            self.app
                .engine()
                .model()
                .revenue
                .display_cursor()
                .sample_index
                .is_some()
        );
        self.shot("chart-pressed", "localized.chart-pressed");
        self.raw(RawInput::PointerCancel { id: PointerId(0) });
        self.tap(Key(12));
        assert_eq!(self.app.engine().model().page, Page::Shop);
        self.reveal(Key(340));
        self.shot("product", "localized.product-price");
    }
    fn scenario(&mut self) {
        assert_eq!(self.app.engine().model().page, Page::Profile);
        self.shot("profile", "page.profile");
        self.tap(PROFILE_NAME);
        assert_eq!(self.app.engine().text_target(), Some(PROFILE_NAME));
        assert!(self.bounds(Key(70)).1.h > 0);
        self.shot("editing", "editor.active");
        self.tap_label("q");
        assert!(self.app.node_text(PROFILE_NAME).unwrap().contains('q'));
        self.shot("edit-typed", "editor.q-entered");
        self.raw(RawInput::Back);
        assert!(
            self.app
                .engine()
                .active_tree()
                .node_by_key(Key(70))
                .is_none()
        );
        self.shot("edit-closed", "editor.closed");
        self.tap(BIRTHDAY);
        assert!(self.app.engine().model().birthday.is_open());
        self.shot("birthday", "date.open");
        self.tap_label("15");
        assert_eq!(self.app.engine().model().birthday.draft().unwrap().day, 15);
        self.tap(BIRTHDAY.sub(8));
        assert!(!self.app.engine().model().birthday.is_open());
        assert_eq!(self.app.engine().model().birthday.value().day, 15);
        self.shot("birthday-applied", "date.day15");
        self.tap(Key(11));
        assert_eq!(self.app.engine().model().page, Page::Analytics);
        self.shot("analytics", "page.analytics");
        let chart = self.reveal(Key(220));
        let start = Point::new(
            chart.x + chart.w as i32 * 2 / 3,
            chart.y + chart.h as i32 / 2,
        );
        self.touch(start, true);
        assert!(
            self.app
                .engine()
                .model()
                .revenue
                .display_cursor()
                .sample_index
                .is_some()
        );
        self.shot("chart-pressed", "chart.point-pressed");
        self.touch(start, false);
        assert!(
            self.app
                .engine()
                .model()
                .revenue
                .cursor
                .sample_index
                .is_some()
        );
        self.shot("chart-released", "chart.pointer-released");
        self.touch(start, true);
        let end = Point::new(start.x - (chart.w / 4) as i32, start.y);
        self.raw(RawInput::PointerMove {
            id: PointerId(0),
            pos: end,
        });
        self.touch(end, false);
        assert!(self.app.engine().model().revenue.scroll_x > 0);
        self.tap_at(start);
        assert!(
            self.app
                .engine()
                .model()
                .revenue
                .cursor
                .sample_index
                .is_some()
        );
        self.shot("chart-scrolled", "chart.panned-selected");
        let selected = self.app.engine().model().revenue.cursor.sample_index;
        self.touch(end, true);
        self.raw(RawInput::PointerCancel { id: PointerId(0) });
        assert_eq!(
            self.app
                .engine()
                .model()
                .revenue
                .display_cursor()
                .sample_index,
            selected
        );
        self.shot("chart-cancelled", "chart.gesture-ended");
        self.reveal(Key(232));
        self.shot("meter", "meter.visible");
        self.tap(Key(12));
        assert_eq!(self.app.engine().model().page, Page::Shop);
        self.shot("shop", "page.shop");
        self.reveal(Key(400));
        self.shot("shop-scrolled", "shop.notifications-visible");
        let checked = |s: &Self| {
            s.app
                .engine()
                .active_tree()
                .node_by_key(Key(400))
                .unwrap()
                .props
                .checked()
        };
        let before_notice = checked(self);
        let r = self.bounds(Key(400)).1;
        self.touch(Point::new(r.x + r.w as i32 / 2, r.y + r.h as i32 / 2), true);
        assert!(
            self.app
                .engine()
                .active_tree()
                .node_by_key(Key(400))
                .unwrap()
                .pressed
        );
        self.shot("notice-pressed", "shop.notification-pressed");
        self.raw(RawInput::PointerCancel { id: PointerId(0) });
        assert_eq!(before_notice, checked(self));
        self.shot("notice-cancelled", "shop.notification-unchanged");
        self.tap(Key(400));
        assert_ne!(before_notice, checked(self));
        self.shot("notice", "shop.notification-toggled");
        let accent = |s: &Self| {
            s.app
                .engine()
                .active_tree()
                .node_by_key(Key(13))
                .unwrap()
                .props
                .accent
        };
        let before = accent(self);
        self.tap(Key(13));
        self.reveal(Key(82));
        self.shot("palette", "theme.palette-open");
        self.tap(Key(82));
        assert_ne!(before, accent(self));
        self.shot("theme", "theme.accent-changed");
        self.tap(Key(10));
        assert_eq!(self.app.engine().model().page, Page::Profile);
        assert_eq!(self.app.engine().model().birthday.value().day, 15);
        self.shot("returned", "page.profile-returned");
        self.tap(Key(11));
        assert_eq!(self.app.engine().model().page, Page::Analytics);
        self.shot("analytics-returned", "page.analytics-returned");
        self.tap(Key(12));
        assert_eq!(self.app.engine().model().page, Page::Shop);
        assert_ne!(before_notice, checked(self));
        self.shot("shop-returned", "page.shop-returned");
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let size = Size::new(
        args.next().expect("width").parse().unwrap(),
        args.next().expect("height").parse().unwrap(),
    );
    let out = PathBuf::from(args.next().expect("output directory"));
    fs::create_dir_all(&out).unwrap();
    let variant = args.next();
    if let Some(variant) = variant {
        #[cfg(feature = "international")]
        {
            use liuli_lvgl_widgets::{Locale, Presentation};
            let (locale, dark) = match variant.as_str() {
                "ar-large-dark" => (Locale::Arabic, true),
                "en-long-large" => (Locale::LongEnglish, false),
                "zh-large" => (Locale::Chinese, false),
                other => panic!("unknown variant {other}"),
            };
            let config = Presentation {
                locale,
                dark,
                large_text: true,
            };
            return run(
                size,
                out,
                Model::with_presentation(size, config),
                config.shaped_fonts(),
                true,
            );
        }
        #[cfg(not(feature = "international"))]
        panic!("variant {variant} requires the international feature");
    }
    run(size, out, Model::new(size), fonts(), false);
}

fn run<F: FontProvider + TextMeasurer>(
    size: Size,
    out: PathBuf,
    model: Model,
    fonts: F,
    adversarial: bool,
) {
    let mut storage = Box::new(Storage::new());
    let app =
        AppSession::<WidgetsApp, F>::new(&mut storage, model, fonts, size, InstantMs(0), true)
            .unwrap();
    let mut replay = Replay {
        app,
        size,
        out,
        trace: Trace::with_metadata(size, InputProfile::HYBRID),
        now: InstantMs(0),
        states: String::new(),
        observations: "name\tpage\tdate\tdate_open\trevenue_scroll_x\trevenue_sample\n".into(),
        input_steps: 0,
        presentations_with_pixels: 0,
        interval_pixels: 0,
        metrics: "name\tms\tshot_status\tactive_nodes\tactive_commands\tshot_measured_nodes\tshot_commands_replayed\tshot_bands\tshot_pixels_sent\tinterval_inputs\tinterval_presentations_with_pixels\tinterval_pixels_sent\n".to_string(),
    };
    if adversarial {
        #[cfg(feature = "international")]
        replay.adversarial();
    } else {
        replay.scenario();
    }
    assert!(!replay.trace.is_overflowed());
    fs::write(replay.out.join("input.trace"), replay.trace.as_str()).unwrap();
    fs::write(replay.out.join("states.tsv"), replay.states).unwrap();
    fs::write(replay.out.join("metrics.tsv"), replay.metrics).unwrap();
    fs::write(replay.out.join("observations.tsv"), replay.observations).unwrap();
}
