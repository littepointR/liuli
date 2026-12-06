#![cfg(feature = "scene-planner")]
use liuli::prelude::*;
use liuli_widgets::{Dropdown, DropdownState, Theme};

#[test]
fn planner_uses_the_supplied_viewport_for_responsive_nodes() {
    struct Responsive;
    impl App for Responsive {
        type Model = ();
        type Msg = ();
        type ViewState = ();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn view(_: &()) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                if ui.viewport_size().width >= 600 {
                    ui.button(Key(2), Props::new().input(InputSpec::READ_ONLY))?;
                }
                if ui
                    .font_line_height(FontId::Body16)
                    .is_some_and(|line| line > 14)
                {
                    ui.label(Key(3), Props::new())?;
                }
                Ok(())
            })
        }
    }
    use liuli::scene::{capacity_full, capacity_full_for};
    assert_eq!(
        capacity_full::<Responsive>(&()),
        Err(BuildError::ViewportRequired)
    );
    assert_eq!(
        capacity_full_for::<Responsive>(&(), Size::new(150, 80)),
        Err(BuildError::FontsRequired)
    );
    let short = FontSet::single(liuli::text::misc_fixed::medium_6x10());
    let tall = FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    let plan = |size, fonts: &FontSet<'_>| {
        liuli::scene::capacity_full_with_fonts::<Responsive>(&(), size, fonts).unwrap()
    };
    let small = plan(Size::new(150, 80), &short);
    let large = plan(Size::new(750, 400), &short);
    assert_eq!(large.tree.nodes, small.tree.nodes + 1);
    assert_ne!(large.aux.node_kinds_mask, small.aux.node_kinds_mask);
    assert_eq!(
        plan(Size::new(750, 400), &tall).tree.nodes,
        large.tree.nodes + 1
    );
}

struct Popup;
impl App for Popup {
    type Model = ();
    type Msg = ();
    type ViewState = ();
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
    fn view(_: &()) -> impl Scene {
        layout(Key(1), Props::new(), |ui| {
            ui.column(
                Key(9),
                Props::new().width(Length::Px(64)).height(Length::Fill(1)),
                |col| {
                    Dropdown::new(
                        &["One", "Two", "Three", "Four"],
                        DropdownState {
                            selected: 0,
                            open: true,
                        },
                    )
                    .show(
                        col,
                        [Key(2), Key(3), Key(4)],
                        20,
                        Theme::MONO_LIGHT.with_font(FontId::Small12),
                    )
                },
            )
        })
    }
}

#[test]
fn dropdown_plan_covers_a_scrolling_list_on_a_tall_screen() {
    let plan = liuli::scene::capacity_full_with_fonts::<Popup>(
        &(),
        Size::new(160, 500),
        &FontSet::single(liuli::text::misc_fixed::medium_6x10()),
    )
    .unwrap();
    assert_ne!(plan.aux.node_kinds_mask & (1 << NodeKind::ScrollY as u8), 0);
}

#[test]
fn dropdown_rows_follow_the_face_installed_in_a_font_slot() {
    use liuli_sim::session::AppSession;
    let large = Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap();
    let mut storage = Storage::new();
    let mut app = AppSession::<Popup>::new(
        &mut storage,
        (),
        FontSet::single(liuli::text::misc_fixed::medium_6x10()),
        Size::new(180, 108),
        InstantMs(0),
        true,
    )
    .unwrap();
    let initial = app
        .engine()
        .active_tree()
        .node_by_key(Key(20))
        .unwrap()
        .layout_rect;
    let pixels = app.screen().words().to_vec();
    app.engine_mut()
        .reload_fonts(FontSet::single(large), InstantMs(16))
        .unwrap();
    let tree = app.engine().active_tree();
    let row = tree.node_by_key(Key(20)).unwrap().layout_rect;
    assert!(
        row.h >= large.line_height() + 2 && row.h > initial.h,
        "row {row:?}, initial {initial:?}, line {}",
        large.line_height()
    );
    assert!(tree.node_by_key(Key(2)).unwrap().layout_rect.h >= large.line_height() + 2);
    app.step(InstantMs(32), None, true).unwrap();
    assert_ne!(pixels, app.screen().words());
}

#[cfg(feature = "interactive-overlays")]
#[test]
fn persistent_drawer_plan_includes_the_narrow_modal_structure() {
    struct Drawer;
    impl App for Drawer {
        type Model = ();
        type Msg = ();
        type ViewState = ();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn view(_: &()) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                liuli_widgets::NavigationDrawer::new(90, 320).view(
                    ui,
                    [Key(2), Key(3), Key(4), Key(5)],
                    &[],
                    0,
                    Theme::LIGHT,
                    |content| content.label(Key(10), Props::new()),
                )
            })
        }
    }
    let plan = liuli::scene::capacity_full_for::<Drawer>(&(), Size::new(800, 320)).unwrap();
    for kind in [NodeKind::Stack, NodeKind::Row, NodeKind::Modal] {
        assert_ne!(plan.aux.node_kinds_mask & (1 << kind as u8), 0, "{kind:?}");
    }
}

