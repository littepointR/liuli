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
    parts: ProgressBar::parts()
        .indicator(PartStyle::new().solid(QUIET))
        .resolved(),
    text: TextRef::Static("Meter"),
    letter_spacing: -1,
    smooth_corners: true,
    ..NodeProps::new().size(Length::Fill(1), Length::Fill(1))
};
fixed_page! {
    pub(crate) page PAGE(ROOT) {
        Native(COLUMN) {
            kind: NodeKind::Column;
            props: RAW_STYLE;
            Label(READOUT) {
                width: Px(80);
                height: Px(18);
                max_lines: 1;
                text: &TEXT;
                palette: &COLORS;
            }
            Slider(CONTROL) {
                width: Px(80);
                height: Px(16);
                range: 0..=100;
                value: &VALUE;
            }
        }
    }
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
        page MANY(Key(0)) {
            for group in 0..GROUPS {
                for offset in 0..5 {
                    Slider(Key(199 - (6 * group + offset) as u32)) {
                        width: Px(80);
                        height: Px(8);
                        value: &COLD_VALUE;
                    }
                }
                Button(Key(194 - (6 * group) as u32)) {}
            }
            for offset in 0..6 {
                Slider(Key(199 - (6 * GROUPS + offset) as u32)) {
                    width: Px(80);
                    height: Px(8);
                    value: if offset == 5 { &HOT_VALUE } else { &COLD_VALUE };
                }
            }
        }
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
        page PARTIAL(ROOT) {
            Label(READOUT) { text: &TEXT; }
            Slider(CONTROL) { value: &LATE_ERROR; }
        }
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
    use liuli_widgets::{Theme, ThemePreset};

    struct Screen;
    output_sources! { struct Fields for Model { Warning: bool => warning, Level: i16 => level } }
    const INDUSTRIAL: Theme = Theme::preset(ThemePreset::Industrial, true);
    fixed_page! {
        page CONTROLS(ROOT) {
            inputs: Fields;
            theme: match (warning, level) {
                (true, _) => Theme::LIGHT,
                (false, v) if v == 0 => Theme::DARK,
                _ => INDUSTRIAL,
            };
            bg: QUIET;
            Column(COLUMN) {
                gap: 3;
                justify: Justify::Center;
                padding: EdgeInsets::all(2);
                Button(CONTROL) {
                    variant: Primary;
                    text: "Apply";
                    width: Px(41);
                    height: Px(13);
                    padding: 0;
                    focusable: false;
                    enabled: false;
                }
                Column(Key(20)) {}
                Label(READOUT) {
                    text: "{{{level:02}}} {warning}";
                    fg: NodeProps::new().fg;
                }
            }
            Slider(Key(21)) {
                range: -10..=10;
                step: 2;
                value: 4;
            }
            Button(Key(22)) {
                    variant: Danger;
                    text: "Delete";
                    activated => ();
            }
        }
    }
    impl App for Screen {
        type Model = Model;
        type Msg = ();
        CONTROLS!();
        fn update(model: &mut Model, _: (), _: InstantMs) -> Change {
            Fields::Warning.set(model, !model.warning)
        }
    }
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    let mut model = Model {
        level: 9,
        warning: true,
    };
    Screen::view(&model).build(&mut view).unwrap();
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
    assert_eq!(pools.text_str(draft.nodes[4].props.text()), "{09} true");
    assert_eq!(draft.nodes[5].props.fg, Theme::LIGHT.colors.knob);
    assert_eq!(draft.nodes[5].props.value, 4);
    assert_eq!(draft.nodes[6].props.bg(), Some(Theme::LIGHT.danger));
    assert_eq!(draft.nodes[2].props.width_len(), Length::Px(41));
    assert_eq!(draft.nodes[2].props.height_len(), Length::Px(13));
    assert!(!draft.nodes[2].props.focusable());
    assert!(!draft.nodes[2].props.enabled());

    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    let msg = Screen::on_action(
        &model,
        UiAction {
            key: Key(22),
            kind: ActionKind::Activate,
        },
    )
    .unwrap();
    Screen::update(&mut model, msg, InstantMs(1));
    Screen::view(&model).build(&mut view).unwrap();
    view.finish().unwrap();
    assert_eq!(draft.nodes[0].props.bg(), Some(QUIET));
    assert_eq!(draft.nodes[2].props.padding, EdgeInsets::ZERO);
    assert_eq!(draft.nodes[4].props.fg, NodeProps::new().fg);
    assert_eq!(pools.text_str(draft.nodes[4].props.text()), "{09} false");
    assert_eq!(draft.nodes[5].props.accent, INDUSTRIAL.accent);
    assert_eq!(draft.nodes[6].props.bg(), Some(INDUSTRIAL.danger));

    Fields::Level.set(&mut model, 0);
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&model).build(&mut view).unwrap();
    view.finish().unwrap();
    assert_eq!(draft.nodes[5].props.accent, Theme::DARK.accent);
    assert_eq!(draft.nodes[6].props.bg(), Some(Theme::DARK.danger));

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
fn labels_resolve_their_declared_typography_from_the_page_theme() {
    use liuli_widgets::Theme;
    page! { page STATUS {
        theme: Theme::DARK;
        Column(Key(1)) {
            Label(Key(2)) { variant: Title; text: "Settings"; }
            Label(Key(3)) { variant: Caption; text: "Hold to select"; }
            Label(Key(4)) { text: "Ready"; }
            Label(Key(5)) { variant: Title; align_cross: Align::Start; text: "Top"; }
        }
    } }
    struct Screen;
    impl App for Screen {
        type Model = ();
        type Msg = ();
        STATUS!();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change { Change::Unchanged }
    }
    let mut draft = liuli::core::view::DraftTree::new();
    let mut pools = liuli::core::node::ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&()).build(&mut view).unwrap();
    view.finish().unwrap();
    for (index, expected) in [
        (2, Theme::DARK.title()),
        (3, Theme::DARK.caption()),
        (4, Theme::DARK.paragraph()),
    ] {
        assert_eq!(draft.nodes[index].props.font(), expected.font);
        assert_eq!(draft.nodes[index].props.fg, expected.fg);
        assert_eq!(draft.nodes[index].props.align_cross(), expected.align_cross);
    }
    assert_eq!(draft.nodes[5].props.align_cross(), Align::Start);
}

