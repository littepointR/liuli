#![cfg(feature = "output-routing")]
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{SelectableTable, TableColumn, Theme, data_table, selectable_table};
use std::cell::Cell;

const COLUMNS: [TableColumn; 2] = [
    TableColumn::new("A", Length::Fill(1), TextAlign::Start),
    TableColumn::new("B", Length::Fill(1), TextAlign::End),
];
const ROWS: &[&[&str]] = &[&["A", "1"], &["B", "2"], &["C", "3"]];

#[derive(Clone, Debug, Default)]
struct Account {
    selected: Option<u16>,
}
output_sources! { struct Fields for Account { Selection: Option<u16> => selected } }
const TABLE: SelectableTable = selectable_table!(20, COLUMNS.len(), Fields::Selection.source());
thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
struct View<const ROUTED: bool, const CUSTOM: bool = false>;

impl<const ROUTED: bool, const CUSTOM: bool> App for View<ROUTED, CUSTOM> {
    type Msg = Option<u16>;
    type Model = Account;
    type ViewState = ();

    const OUTPUT_VIEW: Option<OutputView<Account, ()>> =
        Some(OutputView::model(Fields::read, |m, values, out| {
            if ROUTED {
                BUILDS.set(BUILDS.get() + 1);
            }
            out.root(Key(1), Props::new().bg(Theme::DARK.background), |ui| {
                if ROUTED {
                    TABLE.show(ui, values, &COLUMNS, ROWS, 18, Theme::DARK)
                } else {
                    data_table(
                        ui,
                        20,
                        &COLUMNS,
                        ROWS,
                        m.selected.map(usize::from),
                        18,
                        Theme::DARK,
                    )
                }?;
                #[cfg(feature = "interactive-overlays")]
                if CUSTOM {
                    let row =
                        liuli_widgets::data::data_table_row_key(20, COLUMNS.len(), 1).unwrap();
                    ui.style_parts(row, Row::parts().paint_with(&ROW_MARKER).resolved())?;
                }
                Ok(())
            })
        }));

    fn on_action(_: &Account, event: UiAction) -> Option<Self::Msg> {
        TABLE.row_action(ROWS.len(), event).map(Some)
    }
    fn update(m: &mut Account, v: Self::Msg, _: InstantMs) -> Change {
        let changed = Fields::Selection.set(m, v);
        if ROUTED { changed } else { Change::View }
    }
}
fn face() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap())
}

