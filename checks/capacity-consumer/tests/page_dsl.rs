use liuli::prelude::*;
use liuli_widgets::{Gauge, Theme};

#[derive(Default)]
struct Model {
    open: bool,
    rows: Vec<u32>,
    level: i16,
    selected: u32,
}
output_sources! {
    struct Fields for Model { Open: bool => open, Rows: [Vec<u32>] => rows, Level: i16 => level }
}
#[derive(Debug, PartialEq)]
enum Msg {
    Open,
    Select(u32),
    Replace(Vec<u32>),
    Level(i16),
}

const SAMPLES: [u32; 3] = [11, 22, 33];
const ROOT: Key = Key(1);
const TOGGLE: Key = Key(2);
const METER: Key = Key(3);
const fn row_key(id: u32) -> Key {
    Key(2000 + id * 8)
}

fn badge_action(_: &Model, e: UiAction) -> Option<Msg> {
    (e.key == Key(501) && e.kind == ActionKind::Activate).then_some(Msg::Open)
}

#[test]
fn only_mounted_branches_invalidate_structure() {
    page! { page CONDITIONAL(ROOT) {
        inputs: Fields;
        Column(Key(10)) {
            Label(Key(11)) { text: "Always"; }
            if open {
                match level {
                    41 => { Label(Key(12)) { text: "Forty-one"; } }
                    _ => { Label(Key(13)) { text: "Other"; } }
                }
                for id in rows.iter().copied() bounded(3, |i| SAMPLES[i]) {
                    Label(row_key(id)) { text: "Row"; }
                }
            }
        }
    } }
    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        CONDITIONAL!();
        fn update(model: &mut Model, message: Msg, _: InstantMs) -> Change {
            match message {
                Msg::Open => Fields::Open.set(model, !model.open),
                Msg::Level(n) => Fields::Level.set(model, n),
                Msg::Replace(rows) => { model.rows = rows; Change::Sources(Fields::Rows.source().mask()) }
                Msg::Select(_) => Change::Unchanged,
            }
        }
    }
    let storage = &mut *Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(storage, Model::default(),
        liuli::text::misc_fixed::MEDIUM_6X10, Rect::new(0, 0, 128, 64), InstantMs(0)).unwrap();
    let initial = core::ptr::from_ref(engine.active_tree());
    engine.send(Msg::Level(41), InstantMs(1)).unwrap();
    assert_eq!(core::ptr::from_ref(engine.active_tree()), initial);
    engine.send(Msg::Replace(vec![22]), InstantMs(2)).unwrap();
    assert_eq!(core::ptr::from_ref(engine.active_tree()), initial);
    engine.send(Msg::Open, InstantMs(3)).unwrap();
    assert!(engine.active_tree().node_by_key(Key(12)).is_some());
    assert!(engine.active_tree().node_by_key(row_key(22)).is_some());
    engine.send(Msg::Level(42), InstantMs(4)).unwrap();
    assert!(engine.active_tree().node_by_key(Key(13)).is_some());
    engine.send(Msg::Replace(vec![33]), InstantMs(5)).unwrap();
    assert!(engine.active_tree().node_by_key(row_key(22)).is_none());
    assert!(engine.active_tree().node_by_key(row_key(33)).is_some());
    engine.send(Msg::Open, InstantMs(6)).unwrap();
    let closed = core::ptr::from_ref(engine.active_tree());
    engine.send(Msg::Level(41), InstantMs(7)).unwrap();
    assert_eq!(core::ptr::from_ref(engine.active_tree()), closed);
}

