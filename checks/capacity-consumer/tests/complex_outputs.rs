use liuli::prelude::*;
use std::cell::Cell;

const COUNT: Key = Key(10);
const LOAD: Key = Key(11);
const ARMED: Key = Key(12);
const ROOM: Key = Key(13);
const HEADER: Key = Key(2);
const STATUS: Key = Key(14);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bay {
    wing: &'static str,
    number: u16,
}

#[derive(Clone, Copy)]
struct Panel {
    packets: u32,
    load: i16,
    armed: bool,
    room: Bay,
    details: bool,
    deliveries: usize,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Sample(u32, i16),
    Rearm(bool),
    Move(Bay),
    Record(u32, bool),
    Burst(u32, u32),
    Page,
}

thread_local! {
    static BUILDS: Cell<usize> = const { Cell::new(0) };
    static PROJECTIONS: Cell<usize> = const { Cell::new(0) };
    static EVALUATIONS: Cell<[usize; 5]> = const { Cell::new([0; 5]) };
    static ROWS: Cell<usize> = const { Cell::new(0) };
}

fn evaluated<T>(index: usize, value: T) -> T {
    let mut counts = EVALUATIONS.get();
    counts[index] += 1;
    EVALUATIONS.set(counts);
    value
}

output_sources! {
    struct Fields for Panel {
        Packets: u32 => packets,
        Load: i16 => load,
        Armed: bool => armed,
        Room: [Bay] => room,
        Details: bool => details,
    }
}
const COUNT_TEXT: Output = text_output!(
    [n = Fields::Packets.source(), armed = Fields::Armed.source()],
    "{:width$} {}",
    evaluated(0, n),
    if armed { "Y" } else { "N" },
    width = if n == u32::MAX { MAX_TEXT_BYTES + 1 } else { 0 }
);
const ROOM_TEXT: Output = text_output!(
    [ref r = Fields::Room.source()],
    "{} {}",
    r.wing,
    evaluated(1, r.number)
);
const LOAD_METER: Output = output!(
    progress,
    [value = Fields::Load.source()],
    evaluated(2, value)
);
const ARM_SWITCH: Output = output!(
    toggle,
    [value = Fields::Armed.source()],
    evaluated(3, value)
);

const STATUS_PALETTE: Output = output!(
    palette(NodeKind::Button),
    [ref r = Fields::Room.source()],
    evaluated(
        4,
        Palette {
            foreground: Rgb565::new(31, 63, 31),
            background: Some(if r.number % 2 == 0 {
                Rgb565::new(5, 45, 5)
            } else {
                Rgb565::new(25, 10, 10)
            }),
            accent: Rgb565::new(0, 40, 25),
        }
    )
);

struct Dashboard;
impl App for Dashboard {
    type Model = Panel;
    type ViewState = bool;
    type Msg = Message;
    const OUTPUT_VIEW: Option<OutputView<Panel, bool>> = Some(OutputView::tracked(
        layout_inputs!([details = Fields::Details.source()], {
            PROJECTIONS.set(PROJECTIONS.get() + 1);
            details
        }),
        Fields::read,
        layout_panel,
    ));
    fn update(m: &mut Panel, msg: Message, _: InstantMs) -> Change {
        m.deliveries += 1;
        match msg {
            Message::Sample(n, load) => Fields::Packets.set(m, n).merge(Fields::Load.set(m, load)),
            Message::Rearm(on) => Fields::Armed.set(m, on),
            Message::Record(n, on) => Fields::Packets.set(m, n).merge(Fields::Armed.set(m, on)),
            Message::Move(room) => Fields::Room.set(m, room),
            Message::Burst(a, b) => Fields::Packets.set(m, a).merge(Fields::Packets.set(m, b)),
            Message::Page => Fields::Details.set(m, !m.details),
        }
    }
    fn on_action(_: &Panel, _: UiAction) -> Option<Message> {
        None
    }
}

fn layout_panel(
    details: &bool,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    BUILDS.set(BUILDS.get() + 1);
    out.root(Key(1), Props::new(), |ui| {
        let flex = Props::new().size(Length::Fill(1), Length::Fill(1));
        ui.column(HEADER, flex, |ui| {
            let mut label = NodeProps::new().size(Length::Fill(1), Length::Px(16));
            label.fg = Rgb565::new(31, 63, 31);
            label.max_lines = 1;
            ui.output(ROOM, label, values, &ROOM_TEXT)?;
            if ui.optional(*details) {
                let mut control = NodeProps::new().size(Length::Px(68), Length::Px(12));
                control.fg = Rgb565::new(31, 63, 31);
                control.bg = Some(Rgb565::new(3, 5, 3));
                control.accent = Rgb565::new(31, 8, 1);
                control.max = 100;
                ui.output(LOAD, control, values, &LOAD_METER)?;
                ui.output(ARMED, control, values, &ARM_SWITCH)?;
                ui.output(
                    STATUS,
                    NodeProps {
                        text: TextRef::Static("Alarm"),
                        ..control
                    },
                    values,
                    &STATUS_PALETTE,
                )?;
                ui.output(COUNT, label, values, &COUNT_TEXT)?;
            }
            // Each call constructs an independent inventory row. Only navigation
            // and full fallback should ever invoke their content closures again.
            for i in 0..12 {
                ui.row(
                    Key(100 + i),
                    NodeProps::new().size(Length::Fill(1), Length::Px(6)),
                    |ui| {
                        ROWS.set(ROWS.get() + 1);
                        ui.label(Key(200 + i), Props::new().text(TextRef::Static("sensor")))
                    },
                )?;
            }
            Ok(())
        })
    })
}

