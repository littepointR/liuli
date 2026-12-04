use liuli::core::geometry::IntoStorage;
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{CartesianChart, ChartAxisSpec, ChartKind, ChartNavigation, ChartSeries, rgb8};

const SERIES: &[ChartSeries<'static>] = &[
    ChartSeries {
        name: "Pump",
        values: &[12, 25, 42, 70, 15, 60],
        color: rgb8(192, 64, 32),
    },
    ChartSeries {
        name: "Fan",
        values: &[65, 44, 16, 80, 32],
        color: rgb8(32, 160, 96),
    },
];
const LABELS: &[&str] = &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

fn energy_chart() -> CartesianChart<'static> {
    let axis = ChartAxisSpec {
        y_ticks: 11,
        ..ChartAxisSpec::DEFAULT.with_x_labels(LABELS).with_unit("W")
    };
    CartesianChart::new(ChartKind::GroupedBar, SERIES, axis)
        .with_visible_samples(3)
        .with_major_tick_every(2)
}

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/small12.lf4")).unwrap())
}

#[test]
fn slot_boundaries_extremes_and_stacked_endpoints_share_the_scale() {
    let chart = energy_chart();
    for width in [0, 1, 2, 5, 37, 113, 219] {
        for scroll in [0, 1, 7, u32::MAX] {
            let g = chart.geometry(Size::new(width, 96), 12, scroll);
            assert!(g.scroll_x() <= g.max_scroll_x());
            for x in g.plot.x..g.plot.right64() as i32 {
                let p = Point::new(x, g.plot.y);
                let group = g.sample_at(p).unwrap();
                assert!(
                    g.sample_slot(group).unwrap().contains_point(p),
                    "{g:?} {group} {x}"
                );
            }
            assert_eq!(g.sample_at(Point::new(g.plot.right64() as i32, 3)), None);
        }
    }
    let g = chart.geometry(Size::new(217, 99), 16, u32::MAX);
    assert_eq!(
        g.sample_at(Point::new((g.plot.right64() - 1) as i32, g.plot.y)),
        Some(5)
    );
    assert_eq!(chart.readings(g, 5).count(), 1);
    let items: Vec<_> = chart.readings(g, 4).collect();
    assert_eq!(items.len(), 2);
    assert!(items[0].anchor.x < items[1].anchor.x);
    for item in items {
        assert_eq!(g.sample_at(item.anchor), Some(4));
    }
    let stack = [
        ChartSeries {
            values: &[-40, i16::MAX],
            ..SERIES[0]
        },
        ChartSeries {
            values: &[-30, i16::MAX],
            ..SERIES[1]
        },
        ChartSeries {
            values: &[20, i16::MIN],
            ..SERIES[1]
        },
    ];
    let stacked = CartesianChart::new(
        ChartKind::StackedBar,
        &stack,
        ChartAxisSpec::DEFAULT.with_auto_range(true),
    );
    let gs = stacked.geometry(Size::new(240, 120), 12, 0);
    let a: Vec<_> = stacked.readings(gs, 0).collect();
    assert_eq!(a[0].anchor.y, gs.value_y(-40));
    assert_eq!(a[1].anchor.y, gs.value_y(-70));
    assert_eq!(a[2].anchor.y, gs.value_y(20));
    let empty = CartesianChart::new(ChartKind::Line, &[], ChartAxisSpec::DEFAULT);
    assert_eq!(
        empty
            .geometry(Size::new(80, 40), 12, 4)
            .sample_at(Point::new(40, 20)),
        None
    );
    let constant = [ChartSeries {
        values: &[i16::MAX],
        ..SERIES[0]
    }];
    let single = CartesianChart::new(
        ChartKind::Line,
        &constant,
        ChartAxisSpec::DEFAULT.with_auto_range(true),
    );
    let gs = single.geometry(Size::new(220, 100), 12, 0);
    assert_eq!(
        gs.sample_at(single.readings(gs, 0).next().unwrap().anchor),
        Some(0)
    );
}

const SIZE: Size = Size::new(220, 110);
const CHART: Key = Key(3);
struct EnergyMonitor;
enum Event {
    Touch(PointerEvent),
    Step(i16),
}
struct Model {
    chart: CartesianChart<'static>,
    nav: ChartNavigation,
    line_height: u32,
    rev: u32,
}
impl App for EnergyMonitor {
    type Model = Model;
    type ViewState = ();
    type Msg = Event;