#[test]
#[cfg(feature = "part-fills")]
fn checked_transition_inherits_enter_and_reverses_from_the_visible_radius() {
    use liuli::core::paint::PaintCmd;
    const TIMED: Theme = Theme {
        motion: liuli_widgets::Motion {
            state_ms: 200,
            toggle_easing: Easing::Linear,
            state_curve: None,
            ..Theme::DARK.motion
        },
        ..Theme::DARK
    };
    const REDUCED: Theme = Theme {
        motion: TIMED.motion.with_reduced(true),
        ..TIMED
    };
    fixed_page! { page FAVORITES(ROOT) {
        inputs: Fields;
        theme: if level == 0 { TIMED } else { REDUCED };
        Button(TOGGLE) {
            size: (Px(80), Px(48));
            checked: open;
            background.radius: 4;
            state checked {
                background.radius: 20;
                transition: { exit: 40ms Linear; };
            }
            state pressed { background.radius: 8; transition: 80ms Linear; }
            activated => Msg::Open;
        }
    }}
    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        FAVORITES!();
        fn update(model: &mut Model, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Open => Fields::Open.set(model, !model.open),
                Msg::Level(v) => Fields::Level.set(model, v),
                _ => Change::Unchanged,
            }
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut ui = Engine::<Screen>::new_in_place(
        &mut storage,
        Model::default(),
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 60),
        InstantMs(0),
    )
    .unwrap();
    let radius = |cmds: &[PaintCmd]| {
        cmds.iter()
            .find_map(|cmd| match cmd {
                PaintCmd::SmoothRoundedRect { rect, radii, .. } if rect.w == 80 => Some(radii[0]),
                PaintCmd::FillRoundedRect { rect, radius, .. } if rect.w == 80 => Some(*radius),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(radius(ui.active_commands().as_slice()), 4);
    ui.send(Msg::Open, InstantMs(10)).unwrap();
    assert!(ui.model().open);
    ui.tick(InstantMs(110)).unwrap();
    assert_eq!(radius(ui.active_commands().as_slice()), 12);
    ui.send(Msg::Open, InstantMs(110)).unwrap();
    assert!(!ui.model().open);
    ui.tick(InstantMs(130)).unwrap();
    assert_eq!(radius(ui.active_commands().as_slice()), 8);
    ui.tick(InstantMs(150)).unwrap();
    assert_eq!(radius(ui.active_commands().as_slice()), 4);
    let button = ui.active_tree().node_by_key(TOGGLE).unwrap();
    if !button.props.state_motion_mask().is_empty() {
        let pos = Point::new(button.layout_rect.x + 10, button.layout_rect.y + 10);
        let id = PointerId(1);
        ui.send(Msg::Open, InstantMs(160)).unwrap();
        ui.tick(InstantMs(360)).unwrap();
        assert_eq!(radius(ui.active_commands().as_slice()), 20);
        ui.handle_input(RawInput::PointerDown { id, pos }, InstantMs(370))
            .unwrap();
        ui.tick(InstantMs(410)).unwrap();
        assert_eq!(radius(ui.active_commands().as_slice()), 14);
        ui.handle_input(RawInput::PointerCancel { id }, InstantMs(410))
            .unwrap();
        ui.tick(InstantMs(490)).unwrap();
        assert_eq!(radius(ui.active_commands().as_slice()), 20);
        assert!(ui.model().open);
        ui.send(Msg::Open, InstantMs(500)).unwrap();
    }
    ui.send(Msg::Level(1), InstantMs(550)).unwrap();
    ui.send(Msg::Open, InstantMs(560)).unwrap();
    assert_eq!(radius(ui.active_commands().as_slice()), 20);
    ui.send(Msg::Open, InstantMs(570)).unwrap();
    assert_eq!(radius(ui.active_commands().as_slice()), 4);
}

#[test]
fn shared_theme_defaults_do_not_consume_override_slots() {
    use liuli_widgets::{ComponentParts, WidgetClass};

    const BASE: ComponentParts = ComponentParts::from_defaults(&[Slider::parts()
        .track(PartStyle::new().thickness(5))
        .declaration()]);
    const LOCAL: Theme = Theme {
        parts: BASE
            .merge(Slider::parts().knob(PartStyle::new().diameter(10)))
            .merge(Slider::parts().track(PartStyle::new().radius(2))),
        ..Theme::DARK
    };
    page! { page TRACKS(ROOT) {
        inputs: Fields; theme: LOCAL;
        Slider(Key(4)) { range: 0..=100; value: level; changed(v) => Msg::Level(v); }
    }}
    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        TRACKS!();
        fn update(_: &mut Model, _: Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
    }

    assert_eq!(BASE.resolve(WidgetClass::SLIDER).track_thickness(), Some(5));
    assert_eq!(BASE.resolve(WidgetClass::SLIDER).knob_size(), None);
    let plan = liuli::scene::capacity_full::<Screen>(&Model::default());
    if liuli::core::capacity::MAX_THEME_OVERRIDES == 0 {
        assert_eq!(plan.unwrap_err(), BuildError::PartStyles);
    } else {
        assert_eq!(plan.unwrap().aux.theme_overrides, Some(1));
        let parts = LOCAL.parts.resolve(WidgetClass::SLIDER);
        assert_eq!(parts.track_thickness(), Some(5));
        assert_eq!(parts.track_radius(), Some(2));
        assert_eq!(parts.knob_size(), Some((10, 10)));
    }

    if liuli::core::capacity::MAX_THEME_OVERRIDES >= 2 {
        // A product can prepare model values from a theme before calling its scene planner.
        let prepared = LOCAL
            .parts
            .merge(Button::parts().icon(PartStyle::new().size(18, 18)));
        let model = Model {
            level: i16::from(prepared.resolve(WidgetClass::BUTTON).icon_size().unwrap()),
            ..Model::default()
        };
        let demand = liuli::scene::capacity_full::<Screen>(&model).unwrap().aux;
        assert_eq!(demand.theme_overrides, Some(2));
    }
}

#[test]
#[cfg(feature = "part-fills")]
fn slider_parts_follow_the_track_and_button_fills_follow_the_body() {
    use liuli::core::paint::PaintCmd;
    use liuli_widgets::SliderTrack;
    const SCALE: PartFill = PartFill::SPECTRUM;
    const PLATE: PartFill =
        PartFill::vertical(&[(0, Rgb565::new(3, 3, 3)), (255, Rgb565::new(1, 1, 1))]);
    const COMMON: ScaleParts = ScaleParts::new()
        .background(PartStyle::new().fill(&PLATE))
        .track(PartStyle::new().fill(&SCALE).border(DARK, 1))
        .indicator(PartStyle::new().fill(&PartFill::Transparent));
    const WHITE: Rgb565 = Rgb565::new(31, 63, 31);
    const DARK: Rgb565 = Rgb565::new(2, 3, 4);
    const STYLE: Parts<Slider> = Slider::parts().with(COMMON).knob(
        PartStyle::new()
            .solid(WHITE)
            .border(DARK, 2)
            .on(VisualState::PRESSED, PartStyle::new().fill(&SCALE)),
    );
    const THEME: Theme = Theme {
        parts: liuli_widgets::ComponentParts::from_defaults(&[
            STYLE.declaration(),
            Gauge::parts().with(COMMON).declaration(),
        ])
        .merge(Slider::parts().knob(PartStyle::new().diameter(12)))
        .merge(
            Button::parts().background(
                PartStyle::new()
                    .fill(&PLATE)
                    .on(VisualState::PRESSED, PartStyle::new().fill(&SCALE)),
            ),
        ),
        ..Theme::DARK
    };
    const RING: SliderTrack = SliderTrack::arc(-90, -360);
    page! { page FILLS(ROOT) {
        inputs: Fields;
        theme: THEME;
        Column {
            Slider(Key(60)) {
                track: if open { &RING } else { &SliderTrack::LINEAR };
                state pressed { knob.border: (WHITE, 1); }
                size: (Px(64), Px(64)); value: level;
                changed(v) => Msg::Level(v);
            }
            ProgressBar(Key(61)) {
                size: (Px(64), Px(12)); value: level;
                indicator.fill: &SCALE;
            }
            Button(Key(62)) {
                size: (Px(60), Px(20)); text: "OK";
                activated => Msg::Open;
            }
        }
    }}
    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        FILLS!();
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Level(v) => Fields::Level.set(m, v),
                _ => Change::Unchanged,
            }
        }
    }
    let model = Model {
        level: 50,
        ..Model::default()
    };
    // The page and theme change different paint properties of the same pressed handle.
    let demand = liuli::scene::capacity_full::<Screen>(&model).unwrap().aux;
    assert_eq!(demand.part_states, 1);
    assert_eq!(demand.theme_overrides, Some(2));
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        model,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 96, 112),
        InstantMs(0),
    )
    .unwrap();
    let dims = |cmd: &PaintCmd| match cmd {
        PaintCmd::RampRect {
            rect,
            span,
            gradient,
            ..
        } if gradient.direction == GradientDirection::AlongTrack => Some((rect.w, *span)),
        _ => None,
    };
    let commands = engine.active_commands().as_slice();
    let widths: Vec<_> = commands.iter().filter_map(dims).collect();
    assert_eq!(widths.len(), 2);
    assert_eq!(widths[0].0, widths[0].1); // Full spectrum on the slider.
    assert_eq!(widths[1].0, widths[1].1.div_ceil(2)); // Half of the same scale.
    for key in [Key(60), Key(62)] {
        let bounds = engine.active_tree().node_by_key(key).unwrap().layout_rect;
        assert!(commands.iter().any(|cmd| match cmd {
            PaintCmd::RampRect { rect, gradient, .. }
            | PaintCmd::RampCorners { rect, gradient, .. } =>
                *rect == bounds && gradient.direction == GradientDirection::Vertical,
            _ => false,
        }));
    }
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, PaintCmd::FillRoundedRect {
        rect, color: WHITE, border_color: Some(DARK), border_width: 2, ..
    } if (rect.w, rect.h) == (12, 12)))
    );
    engine.try_with_model(|m| m.open = true).unwrap();
    engine.commit_view(InstantMs(1)).unwrap();
    let commands = engine.active_commands().as_slice();
    assert_eq!(
        commands
            .iter()
            .filter(|cmd| matches!(cmd, PaintCmd::RampArc { sweep: -360, .. }))
            .count(),
        1
    );
    assert!(
        commands
            .iter()
            .filter(|cmd| matches!(cmd, PaintCmd::Arc { .. }))
            .count()
            == 1
            && commands.iter().any(|cmd| matches!(
                cmd,
                PaintCmd::Arc {
                    color: DARK,
                    edge_width: 1,
                    sweep_deg: -360,
                    ..
                }
            ))
    );
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, PaintCmd::FillRoundedRect {
        rect, color: WHITE, border_color: Some(DARK), border_width: 2, ..
    } if (rect.w, rect.h) == (12, 12)))
    );
    let dial = engine
        .active_tree()
        .node_by_key(Key(60))
        .unwrap()
        .layout_rect;
    let button = engine
        .active_tree()
        .node_by_key(Key(62))
        .unwrap()
        .layout_rect;
    for (i, (bounds, knob)) in [(dial, true), (button, false)].into_iter().enumerate() {
        let pos = Point::new(bounds.x + bounds.w as i32 / 2, bounds.y + 5);
        let id = PointerId(1);
        engine
            .try_dispatch(
                RawInput::PointerDown { id, pos },
                InstantMs(10 + i as u64 * 2),
                false,
            )
            .unwrap();
        let commands = engine.active_commands().as_slice();
        assert!(
            commands.iter().any(|cmd| match cmd {
                PaintCmd::RampRect { rect, gradient, .. }
                | PaintCmd::RampCorners { rect, gradient, .. } =>
                    gradient.direction == GradientDirection::AlongTrack
                        && if knob {
                            rect.w == 12 && rect.h == 12
                        } else {
                            *rect == bounds
                        },
                _ => false,
            }),
            "pressed fill for bounds {bounds:?}"
        );
        if knob {
            assert!(
                commands
                    .iter()
                    .any(|cmd| matches!(cmd, PaintCmd::StrokeRoundedRect {
                rect, color: WHITE, width: 1, ..
            } if (rect.w, rect.h) == (12, 12)))
            );
        }
        engine
            .try_dispatch(
                RawInput::PointerUp { id, pos },
                InstantMs(11 + i as u64 * 2),
                false,
            )
            .unwrap();
    }
    // A solid and gradient can each override the other.
    let solid = Slider::parts()
        .track(PartStyle::new().solid(Rgb565::new(0, 0, 0)))
        .resolved();
    assert_eq!(STYLE.resolved().merge(solid).fill(WidgetPart::Track), None);
    assert_eq!(
        solid.merge(STYLE.resolved()).fill(WidgetPart::Track),
        Some(&SCALE)
    );
}

