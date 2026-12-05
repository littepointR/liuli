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

macro_rules! panel {
    ($name:ident, $first:ident, $second:ident) => {
        fixed_page! {
            page $name(Key(1)) {
                Column(Key(2)) {
                    width: Fill;
                    height: Fill;
                    for i in 0..NODES - 4 {
                        Label(Key(12 + i as u32)) {
                            visible: false;
                            font: FontId(6);
                            text: "reading";
                        }
                    }
                    Slider(FIRST) {
                        width: Px(100);
                        height: Px(20);
                        focusable: true;
                        range: $first.min..=$first.max;
                        step: $first.step;
                        value: &FIRST_OUTPUT;
                    }
                    Slider(SECOND) {
                        width: Px(100);
                        height: Px(20);
                        focusable: true;
                        range: $second.min..=$second.max;
                        step: $second.step;
                        value: &SECOND_OUTPUT;
                    }
                }
            }
        }
    };
}

panel!(FRONT, TEMPERATURE, SPEED);
panel!(BACK, SPEED, TEMPERATURE);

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
        OutputView::fixed(layout_inputs!([], ()), read, &BACK, |_| &())
    } else {
        OutputView::fixed(layout_inputs!([], ()), read, &FRONT, |_| &())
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
    page METER(Key(1)) {
        Native(FIRST) {
            kind: NodeKind::ProgressBar;
            props: NodeProps::new()
                .accent(INDICATOR)
                .size(Length::Px(100), Length::Px(12))
                .range(TEMPERATURE.min, TEMPERATURE.max, TEMPERATURE.step)
                .value(30);
        }
        Native(SECOND) {
            kind: NodeKind::Custom;
            props: NodeProps::new()
                .size(Length::Px(12), Length::Px(12))
                .range(SPEED.min, SPEED.max, SPEED.step);
        }
        Native(RANGED_BUTTON) {
            kind: NodeKind::Button;
            props: NodeProps::new()
                .ranged_value(true).range(SPEED.min, SPEED.max, SPEED.step);
        }
    }
}
impl App for Meter {
    type Model = ();
    type Msg = ();
    METER!();
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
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