struct Frame {
    width: usize,
    pixels: Vec<u16>,
}
impl Frame {
    fn new(w: u32, h: u32) -> Self {
        Self {
            width: w as usize,
            pixels: vec![0; (w * h) as usize],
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

fn snapshot() -> (usize, [usize; 5], usize) {
    (BUILDS.get(), EVALUATIONS.get(), ROWS.get())
}
fn clear_counts() {
    PROJECTIONS.set(0);
    BUILDS.set(0);
    EVALUATIONS.set([0; 5]);
    ROWS.set(0);
}

fn record_calls(width: u32, tick: u64, event: std::fmt::Arguments<'_>) {
    let name = event.to_string().replace('"', "\"\"");
    let projection = PROJECTIONS.get();
    let (builds, [count, room, meter, switch, palette], rows) = snapshot();
    println!(
        "complex-calls,{width},{tick},\"{name}\",{projection},{builds},{count},{room},{meter},{switch},{palette},{rows}"
    );
}

// Running a second ordinary scene preserves animation and input history while
// always using full construction. A new mount would start its toggle at rest.
struct Complete<'a>(&'a Panel);
impl Scene for Complete<'_> {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        let model = self.0;
        layout_panel(
            &model.details,
            OutputValues::new(&|s| Fields::read(model, s)),
            out,
        )
    }
}
struct Reference;
impl App for Reference {
    type Model = Panel;
    type ViewState = ();
    type Msg = Message;
    fn view(m: &Panel) -> impl Scene {
        Complete(m)
    }
    fn update(m: &mut Panel, msg: Message, now: InstantMs) -> Change {
        Dashboard::update(m, msg, now)
    }
    fn on_action(_: &Panel, _: UiAction) -> Option<Message> {
        None
    }
}
fn compare_frames<A: App, B: App>(
    ui: &mut Engine<'_, '_, A>,
    full: &mut Engine<'_, '_, B>,
    frame: &mut Frame,
    expected: &mut Frame,
    bounds: Rect,
) {
    let mut scratch = vec![0; bounds.w as usize * 8];
    ui.present(frame, &mut scratch).unwrap();
    full.invalidate_screen().unwrap();
    full.present(expected, &mut scratch).unwrap();
    let different = frame
        .pixels
        .iter()
        .zip(&expected.pixels)
        .position(|(a, b)| a != b);
    assert_eq!(
        different, None,
        "first divergent pixel at {different:?} on {}x{}",
        bounds.w, bounds.h
    );
}

#[derive(Clone, Copy, Debug)]
struct Badge {
    number: u32,
    warning: bool,
}
output_sources! {
    struct BadgeFields for Badge {
        Number: u32 => number,
        Warning: bool => warning,
    }
}

const BADGE_TEXT: Output = text_output!([n = BadgeFields::Number.source()], "{}", evaluated(0, n));
const BADGE_COLOR: Output = output!(
    palette(NodeKind::Label),
    [warning = BadgeFields::Warning.source()],
    evaluated(1, badge_palette(warning))
);
fn badge_palette(warning: bool) -> Palette {
    Palette {
        foreground: if warning {
            Rgb565::new(31, 20, 0)
        } else {
            Rgb565::new(0, 60, 15)
        },
        background: Some(if warning {
            Rgb565::new(7, 1, 0)
        } else {
            Rgb565::new(0, 2, 4)
        }),
        accent: Rgb565::new(31, 63, 31),
    }
}
fn badge_props() -> NodeProps {
    NodeProps::new()
        .size(Length::Px(80), Length::Px(20))
        .max_lines(1)
}

struct BadgePage<const COLOR_FIRST: bool, const TYPED: bool>;
impl<const COLOR_FIRST: bool, const TYPED: bool> App for BadgePage<COLOR_FIRST, TYPED> {
    type Model = Badge;
    type Msg = Badge;
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Badge, ()>> = Some(OutputView::new(
        |_| (),
        BadgeFields::read,
        |_, values, out| {
            BUILDS.set(BUILDS.get() + 1);
            out.root(Key(1), Props::new(), |ui| {
                if TYPED {
                    return ui.label(
                        COUNT,
                        Props::new()
                            .palette(liuli_widgets::bind!(values => &BADGE_COLOR))
                            .text(liuli_widgets::bind!(values => &BADGE_TEXT))
                            .size(Length::Px(80), Length::Px(20))
                            .max_lines(1),
                    );
                }
                let outputs = if COLOR_FIRST {
                    [&BADGE_COLOR, &BADGE_TEXT]
                } else {
                    [&BADGE_TEXT, &BADGE_COLOR]
                };
                ui.outputs(COUNT, badge_props(), values, &outputs)
            })
        },
    ));
    fn update(m: &mut Badge, next: Badge, _: InstantMs) -> Change {
        BadgeFields::Number
            .set(m, next.number)
            .merge(BadgeFields::Warning.set(m, next.warning))
    }
    fn on_action(_: &Badge, _: UiAction) -> Option<Badge> {
        None
    }
}