#[test]
fn radial_tracks_share_native_slider_values_and_keep_the_full_turn_seam() {
    use liuli::core::paint::PaintCmd;
    use liuli_widgets::{GaugeDial, SliderTrack};

    const ARC: Key = Key(41);
    const LINE: Key = Key(42);
    const GAUGE: Key = Key(43);
    const TRACK: Rgb565 = Rgb565::new(4, 8, 12);
    const INDICATOR: Rgb565 = Rgb565::new(30, 56, 8);
    const DIAL_THEME: Theme = Theme {
        parts: Theme::DARK
            .parts
            .merge(Gauge::parts().track(PartStyle::new().solid(TRACK).thickness(7))),
        ..Theme::DARK
    };
    const RING: SliderTrack = SliderTrack::arc(-90, 360);
    struct Screen;
    page! { page DIALS(ROOT) {
        inputs: Fields;
        theme: DIAL_THEME;
        Column {
            Slider(ARC) {
                track: if open { &SliderTrack::LINEAR } else { &RING };
                text: "{level} RPM"; size: (Px(64), Px(64));
                range: 0..=100; step: 5; value: level; changed(v) => Msg::Level(v);
            }
            Slider(LINE) {
                size: (Px(64), Px(20)); range: 0..=100; step: 5; value: level;
                changed(v) => Msg::Level(v);
            }
            liuli_widgets::dsl::Gauge(GAUGE) {
                indicator.color: INDICATOR;
                dial: &const { GaugeDial::new(45, -360) };
                value: 50; diameter: 64; ticks: 8; label: TextRef::Static("RPM");
                transition: 120ms Linear;
            }
        }
    }}
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        DIALS!();
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Level(v) => Fields::Level.set(m, v),
                _ => Change::Unchanged,
            }
        }
    }
    let model = Model {
        level: 150,
        ..Model::default()
    };
    assert_eq!(
        liuli::scene::capacity_full::<Screen>(&model)
            .unwrap()
            .tree
            .nodes,
        5
    );
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        model,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 96, 160),
        InstantMs(0),
    )
    .unwrap();
    let arc = engine.active_tree().node_by_key(ARC).unwrap();
    assert_eq!((arc.kind, arc.props.value), (NodeKind::Slider, 100));
    assert_eq!(arc.props.pointer_capture(), PointerCaptureMode::Free);
    let rect = arc.layout_rect;
    let line = engine.active_tree().node_by_key(LINE).unwrap();
    assert_eq!(
        (line.props.pointer_capture(), line.props.value),
        (PointerCaptureMode::LinearX, 100)
    );
    let arcs = engine.active_commands().as_slice();
    assert!(arcs.iter().any(|c| matches!(
        c,
        PaintCmd::Arc {
            start_deg: 45,
            sweep_deg: -360,
            color: TRACK,
            width: 7,
            ..
        }
    )));
    assert!(arcs.iter().any(|c| matches!(
        c,
        PaintCmd::Arc {
            start_deg: 45,
            sweep_deg: -180,
            color: INDICATOR,
            width: 7,
            ..
        }
    )));

    let id = PointerId(1);
    let point = |x, y| Point::new(rect.x + 32 + x, rect.y + 32 + y);
    for (i, (input, expected)) in [
        (
            RawInput::PointerDown {
                id,
                pos: point(28, 0),
            },
            25,
        ),
        (
            RawInput::PointerMove {
                id,
                pos: point(0, 28),
            },
            50,
        ),
        (
            RawInput::PointerMove {
                id,
                pos: point(-28, 0),
            },
            75,
        ),
        (
            RawInput::PointerMove {
                id,
                pos: point(-3, -28),
            },
            100,
        ),
        (
            RawInput::PointerMove {
                id,
                pos: point(0, 0),
            },
            100,
        ),
        (
            RawInput::PointerMove {
                id,
                pos: point(3, -28),
            },
            100,
        ),
        (
            RawInput::PointerUp {
                id,
                pos: point(3, -28),
            },
            100,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        engine
            .try_dispatch(input, InstantMs(1 + i as u64), false)
            .unwrap();
        assert_eq!(engine.model().level, expected);
        for key in [LINE, ARC] {
            assert_eq!(
                engine.active_tree().node_by_key(key).unwrap().props.value,
                expected
            );
        }
        let tree = engine.active_tree();
        assert_eq!(
            tree.text_str(tree.node_by_key(ARC).unwrap().props.text()),
            format!("{expected} RPM")
        );
    }
    engine
        .try_dispatch(RawInput::Activate, InstantMs(10), false)
        .unwrap();
    engine
        .try_dispatch(RawInput::Adjust(-1), InstantMs(11), false)
        .unwrap();
    assert_eq!(engine.model().level, 95);

    engine.try_with_model(|m| m.open = true).unwrap();
    engine.commit_view(InstantMs(12)).unwrap();
    let slider = engine.active_tree().node_by_key(ARC).unwrap();
    assert_eq!(
        (
            slider.kind,
            slider.props.pointer_capture(),
            slider.props.value
        ),
        (NodeKind::Slider, PointerCaptureMode::LinearX, 95)
    );
    engine
        .try_dispatch(RawInput::Adjust(-1), InstantMs(13), false)
        .unwrap();
    assert_eq!(engine.model().level, 90);
}

