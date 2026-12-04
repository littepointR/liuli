use liuli::prelude::*;
use std::cell::Cell;

const ROOT: Key = Key(50);
const COLUMN: Key = Key(12);
const READOUT: Key = Key(70);
const CONTROL: Key = Key(9);
const LEVEL: Source<i16> = Source::new(1);
const WARNING: Source<bool> = Source::new(11);

#[derive(Clone, Copy, Debug)]
struct Model {
    level: i16,
    warning: bool,
}

thread_local! {
    static STYLED: Cell<usize> = const { Cell::new(0) };
    static READS: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
}

fn read(model: &Model, source: Source) -> Option<SourceValue<'_>> {
    let mut calls = READS.get();
    let value = match source.index() {
        n if n == LEVEL.index() => {
            calls[0] += 1;
            SourceValue::scalar(&model.level)
        }
        n if n == WARNING.index() => {
            calls[1] += 1;
            SourceValue::scalar(&model.warning)
        }
        _ => return None,
    };
    READS.set(calls);
    Some(value)
}

const TEXT: Output = text_output!([level = LEVEL], "{level:02}");
const VALUE: Output = Output::slider(LEVEL);
const ALERT: Rgb565 = Rgb565::new(31, 0, 0);
const QUIET: Rgb565 = Rgb565::new(0, 63, 0);
const COLORS: Output = output!(
    palette(NodeKind::Label),
    [warning = WARNING],
    Palette {
        foreground: if warning { ALERT } else { QUIET },
        background: None,
        accent: QUIET,
    }
);
const FILL: Props<Root> = Props::new().size(Length::Fill(1), Length::Fill(1));
const RAW_STYLE: NodeProps = NodeProps {
    style_source: liuli::core::style_source::StyleSource::named("control panel")
        .with_variant("meter")
        .declared(),
    parts: WidgetPartStyle::new().with_indicator_color(QUIET),
    text: TextRef::Static("Meter"),
    letter_spacing: -1,
    smooth_corners: true,
    ..NodeProps::new().size(Length::Fill(1), Length::Fill(1))
};
fixed_page! {
    pub(crate) static PAGE = [
        PageNode::root(ROOT, FILL),
        PageNode::child(COLUMN, ROOT, NodeKind::Column, RAW_STYLE),
        PageNode::leaf(
            READOUT,
            COLUMN,
            Props::<Label>::new()
                .size(Length::Px(80), Length::Px(18))
                .max_lines(1)
                .text(&TEXT)
                .palette(&COLORS)
                .fixed(),
        ),
        PageNode::leaf(
            CONTROL,
            COLUMN,
            Props::<Slider>::new()
                .size(Length::Px(80), Length::Px(16))
                .range(0, 100, 1)
                .value(&VALUE)
                .fixed(),
        ),
    ];
}

struct Panel;
impl App for Panel {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;
    const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::fixed(
        layout_inputs!([], ()),
        read,
        &PAGE,
        |_, key, style| {
            assert!(matches!(
                (key, style),
                (ROOT, PageStyle::Root(_))
                    | (COLUMN, PageStyle::Column(_))
                    | (READOUT, PageStyle::Label(_))
                    | (CONTROL, PageStyle::Slider(_))
            ));
            STYLED.set(STYLED.get() + 1);
        },
    ));
    fn update(model: &mut Model, next: Model, _: InstantMs) -> Change {
        let mut sources = 0;
        if next.level != model.level {
            sources |= LEVEL.mask();
        }
        if next.warning != model.warning {
            sources |= WARNING.mask();
        }
        *model = next;
        Change::Sources(sources)
    }
    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }
}

#[test]
fn one_node_accepts_independent_text_and_palette_and_routes_each_sparse_source_once() {
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Panel>::new_in_place(
        &mut storage,
        Model {
            level: 12,
            warning: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 64),
        InstantMs(0),
    )
    .unwrap();
    let tree = engine.active_tree();
    let column = &tree.node_by_key(COLUMN).unwrap().props;
    assert_eq!(column.width_len(), RAW_STYLE.width);
    assert_eq!(column.height_len(), RAW_STYLE.height);
    assert_eq!(column.letter_spacing(), RAW_STYLE.letter_spacing);
    assert_eq!(tree.part_style(COLUMN), &RAW_STYLE.parts);
    let initial_style_calls = STYLED.get();
    assert!(initial_style_calls > 0);
    for (time, level, warning, expected_reads) in [
        (1, 25, false, [1, 0]),
        (2, 25, true, [0, 1]),
        (3, 36, false, [1, 1]),
    ] {
        READS.set([0, 0]);
        engine
            .try_message(Model { level, warning }, InstantMs(time), false)
            .unwrap();
        let tree = engine.active_tree();
        let readout = &tree.node_by_key(READOUT).unwrap().props;
        assert_eq!(tree.text_str(readout.text()), format!("{level:02}"));
        assert_eq!(readout.fg, if warning { ALERT } else { QUIET });
        assert_eq!(tree.node_by_key(CONTROL).unwrap().props.value, level);
        if option_env!("LIULI_OUTPUT_ROUTE_MODES") != Some("0")
            && liuli::core::scene::LOCAL_PROPERTIES >= 3
            && liuli::core::capacity::output_source_slot(WARNING.index()).is_some()
            && liuli::core::capacity::output_source_slot(LEVEL.index()).is_some()
        {
            assert_eq!(READS.get(), expected_reads);
            assert_eq!(STYLED.get(), initial_style_calls, "fixed page remounted");
        } else {
            assert!(
                STYLED.get() > initial_style_calls,
                "missing full reconstruction"
            );
        }
    }
}

