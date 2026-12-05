use super::*;

pub const LABEL: Key = Key(3);
pub const COUNT: usize = 256;
pub const WIDE_NODES: usize = COUNT + 3;

pub const fn bounds(index: usize) -> NumericRange {
    NumericRange {
        min: -1 - index as i16,
        max: 185 + index as i16,
        step: 1 + (index % 4) as i16,
    }
}

pub const fn key(index: usize) -> Key {
    if index == 0 {
        FIRST
    } else if index == COUNT - 1 {
        SECOND
    } else {
        Key(1000 + index as u32)
    }
}

fixed_page! {
    page WIDE(Key(1)) {
        Column(Key(2)) {
            width: Fill;
            height: Fill;
            Label(LABEL) {
                visible: false;
                text: "range";
            }
            Slider(FIRST) {
                width: Px(100);
                height: Px(20);
                focusable: true;
                range: bounds(0).min..=bounds(0).max;
                step: bounds(0).step;
                value: &FIRST_OUTPUT;
            }
            for i in 0..COUNT - 2 {
                Slider(key(i + 1)) {
                    visible: false;
                    range: bounds(i + 1).min..=bounds(i + 1).max;
                    step: bounds(i + 1).step;
                }
            }
            Slider(SECOND) {
                width: Px(100);
                height: Px(20);
                focusable: true;
                range: bounds(COUNT - 1).min..=bounds(COUNT - 1).max;
                step: bounds(COUNT - 1).step;
                value: &SECOND_OUTPUT;
            }
        }
    }
}

pub struct Wide;
impl App for Wide {
    type Model = [i16; 2];
    type ViewState = ();
    type Msg = (usize, i16);
    const OUTPUT_VIEW: Option<OutputView<Self::Model, ()>> = Some(OutputView::fixed(
        layout_inputs!([], ()),
        read,
        &WIDE,
        |_| &(),
    ));
    fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        Panel::<false>::update(m, msg, now)
    }
    fn on_action(m: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Panel::<false>::on_action(m, action)
    }
}