// Build this label directly from its model, independently of multi-output mounting.
struct FullBadge;
impl App for FullBadge {
    type Model = Badge;
    type Msg = Badge;
    type ViewState = ();
    fn view(m: &Badge) -> impl Scene {
        layout(Key(1), Props::new(), |ui| {
            let palette = badge_palette(m.warning);
            let text = ui.text_fmt(format_args!("{}", m.number))?;
            ui.label(
                COUNT,
                Props::new()
                    .size(Length::Px(80), Length::Px(20))
                    .max_lines(1)
                    .text(text)
                    .palette(palette),
            )
        })
    }
    fn update(m: &mut Badge, next: Badge, _: InstantMs) -> Change {
        *m = next;
        Change::View
    }
    fn on_action(_: &Badge, _: UiAction) -> Option<Badge> {
        None
    }
}

#[test]
fn independent_text_and_color_on_one_label_compose_in_either_order() {
    fn run<const COLOR_FIRST: bool, const TYPED: bool>() {
        let bounds = Rect::new(0, 0, 96, 28);
        let initial = Badge {
            number: 70_000,
            warning: false,
        };
        let font = liuli::text::misc_fixed::MEDIUM_6X10;
        let mut storage = Box::new(Storage::new());
        let mut reference_storage = Box::new(Storage::new());
        let mut ui = Engine::<BadgePage<COLOR_FIRST, TYPED>>::new_in_place(
            &mut storage,
            initial,
            font,
            bounds,
            InstantMs(0),
        )
        .unwrap();
        let mut full = Engine::<FullBadge>::new_in_place(
            &mut reference_storage,
            initial,
            font,
            bounds,
            InstantMs(0),
        )
        .unwrap();
        let mut frame = Frame::new(bounds.w, bounds.h);
        let mut expected = Frame::new(bounds.w, bounds.h);
        compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
        for (i, (number, warning, calls)) in [
            (70_001, false, [1, 0, 0, 0, 0]),
            (70_001, true, [0, 1, 0, 0, 0]),
            (70_002, false, [1, 1, 0, 0, 0]),
        ]
        .into_iter()
        .enumerate()
        {
            let badge = Badge { number, warning };
            let now = InstantMs((i + 1) as u64);
            let previous = frame.pixels.clone();
            clear_counts();
            ui.try_message(badge, now, false).unwrap();
            assert_eq!(
                snapshot(),
                (0, calls, 0),
                "color_first={COLOR_FIRST} frame={i}"
            );
            full.try_message(badge, now, false).unwrap();
            compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
            assert_ne!(frame.pixels, previous);
        }
    }
    run::<false, false>();
    run::<true, false>();
    run::<true, true>();
}

#[test]
fn only_mounted_consumers_run_and_every_frame_matches_full_construction() {
    for w in [96, 160] {
        let bounds = Rect::new(0, 0, w, 150);
        let mut storage = Box::new(Storage::new());
        let initial = Panel {
            packets: 3_000_000,
            load: 34,
            armed: true,
            room: Bay {
                wing: "bay",
                number: 10,
            },
            details: true,
            deliveries: 0,
        };
        clear_counts();
        let mut ui = Engine::<Dashboard>::new_in_place(
            &mut storage,
            initial,
            liuli::text::misc_fixed::MEDIUM_6X10,
            bounds,
            InstantMs(0),
        )
        .unwrap();
        record_calls(w, 0, format_args!("Mount"));
        let mut frame = Frame::new(bounds.w, bounds.h);
        let mut full_storage = Box::new(Storage::new());
        let mut full = Engine::<Reference>::new_in_place(
            &mut full_storage,
            initial,
            liuli::text::misc_fixed::MEDIUM_6X10,
            bounds,
            InstantMs(0),
        )
        .unwrap();
        let mut expected = Frame::new(bounds.w, bounds.h);
        compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
        let mut tick = 0u64;
        macro_rules! check {
            ($message:expr,$counts:expr) => {{
                clear_counts();
                tick += 1;
                let now = InstantMs(tick);
                let message = $message;
                let moving_toggle = liuli::core::capacity::MAX_ANIMATIONS != 0
                    && ui.model().details
                    && matches!(message, Message::Rearm(_) | Message::Record(_, _));
                ui.try_message(message, now, false).unwrap();
                assert_eq!(snapshot(), $counts, "{message:?}");
                if matches!(message, Message::Page) {
                    assert!(PROJECTIONS.get() > 0, "full rebuild of {message:?}");
                } else {
                    assert_eq!(
                        PROJECTIONS.get(),
                        0,
                        "unrelated structural projection for {message:?}"
                    );
                }
                record_calls(w, tick, format_args!("{message:?}"));
                full.try_message(message, now, false).unwrap();
                compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
                if moving_toggle {
                    for dt in [80, 120] {
                        tick += dt;
                        clear_counts();
                        ui.try_advance(InstantMs(tick), false).unwrap();
                        record_calls(w, tick, format_args!("Advance({dt})"));
                        full.try_advance(InstantMs(tick), false).unwrap();
                        compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
                    }
                }
            }};
        }
        check!(Message::Sample(3_000_001, 36), (0, [1, 0, 1, 0, 0], 0));
        assert_eq!(ui.active_tree().node_by_key(LOAD).unwrap().props.value, 36);
        check!(
            Message::Move(Bay {
                wing: "bay",
                number: 11
            }),
            (0, [0, 1, 0, 0, 1], 0)
        );
        assert_eq!(
            ui.active_tree().node_by_key(STATUS).unwrap().props.bg(),
            Some(Rgb565::new(25, 10, 10))
        );
        check!(Message::Rearm(false), (0, [1, 0, 0, 1, 0], 0));
        assert!(!ui.active_tree().node_by_key(ARMED).unwrap().props.checked());
        check!(Message::Burst(3_000_008, 3_000_001), (0, [0; 5], 0));
        check!(Message::Record(3_000_002, true), (0, [1, 0, 0, 1, 0], 0));
        check!(Message::Page, (1, [0, 1, 0, 0, 0], 12));
        check!(Message::Sample(3_000_002, 38), (0, [0; 5], 0));
        check!(Message::Rearm(false), (0, [0; 5], 0));
        check!(Message::Page, (1, [1; 5], 12));
        let tree = ui.active_tree();
        assert_eq!(
            tree.text_str(tree.node_by_key(COUNT).unwrap().props.text()),
            "3000002 N"
        );
        let before = ui.model().deliveries;
        let commands = ui.active_commands().as_slice().to_vec();
        clear_counts();
        tick += 1;
        assert!(matches!(
            ui.try_message(Message::Sample(u32::MAX, 55), InstantMs(tick), false),
            Err(TransactionError::Build(BuildError::TextBytes))
        ));
        record_calls(w, tick, format_args!("Sample({}, 55) failed", u32::MAX));
        assert!(matches!(
            full.try_message(Message::Sample(u32::MAX, 55), InstantMs(tick), false),
            Err(TransactionError::Build(BuildError::TextBytes))
        ));
        assert_eq!(ui.active_commands().as_slice(), commands);
        assert_eq!(ui.active_tree().node_by_key(LOAD).unwrap().props.value, 38);
        assert_eq!(ui.model().deliveries, before + 1);
        clear_counts();
        assert!(ui.commit_view(InstantMs(tick)).is_err());
        record_calls(w, tick, format_args!("Retry failed"));
        assert_eq!(ui.model().deliveries, before + 1);
        clear_counts();
        ui.try_model_mut().unwrap().packets = 3_000_003;
        ui.commit_view(InstantMs(tick)).unwrap();
        record_calls(w, tick, format_args!("Correct and commit"));
        full.try_model_mut().unwrap().packets = 3_000_003;
        full.commit_view(InstantMs(tick)).unwrap();
        compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
        assert_eq!(ui.model().deliveries, before + 1);
    }
}