    fn view(m: &Model) -> impl Scene {
        let rev = m.rev;
        layout(
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            move |ui| {
                ui.scroll_y(
                    Key(2),
                    NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                    |content| {
                        content.custom(
                            CHART,
                            NodeProps::new()
                                .size(Length::Fill(1), Length::Px(SIZE.height))
                                .fg(rgb8(240, 240, 240))
                                .bg(rgb8(20, 28, 32))
                                .input(ChartNavigation::INPUT),
                        )?;
                        content.set_custom_rev(CHART, rev)?;
                        content.column(
                            Key(4),
                            Props::new().size(Length::Fill(1), Length::Px(120)),
                            |_| Ok(()),
                        )
                    },
                )
            },
        )
    }

    fn on_pointer(_: &Model, key: Key, event: PointerEvent) -> Option<Event> {
        (key == CHART).then_some(Event::Touch(event))
    }

    fn on_action(_: &Model, action: UiAction) -> Option<Event> {
        match action.kind {
            ActionKind::Adjust(n) if action.key == CHART => Some(Event::Step(n)),
            _ => None,
        }
    }

    fn update(m: &mut Model, msg: Event, _: InstantMs) -> Change {
        let geo = m.chart.geometry(SIZE, m.line_height, m.nav.scroll_x);
        let changed = match msg {
            Event::Touch(p) => m.nav.pointer(geo, p),
            Event::Step(n) => m.nav.step(geo, n.into()),
        };
        if changed {
            m.rev += 1;
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn paint_model(
        m: &Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key != CHART {
            return Ok(());
        }
        let chart = m.chart;
        chart.paint(
            chart.geometry(
                canvas.size(),
                canvas.line_height(FontId::Small12),
                m.nav.scroll_x,
            ),
            m.nav.display_cursor(),
            props,
            canvas,
        )
    }
}

#[test]
fn energy_monitor_scrolls_without_selecting_and_reads_the_group_at_the_rendered_bars() {
    let font = fonts();
    let line_height = font.line_height(FontId::Small12);
    let mut storage = Storage::new();
    let mut session = AppSession::<EnergyMonitor>::new(
        &mut storage,
        Model {
            chart: energy_chart(),
            nav: Default::default(),
            line_height,
            rev: 1,
        },
        font,
        SIZE,
        InstantMs(0),
        true,
    )
    .unwrap();
    let chart = energy_chart();
    let geo = chart.geometry(SIZE, line_height, 0);
    let y = geo.plot.y + 10;
    let start = Point::new(geo.plot.right64() as i32 - 10, y);
    let end = Point::new(start.x - 79, y);
    let fixed_axis = |s: &AppSession<'_, '_, EnergyMonitor>| -> Vec<u16> {
        (geo.plot.y..geo.plot.bottom64() as i32)
            .flat_map(|y| (0..geo.plot.x as u32 - 3).map(move |x| s.screen().pixel(x, y as u32)))
            .collect()
    };
    let baseline = fixed_axis(&session);
    let mut now = 0;
    let mut send = |session: &mut AppSession<'_, '_, EnergyMonitor>, input| {
        now += 8;
        session.step(InstantMs(now), Some(input), true).unwrap();
    };
    let down = |pos| RawInput::PointerDown {
        id: PointerId(0),
        pos,
    };
    let up = |pos| RawInput::PointerUp {
        id: PointerId(0),
        pos,
    };
    let mv = |pos| RawInput::PointerMove {
        id: PointerId(0),
        pos,
    };
    send(&mut session, down(start));
    send(&mut session, up(end)); // Coalesced release, with no intervening Move.
    assert_eq!(session.engine().model().nav.cursor.sample_index, None);
    send(&mut session, down(start));
    send(&mut session, mv(end));
    send(&mut session, up(end));
    assert_eq!(session.engine().model().nav.cursor.sample_index, None);
    assert_eq!(session.engine().model().nav.scroll_x, 79);
    let scrolled = chart.geometry(SIZE, line_height, 79);
    assert_eq!(baseline, fixed_axis(&session));
    let slot = scrolled.sample_slot(3).unwrap();
    let tap = Point::new(slot.x + slot.w as i32 / 2, y);
    let index = scrolled.sample_at(tap).unwrap();
    send(&mut session, down(tap));
    assert_eq!(
        session.engine().model().nav.display_cursor().sample_index,
        Some(index)
    );
    assert_eq!(session.engine().model().nav.cursor.sample_index, None);
    send(&mut session, up(tap));
    assert_eq!(
        session.engine().model().nav.cursor.sample_index,
        Some(index)
    );
    for item in chart.readings(scrolled, index) {
        assert!(scrolled.plot.contains_point(item.anchor));
        assert_eq!(
            session
                .screen()
                .pixel(item.anchor.x as u32, item.anchor.y as u32 + 1),
            SERIES[item.series_index].color.into_storage()
        );
    }
    let command_text = |text: &str| {
        session.engine().active_commands().as_slice().iter().any(|c| {
        matches!(c, liuli::core::paint::PaintCmd::InlineText { bytes, len, .. } if &bytes[..usize::from(*len)] == text.as_bytes())
    })
    };
    for s in SERIES {
        assert!(command_text(&format!("{}W", s.values[index])));
    }
    let selected = session.engine().model().nav.cursor;
    send(&mut session, down(start));
    assert_ne!(session.engine().model().nav.display_cursor(), selected);
    send(&mut session, RawInput::PointerCancel { id: PointerId(0) });
    assert_eq!(session.engine().model().nav.cursor, selected);
    assert_eq!(session.engine().model().nav.display_cursor(), selected);
    send(&mut session, RawInput::Activate);
    send(&mut session, RawInput::Adjust(1));
    assert_eq!(
        session.engine().model().nav.cursor.sample_index,
        Some(index + 1)
    );
    let saved = session.engine().model().nav;
    send(&mut session, down(Point::new(start.x, 85)));
    send(&mut session, mv(Point::new(start.x, 40)));
    send(&mut session, up(Point::new(start.x, 39)));
    assert!(
        session
            .engine()
            .active_tree()
            .node_by_key(Key(2))
            .unwrap()
            .scroll_y
            > 0
    );
    assert_eq!(session.engine().model().nav.cursor, saved.cursor);
}

#[test]
fn sensor_trend_fades_continuously_across_the_sample_join_and_render_bands() {
    const SENSORS: &[ChartSeries<'static>] = &[ChartSeries {
        name: "Outlet",
        values: &[80, 80, 40, 78],
        color: rgb8(240, 48, 128),
    }];
    let axis = ChartAxisSpec {
        show_legend: false,
        y_ticks: 0,
        ..ChartAxisSpec::DEFAULT
    };
    let chart = CartesianChart::new(ChartKind::Line, SENSORS, axis).with_area_fill(true);
    let font = fonts();
    let line_height = font.line_height(FontId::Small12);
    let mut storage = Storage::new();
    let session = AppSession::<EnergyMonitor>::new(
        &mut storage,
        Model {
            chart,
            nav: Default::default(),
            line_height,
            rev: 1,
        },
        font,
        SIZE,
        InstantMs(0),
        true,
    )
    .unwrap();
    assert!(session.snapshot().bands > 1);
    let geo = chart.geometry(SIZE, line_height, 0);
    let center = chart.readings(geo, 1).next().unwrap().anchor;
    let x = center.x as u32;
    let screen = session.screen();
    let bg = rgb8(20, 28, 32).into_storage();
    for y in [40, 47, 48, 79, 80, 96] {
        assert_eq!(
            screen.pixel(x - 2, y),
            screen.pixel(x + 2, y),
            "gradient seam at {y}"
        );
    }
    assert_eq!(
        screen.pixel(x, center.y as u32),
        SENSORS[0].color.into_storage()
    );
    assert_ne!(screen.pixel(x, 40), screen.pixel(x, 80));
    assert_eq!(screen.pixel(x, 109), bg);
    assert_eq!(screen.pixel(x + 30, 10), bg);
    let commands = session.engine().active_commands().as_slice();
    #[cfg(feature = "surfaces")]
    assert_eq!(
        commands
            .iter()
            .filter(|c| matches!(c, liuli::core::paint::PaintCmd::GradientArea { .. }))
            .count(),
        3
    );
    #[cfg(not(feature = "surfaces"))]
    {
        let fills = commands
            .iter()
            .filter(|c| matches!(c, liuli::core::paint::PaintCmd::GradientRect { .. }))
            .count();
        assert!((3..=90).contains(&fills), "{fills}");
    }
}

#[test]
fn long_months_borrow_free_space_and_a_long_unit_survives_without_a_fixed_string_limit() {
    use liuli::core::paint::PaintCmd;
    const LONG_UNIT: &str = " kilopascals relative to the calibration reference manifold";
    const SERIES: &[ChartSeries<'_>] = &[ChartSeries {
        name: "Gauge",
        values: &[16, 30, 20, 42],
        color: rgb8(32, 160, 96),
    }];
    let axis = ChartAxisSpec {
        y_ticks: 0,
        ..ChartAxisSpec::DEFAULT
            .with_x_labels(&["September", "Reading", "Setting", "December"])
            .with_unit(LONG_UNIT)
    };
    let chart = CartesianChart::new(ChartKind::Line, SERIES, axis);
    let font = FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    for width in [195, 920] {
        let mut storage = Box::new(Storage::new());
        let mut nav = ChartNavigation::default();
        nav.cursor.sample_index = Some(0);
        let s = AppSession::<EnergyMonitor>::new(
            &mut storage,
            Model {
                chart,
                nav,
                line_height: font.line_height(FontId::Small12),
                rev: 1,
            },
            font,
            Size::new(width, 110),
            InstantMs(0),
            true,
        )
        .unwrap();
        let mut legend = String::new();
        let mut endpoints = 0;
        for cmd in s.engine().active_commands().as_slice() {
            if let PaintCmd::InlineText {
                bytes, len, clip, ..
            } = cmd
            {
                let text = std::str::from_utf8(&bytes[..usize::from(*len)]).unwrap();
                if clip.y == 0 {
                    legend.push_str(text);
                }
                if ["September", "December"].contains(&text) {
                    let expected = liuli::core::layout::TextMeasurer::measure(
                        &font,
                        text,
                        liuli::core::layout::TextMeasureSpec::new(FontId::Small12, 1024),
                    );
                    assert!(
                        clip.w >= expected.size.width,
                        "{text} needs {}px but got {clip:?}",
                        expected.size.width
                    );
                    endpoints += 1;
                }
            }
        }
        assert_eq!(endpoints, 2);
        if width == 920 {
            assert!(legend.contains(LONG_UNIT), "incomplete unit {legend:?}");
        }
    }
}

