#![cfg(feature = "grid-tracks")]

use liuli::prelude::*;

static FORM: GridTemplate = GridTemplate {
    columns: &[
        GridTrack::Px(20),
        GridTrack::Content,
        GridTrack::Fr(1),
        GridTrack::Fr(2),
    ],
    rows: &[GridTrack::Content, GridTrack::Content, GridTrack::Px(30)],
    cells: &[
        GridCell::new(0, 0, 1, 2),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(2, 0, 1, 1),
        GridCell::new(3, 0, 1, 1),
        GridCell::new(1, 1, 3, 1),
        GridCell::new(0, 2, 4, 1),
    ],
};
static NARROW: GridTemplate = GridTemplate {
    columns: &[GridTrack::Fr(1)],
    rows: &[GridTrack::Px(50); 6],
    cells: &[
        GridCell::new(0, 0, 1, 1),
        GridCell::new(0, 1, 1, 1),
        GridCell::new(0, 2, 1, 1),
        GridCell::new(0, 3, 1, 1),
        GridCell::new(0, 4, 1, 1),
        GridCell::new(0, 5, 1, 1),
    ],
};
static INVALID: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(4)],
    rows: &[GridTrack::Content],
    cells: &[GridCell::new(0, 0, 2, 1)],
};
static TOO_MANY: GridTemplate = GridTemplate {
    columns: &[GridTrack::Fr(1); MAX_GRID_TRACKS + 1],
    rows: &[GridTrack::Content],
    cells: &[],
};
static AT_LIMIT: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(1); MAX_GRID_TRACKS],
    rows: &[GridTrack::Content],
    cells: &[GridCell::new((MAX_GRID_TRACKS - 1) as u8, 0, 1, 1)],
};

#[derive(Clone, Copy)]
struct Model {
    table: &'static GridTemplate,
    count: usize,
    rtl: bool,
    activated: Option<Key>,
}
#[derive(Copy, Clone, Debug)]
enum Msg {
    Template(&'static GridTemplate, usize),
    Tap(Key),
}
struct Form;
impl App for Form {
    type Model = Model;
    type Msg = Msg;
    fn on_action(_: &Model, ev: UiAction) -> Option<Msg> {
        (ev.kind == ActionKind::Activate).then_some(Msg::Tap(ev.key))
    }
    fn update(m: &mut Model, message: Msg, _: InstantMs) -> Change {
        match message {
            Msg::Template(t, n) => {
                m.table = t;
                m.count = n;
                Change::View
            }
            Msg::Tap(k) => {
                m.activated = Some(k);
                Change::Unchanged
            }
        }
    }
    fn view(m: &Model) -> impl Scene {
        let fill = NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1));
        layout(Key(1), fill, move |root| {
            root.scroll_y(Key(2), fill.scroll_policy(ScrollPolicy::DIRECT), |scroll| {
                let props = NodeProps {
                    layout_dir: Some(if m.rtl {
                        LayoutDir::Rtl
                    } else {
                        LayoutDir::Ltr
                    }),
                    ..NodeProps::new().width(Length::Fill(1)).gap(3)
                };
                scroll.grid_tracks(Key(3), m.table, props, |grid| {
                    let props = [
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(50)),
                        NodeProps::new()
                            .width(Length::Px(18))
                            .height(Length::Px(10)),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(12))
                            .visible(false),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(15)),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(12)),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1)),
                    ];
                    for (i, p) in props.into_iter().take(m.count).enumerate() {
                        grid.button(Key(10 + i as u32), p.focusable(true).clickable(true))?;
                    }
                    Ok(())
                })
            })
        })
    }
}
fn fonts() -> FontSet<'static> {
    FontSet::single(liuli::text::misc_fixed::medium_6x10())
}
fn model() -> Model {
    Model {
        table: &FORM,
        count: 6,
        rtl: false,
        activated: None,
    }
}

