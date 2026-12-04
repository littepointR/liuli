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

const fn nodes() -> [PageNode; WIDE_NODES] {
    let root = PageNode::root(Key(1), Props::new().size(Length::Fill(1), Length::Fill(1)));
    let mut nodes = [root; WIDE_NODES];
    nodes[1] = PageNode::column(
        Key(2),
        Key(1),
        Props::new().size(Length::Fill(1), Length::Fill(1)),
    );
    nodes[2] = PageNode::leaf(
        LABEL,
        Key(2),
        Props::<Label>::new().visible(false).text("range").fixed(),
    );
    let mut index = 0;
    while index < COUNT {
        let range = bounds(index);
        nodes[index + 3] = if index == 0 {
            slider(key(index), range, &FIRST_OUTPUT)
        } else if index == COUNT - 1 {
            slider(key(index), range, &SECOND_OUTPUT)
        } else {
            PageNode::leaf(
                key(index),
                Key(2),
                Props::<Slider>::new()
                    .visible(false)
                    .range(range.min, range.max, range.step)
                    .fixed(),
            )
        };
        index += 1;
    }
    nodes
}

fixed_page! { static WIDE = nodes(); }

pub struct Wide;
impl App for Wide {
    type Model = [i16; 2];
    type ViewState = ();
    type Msg = (usize, i16);
    const OUTPUT_VIEW: Option<OutputView<Self::Model, ()>> = Some(OutputView::fixed(
        layout_inputs!([], ()),
        read,
        &WIDE,
        |_, _, _| {},
    ));
    fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        Panel::<false>::update(m, msg, now)
    }
    fn on_action(m: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Panel::<false>::on_action(m, action)
    }
}