#[test]
fn three_rows_share_one_field_and_keep_the_reference_picture_on_select_clear_and_press() {
    let mut a = Box::new(Storage::new());
    let mut b = Box::new(Storage::new());
    let mut live = AppSession::<View<true>>::new(
        &mut a,
        Account::default(),
        face(),
        Size::new(128, 96),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut full = AppSession::<View<false>>::new(
        &mut b,
        Account::default(),
        face(),
        Size::new(128, 96),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut t = 0;
    for v in [
        Some(0),
        Some(2),
        Some(2),
        None,
        Some(1),
        Some(u16::MAX),
        Some(1),
    ] {
        t += 10;
        let before = BUILDS.get();
        live.message(InstantMs(t), v, true).unwrap();
        full.message(InstantMs(t), v, true).unwrap();
        assert_eq!(
            live.screen().diff_first_mismatch(full.screen()),
            None,
            "selection {v:?}"
        );
        assert_eq!(
            BUILDS.get(),
            before,
            "selection {v:?} triggered a full build"
        );
    }
    for row in [1usize, 2, 0] {
        let key = liuli_widgets::data::data_table_row_key(20, COLUMNS.len(), row).unwrap();
        let tree = live.engine().active_tree();
        let r = tree.screen_visible_rect(tree.find_slot_by_key(key).unwrap());
        let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
        for input in [
            RawInput::PointerDown {
                id: PointerId(1),
                pos,
            },
            RawInput::PointerUp {
                id: PointerId(1),
                pos,
            },
        ] {
            t += 20;
            let before = BUILDS.get();
            live.step(InstantMs(t), Some(input), true).unwrap();
            full.step(InstantMs(t), Some(input), true).unwrap();
            assert_eq!(
                live.screen().diff_first_mismatch(full.screen()),
                None,
                "row {row}, {input:?}"
            );
            assert_eq!(BUILDS.get(), before, "full build on row {row}, {input:?}");
        }
        assert_eq!(live.engine().model().selected, Some(row as u16));
    }
}

struct Colors;
impl App for Colors {
    type Model = ();
    type Msg = ();
    type ViewState = ();
    fn view(_: &()) -> impl Scene {
        layout(Key(1), Props::new(), |ui| {
            ui.column(
                Key(2),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |col| {
                    let style = Row::parts()
                        .background(
                            PartStyle::new()
                                .on(
                                    VisualState::CHECKED,
                                    PartStyle::new().solid(Rgb565::new(31, 0, 0)),
                                )
                                .on(
                                    VisualState::PRESSED,
                                    PartStyle::new().solid(Rgb565::new(0, 0, 31)),
                                )
                                .on(
                                    VisualState::DISABLED,
                                    PartStyle::new().solid(Rgb565::new(0, 63, 0)),
                                ),
                        )
                        .resolved();
                    for i in 0..2 {
                        let p = NodeProps::new()
                            .size(Length::Px(64), Length::Px(22))
                            .bg(Rgb565::new(0, 0, 0))
                            .checked(true)
                            .enabled(i == 0)
                            .focusable(true)
                            .clickable(true)
                            .with_parts(style);
                        col.row(Key(3 + i), p, |_| Ok(()))?;
                    }
                    Ok(())
                },
            )
        })
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }
    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
}

#[test]
fn explicit_pressed_and_disabled_fills_take_precedence_over_selected_fill() {
    let mut store = Box::new(Storage::new());
    let mut app = AppSession::<Colors>::new(
        &mut store,
        (),
        face(),
        Size::new(64, 44),
        InstantMs(0),
        true,
    )
    .unwrap();
    assert_eq!(app.screen().pixel(8, 8), 0xf800);
    assert_eq!(app.screen().pixel(8, 30), 0x07e0);
    app.step(
        InstantMs(20),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: Point::new(8, 8),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.screen().pixel(8, 8), 0x001f);
    assert_eq!(app.screen().pixel(8, 30), 0x07e0);
    app.step(
        InstantMs(40),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: Point::new(8, 8),
        }),
        true,
    )
    .unwrap();
    assert_eq!(app.screen().pixel(8, 8), 0xf800);
}

#[derive(Clone, Copy, Default)]
struct Room {
    first: Option<u16>,
    second: Option<u16>,
    light: bool,
    other: bool,
}
output_sources! { struct RoomFields for Room {
    First: Option<u16> => first, Second: Option<u16> => second, Other: bool => other,
}}
const FIRST: SelectableTable = selectable_table!(50, 1, RoomFields::First.source());
const SECOND: SelectableTable = selectable_table!(500, 1, RoomFields::Second.source());
const NAMES: &[&[&str]] = &[
    &["A"],
    &["B"],
    &["C"],
    &["D"],
    &["E"],
    &["F"],
    &["G"],
    &["H"],
];
const ONE: &[TableColumn] = &[TableColumn::new("Id", Length::Fill(1), TextAlign::Start)];
struct TwoTables<const ROUTED: bool>;
impl<const ROUTED: bool> App for TwoTables<ROUTED> {
    type Model = Room;
    type ViewState = ();
    type Msg = (Option<u16>, Option<u16>, bool, bool);
    const OUTPUT_VIEW: Option<OutputView<Room, ()>> =
        Some(OutputView::model(RoomFields::read, |m, v, out| {
            if ROUTED {
                BUILDS.set(BUILDS.get() + 1);
            }
            let theme = if m.light { Theme::LIGHT } else { Theme::DARK };
            out.root(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(theme.background),
                |ui| {
                    ui.row(
                        Key(2),
                        NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                        |r| {
                            for (table, base, selected) in
                                [(&FIRST, 50, m.first), (&SECOND, 500, m.second)]
                            {
                                if ROUTED {
                                    table.show(r, v, ONE, NAMES, 14, theme)?;
                                } else {
                                    data_table(
                                        r,
                                        base,
                                        ONE,
                                        NAMES,
                                        selected.map(usize::from),
                                        14,
                                        theme,
                                    )?;
                                }
                            }
                            Ok(())
                        },
                    )
                },
            )
        }));
    fn on_action(_: &Room, _: UiAction) -> Option<Self::Msg> {
        None
    }
    fn update(m: &mut Room, (first, second, light, other): Self::Msg, _: InstantMs) -> Change {
        let change = RoomFields::First
            .set(m, first)
            .merge(RoomFields::Second.set(m, second))
            .merge(RoomFields::Other.set(m, other));
        if !ROUTED || m.light != light {
            m.light = light;
            Change::View
        } else {
            change
        }
    }
}

