use super::{DemoTheme, ShowcaseModel, i18n, sections};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, ChartAxisSpec, ChartCursor, ChartSeries, DonutSlice, GaugeSpec, RichTextOptions,
    TextSpan, Theme, ThresholdBand, gauge, hit_test_rich_text, paint_bar_chart, paint_donut_chart,
    paint_gauge, paint_rich_text_with, paint_spinner, paint_status_grid, paint_telemetry_chart,
    paint_waveform, rgb8, spinner,
};

fn build_overview_spans<'a>(
    zh: bool,
    width: u32,
    load_str: &'a str,
    temp_str: &'a str,
    on_accent: Rgb565,
    fg: Rgb565,
    accent: Rgb565,
) -> [TextSpan<'a>; 6] {
    let wide = width >= 560;
    let compact = width < 380;
    [
        TextSpan::badge(if zh { "实时" } else { "LIVE" }, on_accent, accent),
        TextSpan::new(if compact {
            " "
        } else if zh {
            " 负载 "
        } else {
            " Load "
        })
        .with_color(fg)
        .with_icon(IconKind::Gauge),
        TextSpan::new(load_str).with_color(accent).with_bold(true),
        TextSpan::new(if compact {
            " "
        } else if zh {
            " 温度 "
        } else {
            " Temp "
        })
        .with_color(fg)
        .with_icon(IconKind::Thermometer),
        TextSpan::new(temp_str).with_color(rgb8(245, 158, 11)),
        TextSpan::new(if wide {
            if zh { " 切换图表" } else { " Chart" }
        } else {
            " [+]"
        })
        .with_color(accent)
        .with_underline(true)
        .with_link(1),
    ]
}

pub fn rich_text_hit(model: &ShowcaseModel, ev: PointerEvent) -> Option<u16> {
    let theme = model.theme();
    let mut buf = super::StackBuf::<24>::new();
    let _ = core::fmt::Write::write_fmt(&mut buf, format_args!("{}%", model.load));
    let mut tbuf = super::StackBuf::<24>::new();
    let _ = core::fmt::Write::write_fmt(&mut tbuf, format_args!("{}C", model.temp));
    let spans = build_overview_spans(
        model.is_zh(),
        model.viewport.width,
        buf.as_str(),
        tbuf.as_str(),
        theme.on_accent,
        theme.text,
        theme.accent,
    );
    let opts = RichTextOptions::DEFAULT
        .with_max_lines(2, true)
        .with_mono(theme.is_monochrome());
    let small = Lf4Font::from_bytes(super::SHOWCASE_SMALL_LF4).ok();
    if let Some(small_f) = small {
        let fonts = FontSet::new(model.body_font, small_f);
        hit_test_rich_text(
            Some(&fonts),
            &spans,
            model.body_font(),
            ev.size.width,
            opts,
            ev.local,
        )
    } else {
        hit_test_rich_text(
            Some(&model.body_font),
            &spans,
            model.body_font(),
            ev.size.width,
            opts,
            ev.local,
        )
    }
}

