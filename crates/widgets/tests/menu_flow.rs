#![cfg(feature = "mono")]

use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame, MonoInk, changed_columns};
use liuli_widgets::{
    Menu, MenuItem, MenuOutcome,
    page::{
        PageBody, PageValues,
        PageState, PagePointer, InkStyle,
    },
};

#[cfg(feature = "output-routing")]
use liuli_widgets::page::RowCheck;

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
    page! { page DECLARATION {
        Column(Key(1)) {
            Custom(Key(12)) {}
        }
    } }
    struct Empty;
    impl PageValues for Empty {
        fn text(&self, _: Key) -> &str {
            ""
        }
        fn percent(&self, _: Key) -> u8 {
            0
        }
    }
    let face = MonoFont::new(liuli::text::misc_fixed::medium_6x10()).unwrap();
    let style = InkStyle {
        body: face,
        title: face,
        inset: 0,
        gap: 0,
        meter_height: 3,
        row_height: 11,
        title_leading: 0,
    };
    let display = |state_bytes| liuli_widgets::page::InkDisplay::<2, 2, 0> { style: &style, bounds, state_bytes };
    let bytes = core::mem::size_of::<PageState<2, 2, 0>>();
    assert!(DECLARATION.mount_in(display(bytes - 1)).is_err());
    let mut view = DECLARATION.mount_in(display(bytes)).unwrap();
    let mut frame = MonoFrame::<52, 4>::new();
    let screen = frame.bounds();
    frame.canvas(screen).fill(screen, MonoInk::Set);
    let mut paint = |view: &mut PageState<2, 2, 0>, ms| {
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
impl PageValues for Values {
    fn text(&self, _: Key) -> &str {
        self.0
    }
    fn percent(&self, _: Key) -> u8 {
        50
    }
}

fn small_style() -> &'static InkStyle<'static> {
    &const {
    let font = MonoFont::new(liuli::text::misc_fixed::medium_6x10()).unwrap();
    InkStyle {
        title: font,
        body: font,
        inset: 1,
        gap: 2,
        row_height: 10,
        meter_height: 4,
        title_leading: 1,
    }
    }
}

#[test]
fn status_page_draws_and_updates_without_menu_storage() {
    const TITLE_FIELD: Source<&'static str> = Source::new(3);
    const TITLE_TEXT: Output = text_output!([title = TITLE_FIELD], "{}", title);
    page! { page DECLARATION {
        Column(Key(1)) {
            Label(Key(2)) { output: &TITLE_TEXT; }
            ProgressBar(Key(3)) {}
        }
    } }
    const LAYOUT: PageBody = DECLARATION.body();
    let mut frame = MonoFrame::<36, 3>::new();
    let mut page = PageState::<3, 0, 1, 0>::new(&LAYOUT, small_style(), frame.bounds());
    assert!(page.draw_content(&mut frame, &Values("ABC"), InstantMs(0)));
    let before = frame.0;
    assert!(before[0].iter().any(|b| *b != 0));
    let mut default_page = PageState::<3, 0, 1>::new(&LAYOUT, small_style(), frame.bounds());
    let mut reference = MonoFrame::<36, 3>::new();
    assert!(default_page.draw_content(&mut reference, &Values("ABC"), InstantMs(0)));
    assert_eq!(before, reference.0);
    assert!(page.draw_outputs(
        &mut frame,
        &Values("ABC"),
        &Values("BCD"),
        TITLE_FIELD.mask(),
        &[] as &[Menu<'_, (), 0>],
        InstantMs(16)
    ));
    assert_ne!(frame.0, before);
    assert!(!page.needs_frame());

    page! { page STATIC {
        Column(Key(1)) {
            Label(Key(2)) { text: "ABC"; }
            ProgressBar(Key(3)) { value: 50; }
        }
    } }
    const FIXED: PageBody = STATIC.body();
    struct Unused;
    impl PageValues for Unused {
        fn text(&self, _: Key) -> &str { panic!("literal text queried the model") }
        fn percent(&self, _: Key) -> u8 { panic!("literal progress queried the model") }
    }
    let mut static_page = PageState::<3, 0, 1, 0>::new(&FIXED, small_style(), frame.bounds());
    let mut static_frame = MonoFrame::<36, 3>::new();
    static_page.draw_content(&mut static_frame, &Unused, InstantMs(0));
    assert_eq!(static_frame.0, before);
}

#[cfg(feature = "output-routing")]
#[test]
fn menu_checks_target_only_the_subscribed_pane_in_both_pixel_formats() {
    page! { page PANES {
        Row(Key(1)) { Custom(Key(2)) {} Custom(Key(3)) {} }
    } }
    const LAYOUT: PageBody = PANES.body();
    let left = [MenuItem::action(1, "Left", ()).checked_from(1)];
    let right = [MenuItem::action(1, "Right", ()).checked_from(2)];
    let menus = [
        Menu::<_, 1>::new(Key(2), &left, "<"),
        Menu::new(Key(3), &right, "<"),
    ];
    let values = Values("");
    let mut frame = MonoFrame::<100, 4>::new();
    let mut page = PageState::<3, 1, 0, 2>::new(&LAYOUT, small_style(), frame.bounds());
    let mut band = PageState::<3, 1, 0, 2>::new(&LAYOUT, small_style(), frame.bounds());
    page.draw_menus(&mut frame, &values, &menus, InstantMs(0));
    band.prepare(None, &values, 0, &menus, InstantMs(0));
    let mut menus = menus;
    menus[0].checked = Some(&|_| panic!("left pane evaluated"));
    let evaluations = core::cell::Cell::new(0);
    let mark = |_: &MenuItem<'_, ()>| { evaluations.set(evaluations.get() + 1); true };
    menus[1].checked = Some(&mark);
    let before = frame.0;
    assert!(page.draw_outputs(&mut frame, &values, &values, 2, &menus, InstantMs(0)));
    assert_eq!(evaluations.get(), 1);
    let region = band.prepare(Some(&values), &values, 2, &menus, InstantMs(0)).unwrap();
    assert_eq!(Some(region), page.item_rect(Key(3)));
    for (old, new) in before.iter().zip(&frame.0) {
        assert_eq!(&old[..region.x as usize], &new[..region.x as usize]);
    }
    assert_ne!(before, frame.0);
    let error = band.band_painter(&values, &menus, &mut [], 0, 0xffff).err().unwrap();
    assert_eq!((error.root, error.required, error.available), (Key(1), 2, 0));
    let mut checks = [RowCheck::default(); 2];
    let mut paint = band.band_painter(&values, &menus, &mut checks, 0, 0xffff).unwrap();
    for dy in (0..region.h).chain(0..region.h).rev() {
        let strip = Rect::new(region.x, region.y + dy as i32, region.w, 1);
        let mut words = vec![0; strip.w as usize];
        paint(&mut liuli::render::BandTarget::new::<()>(&mut words, strip).unwrap());
        for (dx, pixel) in words.into_iter().enumerate() {
            assert_eq!(pixel != 0, frame.pixel(strip.x as usize + dx, strip.y as usize));
        }
    }
    assert_eq!(evaluations.get(), 2, "all strips and retries share one row evaluation");
}

#[test]
fn two_declared_menus_route_input_and_paint_independently() {
    const ITEMS: Source<u32> = Source::new(1);
    const ROWS: Output = Output::new(NodeKind::Custom, ITEMS.mask(), |_, values, key, out| {
        out.widget(key, NodeKind::Custom, LeafUpdate::new().revision(values.get(ITEMS)?))
    }).as_widget();
    page! { page DECLARATION {
        Row(Key(1)) {
            Custom(Key(2)) { output: &ROWS; }
            Custom(Key(3)) {}
        }
    } }
    const LAYOUT: PageBody = DECLARATION.body();
    let items = [MenuItem::action(1, "A", 10), MenuItem::action(2, "B", 20)];
    let menus = [
        Menu::<_, 2>::new(Key(2), &items, "<"),
        Menu::new(Key(3), &items, "<"),
    ];
    let mut frame = MonoFrame::<68, 4>::new();
    use liuli_widgets::page::{PageCapacityError, PageResource};
    // The embedded menus can supply their own revisions to the geometry API.
    // Executing the declared widget property itself requires the retained target.
    assert!(DECLARATION.mount_in(liuli_widgets::page::InkDisplay::<3, 1, 0, 2> {
        style: small_style(), bounds: frame.bounds(), state_bytes: usize::MAX,
    }).is_err());
    let short = PageState::<3, 1, 0, 1>::try_new(&LAYOUT, small_style(), frame.bounds());
    assert_eq!(short.err(), Some(PageCapacityError {
        root: Key(1), resource: PageResource::Menus, required: 2, available: 1,
    }));
    assert_eq!(PageState::<3, 0, 0, 2>::check_capacity(&LAYOUT).unwrap_err().resource, PageResource::MenuDepth);
    let mut page = PageState::<3, 1, 0, 2>::new(&LAYOUT, small_style(), frame.bounds());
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
    let mut reference = PageState::<3, 1, 0, 2>::new(&LAYOUT, small_style(), expected.bounds());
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
        page.draw_outputs(
            &mut frame,
            &Values(""),
            &Values(""),
            ITEMS.mask(),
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
    page! { page DECLARATION {
        Column(Key(1)) {
            Label(Key(2)) { variant: Title; }
            ProgressBar(Key(3)) {}
            Custom(Key(4)) {}
            Label(Key(5)) {}
        }
    } }
    const LAYOUT: PageBody = DECLARATION.body();
    let mut ltr_frame = MonoFrame::<128, 8>::new();
    let mut rtl_frame = MonoFrame::<128, 8>::new();
    let mut ltr_page = PageState::<5, 2, 1>::new(&LAYOUT, small_style(), bounds);
    let mut rtl_page = PageState::<5, 2, 1>::new(&LAYOUT, small_style(), bounds).with_rtl(true);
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

    // The RGB565 presenter starts with uninitialized scratch strips and can retry
    // any of them without changing focus, scroll or the animation position.
    let mut band_page = PageState::<5, 2, 1>::new(&LAYOUT, small_style(), bounds).with_rtl(true);
    #[cfg(feature = "flow-motion")]
    band_page.set_reduced_motion(true);
    let values = Values("Title");
    assert_eq!(band_page.prepare(None, &values, 0, &[menu], InstantMs(0)), Some(bounds));
    assert_eq!(band_page.prepare(None, &values, 0, &[menu], InstantMs(0)), None);
    let menus = [menu];
    let mut paint = band_page.band_painter(&values, &menus, &mut [], 0x1234, 0xf821).unwrap();
    for y in (0..64).step_by(7).rev().chain([14]) {
        for (x, width) in [(0, 9), (9, 119)] {
            let height = 7.min(64 - y);
            let clip = Rect::new(x, y, width, height as u32);
            let mut words = [0xdead; 128 * 7];
            let mut band = liuli::render::BandTarget::new::<()>(&mut words, clip).unwrap();
            paint(&mut band);
            for (i, &color) in band.words().iter().enumerate() {
                let lit = rtl_frame.pixel(x as usize + i % width as usize, y as usize + i / width as usize);
                assert_eq!(color, if lit { 0xf821 } else { 0x1234 }, "strip {clip:?}, pixel {i}");
            }
        }
    }

    struct Display {
        pixels: Vec<u16>,
        fail_on: Option<usize>,
        attempts: usize,
        swaps: usize,
    }
    impl liuli::render::DisplaySink for Display {
        type Error = ();
        fn flush_rect(&mut self, r: Rect, pixels: &[u16]) -> Result<(), ()> {
            self.attempts += 1;
            if self.fail_on == Some(self.attempts) {
                self.fail_on = None;
                return Err(());
            }
            for row in 0..r.h as usize {
                let start = (r.y as usize + row) * 128 + r.x as usize;
                self.pixels[start..start + r.w as usize].copy_from_slice(
                    &pixels[row * r.w as usize..(row + 1) * r.w as usize],
                );
            }
            Ok(())
        }
        fn finish_frame(&mut self) -> Result<(), ()> { self.swaps += 1; Ok(()) }
    }
    let mut display = Display { pixels: vec![0xdead; 128 * 64], fail_on: Some(3), attempts: 0, swaps: 0 };
    let mut scratch = [0u16; 128 * 4];
    let mut damage = DamageSet::new();
    damage.mark_full_screen(bounds);
    let mut present = |damage: &mut DamageSet, display: &mut Display| {
        liuli::render::present_regions(display, &mut scratch, bounds, 4, damage, &mut paint)
    };
    assert!(matches!(present(&mut damage, &mut display), Err(PresentError::Target(()))));
    assert!(damage.is_full_screen());
    assert_eq!(display.swaps, 0);
    assert_eq!(present(&mut damage, &mut display).unwrap().0, PresentStatus::Presented);
    assert!(damage.is_empty());
    assert_eq!(display.swaps, 1);
    for (i, color) in display.pixels.iter().enumerate() {
        assert_eq!(*color, if rtl_frame.pixel(i % 128, i / 128) { 0xf821 } else { 0x1234 });
    }
    let attempts = display.attempts;
    assert_eq!(present(&mut damage, &mut display).unwrap().0, PresentStatus::Idle);
    assert_eq!((display.attempts, display.swaps), (attempts, 1));

    // Check progress bar fill is mirrored to the right edge in RTL.
    let bar_rect = rtl_page.item_rect(Key(3)).unwrap();
    let mid_y = (bar_rect.y + bar_rect.h as i32 / 2) as usize;
    let px = |f: &MonoFrame<128, 8>, x: i32| f.0[mid_y / 8][x as usize] & (1 << (mid_y % 8)) != 0;
    assert!(px(&ltr_frame, bar_rect.x + 3));
    assert!(!px(&ltr_frame, bar_rect.x + bar_rect.w as i32 - 4));
    assert!(!px(&rtl_frame, bar_rect.x + 3));
    assert!(px(&rtl_frame, bar_rect.x + bar_rect.w as i32 - 4));

    page! { page MENU_ONLY { Column(Key(1)) { Custom(Key(4)) {} } } }
    const BODY: PageBody = MENU_ONLY.body();
    let font = MonoFont::new(liuli::text::misc_fixed::bold_8x13()).unwrap();
    let style = InkStyle { title: font, body: font, inset: 2, gap: 0,
        row_height: 15, meter_height: 0, title_leading: 0 };
    let mut c_ltr = MonoFrame::<128, 8>::new();
    let mut c_rtl = MonoFrame::<128, 8>::new();
    for (rtl, frame) in [(false, &mut c_ltr), (true, &mut c_rtl)] {
        let mut page = PageState::<2, 2, 0>::new(&BODY, &style, bounds).with_rtl(rtl);
        #[cfg(feature = "flow-motion")]
        page.set_reduced_motion(true);
        page.draw(frame, &values, menu, InstantMs(0));
        page.input(menu, RawInput::Activate, InstantMs(1));
        page.draw(frame, &values, menu, InstantMs(2));
    }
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
    page! { page DECLARATION {
        Column(Key(1)) {
            Label(Key(2)) { variant: Title; }
            Custom(Key(4)) {}
            Label(Key(5)) {}
        }
    } }
    const LAYOUT: PageBody = DECLARATION.body();
    let mut frame = MonoFrame::<128, 8>::new();
    let mut page = PageState::<4, 2, 0>::new(&LAYOUT, small_style(), bounds);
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
        PagePointer::Menu(MenuOutcome::Ignored)
    );
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_left, PointerPhase::Up, InstantMs(13)),
        PagePointer::Softkey(0)
    );
    page.set_rtl(true);
    page.draw(&mut frame, &Values("Head"), menu, InstantMs(14));
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_right, PointerPhase::Down, InstantMs(15)),
        PagePointer::Menu(MenuOutcome::Ignored)
    );
    assert_eq!(
        page.on_pointer_with_softkeys(menu, Key(5), 3, p_right, PointerPhase::Up, InstantMs(16)),
        PagePointer::Softkey(0)
    );
}