#[test]
fn widget_slots_and_reusable_fragments_share_keys_values_and_actions() {
    use product_controls::Accessories;
    fn panel(model: &Model) -> impl Fragment<Msg> + '_ {
        page! { fragment(Key(300)) {
            inputs: Fields;
            theme: Theme::DARK;
            Accessories {
                trailing: {
                    if open {
                        let level = ui.text_fmt(format_args!("{}", model.level))?;
                        let selected = model.selected;
                        Button {
                            text: level; activated => Msg::Select(selected);
                            long_pressed => Msg::Level(model.level);
                        }
                    }
                };
                leading: slot! { ProgressBar(METER) { value: level; } };
            }
            liuli_widgets::dsl::VirtualList {
                keys: [Key(70), Key(71), Key(72)]; count: 1000;
                viewport: 48; offset: 0; row_height: core::num::NonZeroU16::new(16).unwrap();
                row: { |index| from |key: Key| key.0.checked_sub(row_key(0).0).map(|v| v / 8).filter(|i| *i < 1000);
                    Accessories(row_key(index)) {
                        leading: slot! { Button { height: Px(16); text: "Row {index}"; activated => Msg::Select(index); } };
                        trailing: {};
                    }
                };
            }
        }}
    }
    page! { page WITH_PANEL(ROOT) { include panel(model); } }
    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        WITH_PANEL!(model(Fields::read));
        fn update(_: &mut Model, _: Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let mut model = Model {
        open: true,
        selected: 91,
        level: 43,
        ..Model::default()
    };
    let click = |key| UiAction {
        key,
        kind: ActionKind::Activate,
    };
    let plan = liuli::scene::capacity_full::<Screen>(&model).unwrap();
    assert!(
        plan.tree.nodes < 20,
        "must size the virtual window, not 1000 rows"
    );
    let storage = &mut *Box::new(Storage::new());
    let engine = Engine::<Screen>::new_in_place(
        storage,
        model,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 180, 120),
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(METER).unwrap().props.value,
        43
    );
    let row_button = row_key(1).sub(1);
    assert!(engine.active_tree().node_by_key(row_button).is_some());
    assert!(engine.active_tree().node_by_key(row_key(999)).is_none());
    assert_eq!(
        Screen::on_action(engine.model(), click(row_button)),
        Some(Msg::Select(1))
    );
    let tree = engine.active_tree();
    let button = tree
        .nodes
        .iter()
        .find(|n| n.occupied && n.kind == NodeKind::Button && tree.text_str(n.props.text()) == "43")
        .unwrap()
        .key;
    assert_eq!(
        Screen::on_action(engine.model(), click(button)),
        Some(Msg::Select(91))
    );
    assert_eq!(
        Screen::on_action(
            engine.model(),
            UiAction {
                key: button,
                kind: ActionKind::LongPress
            }
        ),
        Some(Msg::Level(43))
    );
    model = Model::default();
    assert_eq!(panel(&model).dispatch(click(button)), None);
    let model = &model;
    let scene = page! { scene(ROOT) { include panel(model); }};
    assert_eq!(scene.dispatch(click(row_button)), Some(Msg::Select(1)));
}

#[test]
fn native_and_library_controls_route_raw_input_with_the_same_declaration() {
    use liuli_widgets::dsl::Checkbox;
    struct Screen;
    const CHECKED: Output = output!(
        checked(NodeKind::Custom),
        [open = Fields::Open.source()],
        open
    );
    page! { page CHOICES(ROOT) {
        inputs: Fields;
        theme: Theme::DARK;
        Column {
            Button(TOGGLE) { text: "Reset"; activated => Msg::Level(0); }
            Checkbox {
                label: TextRef::Static("Remember"); checked: false; output: &CHECKED;
                activated => Msg::Open; long_pressed => Msg::Level(7);
            }
        }
    }}
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        CHOICES!();
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Open => return Fields::Open.set(m, !m.open),
                Msg::Level(level) => m.level = level,
                _ => {}
            }
            Change::View
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        Model::default(),
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
    )
    .unwrap();
    let checkbox = engine
        .active_tree()
        .nodes
        .iter()
        .find(|n| n.occupied && n.kind == NodeKind::Custom)
        .unwrap();
    let key = checkbox.key;
    let pos = Point::new(checkbox.layout_rect.x + 2, checkbox.layout_rect.y + 2);
    for (time, ev) in [
        (
            1,
            RawInput::PointerDown {
                id: PointerId(1),
                pos,
            },
        ),
        (
            2,
            RawInput::PointerUp {
                id: PointerId(1),
                pos,
            },
        ),
    ] {
        engine.try_dispatch(ev, InstantMs(time), false).unwrap();
    }
    assert!(engine.model().open);
    engine
        .try_dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine.tick(InstantMs(1210)).unwrap();
    engine
        .try_dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos,
            },
            InstantMs(1211),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().level, 7);
    assert!(
        engine
            .active_tree()
            .node_by_key(key)
            .unwrap()
            .props
            .checked()
    );
    assert_eq!(
        Screen::on_action(
            engine.model(),
            UiAction {
                key: TOGGLE,
                kind: ActionKind::Activate
            }
        ),
        Some(Msg::Level(0))
    );
}

#[liuli::page_widget(name = DecodedButton)]
fn decoded_button(ui: &mut Children<'_, '_>, model: &Model) -> Result<(), BuildError> {
    let decode = page! { children(ui) {
        Button(Key(902)) { activated => Msg::Select(model.level as u32); }
    }}?;
    assert_eq!(
        decode(UiAction {
            key: Key(902),
            kind: ActionKind::Activate
        }),
        Some(Msg::Select(61))
    );
    Ok(())
}

#[test]
fn a_themed_slot_inherits_the_local_style_and_children_can_return_a_decoder() {
    use liuli::core::{node::ScenePools, view::DraftTree};
    let model = &Model {
        level: 61,
        ..Model::default()
    };
    let scene = page! { scene(ROOT) {
        inputs: Fields;
        theme: Theme::DARK;
        liuli_widgets::dsl::ThemeScope {
            style: Theme::LIGHT;
            content: slot! {
            Label(Key(901)) { text: "Light"; }
            ProgressBar(METER) { value: level; }
            DecodedButton { model: model; }
        };
            theme: theme;
        }
    }};
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    scene.build(&mut view).unwrap();
    view.finish().unwrap();
    let nodes = &draft.nodes[..usize::from(draft.count)];
    assert_eq!(
        nodes.iter().find(|n| n.key == Key(901)).unwrap().props.fg,
        Theme::LIGHT.text
    );
    assert_eq!(
        nodes.iter().find(|n| n.key == METER).unwrap().props.value,
        61
    );
    assert!(nodes.iter().any(|n| n.key == Key(902)));
}

