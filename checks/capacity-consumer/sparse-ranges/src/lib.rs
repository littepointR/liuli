//! An independent product with many text nodes and two page-local ranges.
use liuli::{core::view::NumericRange, prelude::*};

#[cfg(feature = "many-ranges")]
pub mod wide;

pub const FIRST: Key = Key(300);
pub const SECOND: Key = Key(301);
pub const NODES: usize = 104;
pub const TEMPERATURE: NumericRange = NumericRange {
    min: -20,
    max: 80,
    step: 5,
};
pub const SPEED: NumericRange = NumericRange {
    min: 1,
    max: 9,
    step: 2,
};
const FIRST_VALUE: Source<i16> = Source::new(2);
const SECOND_VALUE: Source<i16> = Source::new(10);
const FIRST_OUTPUT: Output = Output::slider(FIRST_VALUE);
const SECOND_OUTPUT: Output = Output::slider(SECOND_VALUE);

const fn slider(key: Key, range: NumericRange, output: &'static Output) -> PageNode {
    PageNode::leaf(
        key,
        Key(2),
        Props::<Slider>::new()
            .size(Length::Px(100), Length::Px(20))
            .focusable(true)
            .range(range.min, range.max, range.step)
            .value(output)
            .fixed(),
    )
}

const fn page_nodes(first: NumericRange, second: NumericRange) -> [PageNode; NODES] {
    let root = PageNode::root(Key(1), Props::new().size(Length::Fill(1), Length::Fill(1)));
    let mut nodes = [root; NODES];
    nodes[1] = PageNode::column(
        Key(2),
        Key(1),
        Props::new().size(Length::Fill(1), Length::Fill(1)),
    );
    let mut i = 2;
    while i < NODES - 2 {
        nodes[i] = PageNode::leaf(
            Key(i as u32 + 10),
            Key(2),
            Props::<Label>::new()
                .visible(false)
                .font(FontId(6))
                .text("reading")
                .fixed(),
        );
        i += 1;
    }
    nodes[NODES - 2] = slider(FIRST, first, &FIRST_OUTPUT);
    nodes[NODES - 1] = slider(SECOND, second, &SECOND_OUTPUT);
    nodes
}

fixed_page! { static FRONT = page_nodes(TEMPERATURE, SPEED); }
fixed_page! { static BACK = page_nodes(SPEED, TEMPERATURE); }

fn read(m: &[i16; 2], field: Source) -> Option<SourceValue<'_>> {
    if field.index() == FIRST_VALUE.index() {
        Some(SourceValue::scalar(&m[0]))
    } else if field.index() == SECOND_VALUE.index() {
        Some(SourceValue::scalar(&m[1]))
    } else {
        None
    }
}

pub struct Panel<const REVERSED: bool>;
impl<const REVERSED: bool> App for Panel<REVERSED> {
    type Model = [i16; 2];
    type Msg = (usize, i16);
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Self::Model, ()>> = Some(if REVERSED {
        OutputView::fixed(layout_inputs!([], ()), read, &BACK, |_, _, _| {})
    } else {
        OutputView::fixed(layout_inputs!([], ()), read, &FRONT, |_, _, _| {})
    });
    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        let ActionKind::SetValue(v) = action.kind else {
            return None;
        };
        match action.key {
            FIRST => Some((0, v)),
            SECOND => Some((1, v)),
            _ => None,
        }
    }
    fn update(m: &mut Self::Model, (i, v): Self::Msg, _: InstantMs) -> Change {
        m[i] = v;
        Change::Sources([FIRST_VALUE, SECOND_VALUE][i].mask())
    }
}

/// Switch between the two declared panel topologies in one retained tree.
pub struct SwitchingPanel;
impl App for SwitchingPanel {
    type Model = (bool, [i16; 2]);
    type ViewState = Self::Model;
    type Msg = bool;

    fn view(model: &Self::Model) -> impl Scene<Self::ViewState> {
        property_scene(
            *model,
            |(back, values), out| {
                if *back {
                    Panel::<true>::view(values).build(out)
                } else {
                    Panel::<false>::view(values).build(out)
                }
            },
            |_| Ok(()),
        )
    }

    fn update(model: &mut Self::Model, back: bool, _: InstantMs) -> Change {
        model.0 = back;
        Change::View
    }
    fn on_action(_: &Self::Model, _: UiAction) -> Option<bool> {
        None
    }
}

pub struct Meter;
pub const INDICATOR: Rgb565 = Rgb565::new(29, 3, 17);
pub const RANGED_BUTTON: Key = Key(302);
pub const CUSTOM_INK: Rgb565 = Rgb565::new(2, 49, 3);
fixed_page! {
    static METER = [
        PageNode::root(Key(1), Props::new().size(Length::Fill(1), Length::Fill(1))),
        PageNode::child(FIRST, Key(1), NodeKind::ProgressBar, NodeProps::new()
            .size(Length::Px(100), Length::Px(12))
            .range(TEMPERATURE.min, TEMPERATURE.max, TEMPERATURE.step)
            .value(30)),
        PageNode::child(SECOND, Key(1), NodeKind::Custom, NodeProps::new()
            .size(Length::Px(12), Length::Px(12))
            .range(SPEED.min, SPEED.max, SPEED.step)),
        PageNode::child(RANGED_BUTTON, Key(1), NodeKind::Button, NodeProps::new()
            .ranged_value(true).range(SPEED.min, SPEED.max, SPEED.step)),
    ];
}
impl App for Meter {
    type Model = ();
    type ViewState = ();
    type Msg = ();
    const OUTPUT_VIEW: Option<OutputView<(), ()>> = Some(OutputView::fixed(
        layout_inputs!([], ()),
        |_, _| None,
        &METER,
        |_, _, style| {
            if let PageStyle::Other(NodeKind::ProgressBar, mut bar) = style {
                bar.accent(INDICATOR);
            }
        },
    ));
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
    fn paint_model(
        _: &(),
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        assert_eq!(key, SECOND);
        assert_eq!(
            (props.min, props.max, props.step),
            (SPEED.min, SPEED.max, SPEED.step)
        );
        canvas.circle(Point::new(4, 4), 3, Some(CUSTOM_INK), None, 0)
    }
}