struct SensorPage<const AUDITED: bool>;
const SWATCH: Key = Key(50);

impl<const AUDITED: bool> App for SensorPage<AUDITED> {
    type Model = Badge;
    type ViewState = ();
    type Msg = Badge;
    const ADAPTIVE_LAYOUT: bool = true;
    const OUTPUT_VIEW: Option<OutputView<Badge, ()>> =
        Some(OutputView::model(BadgeFields::read, |_, values, out| {
            BUILDS.set(BUILDS.get() + 1);
            out.root(Key(1), Props::new(), |ui| {
                ui.column(
                    HEADER,
                    Props::new().size(Length::Fill(1), Length::Fill(1)),
                    |ui| {
                        ui.output(COUNT, badge_props(), values, &BADGE_TEXT)?;
                        ui.custom(
                            SWATCH,
                            NodeProps::new().size(Length::Content, Length::Content),
                        )
                    },
                )
            })
        }));

    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        if AUDITED {
            BadgeFields::Warning.source().mask()
        } else {
            u32::MAX
        }
    }
    fn measure_custom(m: &Badge, _: Key, _: FontId, _: Size, _: PartMetrics) -> Size {
        Size::new(if m.warning { 28 } else { 14 }, 8)
    }
    fn paint_model(
        m: &Badge,
        _: Key,
        _: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        ROWS.set(ROWS.get() + 1);
        let size = canvas.size();
        canvas.fill(
            Rect::new(0, 0, size.width, size.height),
            badge_palette(m.warning).foreground,
        )
    }
    fn update(m: &mut Badge, next: Badge, _: InstantMs) -> Change {
        BadgeFields::Number
            .set(m, next.number)
            .merge(BadgeFields::Warning.set(m, next.warning))
    }
    fn on_action(_: &Badge, _: UiAction) -> Option<Badge> {
        None
    }
}

#[test]
fn custom_model_readers_invalidate_intrinsic_size_and_pixels() {
    let bounds = Rect::new(0, 0, 100, 64);
    let initial = Badge {
        number: 70_000,
        warning: false,
    };
    let mut storage = Box::new(Storage::new());
    let mut full_storage = Box::new(Storage::new());
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let mut ui =
        Engine::<SensorPage<true>>::new_in_place(&mut storage, initial, font, bounds, InstantMs(0))
            .unwrap();
    let mut full = Engine::<SensorPage<false>>::new_in_place(
        &mut full_storage,
        initial,
        font,
        bounds,
        InstantMs(0),
    )
    .unwrap();
    let mut frame = Frame::new(bounds.w, bounds.h);
    let mut expected = Frame::new(bounds.w, bounds.h);
    compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
    for (i, warning) in [false, true, false].into_iter().enumerate() {
        let now = InstantMs(1 + i as u64);
        let model = Badge {
            number: 70_001,
            warning,
        };
        clear_counts();
        ui.try_message(model, now, false).unwrap();
        if i == 0 {
            assert_eq!((BUILDS.get(), ROWS.get()), (0, 0));
        } else {
            assert_eq!(BUILDS.get(), 1);
            assert!(ROWS.get() > 0);
        }
        let rect = ui.active_tree().node_by_key(SWATCH).unwrap().layout_rect;
        assert_eq!(rect.w, if warning { 28 } else { 14 });
        clear_counts();
        full.try_message(model, now, false).unwrap();
        assert_eq!(
            BUILDS.get(),
            1,
            "unclassified custom readers conservatively depend on all fields"
        );
        assert!(ROWS.get() > 0);
        let previous = frame.pixels.clone();
        compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
        assert_ne!(previous, frame.pixels);
    }
}