// The final binding belongs to a separate input and sits beyond the first
// subscriber word. Unbound buttons are interleaved with the bound controls.
#[test]
fn generated_array_routes_the_last_binding_across_a_word_boundary() {
    const N: usize = 43;
    thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
    const COLD: Source<i16> = Source::new(1);
    const HOT: Source<i16> = Source::new(31);
    const COLD_VALUE: Output = Output::slider(COLD);
    const HOT_VALUE: Output = Output::slider(HOT);
    const fn nodes() -> [PageNode; N] {
        let mut nodes = [PageNode::root(Key(0), FILL); N];
        let mut i = 1;
        while i < N {
            let key = Key(200 - i as u32);
            nodes[i] = if i % 6 == 0 && i + 1 < N {
                PageNode::leaf(key, Key(0), Props::<Button>::new().fixed())
            } else {
                let value = if i + 1 == N { &HOT_VALUE } else { &COLD_VALUE };
                PageNode::leaf(
                    key,
                    Key(0),
                    Props::<Slider>::new()
                        .size(Length::Px(80), Length::Px(8))
                        .value(value)
                        .fixed(),
                )
            };
            i += 1;
        }
        nodes
    }
    fixed_page! { static MANY = nodes(); }
    struct Many;
    impl App for Many {
        type Model = i16;
        type ViewState = ();
        type Msg = i16;
        const OUTPUT_VIEW: Option<OutputView<i16, ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            |hot, field| match field.index() {
                i if i == HOT.index() => Some(SourceValue::scalar(hot)),
                i if i == COLD.index() => Some(SourceValue::scalar(&5i16)),
                _ => None,
            },
            &MANY,
            |_, key, _| {
                if key == Key(0) {
                    BUILDS.set(BUILDS.get() + 1)
                }
            },
        ));
        fn update(hot: &mut i16, next: i16, _: InstantMs) -> Change {
            *hot = next;
            Change::Sources(HOT.mask())
        }
        fn on_action(_: &i16, _: UiAction) -> Option<i16> {
            None
        }
    }
    let mut storage = Box::new(Storage::new());
    let result = Engine::<Many>::new_in_place(
        &mut storage,
        4,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 64),
        InstantMs(0),
    );
    if liuli::core::capacity::MAX_NODES < N {
        assert!(result.is_err());
        return;
    }
    let mut engine = result.unwrap();
    let before = BUILDS.get();
    engine.send(76, InstantMs(1)).unwrap();
    if option_env!("LIULI_OUTPUT_ROUTE_MODES") != Some("0")
        && liuli::core::scene::LOCAL_PROPERTIES >= PageNode::binding_count(&nodes())
        && [HOT, COLD]
            .iter()
            .all(|source| liuli::core::capacity::output_source_slot(source.index()).is_some())
    {
        assert_eq!(
            BUILDS.get(),
            before,
            "a change to the last binding remounted the page"
        );
    }
    assert_eq!(
        engine
            .active_tree()
            .node_by_key(Key(200 - (N - 1) as u32))
            .unwrap()
            .props
            .value,
        76
    );
    assert_eq!(
        engine
            .active_tree()
            .node_by_key(Key(199))
            .unwrap()
            .props
            .value,
        5
    );
}

