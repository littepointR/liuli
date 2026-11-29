use super::{DemoTheme, ShowcaseModel, i18n, sections};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, ChartSeries, GaugeSpec, TextSpan, Theme, gauge, paint_bar_chart, paint_gauge,
    paint_multi_line_chart, paint_rich_text, paint_spinner, rgb8, rich_text, spinner,
};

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
            rich_text(
                top,
                Key(103),
                Length::Fill(1),
                if inline_spark { 34 } else { 30 },
                theme,
            )?;
            top.set_custom_rev(Key(103), model.sample_rev)?;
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
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_md.min(12)),
            )?;
            let rev = model.overview_anim.revision();
            charts.set_custom_rev(Key(120), rev)?;
            charts.custom(
                Key(121),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(chart_h)
                    .padding(EdgeInsets::all(6))
                    .bg(theme.colors.surface_raised)
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_md.min(12)),
            )?;
            charts.set_custom_rev(Key(121), rev)?;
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
    match key.0 {
        102 => paint_spinner(model.spinner_ms(), props, canvas),
        103 => {
            let mut buf = super::StackBuf::<24>::new();
            let _ = core::fmt::Write::write_fmt(&mut buf, format_args!("{}%", model.load));
            let mut tbuf = super::StackBuf::<24>::new();
            let _ = core::fmt::Write::write_fmt(&mut tbuf, format_args!("{}C", model.temp));
            let spans = [
                TextSpan::new(if zh { "负载 " } else { "Load " }).with_color(props.fg),
                TextSpan::new(buf.as_str()).with_color(props.accent),
                TextSpan::new(if zh { "  温度 " } else { "  Temp " }).with_color(props.fg),
                TextSpan::new(tbuf.as_str()).with_color(rgb8(245, 158, 11)),
            ];
            paint_rich_text(&spans, props, canvas)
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
                color: rgb8(245, 158, 11),
                values: model.overview_anim.chart_b.values(),
            };
            paint_multi_line_chart(&[s0, s1], 0, 100, props, canvas)
        }
        121 => {
            let s0 = ChartSeries {
                name: if zh { "实时" } else { "Avg" },
                color: rgb8(64, 172, 255),
                values: &model.overview_anim.chart_a.values()[..5],
            };
            let s1 = ChartSeries {
                name: if zh { "最高" } else { "Peak" },
                color: rgb8(64, 214, 164),
                values: &model.overview_anim.chart_b.values()[..5],
            };
            paint_bar_chart(&[s0, s1], 0, 100, props, canvas)
        }
        _ => Ok(()),
    }
}