#[test]
fn spanning_form_mirrors_and_scroll_hits_the_reported_cell() {
    for rtl in [false, true] {
        let mut storage = Storage::new();
        let mut e = Engine::<Form>::new_in_place_with_profile(
            &mut storage,
            Model { rtl, ..model() },
            fonts(),
            Rect::new(0, 0, 131, 45),
            InstantMs(0),
            InputProfile::DESKTOP,
        )
        .unwrap();
        let rect = |k| e.active_tree().node_by_key(Key(k)).unwrap().layout_rect;
        assert_eq!(rect(10), Rect::new(if rtl { 111 } else { 0 }, 0, 20, 50));
        assert_eq!(rect(11), Rect::new(if rtl { 90 } else { 23 }, 0, 18, 10));
        // The hidden third child keeps its declared cell.
        assert_eq!(rect(13), Rect::new(if rtl { 0 } else { 75 }, 0, 56, 15));
        assert_eq!(rect(14), Rect::new(if rtl { 0 } else { 23 }, 28, 108, 12));
        assert_eq!(rect(15), Rect::new(0, 53, 131, 30));
        e.dispatch(
            RawInput::PointerWheel {
                pos: Point::new(60, 35),
                delta: Point::new(0, 36),
            },
            InstantMs(16),
            false,
        )
        .unwrap();
        let r = e.active_tree().node_by_key(Key(15)).unwrap().layout_rect;
        assert_eq!(r, Rect::new(0, 17, 131, 30));
        let pos = Point::new(90, 30);
        for (input, t) in [
            (
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos,
                },
                32,
            ),
            (
                RawInput::PointerUp {
                    id: PointerId(0),
                    pos,
                },
                48,
            ),
        ] {
            e.dispatch(input, InstantMs(t), false).unwrap();
        }
        assert_eq!(e.model().activated, Some(Key(15)));
    }
}