#[test]
fn replacing_samples_clamps_scroll_and_does_not_commit_the_previous_contact() {
    let chart = energy_chart();
    let mut nav = ChartNavigation::default();
    let s = Size::new(260, 110);
    for _ in 0..6 {
        nav.step(chart.geometry(s, 14, nav.scroll_x), 1);
    }
    assert_eq!(nav.cursor.sample_index, Some(5));
    let geometry = chart.geometry(s, 14, nav.scroll_x);
    let local = geometry.sample_slot(5).unwrap();
    let down = PointerEvent::new(
        PointerPhase::Down,
        Point::new(local.x + 1, local.y + 2),
        Point::zero(),
        s,
    );
    nav.pointer(geometry, down);
    let series = [ChartSeries {
        values: &[42],
        ..SERIES[0]
    }];
    let single = CartesianChart::new(ChartKind::Line, &series, ChartAxisSpec::DEFAULT);
    let g = single.geometry(s, 14, nav.scroll_x);
    assert!(nav.reconcile(g));
    assert_eq!((nav.scroll_x, nav.display_cursor().sample_index), (0, None));
    nav.pointer(
        g,
        PointerEvent {
            phase: PointerPhase::Up,
            ..down
        },
    );
    assert_eq!(nav.cursor.sample_index, None);
    assert!(nav.step(g, 1));
    assert_eq!(nav.cursor.sample_index, Some(0));
}