struct CompositePage;

impl App for CompositePage {
    type Model = Badge;
    type Msg = u32;
    type ViewState = ();

    const OUTPUT_VIEW: Option<OutputView<Badge, ()>> = Some(OutputView::tracked(
        layout_inputs!([], ()),
        BadgeFields::read,
        |_, values, out| {
            BUILDS.set(BUILDS.get() + 1);
            out.root(Key(1), Props::new(), |ui| {
                const METER: Output = output!(
                    widget(NodeKind::Custom),
                    [n = BadgeFields::Number.source()],
                    LeafUpdate::new()
                        .value(n as i16)
                        .revision(n)
                        .text(format_args!("{n}"))
                );
                ui.output(
                    SWATCH,
                    NodeProps::new().size(Length::Px(56), Length::Px(20)),
                    values,
                    &METER,
                )
            })
        },
    ));

    fn update(m: &mut Badge, value: u32, _: InstantMs) -> Change {
        BadgeFields::Number.set(m, value)
    }
    fn on_action(_: &Badge, _: UiAction) -> Option<u32> {
        None
    }
    fn paint_model(
        m: &Badge,
        _: Key,
        p: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let text = c.node_text_str();
        assert_eq!(text, m.number.to_string());
        assert_eq!(u32::from(p.value as u16), m.number);
        c.fill(
            Rect::new(0, 0, m.number.min(24), 4),
            Rgb565::new(31, 63, 31),
        )?;
        if m.number == 99 {
            return Err(BuildError::Commands);
        }
        if m.number >= 20 {
            c.fill(Rect::new(0, 6, 10, 1), Rgb565::new(31, 0, 0))?;
        }
        Ok(())
    }
}

#[test]
fn one_compound_painter_uses_candidate_text_and_rolls_back_all_outputs_on_failure() {
    if liuli::core::capacity::USED_WIDGET_KINDS & (1 << NodeKind::Custom as u8) == 0 {
        return;
    }
    let mut storage = Box::new(Storage::new());
    let bounds = Rect::new(0, 0, 80, 32);
    let mut ui = Engine::<CompositePage>::new_in_place(
        &mut storage,
        Badge {
            number: 10,
            warning: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        bounds,
        InstantMs(0),
    )
    .unwrap();
    clear_counts();
    ui.try_message(11, InstantMs(1), false).unwrap();
    assert_eq!(BUILDS.get(), 0);
    ui.try_message(20, InstantMs(2), false).unwrap();
    assert_eq!(BUILDS.get(), 1, "new command requires full composition");
    let before = ui.active_commands().as_slice().to_vec();
    assert!(ui.try_message(99, InstantMs(3), false).is_err());
    let tree = ui.active_tree();
    let slot = usize::from(tree.find_slot_by_key(SWATCH).unwrap());
    assert_eq!(tree.layout_extras.get(slot).custom_rev, 20);
    assert_eq!(tree.nodes[slot].props.value, 20);
    assert_eq!(tree.text_str(tree.nodes[slot].props.text()), "20");
    assert_eq!(ui.active_commands().as_slice(), before);
}

struct Selection {
    index: u8,
}
output_sources! { struct SelectionInput for Selection { Index: u8 => index } }
const HIGHLIGHT: Output = output!(
    widget(NodeKind::Label),
    [index = SelectionInput::Index.source()],
    if index == 1 {
        LeafUpdate::new().palette(Palette {
            foreground: Rgb565::new(31, 63, 31),
            background: Some(Rgb565::new(31, 0, 0)),
            accent: Rgb565::new(31, 63, 31),
        })
    } else {
        LeafUpdate::new()
    }
);

struct Highlight;
impl App for Highlight {
    type Model = Selection;
    type Msg = u8;
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Selection, ()>> = Some(OutputView::new(
        |_| (),
        SelectionInput::read,
        |_, values, out| {
            out.root(Key(1), Props::new(), |ui| {
                ui.output(
                    Key(2),
                    NodeProps {
                        text: TextRef::Static("press"),
                        bg: Some(Rgb565::new(0, 0, 31)),
                        ..NodeProps::new().size(Length::Px(60), Length::Px(20))
                    },
                    values,
                    &HIGHLIGHT,
                )
            })
        },
    ));
    fn on_action(_: &Selection, _: UiAction) -> Option<u8> {
        None
    }
    fn update(m: &mut Selection, value: u8, _: InstantMs) -> Change {
        SelectionInput::Index.set(m, value)
    }
}

#[test]
fn cancelling_highlight_restores_the_declared_palette_and_pixels() {
    let mut storage = Box::new(Storage::new());
    let mut ui = Engine::<Highlight>::new_in_place(
        &mut storage,
        Selection { index: 0 },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 80, 32),
        InstantMs(0),
    )
    .unwrap();
    let mut frame = Frame::new(80, 32);
    let mut band = [0; 80 * 8];
    ui.present(&mut frame, &mut band).unwrap();
    let initial = frame.pixels.clone();
    ui.try_message(1, InstantMs(1), false).unwrap();
    ui.present(&mut frame, &mut band).unwrap();
    assert_ne!(frame.pixels, initial);
    ui.try_message(0, InstantMs(2), false).unwrap();
    ui.present(&mut frame, &mut band).unwrap();
    assert_eq!(
        ui.active_tree().node_by_key(Key(2)).unwrap().props.bg(),
        Some(Rgb565::new(0, 0, 31))
    );
    assert_eq!(frame.pixels, initial);
}

