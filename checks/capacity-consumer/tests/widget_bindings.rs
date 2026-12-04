use liuli::prelude::*;
use liuli_widgets::{Theme, ThemedUi, bind, slider_readout};

struct Model {
    alternate: bool,
    first: i16,
    second: i16,
}

output_pages! {
    struct Pages for Model {
        match |m| m.alternate {
            false => Primary { Gain: i16 => first },
            true => Alternate { Gain: i16 => second },
        }
    }
}

struct Panel<const WRONG: bool, const READING: bool, const TYPED: bool>;
impl<const WRONG: bool, const READING: bool, const TYPED: bool> App
    for Panel<WRONG, READING, TYPED>
{
    type Model = Model;
    type Msg = i16;
    type ViewState = (u8, ());
    const OUTPUT_VIEW: Option<OutputView<Model, Self::ViewState>> =
        Some(OutputView::pages(Pages::read, |_, values, out| {
            out.root(Key(1), Props::new(), |ui| {
                if TYPED {
                    let slider = Props::new().range(10, 70, 1).focusable(true);
                    return if WRONG {
                        ui.slider(Key(2), slider.value(bind!(values, Primary::Gain)))
                    } else {
                        ui.slider(Key(2), slider.value(bind!(values, Alternate::Gain)))
                    };
                }
                let mut ui = ThemedUi::new(ui, Theme::DARK);
                let font = liuli::text::misc_fixed::MEDIUM_6X10;
                if READING {
                    if WRONG {
                        slider_readout(
                            &mut ui,
                            Key(2),
                            0..=100,
                            1,
                            bind!(values, Primary::Gain, "{}%"),
                            &font,
                        )
                    } else {
                        slider_readout(
                            &mut ui,
                            Key(2),
                            0..=100,
                            1,
                            bind!(values, Alternate::Gain, "{}%"),
                            &font,
                        )
                    }
                } else if WRONG {
                    ui.slider_range(Key(2), 0, 100, 1, bind!(values, Primary::Gain))
                } else {
                    ui.slider_range(Key(2), 0, 100, 1, bind!(values, Alternate::Gain))
                }
            })
        }));
    fn on_action(_: &Model, _: UiAction) -> Option<i16> {
        None
    }
    fn update(m: &mut Model, msg: i16, _: InstantMs) -> Change {
        Alternate::Gain.set(m, msg)
    }
}

fn verify<const WRONG: bool, const READING: bool, const TYPED: bool>() {
    let mut storage = Box::new(Storage::new());
    let attempt = Engine::<Panel<WRONG, READING, TYPED>>::new_in_place(
        &mut storage,
        Model {
            alternate: true,
            first: 27,
            second: 61,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 128, 64),
        InstantMs(0),
    );
    if WRONG {
        assert!(
            matches!(attempt, Err(BuildError::InvalidRange)),
            "inactive page binding was accepted"
        );
    } else {
        let mut engine = attempt.unwrap();
        assert_eq!(
            engine
                .active_tree()
                .node_by_key(Key(2))
                .unwrap()
                .props
                .value,
            61
        );
        engine.try_message(48, InstantMs(1), false).unwrap();
        assert_eq!(
            engine
                .active_tree()
                .node_by_key(Key(2))
                .unwrap()
                .props
                .value,
            48
        );
        if TYPED {
            for (time, value, expected) in [(2, -30, 10), (3, 92, 70)] {
                engine.try_message(value, InstantMs(time), false).unwrap();
                assert_eq!(
                    engine
                        .active_tree()
                        .node_by_key(Key(2))
                        .unwrap()
                        .props
                        .value,
                    expected
                );
            }
        }
    }
}

#[test]
fn regular_and_formatted_bindings_keep_page_identity_when_slots_coincide() {
    verify::<false, false, false>();
    verify::<false, true, false>();
    verify::<true, false, false>();
    verify::<true, true, false>();
    verify::<false, false, true>();
    verify::<true, false, true>();
}

#[test]
fn fixed_typed_controls_share_literal_and_program_order_with_live_bindings() {
    const COLOR: Output = output!(palette(NodeKind::Label), [on = Primary::Gain.source()], {
        let foreground = if on > 0 {
            Rgb565::new(31, 0, 0)
        } else {
            Rgb565::new(0, 0, 0)
        };
        Palette {
            foreground,
            background: None,
            accent: foreground,
        }
    });
    const LABEL: FixedLeaf = Props::<Label>::new()
        .palette(&COLOR)
        .text(bind!(Primary::Gain, "{}%"))
        .fixed();
    const SLIDER: FixedLeaf = Props::<Slider>::new()
        .value(bind!(Primary::Gain))
        .range(-10, 20, 2)
        .fixed();
    const FIXED: FixedLeaf = Props::<Slider>::new().range(5, 10, 1).value(51).fixed();
    const POSITIVE: FixedLeaf = Props::<Slider>::new().range(5, 10, 1).fixed();
    const NEGATIVE: FixedLeaf = Props::<Slider>::new().range(-10, -5, 1).fixed();
    const REPLACED: FixedLeaf = Props::<Slider>::new()
        .range(5, 10, 1)
        .range(-2, 8, 1)
        .fixed();

    let [Some(text), Some(palette)] = LABEL.programs() else {
        panic!("missing outputs")
    };
    assert_eq!(text.kind(), NodeKind::Label);
    assert_eq!(text.sources(), Primary::Gain.source().mask());
    assert!(text.preserves_fixed_range());
    assert!(palette.uses_palette());
    let [Some(value), None] = SLIDER.programs() else {
        panic!("missing slider value")
    };
    assert_eq!(value.kind(), NodeKind::Slider);
    assert!(value.preserves_fixed_range());
    assert_eq!(
        (SLIDER.props().min, SLIDER.props().max, SLIDER.props().step),
        (-10, 20, 2)
    );
    assert_eq!(FIXED.props().value, 10);
    assert_eq!(POSITIVE.props().value, 5);
    assert_eq!(NEGATIVE.props().value, -5);
    assert_eq!(REPLACED.props().value, 0);
    assert!(FIXED.programs().into_iter().all(|p| p.is_none()));
}