#[test]
fn telemetry_interaction_hits_exact_painted_plot_without_rebuilding_axis() {
    struct TelemetryApp;
    struct TelemetryModel {
        interaction: liuli_widgets::TelemetryInteraction,
        samples: [i16; 5],
    }
    #[derive(Debug)]
    enum Msg {
        Pointer(PointerEvent),
    }
    impl App for TelemetryApp {
        type Model = TelemetryModel;
        type ViewState = ();
        type Msg = Msg;
        fn view(_: &TelemetryModel) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                ui.custom(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .input(InputSpec::SCRUB_X)
                        .fg(rgb8(255, 255, 255))
                        .bg(rgb8(0, 0, 0))
                        .accent(rgb8(32, 128, 255)),
                )
            })
        }
        fn paint_model(
            m: &TelemetryModel,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                let mut axis = ChartAxisSpec::DEFAULT
                    .with_range(0, 100)
                    .with_x_labels(&["T0", "T4"])
                    .with_unit("%");
                axis.y_ticks = 2;
                let series = [ChartSeries {
                    name: "Load",
                    color: props.accent,
                    values: &m.samples,
                }];
                m.interaction.paint(&series, axis, None, props, canvas)?;
            }
            Ok(())
        }
        fn on_pointer(_: &TelemetryModel, key: Key, ev: PointerEvent) -> Option<Msg> {
            (key == Key(2)).then_some(Msg::Pointer(ev))
        }
        fn on_action(_: &TelemetryModel, _: UiAction) -> Option<Msg> {
            None
        }
        fn update(m: &mut TelemetryModel, msg: Msg, _: InstantMs) -> Change {
            match msg {
                Msg::Pointer(ev) if m.interaction.on_pointer(ev) => Change::View,
                _ => Change::Unchanged,
            }
        }
    }

    let font = fonts();
    let size = Size::new(240, 110);
    let mut store = Storage::new();
    let mut s: AppSession<'_, '_, TelemetryApp> = AppSession::new(
        &mut store,
        TelemetryModel {
            interaction: liuli_widgets::TelemetryInteraction::new(),
            samples: [10, 35, 60, 85, 45],
        },
        font,
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let plot = s.engine().model().interaction.plot_rect();
    assert!(!plot.is_empty());
    assert_eq!(s.engine().model().interaction.cached_size(), size);
    assert_eq!(s.engine().model().interaction.sample_count(), 5);
    assert_eq!(s.engine().model().interaction.series_count(), 1);

    // Click center of plot -> hits middle sample (index 2) without reconstructing ChartAxisSpec.
    let mid = Point::new(plot.x + plot.w as i32 / 2, plot.y + plot.h as i32 / 2);
    let id = PointerId(1);
    s.step(
        InstantMs(1),
        Some(RawInput::PointerDown { id, pos: mid }),
        true,
    )
    .unwrap();
    assert_eq!(s.engine().model().interaction.sample_index(), Some(2));
    // Drag to right edge of plot -> hits last sample (index 4).
    let right = Point::new(plot.x + plot.w as i32 - 1, mid.y);
    s.step(
        InstantMs(2),
        Some(RawInput::PointerMove { id, pos: right }),
        true,
    )
    .unwrap();
    assert_eq!(s.engine().model().interaction.sample_index(), Some(4));
}