struct NarrowTabs;
impl App for NarrowTabs {
    type Model = Selection;
    type Msg = u8;
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Selection, ()>> = Some(OutputView::new(
        |_| (),
        SelectionInput::read,
        |_, values, out| {
            const SELECTED: [Output; 4] = [
                output!(
                    widget(NodeKind::Tab),
                    [v = SelectionInput::Index.source()],
                    LeafUpdate::new().checked(v == 0)
                ),
                output!(
                    widget(NodeKind::Tab),
                    [v = SelectionInput::Index.source()],
                    LeafUpdate::new().checked(v == 1)
                ),
                output!(
                    widget(NodeKind::Tab),
                    [v = SelectionInput::Index.source()],
                    LeafUpdate::new().checked(v == 2)
                ),
                output!(
                    widget(NodeKind::Tab),
                    [v = SelectionInput::Index.source()],
                    LeafUpdate::new().checked(v == 3)
                ),
            ];
            fn changed(key: Key, old: u64, new: u64) -> bool {
                let index = u64::from(key.0 - 10);
                old == index || new == index
            }
            const BOUND: [Output; 4] = [
                SELECTED[0].when_key_changes(SelectionInput::Index.source(), changed),
                SELECTED[1].when_key_changes(SelectionInput::Index.source(), changed),
                SELECTED[2].when_key_changes(SelectionInput::Index.source(), changed),
                SELECTED[3].when_key_changes(SelectionInput::Index.source(), changed),
            ];
            let parts = WidgetPartStyle::new()
                .with_indicator_layout(IndicatorLayout {
                    shape: IndicatorShape::Fill,
                    span: IndicatorSpan::Control,
                    thickness: 0,
                    edge_offset: 2,
                })
                .with_indicator_motion(IndicatorMotion::Slide);
            out.root(Key(1), Props::new(), |ui| {
                ui.tab_bar(
                    Key(2),
                    liuli::core::view::TabLayout::Scroll,
                    NodeProps::new().size(Length::Px(96), Length::Px(24)),
                    |bar| {
                        for (i, text) in ["A", "B", "C", "D"].into_iter().enumerate() {
                            bar.output(
                                Key(10 + i as u32),
                                NodeProps {
                                    text: TextRef::Static(text),
                                    accent: Rgb565::new(0, 50, 10),
                                    parts,
                                    ..NodeProps::new().size(Length::Px(40), Length::Px(24))
                                },
                                values,
                                &BOUND[i],
                            )?;
                        }
                        Ok(())
                    },
                )
            })
        },
    ));
    fn on_action(_: &Selection, _: UiAction) -> Option<u8> {
        None
    }
    fn update(m: &mut Selection, value: u8, _: InstantMs) -> Change {
        SelectionInput::Index.set(m, value)
    }
}

#[test]
fn narrow_tab_bar_moves_the_parent_indicator_and_reveals_the_selected_tab() {
    let mut storage = Box::new(Storage::new());
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let rect = Rect::new(0, 0, 96, 24);
    let mut live = Engine::<NarrowTabs>::new_in_place(
        &mut storage,
        Selection { index: 0 },
        font,
        rect,
        InstantMs(0),
    )
    .unwrap();
    live.try_set_focus_ring_visible(false).unwrap();
    let mut pixels = Frame::new(rect.w, rect.h);
    let mut band = [0; 96 * 8];
    live.present(&mut pixels, &mut band).unwrap();
    for (time, index) in [(1, 1), (2, 3), (3, 0)] {
        live.try_message(index, InstantMs(time), false).unwrap();
        live.present(&mut pixels, &mut band).unwrap();
        let mut full_storage = Box::new(Storage::new());
        let mut reference = Engine::<NarrowTabs>::new_in_place(
            &mut full_storage,
            Selection { index },
            font,
            rect,
            InstantMs(time),
        )
        .unwrap();
        reference.try_set_focus_ring_visible(false).unwrap();
        let mut expected = Frame::new(rect.w, rect.h);
        reference.present(&mut expected, &mut band).unwrap();
        let slot = live
            .active_tree()
            .find_slot_by_key(Key(10 + u32::from(index)))
            .unwrap();
        let node = live.active_tree().node_by_key(Key(2)).unwrap();
        if index == 3 {
            assert!(
                node.scroll_y > 0,
                "selected offscreen tab should scroll into view"
            );
        }
        assert_eq!(live.active_tree().screen_visible_rect(slot).w, 40);
        assert_eq!(
            node.scroll_y,
            reference
                .active_tree()
                .node_by_key(Key(2))
                .unwrap()
                .scroll_y
        );
        assert!(
            pixels.pixels == expected.pixels,
            "stale indicator at selection {index}"
        );
    }
}

#[derive(Clone, Copy, Debug)]
struct Level {
    amount: i16,
    ink: Rgb565,
}
output_sources! {
    struct LevelFields for Level { Amount: i16 => amount, Ink: Rgb565 => ink }
}

