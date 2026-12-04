use liuli::prelude::*;
use liuli_widgets::bind;

const ROOT: Key = Key(10);
const LABEL: Key = Key(20);
output_sources! {struct Field for Model {
    Level: i16 => level,
    Color: Rgb565 => color,
}}
const FILL: Props<Root> = Props::new().size(Length::Fill(1), Length::Fill(1));
fixed_page! {
    static PAGE = [
        PageNode::root(ROOT, FILL),
        PageNode::leaf(
            LABEL,
            ROOT,
            Props::<Label>::new()
                .size(Length::Px(45), Length::Px(20))
                .text(bind!(Field::Level, "{:03}"))
                .fg(bind!(Field::Color))
                .fixed(),
        ),
    ];
}

#[derive(Clone, Copy, Debug)]
struct Model {
    level: i16,
    color: Rgb565,
    available: bool,
}

fn read(model: &Model, source: Source) -> Option<SourceValue<'_>> {
    if source.index() == Field::Color.source().index() && !model.available {
        None
    } else {
        Field::read(model, source)
    }
}

fn dynamic(_: &(), values: OutputValues<'_>, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
    out.root(ROOT, FILL, |ui| {
        // A failed second property must invalidate the candidate even when the
        // application handles the method's Result and proceeds to finish its view.
        let _ = ui.label(
            LABEL,
            Props::new()
                .size(Length::Px(45), Length::Px(20))
                .text(bind!(values, Field::Level, "{:03}"))
                .fg(bind!(values, Field::Color)),
        );
        Ok(())
    })
}

struct Panel<const FIXED: bool>;
impl<const FIXED: bool> App for Panel<FIXED> {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;
    const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(if FIXED {
        OutputView::fixed(layout_inputs!([], ()), read, &PAGE, |_, _, _| {})
    } else {
        OutputView::tracked(layout_inputs!([], ()), read, dynamic)
    });
    fn update(model: &mut Model, msg: Model, _: InstantMs) -> Change {
        *model = msg;
        Change::Sources(Field::Level.source().mask() | Field::Color.source().mask())
    }
    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }
}

fn verify<const FIXED: bool>() {
    let blue = Rgb565::new(0, 0, 31);
    let red = Rgb565::new(31, 0, 0);
    let mut store = Box::new(Storage::new());
    let mut engine = Engine::<Panel<FIXED>>::new_in_place(
        &mut store,
        Model {
            level: 17,
            color: blue,
            available: true,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 80, 40),
        InstantMs(0),
    )
    .unwrap();

    let failed = engine.try_message(
        Model {
            level: 73,
            color: red,
            available: false,
        },
        InstantMs(1),
        false,
    );
    assert!(
        failed.is_err(),
        "a partial property transaction was published"
    );
    assert_eq!(
        engine.build_failure(),
        Some((0, Some(LABEL), BuildError::InvalidRange))
    );
    let tree = engine.active_tree();
    let node = tree.node_by_key(LABEL).unwrap();
    assert_eq!(tree.text_str(node.props.text()), "017");
    assert_eq!(node.props.fg, blue);

    for (time, level, color, expected) in [(2, 61, red, "061"), (3, 29, blue, "029")] {
        engine
            .try_message(
                Model {
                    level,
                    color,
                    available: true,
                },
                InstantMs(time),
                false,
            )
            .unwrap();
        let tree = engine.active_tree();
        let node = tree.node_by_key(LABEL).unwrap();
        assert_eq!(tree.text_str(node.props.text()), expected);
        assert_eq!(node.props.fg, color);
    }
}

#[test]
fn failed_dynamic_second_binding_recovers() {
    verify::<false>();
}
#[test]
fn failed_fixed_second_binding_recovers() {
    verify::<true>();
}

#[test]
fn invalid_multiple_property_declaration_reports_its_first_leaf() {
    let mut draft = liuli::core::view::DraftTree::new();
    let mut pools = liuli::core::node::ScenePools::new();
    let mut out = ViewBuilder::new(&mut draft, &mut pools);
    let values = OutputValues::new(&|_| None);
    let result = out.root(ROOT, FILL, |ui| {
        let _ = ui.outputs(LABEL, NodeProps::new(), values, &[]);
        ui.outputs(Key(30), NodeProps::new(), values, &[])
    });
    assert_eq!(result, Err(BuildError::InvalidKind));
    assert_eq!(out.operation_key(), Some(LABEL));
    assert_eq!(out.finish(), Err(BuildError::InvalidKind));
}