#[test]
fn guarded_editor_and_gesture_routes_follow_live_focus_eligibility() {
    struct Screen;
    page! { page INPUTS(ROOT) { Custom(METER) { input: InputSpec::CANVAS_2D; } } }
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        INPUTS!();
        page! { interactions(m) {
            text(METER, TextInput::Commit("on"), _) if m.open => Some(Fields::Level.set(m, 100));
            text_message(ROOT, TextInput::Commit("off")) => Some(Msg::Level(0));
            measure(METER, _, available, _) => Size::new(available.width, 16);
            layout_custom(ROOT, [first, ..], _, rects) => {
                rects[0] = Rect::new(0, 0, first.width, first.height);
                *first
            };
            transform(METER, _) if m.open => Some(Msg::Open);
            text_target(TOGGLE) => METER;
            back(Some(METER)) => Some(Msg::Open);
            scroll(METER, offset) => Some(Msg::Level(offset as i16));
        }}
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            if let Msg::Level(value) = msg {
                return Fields::Level.set(m, value);
            }
            Change::Unchanged
        }
    }
    let mut m = Model::default();
    assert!(!Screen::accepts_text(&m, METER) && !Screen::accepts_transform(&m, METER));
    assert_eq!(
        Screen::update_text(&mut m, METER, TextInput::Commit("on"), InstantMs(0)),
        None
    );
    m.open = true;
    assert!(Screen::accepts_text(&m, METER) && Screen::accepts_transform(&m, METER));
    assert!(!Screen::accepts_text(&m, TOGGLE));
    assert_eq!(Screen::text_target_for_focus(&m, TOGGLE), METER);
    assert_eq!(Screen::text_target_for_focus(&m, ROOT), ROOT);
    assert!(Screen::update_text(&mut m, METER, TextInput::Commit("on"), InstantMs(0)).is_some());
    assert_eq!(m.level, 100);
    assert!(Screen::accepts_text(&m, ROOT));
    assert!(Screen::update_text(&mut m, ROOT, TextInput::Commit("off"), InstantMs(1)).is_some());
    assert_eq!(m.level, 0);
    let size = Screen::measure_custom(
        &m,
        METER,
        FontId::Body16,
        Size::new(30, 50),
        Default::default(),
    );
    let mut rects = [Rect::new(0, 0, 0, 0)];
    assert_eq!(
        Screen::layout_custom(&m, ROOT, &[size], Size::new(40, 40), &mut rects),
        Size::new(30, 16)
    );
    assert_eq!(rects[0], Rect::new(0, 0, 30, 16));
    assert_eq!(Screen::local_back(&m, Some(METER)), Some(Msg::Open));
    assert_eq!(Screen::on_scroll(&m, METER, 28), Some(Msg::Level(28)));
}

const LEVEL: Output = Output::progress(Fields::Level.source());
#[liuli::page_widget(name = BoundMeter)]
fn meter(ui: &mut Children<'_, '_>, values: OutputValues<'_>) -> Result<(), BuildError> {
    page! { children(ui) {
        values: values;
        let base = Theme::DARK.progress_bar(5);
        ProgressBar(METER) { props: base; padding: 0; value: 7; output: &LEVEL; }
    }}
}

#[test]
fn scene_and_fragment_share_the_callers_output_values() {
    use liuli::core::{node::ScenePools, view::DraftTree};
    page! {
        page PANEL(ROOT) {
            Row(Key(10)) { BoundMeter { values: values; } }
        }
    }
    struct Panel;
    impl App for Panel {
        type Model = Model;
        type Msg = Msg;
        PANEL!(model(Fields::read));
        fn update(_: &mut Model, _: Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let model = Model {
        level: 61,
        ..Model::default()
    };
    let read = |source| Fields::read(&model, source);
    let values = OutputValues::new(&read);
    let scene = page! { scene(ROOT) {
        Row(Key(10)) { BoundMeter { values: values; } }
    }};
    let inspect = |scene: &DraftTree| {
        assert_eq!(scene.count, 3);
        let meter = scene.nodes[..scene.count as usize]
            .iter()
            .find(|n| n.key == METER)
            .unwrap();
        assert_eq!(meter.props.value, 61);
        assert_eq!(meter.props.padding, EdgeInsets::ZERO);
    };
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    scene.build(&mut out).unwrap();
    out.finish().unwrap();
    inspect(&draft);
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    Panel::view(&model).build(&mut out).unwrap();
    out.finish().unwrap();
    inspect(&draft);
}

page! {
    page DASH(ROOT) {
        inputs: Fields;
        theme: Theme::DARK;
        on_action: badge_action;
        Column {
            let current_level = level;
            Toggle(TOGGLE) {
                checked: open; toggled => Msg::Open;
                long_pressed => Msg::Level(current_level);
            }
            ProgressBar(METER) { size: (Fill, Px(12)); value: level; }
            if open {
                for id in rows.iter().copied() bounded(3, |i| SAMPLES[i]) {
                    Row(row_key(id)) {
                        Button {
                            text: "row {id}";
                            activated => Msg::Select(id);
                            long_pressed => Msg::Select(id);
                        }
                        Custom { widget: LeafUpdate::new().value(id as i16); }
                    }
                }
            } else {
                Label { text: "Closed"; }
            }
            product_controls::Record { id: 3; } => |e: UiAction|
                (e.key == Key(111) && e.kind == ActionKind::Activate).then_some(Msg::Select(3));
            liuli_widgets::dsl::BadgeButton {
                keys: [Key(500),Key(501),Key(502)];
                label: TextRef::Static("Details");
                badge_text: TextRef::Static("!");
                badge_bg: theme.accent;
                theme: theme;
            }
        }
    }
}
struct Dashboard;
impl App for Dashboard {
    type Model = Model;
    type Msg = Msg;
    DASH!();
    fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
        match msg {
            Msg::Open => Fields::Open.set(m, !m.open),
            Msg::Replace(v) => Fields::Rows.edit(m, |rows| {
                *rows = v;
                true
            }),
            Msg::Level(v) => Fields::Level.set(m, v),
            Msg::Select(v) => {
                m.selected = v;
                Change::Unchanged
            }
        }
    }
}

#[test]
fn empty_collection_plans_the_peak_and_dispatch_tracks_live_keys() {
    let empty = Model::default();
    let plan = liuli::scene::capacity_full::<Dashboard>(&empty).unwrap();
    assert_eq!(plan.tree.nodes, 19);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Dashboard>::new_in_place(
        &mut storage,
        empty,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 200, 240),
        InstantMs(0),
    )
    .unwrap();
    let send = |engine: &mut Engine<'_, '_, Dashboard>, msg, t| {
        engine.try_message(msg, InstantMs(t), false).unwrap();
    };
    send(&mut engine, Msg::Replace(vec![7, 8]), 1);
    send(&mut engine, Msg::Open, 2);
    assert!(engine.active_tree().node_by_key(row_key(7)).is_some());
    send(&mut engine, Msg::Replace(vec![8, 9, 7]), 3);
    assert!(Dashboard::OUTPUT_VIEW.unwrap().preserves_layout(
        &(),
        engine.model(),
        Change::Sources(Fields::Level.source().mask())
    ));
    send(&mut engine, Msg::Level(61), 4);
    assert_eq!(
        Dashboard::on_action(
            engine.model(),
            UiAction {
                key: TOGGLE,
                kind: ActionKind::LongPress
            }
        ),
        Some(Msg::Level(61))
    );
    assert_eq!(
        engine.active_tree().node_by_key(METER).unwrap().props.value,
        61
    );
    assert_eq!(
        engine
            .active_tree()
            .node_by_key(row_key(7).sub(2))
            .unwrap()
            .props
            .value,
        7
    );
    let pos = engine
        .active_tree()
        .node_by_key(row_key(7).sub(1))
        .unwrap()
        .layout_rect;
    let point = Point::new(pos.x + 2, pos.y + 2);
    for (time, input) in [
        (
            5,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: point,
            },
        ),
        (
            6,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: point,
            },
        ),
    ] {
        engine.try_dispatch(input, InstantMs(time), false).unwrap();
    }
    assert_eq!(engine.model().selected, 7);
    send(&mut engine, Msg::Replace(vec![9]), 7);
    let action = |key, kind| Dashboard::on_action(engine.model(), UiAction { key, kind });
    assert_eq!(action(row_key(7).sub(1), ActionKind::LongPress), None);
    assert_eq!(
        action(row_key(9).sub(1), ActionKind::LongPress),
        Some(Msg::Select(9))
    );
    assert_eq!(action(Key(501), ActionKind::Activate), Some(Msg::Open));
    assert_eq!(action(Key(111), ActionKind::Activate), Some(Msg::Select(3)));
    assert!(
        engine
            .try_message(Msg::Replace(vec![1, 2, 3, 4]), InstantMs(8), false)
            .is_err()
    );
    assert!(engine.active_tree().node_by_key(row_key(9)).is_some());
}

