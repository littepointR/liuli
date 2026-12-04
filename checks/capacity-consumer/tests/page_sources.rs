use liuli::prelude::*;
use std::cell::Cell;

struct Model {
    first: bool,
    left: i16,
    right: i16,
    expanded: bool,
}
output_sources! { struct Shared for Model { Expanded: bool => expanded } }
output_pages! {
    struct Pages for Model {
        @shared Shared;
        @reserve 30;
        @layout bool = layout_inputs!([open = Shared::Expanded.source()], open);
        match |m| m.first {
            true => Left { Value: i16 => left },
            false => Right { Value: i16 => right },
        }
    }
}
thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
struct PagesApp<const WRONG: bool = false>;
#[derive(Debug)]
enum Msg {
    Left(i16),
    Right(i16),
    Expand,
    Switch,
    SwitchAndWrite(i16),
}
impl<const WRONG: bool> App for PagesApp<WRONG> {
    fn on_action(_: &Model, _: UiAction) -> Option<Msg> {
        None
    }
    type Model = Model;
    type Msg = Msg;
    type ViewState = (u8, bool);
    const OUTPUT_VIEW: Option<OutputView<Model, Self::ViewState>> =
        Some(OutputView::pages(Pages::read, build::<WRONG>));
    fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
        match msg {
            Msg::Expand => Shared::Expanded.set(m, !m.expanded),
            Msg::Left(v) => Left::Value.set(m, v),
            Msg::Right(v) => Right::Value.set(m, v),
            Msg::SwitchAndWrite(v) => {
                m.first = !m.first;
                if m.first {
                    Left::Value.set(m, v)
                } else {
                    Right::Value.set(m, v)
                }
            }
            Msg::Switch => {
                m.first = !m.first;
                Change::View
            }
        }
    }
}
const LEFT: Output = Output::slider(Left::Value.source());
const RIGHT: Output = Output::slider(Right::Value.source());
fn build<const WRONG: bool>(
    m: &Model,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    BUILDS.set(BUILDS.get() + 1);
    out.root(Key(1), Props::new(), |ui| {
        if m.expanded {
            ui.label(Key(3), Props::new().text(TextRef::Static("extra")))?;
        }
        ui.output(
            Key(2),
            NodeProps::new()
                .size(Length::Px(54), Length::Px(12))
                .range(0, 100, 1),
            values,
            if m.first || WRONG { &LEFT } else { &RIGHT },
        )
    })
}

#[test]
fn inactive_page_write_is_remembered_without_waking_the_mounted_alias() {
    assert_ne!(
        Left::Value.source().address(),
        Right::Value.source().address()
    );
    assert_eq!(Left::Value.source().mask(), 1 << 31);
    assert_eq!(Right::Value.source().mask(), 1 << 31);
    let mut storage = Box::new(Storage::new());
    let mut ui = Engine::<PagesApp>::new_in_place(
        &mut storage,
        Model {
            first: true,
            left: 10,
            right: 20,
            expanded: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 128, 64),
        InstantMs(0),
    )
    .unwrap();
    let read =
        |ui: &Engine<'_, '_, PagesApp>| ui.active_tree().node_by_key(Key(2)).unwrap().props.value;
    assert_eq!(read(&ui), 10);
    let initial = BUILDS.get();
    ui.try_message(Msg::Right(80), InstantMs(1), false).unwrap();
    assert_eq!(read(&ui), 10);
    assert_eq!(ui.model().right, 80);
    assert_eq!(ui.model().left, 10);
    assert_eq!(BUILDS.get(), initial);
    ui.try_message(Msg::Left(30), InstantMs(2), false).unwrap();
    assert_eq!(read(&ui), 30);
    assert_eq!(BUILDS.get(), initial);
    ui.try_message(Msg::Switch, InstantMs(3), false).unwrap();
    assert_eq!(read(&ui), 80);
    ui.try_message(Msg::Left(23), InstantMs(4), false).unwrap();
    assert_eq!(read(&ui), 80);
    let before = BUILDS.get();
    // An active field publishes a Sources change across navigation, even if
    // the old and new pages would present the same scalar and control key.
    ui.try_message(Msg::SwitchAndWrite(80), InstantMs(5), false)
        .unwrap();
    assert_eq!(read(&ui), 80);
    assert!(BUILDS.get() > before);
    let before = BUILDS.get();
    ui.try_message(Msg::Expand, InstantMs(6), false).unwrap();
    assert!(ui.active_tree().node_by_key(Key(3)).is_some());
    assert!(BUILDS.get() > before);
}
#[test]
fn switching_to_a_page_with_its_existing_value_mounts_it_once() {
    let mut storage = Box::new(Storage::new());
    let mut ui = Engine::<PagesApp>::new_in_place(
        &mut storage,
        Model {
            first: true,
            left: 10,
            right: 20,
            expanded: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 128, 64),
        InstantMs(0),
    )
    .unwrap();
    let before = BUILDS.get();
    ui.try_message(Msg::SwitchAndWrite(20), InstantMs(1), false)
        .unwrap();
    assert!(!ui.model().first);
    assert_eq!(
        ui.active_tree().node_by_key(Key(2)).unwrap().props.value,
        20
    );
    assert_eq!(BUILDS.get(), before + 1);
}

#[test]
fn cross_page_alias_is_rejected_even_for_identical_types_and_slots() {
    let mut storage = Box::new(Storage::new());
    let attempt = Engine::<PagesApp<true>>::new_in_place(
        &mut storage,
        Model {
            first: false,
            left: 22,
            right: 83,
            expanded: false,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 128, 64),
        InstantMs(0),
    );
    assert!(matches!(attempt, Err(BuildError::InvalidRange)));
}

#[test]
fn shared_groups_compose_in_either_order_and_own_their_projections() {
    struct Pair {
        active: bool,
        value: i16,
        extra: i16,
        local: i16,
    }
    output_sources! { struct A for Pair {
        Active: bool => active, Value: i16 => value, Sign: i16 => value @ |v| *v >= 0,
    } }
    output_sources! { struct B for Pair { @start A::END; Extra: i16 => extra } }
    output_pages! { struct Registry for Pair {
        @shared B, A;
        match |m| m.active { true => Page { Local: i16 => local } }
    } }
    let mut model = Pair {
        active: true,
        value: 3,
        extra: 9,
        local: 2,
    };
    assert_eq!(Page::Local.source().index(), B::END as usize);
    assert_eq!(
        Registry::read(&model, B::Extra.source()).unwrap().key(),
        Some(9)
    );
    let change = A::Value.set(&mut model, 12);
    assert_eq!(
        change,
        Change::Sources(A::Sign.source().mask() | A::Value.source().mask())
    );
    assert_eq!(
        Registry::read(&model, A::Value.source()).unwrap().key(),
        Some(12)
    );
    assert_eq!(
        Registry::read(&model, Page::Local.source()).unwrap().key(),
        Some(2)
    );
}