#[test]
fn a_threshold_theme_borrows_the_preset_and_only_remounts_on_crossing() {
    use liuli::core::props::{PageControl, PageTheme};
    use liuli_widgets::Theme;

    #[derive(Clone, Copy)]
    struct Preset(Theme);
    static LOW: Preset = Preset(Theme::DARK);
    static HIGH: Preset = Preset(Theme::LIGHT);
    thread_local! {
        static MOUNTS: Cell<usize> = const { Cell::new(0) };
        static COPIED: Cell<bool> = const { Cell::new(false) };
    }
    impl PageTheme for Preset {
        fn defaults(&self, control: PageControl) -> Option<NodeProps> {
            if control == PageControl::Root {
                MOUNTS.set(MOUNTS.get() + 1);
                COPIED.set(!core::ptr::eq(self, &LOW) && !core::ptr::eq(self, &HIGH));
            }
            self.0.defaults(control)
        }
    }
    struct Screen;
    output_sources! { struct Fields for Model { Level: i16 => level } }
    fixed_page! {
        page METER(ROOT) {
            inputs: Fields;
            theme: if level > 50 { HIGH } else { LOW };
            Slider(CONTROL) { width: Px(80); height: Px(16); value: level; }
        }
    }
    impl App for Screen {
        type Model = Model;
        type Msg = i16;
        METER!();
        fn update(model: &mut Model, level: i16, _: InstantMs) -> Change {
            Fields::Level.set(model, level)
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        Model {
            level: 40,
            warning: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 64),
        InstantMs(0),
    )
    .unwrap();
    let routed = option_env!("LIULI_OUTPUT_ROUTE_MODES") != Some("0")
        && liuli::core::scene::LOCAL_PROPERTIES > 0
        && liuli::core::capacity::output_source_slot(Fields::Level.source().index()).is_some();
    for (time, level, crossed) in [(1, 45, false), (2, 55, true), (3, 70, false), (4, 50, true)] {
        let before = MOUNTS.get();
        engine.try_message(level, InstantMs(time), false).unwrap();
        let tree = engine.active_tree();
        assert_eq!(tree.node_by_key(CONTROL).unwrap().props.value, level);
        let theme = if level > 50 { &HIGH } else { &LOW };
        assert_eq!(
            tree.node_by_key(ROOT).unwrap().props.bg(),
            Some(theme.0.background)
        );
        if routed {
            assert_eq!(MOUNTS.get() != before, crossed, "remount at {level}");
        }
        assert!(!COPIED.get(), "mounted a copy of the preset");
    }
}

#[test]
fn a_model_owned_theme_is_borrowed_and_its_changes_remount() {
    use liuli::core::props::{PageControl, PageTheme};
    struct Ink(Rgb565);
    impl PageTheme for Ink {
        fn defaults(&self, control: PageControl) -> Option<NodeProps> {
            (control == PageControl::Root).then(|| NodeProps::new().bg(self.0))
        }
    }
    struct Data {
        ink: Ink,
        level: i16,
    }
    output_sources! { struct Fields for Data { Ink: [Ink] => ink, Level: i16 => level } }
    fixed_page! {
        page TINT(ROOT) {
            inputs: Fields;
            theme: ink;
            Slider(CONTROL) { value: level; }
        }
    }
    struct Screen;
    impl App for Screen {
        type Model = Data;
        type Msg = Rgb565;
        TINT!();
        fn update(model: &mut Data, color: Rgb565, _: InstantMs) -> Change {
            Fields::Ink.edit(model, |ink| {
                ink.0 = color;
                true
            })
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Screen>::new_in_place(
        &mut storage,
        Data {
            ink: Ink(ALERT),
            level: 2,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 100, 64),
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(ROOT).unwrap().props.bg(),
        Some(ALERT)
    );
    engine.try_message(QUIET, InstantMs(1), false).unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(ROOT).unwrap().props.bg(),
        Some(QUIET)
    );
}

#[test]
fn generated_events_target_the_repeated_instance_and_colors_read_typed_fields() {
    use liuli::core::{node::ScenePools, view::DraftTree};
    struct Data {
        first: bool,
        ink: Rgb565,
        colors: Palette,
        dim: bool,
        other: i16,
    }
    output_pages! {
        struct Pages for Data {
            match |m| m.first {
                true => Fields { Ink: Rgb565 => ink, Colors: [Palette] => colors, Dim: bool => dim },
                false => Other { Other: i16 => other },
            }
        }
    }
    #[derive(Debug, PartialEq)]
    enum Msg {
        Select(usize),
        Adjust(usize, i16),
    }
    struct Screen;
    fixed_page! {
        page ROWS {
            inputs: Fields;
            Column(Key(u32::MAX)) {
                for event in 0..2 {
                    Button {
                        fg: if dim { QUIET } else { ink };
                        activated => Msg::Select(event);
                    }
                    Slider {
                        changed(v) => Msg::Adjust(event, v);
                        palette: colors;
                    }
                }
            }
        }
    }
    impl App for Screen {
        type Model = Data;
        type Msg = Msg;
        ROWS!();
        fn update(_: &mut Data, _: Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
    }
    let data = Data {
        first: true,
        ink: ALERT,
        dim: false,
        other: 0,
        colors: Palette {
            foreground: QUIET,
            background: Some(ALERT),
            accent: QUIET,
        },
    };
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut builder = ViewBuilder::new(&mut draft, &mut pools);
    Screen::view(&data).build(&mut builder).unwrap();
    builder.finish().unwrap();
    for i in 0..2 {
        let button = &draft.nodes[2 + i * 2];
        let slider = &draft.nodes[3 + i * 2];
        let action = |key, kind| Screen::on_action(&data, UiAction { key, kind });
        assert_eq!(button.props.fg, ALERT);
        assert_eq!(slider.props.bg(), Some(ALERT));
        assert_eq!(slider.props.accent, QUIET);
        assert_eq!(
            action(button.key, ActionKind::Activate),
            Some(Msg::Select(i))
        );
        assert_eq!(
            action(slider.key, ActionKind::SetValue(9)),
            Some(Msg::Adjust(i, 9))
        );
        assert_eq!(action(slider.key, ActionKind::Activate), None);
    }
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
        page Status(Status::ROOT) {
            Column(COUNT) {}
        }
    }
    fixed_page! {
        #[allow(non_upper_case_globals)]
        page detail(detail::ROOT) {}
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

#[test]
fn direct_page_outputs_evaluate_each_subscriber_once_per_batch() {
    use liuli::prelude::*;

    #[derive(Default)]
    struct Inputs { level: i16, target: i16, hidden: i16 }
    output_sources! { struct Fields for Inputs {
        Level: i16 => level, Target: i16 => target, Hidden: i16 => hidden,
    } }
    page! { page READOUT {
        inputs: Fields;
        Row {
            Label(Key(31)) { text: "{level}/{target}"; }
            ProgressBar(Key(32)) { value: level; }
        }
    } }

    #[derive(Default)]
    struct Capture { text: Vec<(Key, String)>, bars: Vec<(Key, i16)> }
    impl Properties for Capture {
        fn text(&mut self, key: Key, text: core::fmt::Arguments<'_>) -> Result<(), BuildError> {
            self.text.push((key, text.to_string()));
            Ok(())
        }
        fn progress(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
            self.bars.push((key, value));
            Ok(())
        }
    }

    let model = Inputs { level: 45, target: 100, hidden: 7 };
    let read = |source| Fields::read(&model, source);
    let plan = READOUT.outputs();
    assert_eq!(plan.targets::<1>(NodeKind::Label), [Key(31)]);
    assert_eq!(plan.targets::<1>(NodeKind::ProgressBar), [Key(32)]);
    assert_eq!(plan.target_count(NodeKind::Button), 0);
    let mut sent = Capture::default();
    let values = OutputValues::new(&read);
    plan.write(Fields::Hidden.source().mask(), values, &mut sent).unwrap();
    assert!(sent.text.is_empty() && sent.bars.is_empty());
    plan.write(Fields::Level.source().mask() | Fields::Target.source().mask(), values, &mut sent).unwrap();
    assert_eq!(sent.text, [(Key(31), "45/100".into())]);
    assert_eq!(sent.bars, [(Key(32), 45)]);
}