#[test]
fn chart_caption_font_and_theme_typography_caption_change_rendered_metrics() {
    use liuli_widgets::{Theme, paint_telemetry_chart, tokens::Typography};

    struct FontChartApp;
    struct FontChartModel {
        caption_font: FontId,
        interaction: liuli_widgets::TelemetryInteraction,
    }
    impl App for FontChartApp {
        type Model = FontChartModel;
        type ViewState = ();
        type Msg = ();
        fn view(_: &FontChartModel) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                ui.custom(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .fg(rgb8(255, 255, 255))
                        .bg(rgb8(0, 0, 0))
                        .accent(rgb8(32, 128, 255)),
                )
            })
        }
        fn paint_model(
            m: &FontChartModel,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                let theme = Theme::DARK.with_typography(Typography {
                    caption: m.caption_font,
                    ..Typography::STANDARD
                });
                let axis = ChartAxisSpec::for_theme(&theme)
                    .with_range(0, 100)
                    .with_x_labels(&["A", "B"]);
                let series = [ChartSeries {
                    name: "Sig",
                    color: props.accent,
                    values: &[20, 60, 40],
                }];
                m.interaction.paint(&series, axis, None, props, canvas)?;
                let _ = paint_telemetry_chart(
                    &series,
                    axis,
                    None,
                    liuli_widgets::ChartCursor::default(),
                    props,
                    canvas,
                );
            }
            Ok(())
        }
        fn on_action(_: &FontChartModel, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut FontChartModel, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
    }

    let small_lf4 = Lf4Font::from_bytes(include_bytes!("assets/small12.lf4")).unwrap();
    let body_lf4 = Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap();
    let font_set = FontSet::single(body_lf4).with_slot(FontId::Small12, small_lf4);
    let size = Size::new(260, 140);

    let mut store_a = Storage::new();
    let s_small: AppSession<'_, '_, FontChartApp> = AppSession::new(
        &mut store_a,
        FontChartModel {
            caption_font: FontId::Small12,
            interaction: liuli_widgets::TelemetryInteraction::new(),
        },
        font_set.clone(),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut store_b = Storage::new();
    let s_large: AppSession<'_, '_, FontChartApp> = AppSession::new(
        &mut store_b,
        FontChartModel {
            caption_font: FontId::Body16,
            interaction: liuli_widgets::TelemetryInteraction::new(),
        },
        font_set,
        size,
        InstantMs(0),
        true,
    )
    .unwrap();

    let lh_small = s_small.engine().model().interaction.line_height();
    let lh_large = s_large.engine().model().interaction.line_height();
    assert!(
        lh_large > lh_small,
        "Body16 caption_font line height ({lh_large}) must exceed Small12 ({lh_small})"
    );
    assert_ne!(
        s_small.engine().model().interaction.plot_rect(),
        s_large.engine().model().interaction.plot_rect()
    );
    assert!(
        s_large
            .engine()
            .active_commands()
            .as_slice()
            .iter()
            .any(|cmd| {
                matches!(
                    cmd,
                    liuli::core::paint::PaintCmd::InlineText { font, .. } if *font == FontId::Body16
                )
            })
    );
}