#[test]
fn invalid_templates_and_excess_children_leave_previous_frame_usable() {
    let mut storage = Storage::new();
    let mut e = Engine::<Form>::new_in_place_with_profile(
        &mut storage,
        model(),
        fonts(),
        Rect::new(0, 0, 101, 64),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();
    let old = e.active_tree().node_by_key(Key(13)).unwrap().layout_rect;
    assert_eq!(old.w, 36);
    for (t, n, err, time) in [
        (&INVALID, 1, BuildError::InvalidRange, 10),
        (&TOO_MANY, 0, BuildError::ItemLimit, 20),
        (&AT_LIMIT, 2, BuildError::ItemLimit, 30),
    ] {
        assert!(
            matches!(e.send(Msg::Template(t,n),InstantMs(time)),Err(TransactionError::Build(error)) if error==err)
        );
        assert_eq!(
            e.active_tree().node_by_key(Key(13)).unwrap().layout_rect,
            old
        );
    }
    e.send(Msg::Template(&AT_LIMIT, 1), InstantMs(40)).unwrap();
    assert_eq!(
        e.active_tree().node_by_key(Key(10)).unwrap().layout_rect.x,
        ((MAX_GRID_TRACKS - 1) * 4) as i32
    );
    e.send(Msg::Template(&NARROW, 6), InstantMs(50)).unwrap();
    assert_eq!(
        e.active_tree().node_by_key(Key(13)).unwrap().layout_rect,
        Rect::new(0, 159, 101, 15)
    );
    e.send(Msg::Template(&FORM, 0), InstantMs(60)).unwrap();
    assert!(e.active_tree().node_by_key(Key(10)).is_none());
    assert_eq!(
        e.active_tree()
            .node_by_key(Key(3))
            .unwrap()
            .measured_size
            .height,
        36
    );
}

/// A product/price row is a second use of the same primitives as the device form.
struct Catalog;
static PRODUCTS: GridTemplate = GridTemplate {
    columns: &[GridTrack::Fr(1), GridTrack::Content],
    rows: &[GridTrack::Content, GridTrack::Content],
    cells: &[
        GridCell::new(0, 0, 1, 1),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(0, 1, 2, 1),
    ],
};
impl App for Catalog {
    type Model = u32;
    type Msg = u32;
    fn on_action(_: &u32, _: UiAction) -> Option<u32> {
        None
    }
    fn update(width: &mut u32, new: u32, _: InstantMs) -> Change {
        *width = new;
        Change::View
    }
    fn view(width: &u32) -> impl Scene {
        layout(Key(1), NodeProps::new(), move |r| {
            r.grid_tracks(
                Key(3),
                &PRODUCTS,
                NodeProps::new().width(Length::Px(*width)).gap(2),
                |grid| {
                    grid.label(
                        Key(4),
                        NodeProps::new()
                            .text("A moderately long product name".into())
                            .max_lines(6)
                            .width(Length::Fill(1)),
                    )?;
                    grid.label(Key(5), NodeProps::new().text("$12".into()))?;
                    grid.label(
                        Key(6),
                        NodeProps::new()
                            .text("In stock".into())
                            .width(Length::Fill(1)),
                    )
                },
            )
        })
    }
}

#[test]
fn wrapped_product_height_updates_from_assigned_width_in_a_narrow_container() {
    let mut storage = Storage::new();
    let mut e = Engine::<Catalog>::new_in_place_with_profile(
        &mut storage,
        240,
        fonts(),
        Rect::new(0, 0, 320, 200),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();
    let wide = e.active_tree().node_by_key(Key(4)).unwrap().layout_rect;
    e.send(80, InstantMs(10)).unwrap();
    let rect = |k| e.active_tree().node_by_key(Key(k)).unwrap().layout_rect;
    let name = rect(4);
    let price = rect(5);
    let detail = rect(6);
    assert!(
        name.h > wide.h,
        "narrow name {name:?} must wrap compared with {wide:?}"
    );
    assert_eq!(name.right64() + 2, i64::from(price.x));
    assert_eq!(price.right64(), 80);
    assert_eq!(i64::from(detail.y), name.bottom64() + 2);
    assert_eq!(detail.w, 80);
    e.send(240, InstantMs(20)).unwrap();
    assert_eq!(
        e.active_tree().node_by_key(Key(4)).unwrap().layout_rect,
        wide
    );
}

#[cfg(feature = "responsive-grid")]
mod container_width {
    use super::*;

    static STACKED: GridTemplate = GridTemplate {
        columns: &[GridTrack::Fr(1)],
        rows: &[GridTrack::Content; 2],
        cells: &[GridCell::new(0, 0, 1, 1), GridCell::new(0, 1, 1, 1)],
    };
    static SIDE_BY_SIDE: GridBreakpoint = GridBreakpoint {
        min_width: 200,
        template: &GridTemplate {
            columns: &[GridTrack::Fr(1); 2],
            rows: &[GridTrack::Content],
            cells: &[GridCell::new(0, 0, 1, 1), GridCell::new(1, 0, 1, 1)],
        },
    };

    struct Instruments;
    impl App for Instruments {
        type Model = (u32, bool, Option<Key>);
        type Msg = Option<(u32, bool)>;
        fn on_action(_: &Self::Model, a: UiAction) -> Option<Self::Msg> {
            (a.kind == ActionKind::Activate && a.key == Key(31)).then_some(None)
        }
        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            if let Some((width, reverse)) = msg {
                m.0 = width;
                m.1 = reverse;
                Change::View
            } else {
                m.2 = Some(Key(31));
                Change::Unchanged
            }
        }
        fn view(m: &Self::Model) -> impl Scene {
            layout(Key(1), NodeProps::new(), move |ui| {
                ui.column(Key(2), NodeProps::new().width(Length::Px(m.0)), |ui| {
                    let props = NodeProps {
                        padding: EdgeInsets::all(5),
                        ..NodeProps::new().width(Length::Fill(1)).gap(4)
                    };
                    ui.responsive_grid(Key(3), &STACKED, &SIDE_BY_SIDE, props, |cells| {
                        for key in if m.1 { [32, 31] } else { [31, 32] } {
                            cells.button(
                                Key(key),
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(24))
                                    .focusable(true)
                                    .clickable(true),
                            )?;
                        }
                        Ok(())
                    })
                })
            })
        }
    }
    #[test]
    fn embedded_instrument_panel_switches_at_its_inner_width_and_keeps_focused_identity() {
        let mut storage = Storage::new();
        let mut e = Engine::<Instruments>::new_in_place_with_profile(
            &mut storage,
            (209, false, None),
            fonts(),
            Rect::new(0, 0, 800, 480),
            InstantMs(0),
            InputProfile::DESKTOP,
        )
        .unwrap();
        let top = e.active_tree().node_by_key(Key(31)).unwrap().layout_rect;
        assert_eq!(top, Rect::new(5, 5, 199, 24));
        assert_eq!(
            e.active_tree().node_by_key(Key(32)).unwrap().layout_rect.y,
            33
        );
        let pos = Point::new(10, 12);
        for (t, input) in [
            (
                1,
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos,
                },
            ),
            (
                2,
                RawInput::PointerUp {
                    id: PointerId(0),
                    pos,
                },
            ),
        ] {
            e.dispatch(input, InstantMs(t), false).unwrap();
        }
        assert_eq!(e.model().2, Some(Key(31)));
        assert_eq!(e.focus().focused_key(), Some(Key(31)));
        let id = e.active_tree().find_slot_by_key(Key(31)).unwrap();
        for (time, width) in [(3, 210), (4, 211)] {
            e.send(Some((width, true)), InstantMs(time)).unwrap();
            assert_eq!(e.active_tree().find_slot_by_key(Key(31)), Some(id));
            assert_eq!(e.focus().focused_key(), Some(Key(31)));
            let right = e.active_tree().node_by_key(Key(31)).unwrap().layout_rect;
            let left = e.active_tree().node_by_key(Key(32)).unwrap().layout_rect;
            assert_eq!((left.y, right.y), (5, 5));
            assert_eq!(left.right64() + 4, i64::from(right.x));
            assert_eq!(right.right64(), i64::from(width - 5));
        }
    }
}