#[test]
fn named_native_nodes_use_fixed_tables_and_share_the_input_contract() {
    use liuli::core::view::TabLayout;
    use liuli::core::{node::ScenePools, view::DraftTree};
    struct Screen;
    struct Data {
        level: i16,
        on: bool,
        samples: SampleRing<8>,
    }
    output_sources! { struct Inputs for Data { Level: i16 => level, On: bool => on, Samples: [SampleRing<8>] => samples } }
    page! {
        page ALL {
            inputs: Inputs;
            theme: Theme::DARK;
            Column {
                Row { gap: 2; Label { text: "{level}"; letter_spacing: 0; } }
                Stack { Button { activated => Msg::Level(level); } }
                Wrap { Slider { track: liuli_widgets::SliderTrack::ARC; value: level; } }
                ScrollX { Toggle(TOGGLE) { checked: on; toggled => Msg::Open; } }
                ScrollY { ProgressBar(METER) { value: level; padding: 0; } }
                Grid { grid_cols: 2; Sparkline { samples: samples; } }
                TabBar { tab_layout: TabLayout::Columns(2); Tab { text: "Data"; checked: on; } }
                TabPanel { active_tab: Key(91); CustomContainer { Custom(Key(19)) {
                    widget: LeafUpdate::new().value(level).checked(on);
                    input: InputSpec::CANVAS_2D;
                    navigated(dir) => Msg::Select(dir as u32);
                    adjusted(v) => Msg::Level(v);
                    changed(v) => Msg::Level(v);
                    swiped_left => Msg::Select(1);
                    swiped_right => Msg::Select(2);
                } } }
                Modal { dismissed => Msg::Open; }
            }
        }
    }
    impl App for Screen {
        type Model = Data;
        type Msg = Msg;
        ALL!();
        fn update(_: &mut Data, _: Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let data = Data {
        level: 45,
        on: true,
        samples: SampleRing::new(),
    };
    let plan = liuli::scene::capacity_full::<Screen>(&data).unwrap();
    assert!(plan.aux.fixed_node_kinds);
    assert_eq!(plan.aux.node_kinds_mask, (1 << 20) - 1);
    assert_eq!(plan.aux.property_bindings, 7);
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&data).build(&mut out).unwrap();
    out.finish().unwrap();
    let find = |k| {
        draft.nodes[..draft.count as usize]
            .iter()
            .find(|n| n.kind == k)
            .unwrap()
    };
    assert!(find(NodeKind::Toggle).props.checked());
    assert_eq!(find(NodeKind::Toggle).props.accent, Theme::DARK.accent);
    assert_eq!(find(NodeKind::ProgressBar).props.value, 45);
    assert_eq!(
        find(NodeKind::Slider).props.pointer_capture(),
        PointerCaptureMode::Free
    );
    assert_eq!(find(NodeKind::Slider).props.value, 45);
    assert_eq!(find(NodeKind::Custom).props.value, 45);
    let action = |k, kind| {
        Screen::on_action(
            &data,
            UiAction {
                key: find(k).key,
                kind,
            },
        )
    };
    assert_eq!(
        action(NodeKind::Button, ActionKind::Activate),
        Some(Msg::Level(45))
    );
    assert_eq!(
        action(NodeKind::Custom, ActionKind::Adjust(-3)),
        Some(Msg::Level(-3))
    );
    assert_eq!(
        action(NodeKind::Modal, ActionKind::Dismiss),
        Some(Msg::Open)
    );
}

#[test]
fn match_plans_unmounted_variants_and_layout_expressions_read_the_model() {
    #[derive(Default)]
    struct Data {
        current: Option<u32>,
        level: i16,
    }
    output_sources! { struct Inputs for Data { Current: [Option<u32>] => current, Level: i16 => level } }
    page! {
        page DETAILS {
            inputs: Inputs;
            match current variants([None, Some(3)]) {
                None => { Label { text: "Empty"; } }
                Some(id) => { Row {
                    margin: EdgeInsets::all(1);
                    Button(Key(id)) {
                        text: "id {id}: {level}";
                        enabled: level > 0;
                        activated => Msg::Select(id);
                    }
                } }
            }
        }
    }
    struct Screen;
    impl App for Screen {
        type Model = Data;
        type Msg = Msg;
        DETAILS!();
        fn update(m: &mut Data, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Select(id) => Inputs::Current.edit(m, |v| {
                    *v = Some(id);
                    true
                }),
                Msg::Level(v) => Inputs::Level.set(m, v),
                _ => Change::Unchanged,
            }
        }
    }
    let data = Data::default();
    let plan = liuli::scene::capacity_full::<Screen>(&data).unwrap();
    assert_eq!(plan.tree.nodes, 3);
    assert_eq!(plan.aux.layout_extras, 1);
    let mut storage = Box::new(Storage::new());
    let mut e = Engine::<Screen>::new_in_place(
        &mut storage,
        data,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();
    e.try_message(Msg::Select(31), InstantMs(1), false).unwrap();
    assert!(
        !e.active_tree()
            .node_by_key(Key(31))
            .unwrap()
            .props
            .enabled()
    );
    e.try_message(Msg::Level(4), InstantMs(2), false).unwrap();
    assert!(
        e.active_tree()
            .node_by_key(Key(31))
            .unwrap()
            .props
            .enabled()
    );
    assert_eq!(
        Screen::on_action(
            e.model(),
            UiAction {
                key: Key(31),
                kind: ActionKind::Activate
            }
        ),
        Some(Msg::Select(31))
    );
}

#[test]
fn unified_widgets_share_flat_properties_defaults_and_plain_strings_across_rust_and_dsl() {
    use liuli_widgets::{DialogKeys, SurfaceSpec, TabLayout, dsl::*};

    const DLG: DialogKeys = DialogKeys::new([Key(90), Key(91), Key(92), Key(93)])
        .with_text_keys(Key(94), Key(95))
        .with_actions_row(Key(96));
    const TABS: &[(Key, TextRef)] = &[
        (Key(21), TextRef::Static("A")),
        (Key(22), TextRef::Static("B")),
    ];

    page! {
        page UNIFIED(ROOT) {
            inputs: Fields;
            theme: Theme::DARK;
            Column(Key(10)) {
                width: Fill; height: Fill; gap: 4;
                Tabs(Key(20)) { items: TABS; selected: Key(21); layout: TabLayout::Columns(2); }
                Card(Key(30)) {
                    content: {
                        Checkbox(Key(31)) { label: "Enabled"; checked: open; activated => Msg::Open; }
                        Checkbox(Key(32)) { label: "Disabled"; checked: false; enabled: false; }
                        FormRow {
                            base_key: 40;
                            title: "Baud";
                            subtitle: "Serial";
                            compact: true;
                            trailing: { Label(Key(49)) { text: "115200"; } };
                        }
                        TreeRow(Key(50)) {
                            label: "Sensor";
                            depth: 1;
                            has_children: true;
                            expanded: open;
                        }
                        Gauge(Key(55)) { value: level; range: 0..=100; diameter: 48; label: "RPM"; }
                    };
                }
                Card(Key(60)) {
                    surface: SurfaceSpec::RAISED;
                    content: { Label(Key(61)) { text: "Raised"; } };
                }
            }
            if open {
                Dialog {
                    keys: DLG;
                    title: "Confirm";
                    body: "Apply changes?";
                    confirm: "Apply";
                    cancel: "Cancel";
                    destructive: true;
                } => |ev| DLG.resolve(ev).map(|_| Msg::Open);
            }
        }
    }

    struct Screen;
    impl App for Screen {
        type Model = Model;
        type Msg = Msg;
        UNIFIED!();
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Open => Fields::Open.set(m, !m.open),
                Msg::Level(v) => Fields::Level.set(m, v),
                _ => Change::Unchanged,
            }
        }
    }

    // Direct Rust builder API uses the exact same names and optional defaults,
    // and Gauge::parts() resolves cleanly even under `use liuli_widgets::dsl::*`.
    let _ = Gauge::parts().track(PartStyle::new().thickness(4));
    let _ = liuli_widgets::Dialog::confirm("Apply", "Cancel")
        .title("Confirm")
        .body("Apply changes?")
        .destructive(true);

    let plan =
        liuli::scene::capacity_full_for::<Screen>(&Model::default(), Size::new(240, 220)).unwrap();
    assert!(plan.tree.nodes > 10);

    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        Model {
            level: 40,
            ..Model::default()
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 240, 220),
        InstantMs(0),
    )
    .unwrap();
    let tree = engine.active_tree();
    assert!(tree.node_by_key(Key(31)).unwrap().props.enabled());
    assert!(!tree.node_by_key(Key(32)).unwrap().props.enabled());
    assert!(tree.node_by_key(Key(40)).is_some());
    assert!(tree.node_by_key(Key(50)).is_some());
    assert!(tree.node_by_key(Key(55)).is_some());
    assert!(tree.node_by_key(DLG.modal).is_none());

    // Tap enabled Checkbox(Key(31)) via raw pointer input to toggle `open` -> opens Dialog.
    let cb = tree.node_by_key(Key(31)).unwrap().layout_rect;
    let tap = Point::new(cb.x + (cb.w / 2) as i32, cb.y + (cb.h / 2) as i32);
    engine
        .handle_input(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: tap,
            },
            InstantMs(10),
        )
        .unwrap();
    engine
        .handle_input(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: tap,
            },
            InstantMs(20),
        )
        .unwrap();
    assert!(engine.model().open);
    let tree = engine.active_tree();
    assert!(tree.node_by_key(DLG.modal).is_some());
    assert_eq!(
        tree.node_by_key(DLG.title).unwrap().props.text(),
        TextRef::Static("Confirm")
    );
    assert_eq!(
        tree.node_by_key(DLG.confirm).unwrap().props.text(),
        TextRef::Static("Apply")
    );
    assert_eq!(
        tree.node_by_key(DLG.cancel).unwrap().props.text(),
        TextRef::Static("Cancel")
    );

    // Tap Dialog confirm button via raw pointer input to dismiss Dialog.
    let ok = tree.node_by_key(DLG.confirm).unwrap().layout_rect;
    let ok_tap = Point::new(ok.x + (ok.w / 2) as i32, ok.y + (ok.h / 2) as i32);
    engine
        .handle_input(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: ok_tap,
            },
            InstantMs(30),
        )
        .unwrap();
    engine
        .handle_input(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: ok_tap,
            },
            InstantMs(40),
        )
        .unwrap();
    assert!(!engine.model().open);
    assert!(engine.active_tree().node_by_key(DLG.modal).is_none());
}