#[cfg(feature = "interactive-overlays")]
#[test]
fn embedded_drawer_follows_its_assigned_width_on_a_wide_screen() {
    use liuli_sim::session::AppSession;
    use liuli_widgets::NavigationDrawer;

    struct Model {
        column_width: u32,
        drawer_width: u16,
    }
    struct Consumer;
    impl App for Consumer {
        type Model = Model;
        type Msg = u32;
        type ViewState = ();
        const ADAPTIVE_LAYOUT: bool = true;

        fn resolve_layout(m: &mut Model, cx: &mut LayoutContext<'_>) -> bool {
            let Some(rect) = cx.current_rect(Key(3)) else {
                return false;
            };
            let width = rect.w.clamp(1, u32::from(u16::MAX)) as u16;
            let changed = m.drawer_width != width;
            m.drawer_width = width;
            changed
        }
        fn update(m: &mut Model, width: u32, _: InstantMs) -> Change {
            m.column_width = width;
            Change::View
        }
        fn on_action(_: &Model, _: UiAction) -> Option<u32> {
            None
        }
        fn view(m: &Model) -> impl Scene {
            let Model {
                column_width,
                drawer_width,
            } = *m;
            layout(Key(1), Props::new(), move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Px(column_width))
                        .height(Length::Fill(1)),
                    |column| {
                        NavigationDrawer::new(168, 320).view(
                            column,
                            [Key(3), Key(4), Key(5), Key(6)],
                            &[],
                            drawer_width,
                            Theme::LIGHT,
                            |body| {
                                body.label(Key(7), Props::new().text(TextRef::Static("Content")))
                            },
                        )
                    },
                )
            })
        }
    }
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        Model {
            column_width: 120,
            drawer_width: 0,
        },
        FontSet::single(liuli::text::misc_fixed::medium_6x10()),
        Size::new(800, 480),
        InstantMs(0),
        true,
    )
    .unwrap();
    for (i, width) in [120, 420, 120].into_iter().enumerate() {
        if i > 0 {
            app.message(InstantMs(i as u64 * 16), width, true).unwrap();
        }
        let tree = app.engine().active_tree();
        let host = tree.node_by_key(Key(3)).unwrap();
        let body = tree.node_by_key(Key(6)).unwrap();
        assert_eq!(host.layout_rect.w, width);
        if width < 320 {
            assert_eq!(host.kind, NodeKind::Stack);
            assert!(tree.node_by_key(Key(5)).is_none());
            assert_eq!(body.layout_rect.w, width);
        } else {
            assert_eq!(host.kind, NodeKind::Row);
            assert_eq!(tree.node_by_key(Key(5)).unwrap().layout_rect.w, 168);
            assert_eq!(body.layout_rect.w, width - 168);
        }
    }
}

#[test]
fn dropdown_gives_its_label_the_full_narrow_column_and_restores_the_chevron_when_wide() {
    use liuli_sim::session::AppSession;
    struct Consumer;
    impl App for Consumer {
        type Model = u32;
        type Msg = u32;
        type ViewState = ();
        fn update(m: &mut u32, width: u32, _: InstantMs) -> Change {
            *m = width;
            Change::View
        }
        fn on_action(_: &u32, _: UiAction) -> Option<u32> {
            None
        }
        fn view(width: &u32) -> impl Scene {
            let width = *width;
            layout(Key(1), Props::new(), move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Px(width))
                        .height(Length::Fill(1)),
                    |column| {
                        DropdownState::new(0).view(column, Key(3), &["USB"], Theme::LIGHT)?;
                        column.button(
                            Key(90),
                            Props::new()
                                .input(InputSpec::READ_ONLY)
                                .text("USB")
                                .icon(IconKind::ChevronDown),
                        )?;
                        column.style_parts(
                            Key(90),
                            Button::parts()
                                .icon(PartStyle::new().min_width(136))
                                .resolved(),
                        )
                    },
                )
            })
        }
    }
    let mut storage = Storage::new();
    let mut app = AppSession::<Consumer>::new(
        &mut storage,
        40,
        FontSet::single(liuli::text::misc_fixed::medium_6x10()),
        Size::new(800, 480),
        InstantMs(0),
        true,
    )
    .unwrap();
    for (i, width) in [40, 120, 136, 200, 40].into_iter().enumerate() {
        if i > 0 {
            app.message(InstantMs(16 * i as u64), width, true).unwrap();
        }
        let tree = app.engine().active_tree();
        let slot = tree.find_slot_by_key(Key(3)).unwrap() as usize;
        let cache = tree.text_cache(slot);
        assert_eq!(tree.nodes[slot].layout_rect.w, width);
        // The content-sized companion fits its label without reserving a hidden icon.
        assert_eq!(tree.node_by_key(Key(90)).unwrap().layout_rect.w, 18);
        let painted_chevron = app.engine().active_commands().as_slice().iter().any(|cmd| {
            matches!(
                cmd,
                liuli::core::paint::PaintCmd::Icon {
                    kind: IconKind::ChevronRight,
                    ..
                }
            )
        });
        assert_eq!(painted_chevron, width >= 136);
        assert!(
            cache.wrap_width() >= 18,
            "USB needs 18 pixels, got {} at {width}px",
            cache.wrap_width()
        );
    }
}
