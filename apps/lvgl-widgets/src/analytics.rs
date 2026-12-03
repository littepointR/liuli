use liuli::{core::bitmap::Bitmap, prelude::*};
use liuli_widgets::{
    CartesianChart, ChartAxisSpec, ChartKind, ChartSeries,
    radial::{DialFace, RadialScale},
};

pub(super) const REVENUE: Key = Key(220);
pub(super) const VISITORS: Key = Key(221);
pub(super) const SUMMARY: Key = Key(222);
pub(super) const TARGET: Key = Key(230);
pub(super) const SESSIONS: Key = Key(231);
pub(super) const SPEED: Key = Key(232);
const RETAIL: &[i16] = &[38, 55, 44, 71, 56, 74, 63, 87, 72, 58, 79, 93];
const ONLINE: &[i16] = &[24, 32, 46, 36, 54, 48, 60, 44, 69, 81, 62, 76];
const VISITS: [i16; 12] = [31, 43, 37, 58, 48, 67, 61, 76, 72, 91, 78, 85];
const SALES: &[ChartSeries<'static>] = &[
    ChartSeries {
        name: "Clothes",
        color: Rgb565::new(5, 40, 26),
        values: &[20, 30, 23, 38, 32, 28, 34],
    },
    ChartSeries {
        name: "Books",
        color: Rgb565::new(5, 23, 29),
        values: &[15, 12, 23, 9, 18, 25, 14],
    },
    ChartSeries {
        name: "Other",
        color: Rgb565::new(28, 27, 9),
        values: &[8, 21, 11, 16, 12, 9, 19],
    },
];
pub(super) fn with_chart<T>(
    key: Key,
    accent: Rgb565,
    locale: super::Locale,
    tick: u32,
    f: impl FnOnce(CartesianChart<'_>) -> T,
) -> T {
    let sales = [0, 1, 2].map(|i| ChartSeries {
        name: locale.text(SALES[i].name),
        ..SALES[i]
    });
    let revenue = [
        ChartSeries {
            name: locale.text("Retail"),
            color: accent,
            values: RETAIL,
        },
        ChartSeries {
            name: locale.text("Online"),
            color: Rgb565::new(26, 30, 8),
            values: ONLINE,
        },
    ];
    let mut visits = VISITS;
    // Only the current month is provisional. Replay its change once per second.
    visits[11] += ((tick / 10) % 8) as i16;
    let visitors = [ChartSeries {
        name: locale.text("Visitors"),
        color: accent,
        values: &visits,
    }];
    let (kind, series, labels, visible) = match key {
        SUMMARY => (ChartKind::StackedBar, &sales[..], &locale.weekdays()[..], 7),
        VISITORS => (ChartKind::Line, &visitors[..], &locale.months()[..], 6),
        _ => (ChartKind::GroupedBar, &revenue[..], &locale.months()[..], 6),
    };
    let axis = ChartAxisSpec {
        unit: locale.text(if key == VISITORS {
            " visits"
        } else {
            " orders"
        }),
        y_ticks: 11,
        x_labels: labels,
        ..ChartAxisSpec::DEFAULT
    };
    f(CartesianChart::new(kind, series, axis)
        .with_visible_samples(visible)
        .with_major_tick_every(2)
        .with_area_fill(key == VISITORS))
}

static SOURCE_NEEDLE: Bitmap = Bitmap::from_asset(include_bytes!("../assets/needle.l565")).unwrap();
static NEEDLE: Bitmap = SOURCE_NEEDLE.around_pivot(3, 4).unwrap();

pub(super) fn dial(
    key: Key,
    tick: u32,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let face = DialFace::fit(canvas.size(), 6);
    let colors = [
        props.accent,
        Rgb565::new(23, 34, 4),
        Rgb565::new(19, 23, 26),
    ];
    let percent = RadialScale {
        min: 0,
        max: 100,
        start_deg: -90,
        sweep_deg: 360,
    };

    match key {
        TARGET => {
            for (i, (offset, period)) in [(0, 37), (5, 47), (10, 59)].into_iter().enumerate() {
                let track = face.inset(offset);
                percent.arc(
                    track,
                    0,
                    100,
                    3,
                    props.border_color().unwrap_or(props.fg),
                    canvas,
                )?;
                percent.arc(track, 0, target_value(tick, period), 3, colors[i], canvas)?;
            }
        }
        SESSIONS => {
            let shares = sessions(tick);
            let first = shares[0];
            let second = first + shares[1];
            for (i, (from, to, width)) in
                [(0, first - 1, 3), (first, second - 1, 6), (second, 99, 9)]
                    .into_iter()
                    .enumerate()
            {
                percent.arc(face, from, to, width, colors[i], canvas)?;
            }
        }
        SPEED => {
            let scale = RadialScale {
                min: 10,
                max: 60,
                start_deg: 157,
                sweep_deg: 225,
            };
            for (i, (a, b)) in [(10, 25), (25, 45), (45, 60)].into_iter().enumerate() {
                scale.arc(face, a, b, 4, colors[i], canvas)?;
            }
            scale.ticks(face.inset(4), 21, 4, props.fg, canvas)?;
            for (value, label) in [
                (10, "10"),
                (20, "20"),
                (30, "30"),
                (40, "40"),
                (50, "50"),
                (60, "60"),
            ] {
                scale.label(
                    face.inset(20),
                    value,
                    label,
                    FontId::Small12,
                    props.fg,
                    canvas,
                )?;
            }
            face.inset(8)
                .needle(&NEEDLE, scale.angle(speed(tick)), canvas)?;
        }
        _ => {}
    }
    Ok(())
}
pub(super) fn speed(tick: u32) -> i16 {
    let phase = tick % 100;
    10 + phase.min(100 - phase) as i16
}

fn wave(tick: u32, period: u32) -> i16 {
    let phase = tick % (period * 2);
    (100 * phase.min(2 * period - phase) / period) as i16
}
pub(super) fn target_value(tick: u32, period: u32) -> i16 {
    30 + wave(tick, period) * 2 / 3
}
pub(super) fn sessions(tick: u32) -> [i16; 3] {
    let first = 25 + wave(tick, 57) / 4;
    let second = 25 + wave(tick, 31) / 5;
    [first, second, 100 - first - second]
}
