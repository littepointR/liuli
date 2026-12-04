use liuli::{component::RangePlan, core::view::NumericRange, prelude::*};

const A: NumericRange = NumericRange {
    min: -20,
    max: 80,
    step: 5,
};
const B: NumericRange = NumericRange {
    min: 1,
    max: 9,
    step: 2,
};

const fn page(a: NumericRange, b: NumericRange) -> [PageNode; 3] {
    [
        PageNode::root(Key(1), Props::new()),
        PageNode::leaf(
            Key(2),
            Key(1),
            Props::<Slider>::new().range(a.min, a.max, a.step).fixed(),
        ),
        PageNode::leaf(
            Key(3),
            Key(1),
            Props::<Slider>::new().range(b.min, b.max, b.step).fixed(),
        ),
    ]
}

fixed_page! { static DEFAULT = page(NumericRange::DEFAULT, NumericRange::DEFAULT); }
fixed_page! { static CUSTOM = page(A, NumericRange::DEFAULT); }
fixed_page! { static MULTIPLE = page(A, B); }

const RAW: Output = Output::new(NodeKind::Slider, 1, |_, _, key, output| {
    output.slider(key, 17)
});
fixed_page! {
    static CUSTOM_EMITTER = [
        PageNode::root(Key(1), Props::new()),
        PageNode::leaf(Key(2), Key(1), Props::<Slider>::new().value(&RAW).fixed()),
        PageNode::leaf(Key(3), Key(1), Props::<Label>::new().fixed()),
    ];
}

const LEVEL: Source<i16> = Source::new(0);
const TEXT: Output = text_output!([level = LEVEL], "{level}");
const COLORS: Output = output!(
    palette(NodeKind::Label),
    [level = LEVEL],
    Palette {
        foreground: Rgb565::new(level as u8, 0, 0),
        background: None,
        accent: Rgb565::new(0, 0, 0),
    }
);
const VALUE: Output = output!(slider, [level = LEVEL], level);
const WIDGET: Output = output!(
    widget(NodeKind::Slider),
    [level = LEVEL],
    LeafUpdate::new().range(0, level)
);
fixed_page! {
    static BOUND = [
        PageNode::root(Key(1), Props::new()),
        PageNode::leaf(
            Key(2),
            Key(1),
            Props::<Label>::new().text(&TEXT).palette(&COLORS).fixed(),
        ),
        PageNode::leaf(
            Key(3),
            Key(1),
            Props::<Slider>::new()
                .range(A.min, A.max, A.step)
                .value(&VALUE)
                .fixed(),
        ),
    ];
}

struct Example<const MODE: usize>;
impl<const MODE: usize> App for Example<MODE> {
    type Model = ();
    type ViewState = ();
    type Msg = ();
    const OUTPUT_VIEW: Option<OutputView<(), ()>> = Some({
        macro_rules! view {
            ($page:ident) => {
                OutputView::fixed(
                    layout_inputs!([], ()),
                    |_, _| Some(SourceValue::scalar(&17i16)),
                    &$page,
                    |_, _, _| {},
                )
            };
        }
        match MODE {
            0 => view!(DEFAULT),
            1 => view!(CUSTOM),
            2 => view!(MULTIPLE),
            3 => view!(CUSTOM_EMITTER),
            _ => view!(BOUND),
        }
    });
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
}

struct Manual;
impl App for Manual {
    type Model = ();
    type ViewState = ();
    type Msg = ();
    fn view(model: &()) -> impl Scene {
        Example::<1>::view(model)
    }
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
}

#[test]
fn fixed_plans_merge_only_compatible_numeric_payloads() {
    let plain = liuli::scene::capacity_full::<Example<0>>(&()).unwrap();
    let custom = liuli::scene::capacity_full::<Example<1>>(&()).unwrap();
    let mixed = liuli::scene::capacity_full::<Example<2>>(&()).unwrap();
    let opaque = liuli::scene::capacity_full::<Example<3>>(&()).unwrap();
    assert_eq!(
        liuli::scene::capacity_full::<Manual>(&())
            .unwrap()
            .aux
            .ranges,
        RangePlan::Inline
    );
    assert_eq!(opaque.aux.ranges, RangePlan::Inline);
    assert_eq!(
        liuli::component::FullDemand::default()
            .alternative(custom)
            .aux
            .ranges,
        RangePlan::DEFAULT.with(A)
    );
    assert_eq!(plain.aux.ranges, RangePlan::DEFAULT);
    assert_eq!(custom.aux.ranges, RangePlan::DEFAULT.with(A));
    assert_eq!(mixed.aux.ranges, RangePlan::DEFAULT.with(A).with(B));
    assert_eq!(
        plain.alternative(custom).aux.ranges,
        RangePlan::DEFAULT.with(A)
    );
    assert_eq!(
        custom.alternative(mixed).aux.ranges,
        RangePlan::DEFAULT.with(A).with(B)
    );
    assert!(
        custom
            .report()
            .to_string()
            .contains("RANGE_0_MIN=-20 RANGE_0_MAX=80 RANGE_0_STEP=5")
    );
}

#[test]
fn standard_text_palette_and_value_outputs_keep_the_declared_slider_range() {
    let plan = liuli::scene::capacity_full::<Example<4>>(&()).unwrap();
    assert_eq!(plan.aux.ranges, RangePlan::DEFAULT.with(A));
    assert_eq!(plan.aux.property_bindings, 3);
    assert!(!WIDGET.preserves_fixed_range());
    assert!(!RAW.as_palette().preserves_fixed_range());
}