const METER_FG_BG: Rgb565 = Rgb565::new(1, 3, 7);
const METER_ACCENT: Rgb565 = Rgb565::new(12, 23, 7);
const LEVEL_BUTTON: Key = Key(90);
fixed_page! {
    static LEVEL_PAGE = [
        PageNode::root(
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
        ),
        PageNode::column(
            Key(2),
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
        ),
        PageNode::leaf(
            COUNT,
            Key(2),
            Props::<Label>::new()
                .size(Length::Px(80), Length::Px(18))
                .bg(METER_FG_BG)
                .accent(METER_ACCENT)
                .fg(liuli_widgets::bind!(LevelFields::Ink))
                .text(liuli_widgets::bind!(LevelFields::Amount, "{:02}"))
                .fixed(),
        ),
        PageNode::leaf(
            LOAD,
            Key(2),
            Props::<Slider>::new()
                .size(Length::Px(80), Length::Px(18))
                .bg(METER_FG_BG)
                .accent(METER_ACCENT)
                .range(0, 100, 1)
                .fg(liuli_widgets::bind!(LevelFields::Ink))
                .value(liuli_widgets::bind!(LevelFields::Amount))
                .fixed(),
        ),
        PageNode::leaf(
            LEVEL_BUTTON,
            Key(2),
            Props::<Button>::new()
                .size(Length::Px(80), Length::Px(18))
                .bg(METER_FG_BG)
                .accent(METER_ACCENT)
                .text(liuli_widgets::bind!(LevelFields::Amount, "Set {:02}"))
                .fg(liuli_widgets::bind!(LevelFields::Ink))
                .fixed(),
        ),
    ];
}

struct ColoredMeter<const FIXED: bool>;
impl<const FIXED: bool> App for ColoredMeter<FIXED> {
    type Model = Level;
    type Msg = Level;
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Level, ()>> = Some(if FIXED {
        OutputView::fixed(
            layout_inputs!([], ()),
            LevelFields::read,
            &LEVEL_PAGE,
            |_, _, _| BUILDS.set(BUILDS.get() + 1),
        )
    } else {
        OutputView::tracked(
            layout_inputs!([], ()),
            LevelFields::read,
            |_, values, out| {
                BUILDS.set(BUILDS.get() + 1);
                let fill = Length::Fill(1);
                out.root(Key(1), Props::new().size(fill, fill), |ui| {
                    ui.column(Key(2), Props::new().size(fill, fill), |ui| {
                        ui.label(
                            COUNT,
                            Props::new()
                                .size(Length::Px(80), Length::Px(18))
                                .bg(METER_FG_BG)
                                .accent(METER_ACCENT)
                                .fg(liuli_widgets::bind!(values, LevelFields::Ink))
                                .text(liuli_widgets::bind!(values, LevelFields::Amount, "{:02}")),
                        )?;
                        ui.slider(
                            LOAD,
                            Props::new()
                                .size(Length::Px(80), Length::Px(18))
                                .bg(METER_FG_BG)
                                .accent(METER_ACCENT)
                                .range(0, 100, 1)
                                .fg(liuli_widgets::bind!(values, LevelFields::Ink))
                                .value(liuli_widgets::bind!(values, LevelFields::Amount)),
                        )?;
                        ui.button(
                            LEVEL_BUTTON,
                            Props::new()
                                .size(Length::Px(80), Length::Px(18))
                                .bg(METER_FG_BG)
                                .accent(METER_ACCENT)
                                .text(liuli_widgets::bind!(
                                    values,
                                    LevelFields::Amount,
                                    "Set {:02}"
                                ))
                                .fg(liuli_widgets::bind!(values, LevelFields::Ink)),
                        )
                    })
                })
            },
        )
    });
    fn update(m: &mut Level, next: Level, _: InstantMs) -> Change {
        LevelFields::Amount
            .set(m, next.amount)
            .merge(LevelFields::Ink.set(m, next.ink))
    }
    fn on_action(_: &Level, _: UiAction) -> Option<Level> {
        None
    }
}

#[test]
fn foreground_bindings_preserve_each_controls_background_accent_and_pixels() {
    fn run<const FIXED: bool>() {
        let initial = Level {
            amount: 41,
            ink: Rgb565::new(0, 63, 0),
        };
        let bounds = Rect::new(0, 0, 100, 54);
        let font = liuli::text::misc_fixed::MEDIUM_6X10;
        let mut storage = Box::new(Storage::new());
        let mut ui = Engine::<ColoredMeter<FIXED>>::new_in_place(
            &mut storage,
            initial,
            font,
            bounds,
            InstantMs(0),
        )
        .unwrap();
        let mut frame = Frame::new(bounds.w, bounds.h);
        let mut expected = Frame::new(bounds.w, bounds.h);
        ui.present(&mut frame, &mut [0; 800]).unwrap();
        for (i, (level, color)) in [(41, Rgb565::new(31, 8, 1)), (67, Rgb565::new(0, 30, 31))]
            .into_iter()
            .enumerate()
        {
            let next = Level {
                amount: level,
                ink: color,
            };
            let now = InstantMs((i + 1) as u64);
            let before = BUILDS.get();
            ui.try_message(next, now, false).unwrap();
            assert_eq!(
                BUILDS.get(),
                before,
                "stable foreground/value rebuilt the page"
            );
            let tree = ui.active_tree();
            let button = tree.node_by_key(LEVEL_BUTTON).unwrap();
            assert_eq!(
                tree.text_str(button.props.text()),
                format!("Set {level:02}")
            );
            for key in [COUNT, LOAD, LEVEL_BUTTON] {
                let props = &ui.active_tree().node_by_key(key).unwrap().props;
                assert_eq!(
                    (props.fg, props.bg(), props.accent),
                    (color, Some(METER_FG_BG), METER_ACCENT)
                );
            }
            let mut reference = Box::new(Storage::new());
            let mut full = Engine::<ColoredMeter<FIXED>>::new_in_place(
                &mut reference,
                next,
                font,
                bounds,
                now,
            )
            .unwrap();
            compare_frames(&mut ui, &mut full, &mut frame, &mut expected, bounds);
        }
    }
    run::<false>();
    run::<true>();
}