#[test]
fn independent_eight_row_tables_survive_cross_field_batches_and_theme_remount() {
    let mut a = Box::new(Storage::new());
    let mut b = Box::new(Storage::new());
    let mut live = AppSession::<TwoTables<true>>::new(
        &mut a,
        Room::default(),
        face(),
        Size::new(180, 160),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut full = AppSession::<TwoTables<false>>::new(
        &mut b,
        Room::default(),
        face(),
        Size::new(180, 160),
        InstantMs(0),
        true,
    )
    .unwrap();
    for (i, msg) in [
        (Some(0), None, false, false),
        (Some(7), None, false, true),
        (Some(7), Some(7), false, false),
        (Some(5), Some(2), false, false),
        (Some(5), Some(2), false, true),
        (Some(3), Some(4), true, true),
        (None, None, true, true),
        (Some(u16::MAX), Some(64), true, false),
        (Some(0), Some(0), true, true),
    ]
    .into_iter()
    .enumerate()
    {
        let before = BUILDS.get();
        let now = InstantMs((i as u64 + 1) * 10);
        #[cfg(feature = "routing-trace")]
        eprintln!("BATCH {i} {msg:?}");
        live.message(now, msg, true).unwrap();
        full.message(now, msg, true).unwrap();
        assert_eq!(
            live.screen().diff_first_mismatch(full.screen()),
            None,
            "batch {i} {msg:?}"
        );
        assert_eq!(
            BUILDS.get() - before,
            usize::from(i == 5),
            "batch {i} {msg:?}"
        );
    }
}

#[cfg(feature = "interactive-overlays")]
static ROW_MARKER: PartPainter = PartPainter(|part, props, canvas| {
    if part.role == WidgetPart::Foreground && (props.checked() || canvas.state.pressed) {
        canvas.fill(Rect::new(4, 4, 18, 8), Rgb565::new(31, 0, 31))?;
    }
    Ok(PaintOverride::Default)
});

#[cfg(feature = "interactive-overlays")]
#[test]
fn custom_container_foreground_spanning_cells_keeps_the_full_path() {
    let mut a = Box::new(Storage::new());
    let mut b = Box::new(Storage::new());
    let mut live = AppSession::<View<true, true>>::new(
        &mut a,
        Account::default(),
        face(),
        Size::new(100, 67),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut full = AppSession::<View<false, true>>::new(
        &mut b,
        Account::default(),
        face(),
        Size::new(100, 67),
        InstantMs(0),
        true,
    )
    .unwrap();
    let key = liuli_widgets::data::data_table_row_key(20, 2, 1).unwrap();
    let tree = live.engine().active_tree();
    let rect = tree.screen_visible_rect(tree.find_slot_by_key(key).unwrap());
    let pos = Point::new(rect.x + 4, rect.y + 4);
    for (i, input) in [
        RawInput::PointerDown {
            id: PointerId(2),
            pos,
        },
        RawInput::PointerUp {
            id: PointerId(2),
            pos,
        },
    ]
    .into_iter()
    .enumerate()
    {
        let before = BUILDS.get();
        let now = InstantMs(10 * (i as u64 + 1));
        full.step(now, Some(input), true).unwrap();
        live.step(now, Some(input), true).unwrap();
        assert_eq!(live.screen().diff_first_mismatch(full.screen()), None);
        if i == 1 {
            assert!(BUILDS.get() > before);
        }
    }
    assert_eq!(live.engine().model().selected, Some(1));
}