#[test]
fn a_too_deep_fixed_branch_reports_its_first_offending_key() {
    use liuli::core::{capacity::MAX_DEPTH, node::ScenePools, view::DraftTree};
    // All nodes up to and including the first over-depth node must fit.
    if liuli::core::capacity::MAX_NODES < MAX_DEPTH
        || !liuli::core::capacity::has_kind(NodeKind::Column)
    {
        return;
    }
    const COUNT: usize = MAX_DEPTH + 2;
    const fn chain() -> [PageNode; COUNT] {
        let mut nodes = [PageNode::root(Key(0), Props::new()); COUNT];
        let mut i = 1;
        while i < COUNT {
            nodes[i] = PageNode::column(Key(i as u32), Key(i as u32 - 1), Props::new());
            i += 1;
        }
        nodes
    }
    fixed_page! { static DEEP = chain(); }
    struct Deep;
    impl App for Deep {
        type Model = ();
        type Msg = ();
        type ViewState = ();
        const OUTPUT_VIEW: Option<OutputView<(), ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            |_, _| None,
            &DEEP,
            |_, _, _| {},
        ));
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    assert_eq!(Deep::view(&()).build(&mut view), Err(BuildError::Depth));
    assert_eq!(view.operation_key(), Some(Key(MAX_DEPTH as u32)));
}

#[test]
fn remounts_and_failed_emissions_only_expose_current_programs() {
    use liuli::core::{node::ScenePools, scene::Properties, view::DraftTree};
    let model = Model {
        level: 17,
        warning: false,
    };
    let mut draft = Box::new(DraftTree::new());
    let mut pools = Box::new(ScenePools::new());

    let fixed = |draft: &mut DraftTree, pools: &mut ScenePools| {
        let mut out = ViewBuilder::new(draft, pools);
        Panel::view(&model).build(&mut out).unwrap();
        out.finish().unwrap();
    };
    let dynamic = |draft: &mut DraftTree, pools: &mut ScenePools, fail: bool| {
        let mut out = ViewBuilder::new(draft, pools);
        let reader = |source: Source| {
            if fail && source.address() == WARNING.address() {
                None
            } else {
                read(&model, source)
            }
        };
        let values = OutputValues::new(&reader);
        let result = out.root(ROOT, FILL, |ui| {
            ui.output(CONTROL, NodeProps::new(), values, &VALUE)?;
            ui.output(READOUT, NodeProps::new(), values, &COLORS)
        });
        assert_eq!(
            result,
            if fail {
                Err(BuildError::InvalidRange)
            } else {
                Ok(())
            }
        );
        assert_eq!(out.finish(), result);
    };
    fn programs(draft: &DraftTree, expected: &[&Output], registered: bool) {
        assert_eq!(draft.property_count, expected.len());
        for (i, wanted) in expected.iter().enumerate() {
            let found = draft.output_program(i);
            if registered && i < liuli::core::scene::LOCAL_PROPERTIES {
                let found = found.expect("missing registered property");
                assert_eq!(
                    (found.kind(), found.sources(), found.uses_palette()),
                    (wanted.kind(), wanted.sources(), wanted.uses_palette())
                );
            } else {
                assert!(found.is_none());
            }
        }
        assert!(draft.output_program(expected.len()).is_none());
    }

    fixed(&mut draft, &mut pools);
    let fixed_registered = draft.output_program(0).is_some();
    programs(&draft, &[&TEXT, &COLORS, &VALUE], fixed_registered);
    dynamic(&mut draft, &mut pools, false);
    let dynamic_registered = draft.output_program(0).is_some();
    programs(&draft, &[&VALUE, &COLORS], dynamic_registered);

    // A legacy property has a journal entry but no standalone output program.
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    out.root(ROOT, FILL, |ui| ui.label(READOUT, Props::new().text("old")))
        .unwrap();
    Properties::text(&mut out, READOUT, format_args!("new")).unwrap();
    out.finish().unwrap();
    assert_eq!(draft.property_count, 1);
    assert!(draft.output_program(0).is_none());
    assert!(draft.output_program(1).is_none());

    dynamic(&mut draft, &mut pools, true);
    programs(&draft, &[&VALUE], dynamic_registered);

    // A user emitter can fail even after its sink has recorded a property.
    const LATE_ERROR: Output =
        Output::fixed_range(NodeKind::Slider, LEVEL.mask(), |_, _, key, mut out| {
            out.slider(key, 23)?;
            Err(BuildError::InvalidRange)
        });
    fixed_page! {
        static PARTIAL = [
            PageNode::root(ROOT, FILL),
            PageNode::leaf(READOUT, ROOT, Props::<Label>::new().text(&TEXT).fixed()),
            PageNode::leaf(
                CONTROL,
                ROOT,
                Props::<Slider>::new().value(&LATE_ERROR).fixed(),
            ),
        ];
    }
    struct Partial;
    impl App for Partial {
        type Model = Model;
        type ViewState = ();
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            read,
            &PARTIAL,
            |_, _, _| {},
        ));
        fn on_action(_: &Model, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    assert_eq!(
        Partial::view(&model).build(&mut out),
        Err(BuildError::InvalidRange)
    );
    assert_eq!(out.finish(), Err(BuildError::InvalidRange));
    programs(&draft, &[&TEXT], fixed_registered);

    fixed(&mut draft, &mut pools);
    programs(&draft, &[&TEXT, &COLORS, &VALUE], fixed_registered);
    draft.reset();
    assert!(draft.output_program(0).is_none());
}

