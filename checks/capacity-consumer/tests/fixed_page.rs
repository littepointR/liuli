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
    static THEME_SELECTIONS: Cell<usize> = const { Cell::new(0) };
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
    pub(crate) static PAGE = root(ROOT).size(Length::Fill(1), Length::Fill(1)) {
        node(COLUMN, NodeKind::Column, RAW_STYLE) {
            label(READOUT)
                .size(Length::Px(80), Length::Px(18))
                .max_lines(1)
                .text(&TEXT)
                .palette(&COLORS);
            slider(CONTROL)
                .size(Length::Px(80), Length::Px(16))
                .range(0, 100, 1)
                .value(&VALUE);
        }
    };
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
        |_| {
            THEME_SELECTIONS.set(THEME_SELECTIONS.get() + 1);
            &()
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
    THEME_SELECTIONS.set(0);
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
    assert_eq!(THEME_SELECTIONS.get(), 1, "select the theme once per mount");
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
            assert_eq!(THEME_SELECTIONS.get(), 1, "fixed page remounted");
        } else {
            assert!(THEME_SELECTIONS.get() > 1, "missing full reconstruction");
        }
    }
}

// The final binding belongs to a separate input and sits beyond the first
// subscriber word. Unbound buttons are interleaved with the bound controls.
#[test]
fn repeated_controls_route_the_last_binding_across_a_word_boundary() {
    const GROUPS: usize = 6;
    const N: usize = 1 + GROUPS * 6 + 6;
    thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
    const COLD: Source<i16> = Source::new(1);
    const HOT: Source<i16> = Source::new(31);
    const COLD_VALUE: Output = Output::slider(COLD);
    const HOT_VALUE: Output = Output::slider(HOT);
    fixed_page! {
        static MANY = root(Key(0)).size(Length::Fill(1), Length::Fill(1)) {
            repeat(group, GROUPS) {
                repeat(offset, 5) {
                    slider(Key(199 - (6 * group + offset) as u32))
                        .size(Length::Px(80), Length::Px(8)).value(&COLD_VALUE);
                }
                button(Key(194 - (6 * group) as u32));
            }
            repeat(offset, 6) {
                slider(Key(199 - (6 * GROUPS + offset) as u32))
                    .size(Length::Px(80), Length::Px(8))
                    .value(if offset == 5 { &HOT_VALUE } else { &COLD_VALUE });
            };
        };
    }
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
            |_| {
                BUILDS.set(BUILDS.get() + 1);
                &()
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
        && liuli::core::scene::LOCAL_PROPERTIES >= N - 1 - GROUPS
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
        static PARTIAL = root(ROOT).size(Length::Fill(1), Length::Fill(1)) {
            label(READOUT).text(&TEXT);
            slider(CONTROL).value(&LATE_ERROR);
        };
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
            |_| &(),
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
    use liuli_widgets::{ButtonVariant, Theme, ThemePreset};

    struct Screen;
    const INDUSTRIAL: Theme = Theme::preset(ThemePreset::Industrial, true);
    fixed_page! {
        static CONTROLS = root(ROOT).bg(QUIET) {
            column(COLUMN).gap(3).justify(Justify::Center).padding(EdgeInsets::all(2)) {
                button(CONTROL).variant(ButtonVariant::Primary).text("Apply")
                    .size(Length::Px(41), Length::Px(13)).padding(EdgeInsets::ZERO)
                    .focusable(false).enabled(false);
                column(Key(20)) {}
                label(READOUT).text("Status").fg(NodeProps::new().fg);
            }
            slider(Key(21)).range(-10, 10, 2).value(4);
            button(Key(22)).variant(ButtonVariant::Danger).text("Delete");
        };
    }
    impl App for Screen {
        type Model = bool;
        type ViewState = bool;
        type Msg = ();
        const OUTPUT_VIEW: Option<OutputView<bool, bool>> = Some(OutputView::fixed(
            layout_inputs!([light = WARNING], light),
            |light, _| Some(SourceValue::scalar(light)),
            &CONTROLS,
            |light| if *light { &Theme::LIGHT } else { &INDUSTRIAL },
        ));
        fn update(light: &mut bool, _: (), _: InstantMs) -> Change {
            *light = !*light;
            Change::Sources(WARNING.mask())
        }
        fn on_action(_: &bool, _: UiAction) -> Option<()> {
            None
        }
    }
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&true).build(&mut view).unwrap();
    view.finish().unwrap();
    let links: Vec<_> = draft.nodes[..usize::from(draft.count)]
        .iter()
        .map(|node| (node.key, node.parent.get(), node.next_sibling.get()))
        .collect();
    assert_eq!(
        links,
        [
            (ROOT, None, None),
            (COLUMN, Some(0), Some(5)),
            (CONTROL, Some(1), Some(3)),
            (Key(20), Some(1), Some(4)),
            (READOUT, Some(1), None),
            (Key(21), Some(0), Some(6)),
            (Key(22), Some(0), None),
        ]
    );
    assert_eq!(draft.nodes[0].props.bg(), Some(QUIET));
    assert_eq!(draft.nodes[1].props.justify(), Justify::Center);
    assert_eq!(draft.nodes[1].props.gap, 3);
    assert_eq!(draft.nodes[1].props.padding, EdgeInsets::all(2));
    assert_eq!(draft.nodes[2].props.text(), TextRef::Static("Apply"));
    assert_eq!(draft.nodes[2].props.bg(), Some(Theme::LIGHT.surface_alt));
    assert_eq!(draft.nodes[2].props.padding, EdgeInsets::ZERO);
    assert_eq!(draft.nodes[3].props.padding, EdgeInsets::ZERO);
    assert_ne!(Theme::LIGHT.text, NodeProps::new().fg);
    assert_eq!(draft.nodes[4].props.fg, NodeProps::new().fg);
    assert_eq!(draft.nodes[5].props.fg, Theme::LIGHT.colors.knob);
    assert_eq!(draft.nodes[5].props.value, 4);
    assert_eq!(draft.nodes[6].props.bg(), Some(Theme::LIGHT.danger));
    assert_eq!(draft.nodes[2].props.width_len(), Length::Px(41));
    assert_eq!(draft.nodes[2].props.height_len(), Length::Px(13));
    assert!(!draft.nodes[2].props.focusable());
    assert!(!draft.nodes[2].props.enabled());

    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&false).build(&mut view).unwrap();
    view.finish().unwrap();
    assert_eq!(draft.nodes[0].props.bg(), Some(QUIET));
    assert_eq!(draft.nodes[2].props.padding, EdgeInsets::ZERO);
    assert_eq!(draft.nodes[4].props.fg, NodeProps::new().fg);
    assert_eq!(draft.nodes[5].props.accent, INDUSTRIAL.accent);
    assert_eq!(draft.nodes[6].props.bg(), Some(INDUSTRIAL.danger));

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
        static Status = root(Status::ROOT) { column(COUNT) {} };
    }
    fixed_page! {
        #[allow(non_upper_case_globals)]
        static detail = root(detail::ROOT) {};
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