#[test]
fn labels_show_an_icon_alone_or_beside_text_and_recolor_both_locally() {
    use liuli::core::paint::PaintCmd;

    const ICON_ONLY: Key = Key(3);
    const CAPTION: Key = Key(4);
    struct Screen<const RTL: bool>;
    impl<const RTL: bool> App for Screen<RTL> {
        type Model = Level;
        type Msg = Rgb565;
        type ViewState = ();
        const OUTPUT_VIEW: Option<OutputView<Level, ()>> = Some(OutputView::tracked(
            layout_inputs!([], ()),
            LevelFields::read,
            |_, values, out| {
                BUILDS.set(BUILDS.get() + 1);
                let dir = if RTL { LayoutDir::Rtl } else { LayoutDir::Ltr };
                out.root(Key(1), Props::new().dir(dir), |ui| {
                    ui.column(Key(2), Props::new().align_cross(Align::Start), |ui| {
                        let label = Props::<Label>::new()
                            .fg(liuli_widgets::bind!(values, LevelFields::Ink));
                        ui.label(
                            ICON_ONLY,
                            label
                                .size(Length::Px(14), Length::Px(14))
                                .icon(IconKind::Warning),
                        )?;
                        ui.label(
                            CAPTION,
                            label
                                .size(Length::Content, Length::Content)
                                .icon(IconKind::Info)
                                .text("OK"),
                        )
                    })
                })
            },
        ));
        fn update(model: &mut Level, color: Rgb565, _: InstantMs) -> Change {
            LevelFields::Ink.set(model, color)
        }
        fn on_action(_: &Level, _: UiAction) -> Option<Rgb565> {
            None
        }
    }

    fn run<const RTL: bool>() {
        let mut model = Level {
            amount: 0,
            ink: Rgb565::new(0, 63, 0),
        };
        let font = liuli::text::misc_fixed::MEDIUM_6X10;
        let bounds = Rect::new(0, 0, 64, 40);
        let mut storage = Box::new(Storage::new());
        let mut ui =
            Engine::<Screen<RTL>>::new_in_place(&mut storage, model, font, bounds, InstantMs(0))
                .unwrap();
        let mut frame = Frame::new(bounds.w, bounds.h);
        ui.present(&mut frame, &mut [0; 512]).unwrap();

        let builds = BUILDS.get();
        model.ink = Rgb565::new(31, 0, 0);
        ui.try_message(model.ink, InstantMs(10), false).unwrap();
        assert_eq!(
            BUILDS.get(),
            builds,
            "a foreground change remounted the labels"
        );
        let mut reference = Box::new(Storage::new());
        let mut full =
            Engine::<Screen<RTL>>::new_in_place(&mut reference, model, font, bounds, InstantMs(10))
                .unwrap();
        compare_frames(
            &mut ui,
            &mut full,
            &mut frame,
            &mut Frame::new(bounds.w, bounds.h),
            bounds,
        );

        let commands = ui.active_commands().as_slice();
        let tree = ui.active_tree();
        let icon = |kind| {
            commands
                .iter()
                .find_map(|cmd| match *cmd {
                    PaintCmd::Icon {
                        rect,
                        clip,
                        kind: actual,
                        color,
                    } if actual == kind && color == model.ink => Some(rect.intersect(clip)),
                    _ => None,
                })
                .expect("missing recolored icon")
        };
        let just_icon = icon(IconKind::Warning);
        let square = tree.node_by_key(ICON_ONLY).unwrap();
        assert_eq!((square.layout_rect.w, square.layout_rect.h), (14, 14));
        assert!(!square.props.clickable() && !square.props.focusable());
        assert_eq!(square.layout_rect.intersect(just_icon), just_icon);
        let glyph = icon(IconKind::Info);
        let slot = tree.find_slot_by_key(CAPTION).unwrap();
        let caption = tree.nodes[usize::from(slot)].layout_rect;
        let (text, origin) = commands
            .iter()
            .find_map(|cmd| match *cmd {
                PaintCmd::Text {
                    pos,
                    text,
                    clip,
                    color,
                    ..
                } if usize::from(text.0) == usize::from(slot) && color == model.ink => {
                    Some((clip, pos))
                }
                _ => None,
            })
            .expect("missing recolored caption");
        assert_eq!(
            liuli::core::layout::compute_text_origin(tree, CAPTION),
            Some(origin)
        );
        assert!(
            caption.w >= glyph.w + 12,
            "content width must include the icon and two 6px glyphs"
        );
        assert!(if RTL {
            text.right64() <= i64::from(glyph.x)
        } else {
            glyph.right64() <= i64::from(text.x)
        });
        let ink = liuli::core::geometry::rgb565_to_u16(model.ink);
        for rect in [just_icon, glyph, text] {
            assert!(
                (rect.y..rect.bottom64() as i32).any(|y| {
                    (rect.x..rect.right64() as i32)
                        .any(|x| frame.pixels[y as usize * frame.width + x as usize] == ink)
                }),
                "empty painted region {rect:?}"
            );
        }
    }
    run::<false>();
    run::<true>();
}
