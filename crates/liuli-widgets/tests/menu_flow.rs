#![cfg(feature = "mono")]

use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame, MonoInk, changed_columns};
use liuli_widgets::{
    Menu, MenuItem, MenuOutcome,
    flow::{
        Control, FlowItem, FlowLayout, FlowValues,
        mono::{MonoPage, MonoStyle},
    },
};

#[test]
fn narrow_menu_can_reverse_an_unfinished_page_and_restore_stable_focus() {
    let children = [MenuItem::action(9, "Changed label", 9u8)];
    let root = [
        MenuItem {
            enabled: false,
            ..MenuItem::action(2, "Skip", 2)
        },
        MenuItem::branch(4, "Settings", &children),
        MenuItem::action(6, "Reset", 6),
    ];
    let menu = Menu::<_, 3, 40, 10>::new(Key(12), &root, "<");
    let bounds = Rect::new(5, 4, 37, 22);
    const LAYOUT: FlowLayout<2> = FlowLayout::new([
        FlowItem::new(0, Key(1), Control::Column),
        FlowItem::new(0, Key(12), Control::Menu),
    ]);
    struct Empty;
    impl FlowValues for Empty {
        fn text(&self, _: Key) -> &str {
            ""
        }
        fn percent(&self, _: Key) -> u8 {
            0
        }
    }
    let face = MonoFont::new(liuli::text::misc_fixed::medium_6x10()).unwrap();
    let style = MonoStyle {
        body: face,
        title: face,
        inset: 0,
        gap: 0,
        meter_height: 3,
        row_height: 11,
        title_leading: 0,
    };
    let mut view = MonoPage::<2, 2, 0>::new(&LAYOUT, style, bounds);
    let mut frame = MonoFrame::<52, 4>::new();
    let screen = frame.bounds();
    frame.canvas(screen).fill(screen, MonoInk::Set);
    let mut paint = |view: &mut MonoPage<2, 2, 0>, ms| {
        view.draw(&mut frame, &Empty, menu, InstantMs(ms));
        for y in 0..32 {
            for x in 0..52 {
                if !bounds.contains_point(Point::new(x, y)) {
                    assert_ne!(frame.0[y as usize / 8][x as usize] & (1 << (y % 8)), 0);
                }
            }
        }
        frame.0
    };
    #[cfg(feature = "flow-motion")]
    view.set_reduced_motion(true);
    let root_frame = paint(&mut view, 0);
    assert_eq!(view.menu_state().selected(), Some(4));
    #[cfg(feature = "flow-motion")]
    view.set_reduced_motion(false);
    assert_eq!(
        view.input(menu, RawInput::Activate, InstantMs(1)),
        MenuOutcome::Navigated
    );
    let entering = paint(&mut view, 65);
    assert_ne!(root_frame, entering);
    assert_eq!(view.menu_state().selected(), Some(9));
    assert_eq!(
        view.input(menu, RawInput::Back, InstantMs(65)),
        MenuOutcome::Navigated
    );
    #[cfg(feature = "flow-motion")]
    assert_eq!(entering, paint(&mut view, 65));
    assert_eq!(view.menu_state().selected(), Some(4));
    for time in (81..1600).step_by(16) {
        paint(&mut view, time);
    }
    assert_eq!(root_frame, paint(&mut view, 1600));
    assert!(!view.needs_frame());
    view.input(menu, RawInput::Nav(NavDir::Prev), InstantMs(1600));
    assert_eq!(view.menu_state().selected(), Some(6));
    assert_eq!(
        view.input(menu, RawInput::Activate, InstantMs(1601)),
        MenuOutcome::Action(6)
    );
}

#[test]
fn dirty_span_encloses_every_changed_column_on_page_boundaries() {
    let mut frame = MonoFrame::<9, 2>::new();
    let original = frame.0;
    frame
        .canvas(Rect::new(2, 3, 4, 8))
        .fill(Rect::new(-3, 6, 9, 5), MonoInk::Set);
    assert_eq!(changed_columns(&original[0], &frame.0[0]), Some(2..6));
    assert_eq!(changed_columns(&original[1], &frame.0[1]), Some(2..6));
    assert_eq!(&frame.0[0][2..6], &[0xc0; 4]);
    assert_eq!(&frame.0[1][2..6], &[7; 4]);
    assert_eq!(changed_columns(&frame.0[0], &frame.0[0]), None);
}
