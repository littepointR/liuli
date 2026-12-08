use liuli::prelude::*;
use std::cell::Cell;

thread_local! {static BUILDS: Cell<usize> = const { Cell::new(0) };}
const LABEL: Key = Key(10);
const MIRROR: Key = Key(11);
const FIRST: Key = Key(12);
const SECOND: Key = Key(13);
struct Device;
#[derive(Clone, Copy, Debug)]
struct Model {
    reading: &'static str,
    value: i16,
    narrow: bool,
    overflow: bool,
    messages: usize,
}

impl App for Device {
    type Model = Model;
    type ViewState = bool;
    type Msg = Model;
    fn update(m: &mut Model, next: Model, _: InstantMs) -> Change {
        *m = Model {
            messages: m.messages + 1,
            ..next
        };
        Change::View
    }
    fn view(m: &Model) -> impl Scene<bool> {
        property_scene(m.narrow, form, |p| {
            p.text(LABEL, format_args!("{}", m.reading))?;
            p.slider(FIRST, m.value)?;
            p.slider(SECOND, 100 - m.value)?;
            if m.overflow {
                p.text(
                    MIRROR,
                    format_args!("{:width$}", "", width = MAX_TEXT_BYTES + 1),
                )
            } else {
                p.text(MIRROR, format_args!("{}", m.reading))
            }
        })
    }
    fn on_action(m: &Model, event: UiAction) -> Option<Model> {
        match (event.key, event.kind) {
            (FIRST, ActionKind::SetValue(value)) => Some(Model { value, ..*m }),
            _ => None,
        }
    }
}
fn form(narrow: &bool, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
    BUILDS.set(BUILDS.get() + 1);
    out.root(Key(1), Props::new(), |ui| {
        ui.column(
            Key(2),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            |ui| {
                for key in [LABEL, MIRROR] {
                    let label = Props::new()
                        .size(Length::Px(if *narrow { 12 } else { 70 }), Length::Content)
                        .max_lines(if *narrow { 3 } else { 1 });
                    ui.label(key, label)?;
                }
                // Static sliders precede both bindings in paint order.
                // They must not consume either bound slider's command span.
                for i in 0..5 {
                    let slider = Props::new()
                        .size(Length::Px(24), Length::Px(5))
                        .range(0, 100, 1)
                        .value(50);
                    ui.slider(Key(20 + i), slider)?;
                }
                for key in [FIRST, SECOND] {
                    let slider = Props::new()
                        .size(Length::Px(80), Length::Px(18))
                        .range(0, 100, 1)
                        .focusable(true);
                    ui.slider(key, slider)?;
                }
                Ok(())
            },
        )
    })
}
#[test]
fn ordinary_events_patch_multiple_controls_and_retry_only_the_view() {
    let model = Model {
        reading: "22",
        value: 40,
        messages: 0,
        narrow: false,
        overflow: false,
    };
    let mut store = Storage::new();
    let mut ui = Engine::<Device>::new_in_place(
        &mut store,
        model,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 160, 120),
        InstantMs(0),
    )
    .unwrap();
    let initial = BUILDS.get();
    let next = Model {
        reading: "33",
        value: 60,
        ..model
    };
    ui.try_message(next, InstantMs(1), false).unwrap();
    assert_eq!(initial, BUILDS.get(), "stable values rebuilt the layout");
    let text = |ui: &Engine<'_, '_, Device>, key| {
        let tree = ui.active_tree();
        tree.text_str(tree.node_by_key(key).unwrap().props.text())
            .to_owned()
    };
    assert_eq!(text(&ui, MIRROR), "33");
    assert_eq!(
        ui.active_tree().node_by_key(SECOND).unwrap().props.value,
        40
    );
    let mut reference_storage = Storage::new();
    let reference = Engine::<Device>::new_in_place(
        &mut reference_storage,
        next,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 160, 120),
        InstantMs(1),
    )
    .unwrap();
    assert_eq!(
        ui.active_commands().as_slice(),
        reference.active_commands().as_slice()
    );
    let values = (ui.active_commands().count, ui.scene_version());
    let invalid = Model {
        reading: "44",
        value: 55,
        overflow: true,
        ..next
    };
    assert!(matches!(
        ui.try_message(invalid, InstantMs(2), false),
        Err(TransactionError::Build(BuildError::TextBytes))
    ));
    assert!(ui.view_pending());
    assert_eq!(ui.build_failure().unwrap().1, Some(MIRROR));
    assert_eq!(
        ui.active_commands().as_slice(),
        reference.active_commands().as_slice()
    );
    assert_eq!(text(&ui, LABEL), "33");
    assert_eq!(ui.active_tree().node_by_key(FIRST).unwrap().props.value, 60);
    assert_eq!(values, (ui.active_commands().count, ui.scene_version()));
    assert!(ui.commit_view(InstantMs(2)).is_err());
    assert_eq!(ui.model().messages, 2);
    ui.try_message(
        Model {
            overflow: false,
            value: 0,
            ..invalid
        },
        InstantMs(3),
        false,
    )
    .unwrap();
    assert_eq!(ui.model().messages, 3);
    let last = BUILDS.get();
    ui.try_message(next, InstantMs(4), false).unwrap();
    assert!(
        BUILDS.get() > last,
        "indicator reappeared without full paint"
    );
    let last = BUILDS.get();
    ui.try_message(
        Model {
            reading: "33\n33",
            narrow: true,
            ..next
        },
        InstantMs(5),
        false,
    )
    .unwrap();
    assert!(BUILDS.get() > last);
    assert_eq!(text(&ui, MIRROR), "33\n33");
}