#[test]
fn dual_page_transition_dsl_keeps_single_page_node_budget_and_live_updates() {
    use liuli::core::scene::capacity_full;
    use liuli_widgets::{Motion, NavigationTransition};

    #[derive(Copy, Clone, Eq, PartialEq, Debug)]
    enum Route {
        Home,
        Detail,
    }
    fn route_token(r: Route) -> PageToken {
        match r {
            Route::Home => PageToken::new(0, 0),
            Route::Detail => PageToken::new(1, 0),
        }
    }
    fn token_route(t: PageToken) -> Route {
        if t.tag() == 1 {
            Route::Detail
        } else {
            Route::Home
        }
    }

    struct NavModel {
        nav: NavigationTransition<Route, 4>,
        home_bg: Rgb565,
        detail_bg: Rgb565,
    }
    impl Default for NavModel {
        fn default() -> Self {
            Self {
                nav: NavigationTransition::new(Route::Home).style(DualTransitionStyle::PushLeft),
                home_bg: Rgb565::new(28, 4, 4),
                detail_bg: Rgb565::new(4, 8, 28),
            }
        }
    }

    #[derive(Debug)]
    enum NavMsg {
        PushDetail,
        UpdateLive(Rgb565, Rgb565),
        Pop,
    }

    const HDR_COLOR: Rgb565 = Rgb565::new(0, 48, 0);
    const STAGE_KEY: Key = Key(10);
    const OPEN_BTN: Key = Key(20);
    const DETAIL_BOX: Key = Key(30);

    fn build_route_scene(
        m: &NavModel,
        route: Route,
        out: &mut ViewBuilder<'_>,
    ) -> Result<(), BuildError> {
        let stage_bg = match route {
            Route::Home => m.home_bg,
            Route::Detail => m.detail_bg,
        };
        let scene = page! { scene(ROOT) {
            bg: stage_bg;
            Column(Key(2)) {
                size: (Fill, Fill);
                Label(Key(3)) {
                    size: (Fill, Px(16));
                    bg: HDR_COLOR;
                    text: "Header";
                    fg: Rgb565::new(31, 63, 31);
                }
                liuli_widgets::dsl::PageStage(STAGE_KEY) {
                    bg: stage_bg;
                    content: {
                        match route {
                            Route::Home => {
                                Button(OPEN_BTN) {
                                    size: (Fill, Px(28));
                                    bg: m.home_bg;
                                    text: "Open Detail";
                                    fg: Rgb565::new(31, 63, 31);
                                    clickable: true;
                                }
                            }
                            Route::Detail => {
                                Label(DETAIL_BOX) {
                                    size: (Fill, Px(28));
                                    bg: m.detail_bg;
                                    text: "Detail Page";
                                    fg: Rgb565::new(31, 63, 31);
                                }
                            }
                        }
                    };
                }
            }
        }};
        scene.build(out)
    }

    struct NavApp;
    impl App for NavApp {
        type Model = NavModel;
        type ViewState = ();
        type Msg = NavMsg;

        fn view(m: &Self::Model) -> impl Scene<Self::ViewState> {
            let route = m.nav.current();
            layout(ROOT, Props::new().bg(Rgb565::new(0, 0, 0)), move |ui| {
                // Delegate via single-page scene matching `build_route_scene`.
                let stage_bg = match route {
                    Route::Home => m.home_bg,
                    Route::Detail => m.detail_bg,
                };
                ui.column(
                    Key(2),
                    Props::<Column>::new().size(Length::Fill(1), Length::Fill(1)),
                    |ui| {
                        let mut hdr = NodeProps::default();
                        hdr.width = Length::Fill(1);
                        hdr.height = Length::Px(16);
                        hdr.bg = Some(HDR_COLOR);
                        hdr.text = TextRef::Static("Header");
                        ui.leaf(Key(3), NodeKind::Label, hdr)?;
                        liuli_widgets::PageStage::new()
                            .bg(stage_bg)
                            .show(ui, STAGE_KEY, |ui| match route {
                                Route::Home => {
                                    let mut btn = NodeProps::default();
                                    btn.width = Length::Fill(1);
                                    btn.height = Length::Px(28);
                                    btn.bg = Some(m.home_bg);
                                    btn.text = TextRef::Static("Open Detail");
                                    btn.clickable = true;
                                    ui.leaf(OPEN_BTN, NodeKind::Button, btn)
                                }
                                Route::Detail => {
                                    let mut lbl = NodeProps::default();
                                    lbl.width = Length::Fill(1);
                                    lbl.height = Length::Px(28);
                                    lbl.bg = Some(m.detail_bg);
                                    lbl.text = TextRef::Static("Detail Page");
                                    ui.leaf(DETAIL_BOX, NodeKind::Label, lbl)
                                }
                            })
                    },
                )
            })
        }

        page! { interactions(m) {
            current_page() => route_token(m.nav.current());
            transition() => m.nav.active_transition(route_token);
            build_page(page, out) => Some(build_route_scene(m, token_route(page), out));
            action(UiAction { key, kind: ActionKind::Activate }) if key == OPEN_BTN => Some(NavMsg::PushDetail);
            deadline(now) => match m.nav.next_wakeup(now) {
                NextWakeup::Now => Some(now),
                NextWakeup::At(t) => Some(t),
                NextWakeup::OnEvent => None,
            };
            timer(now) => {
                let _ = m.nav.tick(now);
                Change::Unchanged
            };
        }}

        fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                NavMsg::PushDetail => m
                    .nav
                    .push(Route::Detail, Motion::STANDARD, now)
                    .unwrap_or(Change::Unchanged),
                NavMsg::UpdateLive(h, d) => {
                    m.home_bg = h;
                    m.detail_bg = d;
                    Change::View
                }
                NavMsg::Pop => m
                    .nav
                    .pop(Motion::STANDARD, now)
                    .unwrap_or(Change::Unchanged),
            }
        }
    }

    // 1. Verify single-page peak node budget stays 1x (never sums Home + Detail nodes!).
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let home_model = NavModel::default();
    let mut detail_model = NavModel::default();
    let _ = detail_model
        .nav
        .push(Route::Detail, Motion::REDUCED, InstantMs(0));
    let cap_home = capacity_full::<NavApp>(&home_model).unwrap();
    let cap_detail = capacity_full::<NavApp>(&detail_model).unwrap();
    assert_eq!(cap_home.tree.nodes, 5);
    assert_eq!(cap_detail.tree.nodes, 5);

    // 2. Drive real raw pointer tap -> dual-page push -> live update on BOTH pages mid-flight -> pop.
    struct Fb {
        w: usize,
        px: Vec<u16>,
    }
    impl liuli::render::DisplaySink for Fb {
        type Error = ();
        fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
            let rw = rect.w as usize;
            for r in 0..rect.h as usize {
                let dst = (rect.y as usize + r) * self.w + rect.x as usize;
                let src = r * rw;
                self.px[dst..dst + rw].copy_from_slice(&pixels[src..src + rw]);
            }
            Ok(())
        }
    }

    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<NavApp>::new_in_place(
        &mut storage,
        NavModel::default(),
        font,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();
    let mut fb = Fb {
        w: 120,
        px: vec![0u16; 120 * 80],
    };
    let mut scratch = vec![0u16; 120 * 16];
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.px[4 * 120 + 110], rgb565_to_u16(HDR_COLOR));

    // Raw tap on OPEN_BTN triggers dual-page PushLeft transition.
    let btn_r = engine
        .active_tree()
        .node_by_key(OPEN_BTN)
        .unwrap()
        .layout_rect;
    let tap = Point::new(btn_r.x + 10, btn_r.y + 10);
    engine
        .handle_input(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: tap,
            },
            InstantMs(10),
        )
        .unwrap();
    engine
        .handle_input(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: tap,
            },
            InstantMs(20),
        )
        .unwrap();
    assert!(engine.is_transitioning());

    // Advance partway into the spring (~48ms) so BOTH pages are simultaneously visible!
    engine.tick(InstantMs(68)).unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();
    let prog = engine.model().nav.progress_permille();
    assert!(
        (100..=900).contains(&prog),
        "expected mid-flight progress, got {prog}"
    );
    // Stationary header stays untouched green
    assert_eq!(fb.px[4 * 120 + 110], rgb565_to_u16(HDR_COLOR));

    // Mutate BOTH pages live while in flight!
    let live_home = Rgb565::new(31, 0, 31);
    let live_detail = Rgb565::new(31, 63, 0);
    engine
        .send(NavMsg::UpdateLive(live_home, live_detail), InstantMs(70))
        .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();
    // Far-left of stage belongs to live Home underlay, far-right belongs to live Detail overlay!
    assert_eq!(fb.px[60 * 120 + 2], rgb565_to_u16(live_home));
    assert_eq!(fb.px[60 * 120 + 117], rgb565_to_u16(live_detail));

    // Finish push transition and then pop back to Home.
    let mut t = 86u64;
    while engine.is_transitioning() && t < 2000 {
        engine.tick(InstantMs(t)).unwrap();
        t += 16;
    }
    assert!(!engine.is_transitioning());
    assert_eq!(engine.model().nav.current(), Route::Detail);

    engine.send(NavMsg::Pop, InstantMs(t)).unwrap();
    assert!(engine.is_transitioning());
    while engine.is_transitioning() && t < 4000 {
        t += 16;
        engine.tick(InstantMs(t)).unwrap();
    }
    assert!(!engine.is_transitioning());
    assert_eq!(engine.model().nav.current(), Route::Home);
}