#[test]
fn typed_root_column_and_button_keep_content_and_input_when_the_theme_is_applied() {
    use liuli::core::{node::ScenePools, view::DraftTree};
    use liuli_widgets::{ButtonVariant, Theme};

    struct Screen;
    fixed_page! {
        static CONTROLS = [
            PageNode::root(ROOT, Props::new().bg(QUIET)),
            PageNode::column(COLUMN, ROOT, Props::new().gap(3).justify(Justify::Center)),
            PageNode::leaf(CONTROL, COLUMN,
                Props::<Button>::new().text("Apply").focusable(false).enabled(false).fixed()),
        ];
    }
    impl App for Screen {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<(), ()>> = Some(OutputView::fixed(
            layout_inputs!([], ()),
            |_, _| None,
            &CONTROLS,
            |_, _, style| match style {
                PageStyle::Root(mut root) => root.bg(ALERT),
                PageStyle::Column(mut column) => column.padding(EdgeInsets::all(2)),
                PageStyle::Button(mut button) => {
                    Theme::DARK.style_button(&mut button, ButtonVariant::Primary);
                    button.size(Length::Px(41), Length::Px(13));
                }
                _ => panic!("unexpected control"),
            },
        ));
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&()).build(&mut view).unwrap();
    view.finish().unwrap();
    assert_eq!(draft.nodes[0].props.bg(), Some(ALERT));
    assert_eq!(draft.nodes[1].props.justify(), Justify::Center);
    assert_eq!(draft.nodes[1].props.gap, 3);
    assert_eq!(draft.nodes[1].props.padding, EdgeInsets::all(2));
    assert_eq!(draft.nodes[2].props.text(), TextRef::Static("Apply"));
    assert_eq!(draft.nodes[2].props.bg(), Some(Theme::DARK.surface_alt));
    assert_eq!(draft.nodes[2].props.width_len(), Length::Px(41));
    assert_eq!(draft.nodes[2].props.height_len(), Length::Px(13));
    assert!(!draft.nodes[2].props.focusable());
    assert!(!draft.nodes[2].props.enabled());

    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    view.root(ROOT, Props::new(), |ui| {
        ui.column(COLUMN, Props::new().gap(4), |ui| {
            ui.button(CONTROL, Props::new().text("Go"))
        })
    })
    .unwrap();
    view.finish().unwrap();
    assert_eq!(draft.nodes[1].props.gap, 4);
    assert!(draft.nodes[2].props.focusable());
    assert!(draft.nodes[2].props.clickable());
    assert_eq!(draft.nodes[2].props.text(), TextRef::Static("Go"));

    // Each constructor can infer its own default properties.
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    view.root(ROOT, Default::default(), |ui| {
        ui.column(COLUMN, Default::default(), |ui| {
            ui.button(CONTROL, Default::default())
        })
    })
    .unwrap();
    view.finish().unwrap();
}

#[test]
fn a_page_can_use_keys_from_a_type_or_module_with_its_own_name() {
    struct Status {}
    impl Status {
        const ROOT: Key = Key(1);
    }
    mod detail {
        pub const ROOT: super::Key = super::Key(2);
    }
    const COUNT: Key = Key(3);
    fixed_page! {
        #[allow(non_upper_case_globals)]
        static Status = [
            PageNode::root(Status::ROOT, Props::new()),
            PageNode::column(COUNT, Status::ROOT, Props::new()),
        ];
    }
    fixed_page! {
        #[allow(non_upper_case_globals)]
        static detail = [PageNode::root(detail::ROOT, Props::new())];
    }
    let _ = (&Status, &detail);
}

#[test]
fn a_dynamic_container_rejects_a_second_root_before_building_its_children() {
    use liuli::core::{node::ScenePools, view::DraftTree};

    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut builder = ViewBuilder::new(&mut draft, &mut pools);
    let result = builder.root(ROOT, Props::new(), |ui| {
        ui.container(COLUMN, NodeKind::Root, NodeProps::new(), |_| {
            panic!("nested root mounted")
        })
    });
    assert_eq!(result, Err(BuildError::MultipleRoots));
    assert_eq!(builder.operation_key(), Some(COLUMN));
    assert_eq!(builder.finish(), result);
}