pub fn build(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    let w = model.viewport.width;
    let h = model.viewport.height;
    let inline_spark = w >= 480;
    let card_h = model.card_height();
    let card_props = |gap: u16| -> NodeProps {
        NodeProps::new()
            .width(Length::Fill(1))
            .height(card_h)
            .padding(EdgeInsets::all(model.pad()))
            .gap(gap)
            .bg(theme.colors.surface_raised)
            .border(theme.border, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md.min(12))
            .smooth_corners(model.theme_style == DemoTheme::Ios)
    };

    // Telemetry header bar: animated spinner + rich text + sparkline + Live / +Step
    let spin_sz = (w.min(h) / 16).clamp(24, 34) as u16;
    ui.row(
        Key(101),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .padding(EdgeInsets::symmetric(model.pad(), 6))
            .gap(model.gap())
            .align_cross(Align::Center)
            .bg(theme.colors.surface_raised)
            .border(theme.border, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md.min(12))
            .smooth_corners(model.theme_style == DemoTheme::Ios),
        |top| {
            spinner(top, Key(102), spin_sz, model.spinner_ms(), theme)?;
            top.custom(
                Key(103),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(36))
                    .fg(theme.text)
                    .bg(theme.colors.surface_raised)
                    .accent(theme.accent)
                    .font(model.body_font())
                    .pointer_capture(PointerCaptureMode::LockX),
            )?;
            let rev103 = model
                .sample_rev
                .wrapping_mul(31)
                .wrapping_add(u32::from(model.overview_chart_mode) + 1)
                .max(1);
            top.set_custom_rev(Key(103), rev103)?;
            if inline_spark {
                let spark_w = (w * 165 / 1000).clamp(90, 200);
                top.sparkline(
                    Key(104),
                    model.overview_anim.spark.values(),
                    NodeProps {
                        width: Length::Px(spark_w),
                        height: Length::Px(34),
                        padding: EdgeInsets::all(3),
                        ..theme.sparkline()
                    },
                )?;
            }
            let btn_px = if w < 420 { 6 } else { 10 };
            top.button(
                Key(105),
                model
                    .styled_button(
                        if model.live_sample {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Primary
                        },
                        theme,
                    )
                    .width(Length::Content)
                    .height(Length::Px(30))
                    .padding(EdgeInsets::symmetric(btn_px, 0))
                    .font(FontId::Small12)
                    .text(TextRef::Static(if model.live_sample {
                        c.live_on
                    } else {
                        c.live_off
                    })),
            )?;
            top.button(
                Key(106),
                model
                    .styled_button(ButtonVariant::Outline, theme)
                    .width(Length::Content)
                    .height(Length::Px(30))
                    .padding(EdgeInsets::symmetric(btn_px, 0))
                    .font(FontId::Small12)
                    .text(TextRef::Static(c.step_btn)),
            )
        },
    )?;

    // Gauges section
    let gauge_d = if model.is_narrow() {
        (w * 36 / 100).min(h * 38 / 100).clamp(72, 112) as u16
    } else {
        (w * 13 / 100).min(h * 22 / 100).clamp(72, 128) as u16
    };
    let gauges_h = if model.scrollable() {
        Length::Content
    } else {
        Length::Px((h * 33 / 100).clamp(136, 210))
    };
    sections(
        model,
        ui,
        Key(108),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(gauges_h)
            .gap(10),
        |row| {
            row.column(Key(109), card_props(4).align_cross(Align::Center), |c_ui| {
                gauge(
                    c_ui,
                    Key(110),
                    GaugeSpec {
                        min: 0,
                        max: 100,
                        value: model.load,
                        ticks: 6,
                        diameter: gauge_d,
                        label: TextRef::Static(c.load_title),
                    },
                    theme,
                )?;
                c_ui.row(
                    Key(113),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(8)
                        .justify(Justify::Center),
                    |btns| {
                        btns.button(
                            Key(111),
                            model
                                .styled_button(ButtonVariant::Secondary, theme)
                                .width(Length::Fill(1))
                                .height(Length::Px(26))
                                .padding(EdgeInsets::ZERO)
                                .font(FontId::Small12)
                                .text(TextRef::Static("-8%")),
                        )?;
                        btns.button(
                            Key(112),
                            model
                                .styled_button(ButtonVariant::Primary, theme)
                                .width(Length::Fill(1))
                                .height(Length::Px(26))
                                .padding(EdgeInsets::ZERO)
                                .font(FontId::Small12)
                                .text(TextRef::Static("+8%")),
                        )
                    },
                )
            })?;
            row.column(Key(114), card_props(4).align_cross(Align::Center), |c_ui| {
                gauge(
                    c_ui,
                    Key(115),
                    GaugeSpec {
                        min: 20,
                        max: 90,
                        value: model.temp,
                        ticks: 6,
                        diameter: gauge_d,
                        label: TextRef::Static(c.temp_title),
                    },
                    theme,
                )?;
                c_ui.progress_bar(
                    Key(117),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(6),
                        ..theme.progress_bar(model.temp).range(20, 90, 1)
                    },
                )?;
                c_ui.progress_bar(
                    Key(116),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(8),
                        ..theme.progress_bar(model.load)
                    },
                )
            })
        },
    )?;

    // Dedicated full-width sparkline row on narrow displays
    if !inline_spark {
        ui.sparkline(
            Key(104),
            model.overview_anim.spark.values(),
            NodeProps {
                width: Length::Fill(1),
                height: Length::Px((h / 10).clamp(38, 52)),
                padding: EdgeInsets::all(4),
                ..theme.sparkline()
            },
        )?;
    }

    // Live charts section
    let chart_h = if model.scrollable() {
        Length::Px((h * 24 / 100).clamp(88, 148))
    } else {
        Length::Fill(1)
    };
    sections(
        model,
        ui,
        Key(118),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(model.card_height())
            .gap(10),
        |charts| {
            charts.custom(
                Key(120),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(chart_h)
                    .padding(EdgeInsets::all(6))
                    .bg(theme.colors.surface_raised)
                    .fg(theme.text)
                    .accent(theme.accent)
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_md.min(12))
                    .pointer_capture(PointerCaptureMode::LockX),
            )?;
            let rev = model.overview_anim.revision();
            let rev120 = rev
                .wrapping_mul(31)
                .wrapping_add(model.chart_cursor.map_or(0, |i| i as u32 + 1))
                .max(1);
            charts.set_custom_rev(Key(120), rev120)?;
            charts.custom(
                Key(121),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(chart_h)
                    .padding(EdgeInsets::all(6))
                    .bg(theme.colors.surface_raised)
                    .fg(theme.text)
                    .accent(theme.accent)
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_md.min(12))
                    .clickable(true),
            )?;
            let rev121 = rev
                .wrapping_mul(31)
                .wrapping_add(u32::from(model.overview_chart_mode) + 1)
                .max(1);
            charts.set_custom_rev(Key(121), rev121)?;
            let _ = zh;
            Ok(())
        },
    )
}