#[test]
fn changing_utf8_length_with_identical_glyphs_keeps_the_mounted_layout() {
    // Both characters use the same fallback glyph in this font.
    let mut model = Model { reading: "\u{378}", value: 50, narrow: false, overflow: false, messages: 0 };
    let mut storage = Storage::new();
    let mut ui = Engine::<Device>::new_in_place(&mut storage, model,
        liuli::text::misc_fixed::MEDIUM_6X10, Rect::new(0, 0, 160, 120), InstantMs(0)).unwrap();
    let builds = BUILDS.get();
    for (i, reading) in ["\u{10ffff}", "\u{378}"].into_iter().enumerate() {
        model.reading = reading;
        ui.try_message(model, InstantMs(i as u64 + 1), false).unwrap();
        assert_eq!(BUILDS.get(), builds);
        let tree = ui.active_tree();
        for key in [LABEL, MIRROR] {
            assert_eq!(tree.text_str(tree.node_by_key(key).unwrap().props.text()), reading);
        }
    }
}

#[test]
fn captured_pointer_move_updates_bound_slider_without_rebuilding_layout() {
    let mut storage = Storage::new();
    let mut ui = Engine::<Device>::new_in_place_with_profile(
        &mut storage,
        Model {
            reading: "22",
            value: 40,
            messages: 0,
            narrow: false,
            overflow: false,
        },
        FontSet::single(liuli::text::misc_fixed::MEDIUM_6X10),
        Rect::new(0, 0, 160, 120),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();
    let rect = ui.active_tree().node_by_key(FIRST).unwrap().layout_rect;
    let pos = |x| Point::new(rect.x + x, rect.y + (rect.h / 2) as i32);
    ui.try_dispatch(
        RawInput::PointerDown {
            id: PointerId(1),
            pos: pos(30),
        },
        InstantMs(1),
        false,
    )
    .unwrap();
    let builds = BUILDS.get();
    let value = ui.model().value;
    ui.try_dispatch(
        RawInput::PointerMove {
            id: PointerId(1),
            pos: pos(48),
        },
        InstantMs(2),
        false,
    )
    .unwrap();
    assert_ne!(ui.model().value, value);
    assert_eq!(BUILDS.get(), builds);
    assert_eq!(
        ui.active_tree().node_by_key(SECOND).unwrap().props.value,
        100 - ui.model().value
    );
}

mod routed {
    use super::*;

    #[derive(Clone, Copy, Default)]
    struct State {
        brightness: i16,
        temperature: i16,
        unit: i16,
        extended: bool,
        events: u32,
    }
    output_sources! { struct Input for State { Brightness: i16 => brightness, Temperature: i16 => temperature, Unit: i16 => unit } }
    const SLIDE: Output = Output::slider(Input::Brightness.source());
    const PERCENT: Output = text_output!([v = Input::Brightness.source()], "{v:>3}%");
    const TEMP: Output = text_output!(
        [t = Input::Temperature.source(), u = Input::Unit.source()],
        "{:width$}{}",
        measured(t),
        if u == 0 { "C" } else { "K" },
        width = if t < 0 { MAX_TEXT_BYTES + 1 } else { 0 }
    );
    thread_local! { static READS: Cell<[u32;3]> = const {Cell::new([0;3])};
    static FORMATS: Cell<u32> = const {Cell::new(0)}; }
    fn measured(t: i16) -> i16 {
        FORMATS.set(FORMATS.get() + 1);
        t
    }
    fn read(m: &State, s: Source) -> Option<SourceValue<'_>> {
        let mut counts = READS.get();
        counts[s.index()] += 1;
        READS.set(counts);
        Input::read(m, s)
    }
    struct Form;
    #[derive(Debug)]
    enum Event {
        Values(i16, i16),
        Both(i16, i16),
        Fault,
        Toggle,
    }
    impl App for Form {
        type Model = State;
        type ViewState = bool;
        type Msg = Event;
        const OUTPUT_VIEW: Option<OutputView<State, bool>> =
            Some(OutputView::new(|m| m.extended, read, form));
        fn update(m: &mut State, event: Event, _: InstantMs) -> Change {
            m.events += 1;
            match event {
                Event::Values(a, b) => Input::Brightness
                    .set(m, a)
                    .merge(Input::Brightness.set(m, b)),
                Event::Both(t, u) => Input::Temperature.set(m, t).merge(Input::Unit.set(m, u)),
                Event::Fault => Input::Brightness
                    .set(m, 65)
                    .merge(Input::Temperature.set(m, -1)),
                Event::Toggle => {
                    m.extended = !m.extended;
                    Change::View
                }
            }
        }
        fn on_action(_: &State, event: UiAction) -> Option<Event> {
            match (event.key, event.kind) {
                (FIRST, ActionKind::SetValue(v)) => Some(Event::Values(v, v)),
                _ => None,
            }
        }
    }
    fn form(
        show: &bool,
        values: OutputValues<'_>,
        out: &mut ViewBuilder<'_>,
    ) -> Result<(), BuildError> {
        BUILDS.set(BUILDS.get() + 1);
        out.root(Key(1), Props::new(), |ui| {
            ui.column(
                Key(2),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |ui| {
                    let mut label = NodeProps::new().size(Length::Px(60), Length::Px(15));
                    label.max_lines = 1;
                    ui.output(LABEL, label, values, &PERCENT)?;
                    let mut slider = NodeProps::new().size(Length::Px(80), Length::Px(18));
                    slider.max = 100;
                    slider.step = 1;
                    ui.output(FIRST, slider, values, &SLIDE)?;
                    if ui.optional(*show) {
                        ui.output(MIRROR, label, values, &TEMP)?;
                    }
                    Ok(())
                },
            )
        })
    }
    #[test]
    fn mounts_only_visible_dependencies_and_evaluates_each_changed_output_once() {
        let mut storage = Storage::new();
        let mut ui = Engine::<Form>::new_in_place(
            &mut storage,
            State {
                brightness: 50,
                ..State::default()
            },
            liuli::text::misc_fixed::MEDIUM_6X10,
            Rect::new(0, 0, 160, 120),
            InstantMs(0),
        )
        .unwrap();
        let initial = BUILDS.get();
        READS.set([0; 3]);
        FORMATS.set(0);
        let mut now = 0;
        macro_rules! send {
            ($event:expr) => {{
                now += 1;
                ui.try_message($event, InstantMs(now), false).unwrap();
            }};
        }
        send!(Event::Both(23, 1));
        assert_eq!(READS.get(), [0; 3]);
        send!(Event::Values(25, 50));
        send!(Event::Values(100, 100));
        send!(Event::Values(75, 75));
        assert_eq!(BUILDS.get(), initial);
        assert_eq!(READS.get(), [3, 0, 0]);
        assert_eq!(FORMATS.get(), 0);
        send!(Event::Toggle);
        FORMATS.set(0);
        READS.set([0; 3]);
        let mounted = BUILDS.get();
        send!(Event::Both(24, 0));
        assert_eq!(FORMATS.get(), 1);
        assert_eq!(READS.get(), [0, 1, 1]);
        assert_eq!(BUILDS.get(), mounted);
        ui.try_model_mut().unwrap().temperature = 25;
        ui.commit_view(InstantMs(now)).unwrap();
        assert_eq!(FORMATS.get(), 2);
        let tree = ui.active_tree();
        assert_eq!(
            tree.text_str(tree.node_by_key(MIRROR).unwrap().props.text()),
            "25C"
        );
        send!(Event::Both(1234, 1));
        assert!(BUILDS.get() > mounted);
        let tree = ui.active_tree();
        assert_eq!(
            tree.text_str(tree.node_by_key(MIRROR).unwrap().props.text()),
            "1234K"
        );
        assert_eq!(ui.model().events, 7);
        let mut other = Storage::new();
        let reference = Engine::<Form>::new_in_place(
            &mut other,
            *ui.model(),
            liuli::text::misc_fixed::MEDIUM_6X10,
            Rect::new(0, 0, 160, 120),
            InstantMs(now),
        )
        .unwrap();
        assert_eq!(
            ui.active_commands().as_slice(),
            reference.active_commands().as_slice()
        );
    }
    #[test]
    fn routed_drag_and_failed_batch_preserve_published_values_until_retry() {
        let mut storage = Storage::new();
        let mut ui = Engine::<Form>::new_in_place_with_profile(
            &mut storage,
            State {
                brightness: 40,
                temperature: 23,
                extended: true,
                ..State::default()
            },
            FontSet::single(liuli::text::misc_fixed::MEDIUM_6X10),
            Rect::new(0, 0, 160, 120),
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let rect = ui.active_tree().node_by_key(FIRST).unwrap().layout_rect;
        let pos = |x| Point::new(rect.x + x, rect.y + (rect.h / 2) as i32);
        ui.try_dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: pos(30),
            },
            InstantMs(1),
            false,
        )
        .unwrap();
        let builds = BUILDS.get();
        let before = ui.model().brightness;
        FORMATS.set(0);
        READS.set([0; 3]);
        ui.try_dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: pos(42),
            },
            InstantMs(2),
            false,
        )
        .unwrap();
        assert_ne!(ui.model().brightness, before);
        assert_eq!(BUILDS.get(), builds);
        assert_eq!(FORMATS.get(), 0);
        assert_eq!(READS.get(), [1, 0, 0]);
        let published = ui.active_commands().as_slice().to_vec();
        let value = ui.model().brightness;
        let events = ui.model().events;
        assert!(matches!(
            ui.try_message(Event::Fault, InstantMs(3), false),
            Err(TransactionError::Build(BuildError::TextBytes))
        ));
        assert!(ui.commit_view(InstantMs(4)).is_err());
        assert_eq!(ui.model().events, events + 1);
        assert_eq!(
            ui.active_tree().node_by_key(FIRST).unwrap().props.value,
            value
        );
        assert_eq!(ui.active_commands().as_slice(), published.as_slice());
        ui.try_model_mut().unwrap().temperature = 24;
        ui.commit_view(InstantMs(5)).unwrap();
        assert_eq!(ui.model().events, events + 1);
        assert_eq!(ui.active_tree().node_by_key(FIRST).unwrap().props.value, 65);
    }
}