#[test]
fn exceeding_the_dictionary_keeps_ranges_in_static_page_records() {
    let mut plan = RangePlan::DEFAULT;
    for max in 1..=256 {
        plan = plan.with(NumericRange {
            min: -7,
            max,
            step: 1,
        });
        if max == 255 {
            assert!(matches!(plan, RangePlan::Fixed(_)));
        }
    }
    assert_eq!(plan, RangePlan::PageLocal);
    for (other, expected) in [
        (RangePlan::DEFAULT, RangePlan::PageLocal),
        (RangePlan::Inline, RangePlan::Inline),
    ] {
        assert_eq!(plan.merge(other), expected);
        assert_eq!(other.merge(plan), expected);
    }
}

#[test]
fn an_overridden_scene_keeps_its_own_layout_and_general_firmware_support() {
    struct Override;
    impl App for Override {
        type Model = bool;
        type ViewState = bool;
        type Msg = bool;
        const OUTPUT_VIEW: Option<OutputView<bool, bool>> = Some(OutputView::fixed(
            layout_inputs!([], false),
            |_, _| None,
            &DEFAULT,
            |_, _, _| {},
        ));
        fn view(slider: &bool) -> impl Scene<bool> {
            property_scene(
                *slider,
                |slider, out| {
                    out.root(Key(1), Props::new(), |ui| {
                        if *slider {
                            ui.slider(Key(2), Props::new().range(1, 9, 2).value(5))
                        } else {
                            ui.label(Key(2), Props::new().text("Ready"))
                        }
                    })
                },
                |_| Ok(()),
            )
        }
        fn update(model: &mut bool, slider: bool, _: InstantMs) -> Change {
            *model = slider;
            Change::Sources(1)
        }
        fn on_action(_: &bool, _: UiAction) -> Option<bool> {
            None
        }
    }
    let plan = liuli::scene::capacity_full::<Override>(&false).unwrap();
    assert!(!plan.aux.fixed_node_kinds);
    assert!(
        !plan
            .report()
            .to_string()
            .contains("USED_CONTENT_ICON_KINDS=")
    );
    assert_eq!(plan.aux.ranges, RangePlan::Inline);
    let fixed = liuli::scene::capacity_full::<Example<0>>(&()).unwrap();
    assert!(fixed.aux.fixed_node_kinds);
    assert!(
        !fixed
            .alternative(plan)
            .report()
            .to_string()
            .contains("USED_NODE_KINDS=")
    );

    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Override>::new_in_place(
        &mut storage,
        false,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 96, 64),
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(Key(2)).unwrap().kind,
        NodeKind::Label
    );
    engine.send(true, InstantMs(16)).unwrap();
    let slider = engine.active_tree().node_by_key(Key(2)).unwrap();
    assert_eq!((slider.kind, slider.props.value), (NodeKind::Slider, 5));
}

#[test]
fn a_delegated_view_mounts_the_other_apps_page() {
    struct Delegated;
    impl App for Delegated {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<(), ()>> = Example::<0>::OUTPUT_VIEW;
        fn view(model: &()) -> impl Scene {
            Example::<1>::view(model)
        }
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }
    let plan = liuli::scene::capacity_full::<Delegated>(&()).unwrap();
    assert!(!plan.aux.fixed_node_kinds);
    assert_eq!(plan.aux.ranges, RangePlan::Inline);
    let mut storage = Box::new(Storage::new());
    let engine = Engine::<Delegated>::new_in_place(
        &mut storage,
        (),
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 96, 64),
        InstantMs(0),
    )
    .unwrap();
    let tree = engine.active_tree();
    let slot = tree.find_slot_by_key(Key(2)).unwrap();
    assert_eq!(tree.numeric_range(usize::from(slot)), A);
}

#[test]
fn a_fixed_page_rejects_a_foreign_page_source_during_planning_and_mount() {
    struct WrongScope;
    const VALUE: Output = Output::slider(Source::from_address(0x101));
    fixed_page! {
        static WRONG = [
            PageNode::root(Key(1), Props::new()),
            PageNode::leaf(Key(2), Key(1), Props::<Slider>::new().value(&VALUE).fixed()),
        ];
    }
    impl App for WrongScope {
        type Model = i16;
        type ViewState = ();
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<i16, ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            |model, _| Some(SourceValue::scalar(model)),
            &WRONG,
            |_, _, _| {},
        ));
        fn update(_: &mut i16, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &i16, _: UiAction) -> Option<()> {
            None
        }
    }
    assert_eq!(
        liuli::scene::capacity_full::<WrongScope>(&42),
        Err(BuildError::InvalidRange)
    );
    let mut draft = liuli::core::view::DraftTree::new();
    let mut pools = liuli::core::node::ScenePools::new();
    let mut builder = ViewBuilder::new(&mut draft, &mut pools);
    assert_eq!(
        WrongScope::view(&42).build(&mut builder),
        Err(BuildError::InvalidRange)
    );
}

#[test]
fn a_packed_tab_key_does_not_turn_into_a_slider_range() {
    struct Tabs;
    fixed_page! {
        static PAGE = [
            PageNode::root(Key(1), Props::new()),
            // The low and high halves of this page key also happen to be a
            // valid numeric interval. The kind determines their meaning.
            PageNode::child(Key(2), Key(1), NodeKind::TabPanel,
                NodeProps::new().range(2, 7, 1)),
        ];
    }
    impl App for Tabs {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<(), ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            |_, _| None,
            &PAGE,
            |_, _, _| {},
        ));
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }
    assert_eq!(
        liuli::scene::capacity_full::<Tabs>(&()).unwrap().aux.ranges,
        RangePlan::Inline
    );
}