#[test]
fn a_wider_readout_moves_its_meter_without_reading_the_footer() {
    use core::cell::Cell;
    const TITLE: Key = Key(3);
    const GAUGE: Key = Key(4);
    const FOOT: Key = Key(5);
    const LEVEL: Source<i16> = Source::new(2);
    const PERCENT: Output = Output::progress(LEVEL);
    const TEXT: Output = text_output!([value = LEVEL], "{}%", value);
    page! { page DECLARATION {
        Column(Key(1)) {
            Row(Key(2)) {
                Label(TITLE) { variant: Title; output: &TEXT; }
                ProgressBar(GAUGE) { output: &PERCENT; }
            }
            Label(FOOT) {}
        }
    } }
    const LAYOUT: PageBody = DECLARATION.body();
    struct Readout<'a>(&'a str, u8, Cell<usize>);
    impl PageValues for Readout<'_> {
        fn text(&self, key: Key) -> &str {
            if key == FOOT {
                self.2.set(self.2.get() + 1);
                "Footer"
            } else {
                self.0
            }
        }
        fn percent(&self, _: Key) -> u8 { self.1 }
    }
    for (old, next, moves) in [(("40%", 40), ("45%", 45), false), (("99%", 99), ("100%", 100), true)] {
        let mut frame = MonoFrame::<64, 4>::new();
        let mut page = PageState::<5, 0, 1, 0>::new(&LAYOUT, small_style(), frame.bounds());
        #[cfg(feature = "flow-motion")]
        page.set_reduced_motion(true);
        let old = Readout(old.0, old.1, Cell::new(0));
        let next = Readout(next.0, next.1, Cell::new(0));
        page.draw_content(&mut frame, &old, InstantMs(0));
        let meter = page.item_rect(GAUGE).unwrap();
        old.2.set(0);
        assert!(page.draw_outputs(&mut frame, &old, &next, LEVEL.mask(), &[] as &[Menu<'_, (), 0>], InstantMs(10)));
        assert_eq!(moves, meter.x != page.item_rect(GAUGE).unwrap().x);
        assert_eq!((old.2.get(), next.2.get()), (0, 0));
        let mut reference = MonoFrame::<64, 4>::new();
        let mut full = PageState::<5, 0, 1, 0>::new(&LAYOUT, small_style(), reference.bounds());
        #[cfg(feature = "flow-motion")]
        full.set_reduced_motion(true);
        full.draw_content(&mut reference, &next, InstantMs(10));
        assert_eq!(reference.0, frame.0);
    }
}