struct SingleSlider;
impl App for SingleSlider {
    type Model = (i16, usize);
    type ViewState = ();
    type Msg = i16;
    fn view(m: &Self::Model) -> impl Scene {
        property_scene(
            (),
            |_, out| {
                out.root(Key(1), Props::new(), |ui| {
                    let props = Props::new()
                        .size(Length::Px(70), Length::Px(16))
                        .range(0, 100, 1)
                        .focusable(true);
                    ui.slider(FIRST, props)
                })
            },
            |p| p.slider(FIRST, m.0),
        )
    }
    fn update(m: &mut Self::Model, value: i16, _: InstantMs) -> Change {
        *m = (value, m.1 + 1);
        Change::View
    }
    fn on_action(_: &Self::Model, a: UiAction) -> Option<i16> {
        match a.kind {
            ActionKind::SetValue(v) => Some(v),
            _ => None,
        }
    }
}

#[test]
fn out_of_range_slider_mount_and_update_have_identical_encoder_behavior() {
    for (supplied, limit, outward) in [(120, 100, 1), (-20, 0, -1)] {
        let font = liuli::text::misc_fixed::MEDIUM_6X10;
        let screen = Rect::new(0, 0, 80, 24);
        let profile = InputProfile {
            wrap_ranged_at_bounds: false,
            direct_adjust_single_editable: false,
            ..InputProfile::ENCODER
        };
        let mut updated_storage = Box::new(Storage::new());
        let mut mounted_storage = Box::new(Storage::new());
        let mut updated = Engine::<SingleSlider, _>::new_in_place_with_profile(
            &mut updated_storage,
            (50, 0),
            font,
            screen,
            InstantMs(0),
            profile,
        )
        .unwrap();
        updated.try_message(supplied, InstantMs(1), false).unwrap();
        let mut mounted = Engine::<SingleSlider, _>::new_in_place_with_profile(
            &mut mounted_storage,
            (supplied, 1),
            font,
            screen,
            InstantMs(1),
            profile,
        )
        .unwrap();
        assert_eq!(
            updated.active_commands().as_slice(),
            mounted.active_commands().as_slice()
        );
        for ui in [&mut updated, &mut mounted] {
            assert_eq!(
                ui.active_tree().node_by_key(FIRST).unwrap().props.value,
                limit
            );
            ui.try_dispatch(RawInput::Activate, InstantMs(2), false)
                .unwrap();
            ui.try_dispatch(RawInput::Adjust(outward), InstantMs(3), false)
                .unwrap();
            assert_eq!(
                ui.model().1,
                1,
                "turning past the end delivered an extra value"
            );
            ui.try_dispatch(RawInput::Adjust(-outward), InstantMs(4), false)
                .unwrap();
            assert_eq!(*ui.model(), (limit - outward, 2));
        }
    }
}