pub fn paint(
    model: &ShowcaseModel,
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let theme = model.theme();
    let mono = theme.is_monochrome();
    match key.0 {
        102 => paint_spinner(model.spinner_ms(), props, canvas),
        103 => {
            let mut buf = super::StackBuf::<24>::new();
            let _ = core::fmt::Write::write_fmt(&mut buf, format_args!("{}%", model.load));
            let mut tbuf = super::StackBuf::<24>::new();
            let _ = core::fmt::Write::write_fmt(&mut tbuf, format_args!("{}C", model.temp));
            let spans = build_overview_spans(
                zh,
                model.viewport.width,
                buf.as_str(),
                tbuf.as_str(),
                theme.on_accent,
                props.fg,
                props.accent,
            );
            let opts = RichTextOptions::DEFAULT
                .with_max_lines(2, true)
                .with_mono(mono);
            paint_rich_text_with(&spans, opts, props, canvas)
        }
        110 => paint_gauge(
            GaugeSpec {
                min: 0,
                max: 100,
                value: model.load,
                ticks: 6,
                diameter: 104,
                label: TextRef::Static(i18n::copy(model.locale).load_title),
            },
            props,
            canvas,
        ),
        115 => paint_gauge(
            GaugeSpec {
                min: 20,
                max: 90,
                value: model.temp,
                ticks: 6,
                diameter: 104,
                label: TextRef::Static(i18n::copy(model.locale).temp_title),
            },
            props,
            canvas,
        ),
        120 => {
            let s0 = ChartSeries {
                name: if zh { "负载" } else { "Load" },
                color: props.accent,
                values: model.overview_anim.chart_a.values(),
            };
            let s1 = ChartSeries {
                name: if zh { "温度" } else { "Temp" },
                color: model.adapt_color(theme, rgb8(245, 158, 11)),
                values: model.overview_anim.chart_b.values(),
            };
            let mut axis = ChartAxisSpec::DEFAULT
                .with_range(0, 100)
                .with_x_labels(&["1", "4", "8"])
                .with_mono(mono);
            axis.y_ticks = 2;
            paint_telemetry_chart(
                &[s0, s1],
                axis,
                Some(
                    ThresholdBand::new(model.adapt_color(theme, rgb8(239, 68, 68))).with_upper(80),
                ),
                ChartCursor {
                    sample_index: model.chart_cursor,
                },
                props,
                canvas,
            )
        }
        121 => match model.overview_chart_mode % 4 {
            0 => {
                let s0 = ChartSeries {
                    name: if zh { "实时" } else { "Avg" },
                    color: if mono {
                        props.accent
                    } else {
                        model.adapt_color(theme, rgb8(64, 172, 255))
                    },
                    values: &model.overview_anim.chart_a.values()[..5],
                };
                let s1 = ChartSeries {
                    name: if zh { "最高" } else { "Peak" },
                    color: if mono {
                        props.fg
                    } else {
                        model.adapt_color(theme, rgb8(64, 214, 164))
                    },
                    values: &model.overview_anim.chart_b.values()[..5],
                };
                paint_bar_chart(&[s0, s1], 0, 100, props, canvas)
            }
            1 => {
                let mut buf = super::StackBuf::<16>::new();
                let _ = core::fmt::Write::write_fmt(&mut buf, format_args!("{}%", model.load));
                let idle = (100 - model.load).max(10) as u16;
                let slices = [
                    DonutSlice {
                        label: if zh { "负载" } else { "Load" },
                        value: model.load.max(1) as u16,
                        color: props.accent,
                    },
                    DonutSlice {
                        label: if zh { "温度" } else { "Temp" },
                        value: model.temp.max(1) as u16,
                        color: model.adapt_color(theme, rgb8(245, 158, 11)),
                    },
                    DonutSlice {
                        label: "Idle",
                        value: idle,
                        color: model.adapt_color(theme, rgb8(64, 214, 164)),
                    },
                ];
                paint_donut_chart(&slices, 58, buf.as_str(), mono, props, canvas)
            }
            2 => paint_waveform(&model.waveform, -100, 100, true, mono, props, canvas),
            _ => paint_status_grid(
                2,
                6,
                &[85, 22, 40, 62, 18, 92, 35, 10, 58, 72, 28, 45],
                0,
                100,
                model.adapt_color(theme, rgb8(34, 197, 94)),
                model.adapt_color(theme, rgb8(239, 68, 68)),
                mono,
                props,
                canvas,
            ),
        },
        _ => Ok(()),
    }
}
