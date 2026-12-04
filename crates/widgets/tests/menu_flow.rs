#![cfg(feature = "mono")]

use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame, MonoInk, changed_columns};
use liuli_widgets::{
    Menu, MenuItem, MenuOutcome,
    flow::{
        Control, FlowItem, FlowLayout, FlowValues,
        mono::{MonoPage, MonoPagePointer, MonoStyle},
    },
    menu::direct::MenuPainter,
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

struct Values(&'static str);
impl FlowValues for Values {
    fn text(&self, _: Key) -> &str {
        self.0
    }
    fn percent(&self, _: Key) -> u8 {
        50
    }
}

fn small_style() -> MonoStyle<'static> {
    let font = MonoFont::new(liuli::text::misc_fixed::medium_6x10()).unwrap();
    MonoStyle {
        title: font,
        body: font,
        inset: 1,
        gap: 2,
        row_height: 10,
        meter_height: 4,
        title_leading: 1,
    }
}

#[test]
fn status_page_draws_and_updates_without_menu_storage() {
    const LAYOUT: FlowLayout<3> = FlowLayout::new([
        FlowItem::new(0, Key(1), Control::Column),
        FlowItem::new(0, Key(2), Control::Label),
        FlowItem::new(0, Key(3), Control::ProgressBar),
    ]);
    let mut frame = MonoFrame::<36, 3>::new();
    let mut page = MonoPage::<3, 0, 1, 0>::new(&LAYOUT, small_style(), frame.bounds());
    assert!(page.draw_content(&mut frame, &Values("ABC"), InstantMs(0)));
    let before = frame.0;
    assert!(before[0].iter().any(|b| *b != 0));
    let mut default_page = MonoPage::<3, 0, 1>::new(&LAYOUT, small_style(), frame.bounds());
    let mut reference = MonoFrame::<36, 3>::new();
    assert!(default_page.draw_content(&mut reference, &Values("ABC"), InstantMs(0)));
    assert_eq!(before, reference.0);
    assert!(page.draw_content_updated(
        &mut frame,
        &Values("ABC"),
        &Values("BCD"),
        &[Key(2)],
        InstantMs(16)
    ));
    assert_ne!(frame.0, before);
    assert!(!page.needs_frame());
}

#[test]
fn two_declared_menus_route_input_and_paint_independently() {
    const LAYOUT: FlowLayout<3> = FlowLayout::new([
        FlowItem::new(0, Key(1), Control::Row),
        FlowItem::new(0, Key(2), Control::Menu),
        FlowItem::new(0, Key(3), Control::Menu),
    ]);
    let items = [MenuItem::action(1, "A", 10), MenuItem::action(2, "B", 20)];
    let menus = [
        Menu::<_, 2>::new(Key(2), &items, "<"),
        Menu::new(Key(3), &items, "<"),
    ];
    let mut frame = MonoFrame::<68, 4>::new();
    let mut page = MonoPage::<3, 1, 0, 2>::new(&LAYOUT, small_style(), frame.bounds());
    #[cfg(feature = "flow-motion")]
    page.set_reduced_motion(true);
    page.draw_menus(&mut frame, &Values(""), &menus, InstantMs(0));
    let before = frame.0;
    page.input(menus[1], RawInput::Nav(NavDir::Next), InstantMs(16));
    page.draw_menus(&mut frame, &Values(""), &menus, InstantMs(16));
    assert_ne!(frame.0, before);
    for (first, second) in before.iter().zip(&frame.0) {
        assert_eq!(first[..34], second[..34]);
    }
    assert_eq!(page.menu_state_for(Key(2)).unwrap().selected(), Some(1));
    assert_eq!(
        page.input(menus[1], RawInput::Activate, InstantMs(32)),
        MenuOutcome::Action(20)
    );
    // Replace the selected row, then move its successor to the second position.
    // Only the left menu is published. Compare with a full arrangement each time.
    let mut expected = MonoFrame::<68, 4>::new();
    let mut reference = MonoPage::<3, 1, 0, 2>::new(&LAYOUT, small_style(), expected.bounds());
    #[cfg(feature = "flow-motion")]
    reference.set_reduced_motion(true);
    reference.draw_menus(&mut expected, &Values(""), &menus, InstantMs(0));
    reference.input(menus[1], RawInput::Nav(NavDir::Next), InstantMs(16));
    let replacement = [items[1], MenuItem::action(3, "C", 30)];
    let reordered = [replacement[1], replacement[0]];
    for (step, left) in [&replacement, &reordered].into_iter().enumerate() {
        let now = InstantMs(48 + step as u64 * 16);
        let changed = [Menu::new(Key(2), left, "<"), menus[1]];
        let prior = frame.0;
        page.draw_menus_updated(
            &mut frame,
            &Values(""),
            &Values(""),
            &[Key(2)],
            &changed,
            now,
        );
        reference.invalidate_values();
        reference.draw_menus(&mut expected, &Values(""), &changed, now);
        assert_eq!(frame.0, expected.0);
        assert_ne!(prior, frame.0);
        for (old, new) in prior.iter().zip(&frame.0) {
            assert_eq!(&old[34..], &new[34..]);
        }
        assert_eq!(page.menu_state_for(Key(2)).unwrap().selected(), Some(2));
        assert_eq!(
            page.input(changed[0], RawInput::Activate, now),
            MenuOutcome::Action(20)
        );
        assert_eq!(page.menu_state_for(Key(3)).unwrap().selected(), Some(2));
    }
}

#[test]
fn rtl_menu_painter_and_mono_page_mirror_text_markers_and_progress() {
    let sub = [MenuItem::action(10, "Sub", 10u8)];
    let root = [
        MenuItem {
            value: Some("42%"),
            ..MenuItem::branch(1, "Level", &sub)
        },
        MenuItem {
            checked: true,
            ..MenuItem::action(2, "Check", 2u8)
        },
    ];
    let menu = Menu::<_, 4, 64, 10>::new(Key(4), &root, "<");
    let bounds = Rect::new(0, 0, 128, 64);
    const LAYOUT: FlowLayout<5> = FlowLayout::new([
        FlowItem::new(0, Key(1), Control::Column),
        FlowItem::new(0, Key(2), Control::Title),
        FlowItem::new(0, Key(3), Control::ProgressBar),
        FlowItem::new(0, Key(4), Control::Menu),
        FlowItem::new(0, Key(5), Control::Label),
    ]);
    let mut ltr_frame = MonoFrame::<128, 8>::new();
    let mut rtl_frame = MonoFrame::<128, 8>::new();
    let mut ltr_page = MonoPage::<5, 2, 1>::new(&LAYOUT, small_style(), bounds);
    let mut rtl_page = MonoPage::<5, 2, 1>::new(&LAYOUT, small_style(), bounds).with_rtl(true);
    assert!(!ltr_page.is_rtl());
    assert!(rtl_page.is_rtl());
    #[cfg(feature = "flow-motion")]
    {
        ltr_page.set_reduced_motion(true);
        rtl_page.set_reduced_motion(true);
    }
    ltr_page.draw(&mut ltr_frame, &Values("Title"), menu, InstantMs(0));
    rtl_page.draw(&mut rtl_frame, &Values("Title"), menu, InstantMs(0));
    assert_ne!(ltr_frame.0, rtl_frame.0);

    // Check progress bar fill is mirrored to the right edge in RTL.
    let bar_rect = rtl_page.item_rect(Key(3)).unwrap();
    let mid_y = (bar_rect.y + bar_rect.h as i32 / 2) as usize;
    let px = |f: &MonoFrame<128, 8>, x: i32| f.0[mid_y / 8][x as usize] & (1 << (mid_y % 8)) != 0;
    assert!(px(&ltr_frame, bar_rect.x + 3));
    assert!(!px(&ltr_frame, bar_rect.x + bar_rect.w as i32 - 4));
    assert!(!px(&rtl_frame, bar_rect.x + 3));
    assert!(px(&rtl_frame, bar_rect.x + bar_rect.w as i32 - 4));

    // Direct MenuPainter RTL mirrors header back label and branch marker.
    let font = MonoFont::new(liuli::text::misc_fixed::bold_8x13()).unwrap();
    let mut painter_ltr = MenuPainter::<2>::new(bounds, 15).with_inset(2);
    let mut painter_rtl = MenuPainter::<2>::new(bounds, 15)
        .with_inset(2)
        .with_rtl(true);
    painter_ltr.arrange(&menu, bounds, 15, InstantMs(0));
    painter_rtl.arrange(&menu, bounds, 15, InstantMs(0));
    painter_ltr.input(&menu, RawInput::Activate, InstantMs(1));
    painter_rtl.input(&menu, RawInput::Activate, InstantMs(1));
    #[cfg(feature = "flow-motion")]
    {
        painter_ltr.set_reduced_motion(true);
        painter_rtl.set_reduced_motion(true);
    }
    let mut c_ltr = MonoFrame::<128, 8>::new();
    let mut c_rtl = MonoFrame::<128, 8>::new();
    painter_ltr.paint(&menu, &mut c_ltr.canvas(bounds), font);
    painter_rtl.paint(&menu, &mut c_rtl.canvas(bounds), font);
    assert_ne!(c_ltr.0, c_rtl.0);
    // Right side of header has back label in RTL; left side of header has it in LTR.
    let hdr_left_rtl: u32 = c_rtl.0[0][2..10].iter().map(|b| b.count_ones()).sum();
    let hdr_right_rtl: u32 = c_rtl.0[0][118..126].iter().map(|b| b.count_ones()).sum();
    assert!(hdr_right_rtl > hdr_left_rtl);
}

#[test]
fn mono_page_pointer_clicks_rows_header_back_softkeys_and_selects_by_id() {
    let sub = [
        MenuItem::action(21, "DeepA", 21u8),
        MenuItem::action(22, "DeepB", 22u8),
    ];
    let root = [
        MenuItem {
            enabled: false,
            ..MenuItem::action(1, "Disabled", 1u8)
        },
        MenuItem::branch(2, "Branch", &sub),
        MenuItem::action(3, "Leaf", 3u8),
        MenuItem::action(4, "Four", 4u8),
        MenuItem::action(5, "Five", 5u8),
    ];
    let menu = Menu::<_, 5, 64, 10>::new(Key(4), &root, "<");
    let bounds = Rect::new(0, 0, 128, 64);
    const LAYOUT: FlowLayout<4> = FlowLayout::new([
        FlowItem::new(0, Key(1), Control::Column),
        FlowItem::new(0, Key(2), Control::Title),
        FlowItem::new(0, Key(4), Control::Menu),
        FlowItem::new(0, Key(5), Control::Label),
    ]);
    let mut frame = MonoFrame::<128, 8>::new();
    let mut page = MonoPage::<4, 2, 0>::new(&LAYOUT, small_style(), bounds);
    #[cfg(feature = "flow-motion")]
    page.set_reduced_motion(true);
    page.draw(&mut frame, &Values("Head"), menu, InstantMs(0));

    // Clicking disabled row is ignored.
    let row_disabled = page.menu_row_rect(menu, 1).unwrap();
    let p_dis = Point::new(
        row_disabled.x + 6,
        row_disabled.y + row_disabled.h as i32 / 2,
    );
    assert_eq!(
        page.on_pointer(menu, p_dis, PointerPhase::Down, InstantMs(1)),
        MenuOutcome::Ignored
    );
    assert_eq!(
        page.on_pointer(menu, p_dis, PointerPhase::Up, InstantMs(2)),
        MenuOutcome::Ignored
    );

    // Direct selection by stable ID, rejecting disabled/unknown IDs.
    assert!(!page.select_item_by_id(menu, 1, InstantMs(3)));
    assert!(!page.select_item_by_id(menu, 999, InstantMs(3)));
    assert!(page.select_item_by_id(menu, 5, InstantMs(4)));
    assert_eq!(page.menu_state().selected(), Some(5));
    page.draw(&mut frame, &Values("Head"), menu, InstantMs(4));
    assert!(page.select_item_by_id(menu, 2, InstantMs(5)));
    page.draw(&mut frame, &Values("Head"), menu, InstantMs(5));

    // Click row 3 (Leaf action) via its laid-out rect.
    let row3 = page.menu_row_rect(menu, 3).unwrap();
    let p_leaf = Point::new(row3.x + 8, row3.y + row3.h as i32 / 2);
    assert_eq!(
        page.on_pointer(menu, p_leaf, PointerPhase::Down, InstantMs(6)),
        MenuOutcome::Navigated
    );
    assert_eq!(
        page.on_pointer(menu, p_leaf, PointerPhase::Up, InstantMs(7)),
        MenuOutcome::Action(3)
    );

    // Click branch row 2 -> enters submenu.
    let row2 = page.menu_row_rect(menu, 2).unwrap();
    let p_branch = Point::new(row2.x + 8, row2.y + row2.h as i32 / 2);
    assert_eq!(
        page.on_pointer(menu, p_branch, PointerPhase::Down, InstantMs(8)),
        MenuOutcome::Navigated
    );
    assert_eq!(
        page.on_pointer(menu, p_branch, PointerPhase::Up, InstantMs(9)),
        MenuOutcome::Navigated
    );
    assert_eq!(page.menu_state().depth(), 1);
    assert_eq!(page.menu_state().selected(), Some(21));

    // Click header rect -> returns to root and restores branch selection.
    let hdr = page.menu_header_rect(menu).unwrap();
    let p_hdr = Point::new(hdr.x + 6, hdr.y + hdr.h as i32 / 2);
    assert_eq!(
        page.on_pointer(menu, p_hdr, PointerPhase::Down, InstantMs(10)),
        MenuOutcome::Ignored
    );
    assert_eq!(
        page.on_pointer(menu, p_hdr, PointerPhase::Up, InstantMs(11)),
        MenuOutcome::Navigated
    );
    assert_eq!(page.menu_state().depth(), 0);
    assert_eq!(page.menu_state().selected(), Some(2));

    // Softkey footer clicks using laid-out footer rect in LTR and RTL.
    let footer = page.item_rect(Key(5)).unwrap();
    let p_left = Point::new(bounds.x + 10, footer.y + 2);
    let p_right = Point::new(bounds.x + bounds.w as i32 - 10, footer.y + 2);
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_left, PointerPhase::Down, InstantMs(12)),
        MonoPagePointer::Menu(MenuOutcome::Ignored)
    );
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_left, PointerPhase::Up, InstantMs(13)),
        MonoPagePointer::Softkey(0)
    );
    page.set_rtl(true);
    page.draw(&mut frame, &Values("Head"), menu, InstantMs(14));
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_right, PointerPhase::Down, InstantMs(15)),
        MonoPagePointer::Menu(MenuOutcome::Ignored)
    );
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_right, PointerPhase::Up, InstantMs(16)),
        MonoPagePointer::Softkey(0)
    );
}
