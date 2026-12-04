mod cartesian;
pub use cartesian::{CartesianChart, ChartGeometry, ChartKind, ChartNavigation, ChartReading};

use liuli::prelude::*;
use liuli::render::vector::sin_cos_q12;

use crate::ChartSeries;
use crate::canvas_ext::{
    FillPattern, SeriesMarker, StrokeDash, contrast_text_on, draw_dashed_line, draw_series_marker,
    fill_pattern_rect,
};
use crate::numeric::format_fixed_decimal;

/// Axis, tick, and legend configuration shared by industrial charts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartAxisSpec<'a> {
    pub y_min: i16,
    pub y_max: i16,
    pub auto_range: bool,
    pub y_ticks: u8,
    pub x_labels: &'a [&'a str],
    pub show_legend: bool,
    pub unit: &'a str,
    pub caption_font: FontId,
}

impl Default for ChartAxisSpec<'_> {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl<'a> ChartAxisSpec<'a> {
    pub const DEFAULT: Self = Self {
        y_min: 0,
        y_max: 100,
        auto_range: false,
        y_ticks: 3,
        x_labels: &[],
        show_legend: true,
        unit: "",
        caption_font: FontId::Small12,
    };

    /// Construct a default axis spec whose [`Self::caption_font`] follows `theme.typography.caption`.
    #[inline]
    pub const fn for_theme(theme: &crate::Theme) -> Self {
        Self::DEFAULT.with_caption_font(theme.typography.caption)
    }

    #[inline]
    pub const fn with_caption_font(mut self, font: FontId) -> Self {
        self.caption_font = font;
        self
    }

    #[inline]
    pub const fn with_range(mut self, min: i16, max: i16) -> Self {
        self.y_min = min;
        self.y_max = max;
        self.auto_range = false;
        self
    }

    #[inline]
    pub const fn with_auto_range(mut self, auto: bool) -> Self {
        self.auto_range = auto;
        self
    }

    #[inline]
    pub const fn with_x_labels(mut self, labels: &'a [&'a str]) -> Self {
        self.x_labels = labels;
        self
    }

    #[inline]
    pub const fn with_unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    pub fn resolve_range(&self, series: &[ChartSeries<'_>]) -> (i16, i16) {
        if !self.auto_range {
            return if self.y_min < self.y_max {
                (self.y_min, self.y_max)
            } else {
                (self.y_min, self.y_min.saturating_add(10))
            };
        }
        let mut lo = i16::MAX;
        let mut hi = i16::MIN;
        for s in series {
            for &v in s.values {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        if lo > hi {
            (self.y_min, self.y_max.max(self.y_min.saturating_add(1)))
        } else if lo == hi {
            (lo.saturating_sub(5), hi.saturating_add(5))
        } else {
            let pad = ((i32::from(hi) - i32::from(lo)) / 10).max(1) as i16;
            (lo.saturating_sub(pad), hi.saturating_add(pad))
        }
    }
}

/// Optional upper/lower warning threshold limits rendered onto telemetry charts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThresholdBand {
    pub upper_warn: Option<i16>,
    pub lower_warn: Option<i16>,
    pub warn_color: Rgb565,
}

impl ThresholdBand {
    #[inline]
    pub const fn new(warn_color: Rgb565) -> Self {
        Self {
            upper_warn: None,
            lower_warn: None,
            warn_color,
        }
    }

    #[inline]
    pub const fn with_upper(mut self, v: i16) -> Self {
        self.upper_warn = Some(v);
        self
    }

    #[inline]
    pub const fn with_lower(mut self, v: i16) -> Self {
        self.lower_warn = Some(v);
        self
    }
}

/// Interactive crosshair readout cursor index over chart samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ChartCursor {
    pub sample_index: Option<usize>,
}

/// Stateful pointer interaction cache for [`paint_telemetry_chart`].
/// Caches the painted plot rectangle, size, line height, and sample/series counts during paint
/// so pointer handlers can update [`Self::cursor`] via [`Self::on_pointer`] without
/// reconstructing [`ChartAxisSpec`] or re-measuring fonts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryInteraction {
    pub cursor: ChartCursor,
    plot_rect: core::cell::Cell<Rect>,
    size: core::cell::Cell<Size>,
    line_height: core::cell::Cell<u32>,
    series_count: core::cell::Cell<usize>,
    sample_count: core::cell::Cell<usize>,
}

impl Default for TelemetryInteraction {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryInteraction {
    #[inline]
    pub const fn new() -> Self {
        Self {
            cursor: ChartCursor { sample_index: None },
            plot_rect: core::cell::Cell::new(Rect::ZERO),
            size: core::cell::Cell::new(Size::zero()),
            line_height: core::cell::Cell::new(0),
            series_count: core::cell::Cell::new(0),
            sample_count: core::cell::Cell::new(0),
        }
    }

    #[inline]
    pub const fn sample_index(&self) -> Option<usize> {
        self.cursor.sample_index
    }

    #[inline]
    pub fn plot_rect(&self) -> Rect {
        self.plot_rect.get()
    }

    #[inline]
    pub fn cached_size(&self) -> Size {
        self.size.get()
    }

    #[inline]
    pub fn line_height(&self) -> u32 {
        self.line_height.get()
    }

    #[inline]
    pub fn series_count(&self) -> usize {
        self.series_count.get()
    }

    #[inline]
    pub fn sample_count(&self) -> usize {
        self.sample_count.get()
    }

    /// Paint the telemetry chart using `self.cursor` and cache the resolved plot geometry.
    pub fn paint(
        &self,
        series: &[ChartSeries<'_>],
        axis: ChartAxisSpec<'_>,
        threshold: Option<ThresholdBand>,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        self.paint_with_cursor(series, axis, threshold, self.cursor, props, canvas)
    }

    /// Paint the telemetry chart with an explicit cursor and cache the resolved plot geometry.
    pub fn paint_with_cursor(
        &self,
        series: &[ChartSeries<'_>],
        axis: ChartAxisSpec<'_>,
        threshold: Option<ThresholdBand>,
        cursor: ChartCursor,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let sz = canvas.size();
        let line_height = canvas.line_height(axis.caption_font).max(1);
        let plot = if sz.width >= 32 && sz.height >= 24 && !series.is_empty() {
            let r = telemetry_plot_rect(sz, &axis, series.len(), line_height);
            if r.w >= 4 && r.h >= 4 { r } else { Rect::ZERO }
        } else {
            Rect::ZERO
        };
        self.size.set(sz);
        self.line_height.set(line_height);
        self.series_count.set(series.len());
        self.sample_count
            .set(series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        self.plot_rect.set(plot);
        paint_telemetry_chart(series, axis, threshold, cursor, props, canvas)
    }

    /// Update [`Self::cursor`] from `ev` using the cached painted plot geometry.
    /// Returns `true` when `cursor.sample_index` changes.
    pub fn on_pointer(&mut self, ev: PointerEvent) -> bool {
        if !matches!(
            ev.phase,
            PointerPhase::Down | PointerPhase::Move | PointerPhase::Up
        ) {
            return false;
        }
        let plot = self.plot_rect.get();
        let count = self.sample_count.get();
        if ev.size != self.size.get() || plot.is_empty() || count == 0 {
            return false;
        }
        if ev.phase == PointerPhase::Down
            && !Rect::from_point_size(Point::zero(), ev.size).contains_point(ev.local)
        {
            return false;
        }
        let next = chart_index_from_x(plot, count, ev.local.x);
        if next != self.cursor.sample_index {
            self.cursor.sample_index = next;
            true
        } else {
            false
        }
    }
}

/// Map a local X coordinate inside `plot` to the nearest sample index in `0..count`.
#[inline]
pub fn chart_index_from_x(plot: Rect, count: usize, local_x: i32) -> Option<usize> {
    if count == 0 || plot.w == 0 {
        return None;
    }
    if count == 1 {
        return Some(0);
    }
    let width = plot.w.saturating_sub(1);
    if width == 0 {
        return Some(0);
    }
    let rel = (i64::from(local_x) - i64::from(plot.x)).clamp(0, i64::from(width)) as u64;
    let max_idx = (count - 1).min(u32::MAX as usize) as u64;
    Some(((rel * max_idx + u64::from(width / 2)) / u64::from(width)) as usize)
}

/// Start of a half-open category slot. Shared by standalone and scrolling charts.
pub(crate) fn category_boundary(index: u32, width: u32, count: u32) -> u32 {
    (u64::from(index) * u64::from(width) / u64::from(count.max(1))) as u32
}

fn value_to_y(plot: Rect, val: i16, min: i16, max: i16) -> i32 {
    let span = u32::from(max.abs_diff(min)).max(1);
    let norm = u32::from(val.clamp(min, max).abs_diff(min));
    let height = plot.h.saturating_sub(1);
    let offset = u64::from(norm) * u64::from(height) / u64::from(span);
    (i64::from(plot.y) + i64::from(height) - offset as i64).clamp(i32::MIN as i64, i32::MAX as i64)
        as i32
}

fn sample_x(plot: Rect, idx: usize, total: usize) -> i32 {
    let span = plot.w.saturating_sub(1);
    let dx = if total <= 1 {
        plot.w / 2
    } else {
        category_boundary(
            idx.min(total - 1).min(u32::MAX as usize) as u32,
            span,
            (total - 1).min(u32::MAX as usize) as u32,
        )
    };
    (i64::from(plot.x) + i64::from(dx)).min(i64::from(i32::MAX)) as i32
}

pub use telemetry_plot_rect as telemetry_plot_rect_with_line_height;

/// Compute the plot rectangle for pointer scrubbing with the same `Small12` line height as painting.
pub fn telemetry_plot_rect(
    sz: Size,
    axis: &ChartAxisSpec<'_>,
    series_count: usize,
    line_height: u32,
) -> Rect {
    let sz = Size::new(
        sz.width.min(i32::MAX as u32),
        sz.height.min(i32::MAX as u32),
    );
    let line_height = line_height.max(1);
    let bottom_pad = if !axis.x_labels.is_empty()
        && sz.height >= 64
        && line_height <= sz.height.saturating_sub(14)
    {
        line_height.max(16) + 4
    } else {
        6
    };
    let legend_h = line_height.max(16);
    let top_pad = if axis.show_legend
        && series_count > 0
        && sz.height >= 80
        && legend_h <= sz.height.saturating_sub(bottom_pad + 10)
    {
        6 + legend_h
    } else {
        6
    };
    let axis_width = line_height.saturating_mul(2).max(32);
    let left_pad = if axis.y_ticks > 0 && axis_width <= sz.width.saturating_sub(78) {
        axis_width
    } else {
        6
    };
    Rect::new(
        left_pad as i32,
        top_pad as i32,
        sz.width.saturating_sub(left_pad + 6),
        sz.height.saturating_sub(top_pad + bottom_pad),
    )
}

fn draw_chart_axes_and_legend(
    canvas: &mut WidgetCanvas<'_>,
    sz: Size,
    plot: Rect,
    line_height: u32,
    axis: &ChartAxisSpec<'_>,
    series: &[ChartSeries<'_>],
    y_min: i16,
    y_max: i16,
    bg: Rgb565,
    fg: Rgb565,
    mono: bool,
) -> Result<(), BuildError> {
    let grid_col = if mono { fg } else { mix_rgb565(bg, fg, 36) };
    let label_col = if mono { fg } else { mix_rgb565(bg, fg, 165) };
    let mut ticks = axis.y_ticks.clamp(1, 5);
    if plot.x >= 24 {
        let label_slots = (plot.h.saturating_sub(1) / line_height).min(4) as u8 + 1;
        ticks = ticks.min(label_slots);
    }
    if plot.w >= 4 && plot.h >= 4 {
        for r in 0..ticks {
            let gy = if ticks <= 1 {
                plot.y + (plot.h as i32) / 2
            } else {
                plot.y + ((plot.h as i32 - 1) * i32::from(r)) / i32::from(ticks - 1)
            };
            draw_dashed_line(
                canvas,
                Point::new(plot.x, gy),
                Point::new(plot.x + plot.w as i32 - 1, gy),
                grid_col,
                1,
                if mono && r > 0 && r + 1 < ticks {
                    StrokeDash::Dashed { on: 6, off: 8 }
                } else {
                    StrokeDash::Solid
                },
            )?;
            if plot.x >= 24 && line_height <= sz.height {
                let val = if ticks == 1 {
                    (i32::from(y_max) + i32::from(y_min)) / 2
                } else {
                    i32::from(y_max)
                        - (i32::from(y_max) - i32::from(y_min)) * i32::from(r)
                            / i32::from(ticks - 1)
                };
                let mut buf = [0u8; 10];
                let lbl = format_fixed_decimal(&mut buf, val, 0, "", "");
                let label_y =
                    (gy - (line_height / 2) as i32).clamp(0, (sz.height - line_height) as i32);
                canvas.text(
                    Rect::new(2, label_y, (plot.x - 4) as u32, line_height),
                    lbl,
                    label_col,
                    axis.caption_font,
                    TextAlign::End,
                )?;
            }
        }
    }

    if !axis.x_labels.is_empty()
        && sz.height >= 64
        && plot.bottom64() + 2 + i64::from(line_height) <= i64::from(sz.height)
    {
        let count = axis.x_labels.len();
        let ly = plot.y + plot.h as i32 + 2;
        let max_slot_w = if count <= 1 {
            plot.w.max(24)
        } else {
            (plot.w / 2).max(24)
        };
        let end_reserve = if count > 1 {
            let last_lbl = axis.x_labels[count - 1];
            let last_w = canvas
                .measure_text_full(
                    axis.caption_font,
                    last_lbl,
                    max_slot_w,
                    1,
                    EllipsisMode::End,
                    TextAlign::End,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width
                .clamp(12, max_slot_w);
            (plot.x + plot.w as i32 - last_w as i32).max(plot.x)
        } else {
            i32::MAX
        };
        let mut last_right = i32::MIN;
        for (i, lbl) in axis.x_labels.iter().enumerate() {
            let cx = sample_x(plot, i, count);
            let lbl_w = canvas
                .measure_text_full(
                    axis.caption_font,
                    lbl,
                    u32::MAX / 4,
                    1,
                    EllipsisMode::None,
                    TextAlign::Start,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width;
            let lw = lbl_w.max(12).min(max_slot_w);
            let align = if i == 0 {
                TextAlign::Start
            } else if i + 1 == count {
                TextAlign::End
            } else {
                TextAlign::Center
            };
            let max_x = (sz.width as i32 - lw as i32).max(0);
            let lx = match align {
                TextAlign::Start => cx.clamp(0, max_x),
                TextAlign::End => (cx - lw as i32).clamp(0, max_x),
                TextAlign::Center => (cx - (lw as i32) / 2).clamp(0, max_x),
            };
            if i > 0 && lx < last_right.saturating_add(3) {
                continue;
            }
            if i > 0 && i + 1 < count && lx + lw as i32 + 3 > end_reserve {
                continue;
            }
            canvas.text_ellipsis(
                Rect::new(lx, ly, lw, line_height),
                lbl,
                label_col,
                axis.caption_font,
                align,
                EllipsisMode::End,
            )?;
            last_right = lx + lw as i32;
        }
    }

    if plot.y > 6 && !series.is_empty() {
        let marker_y = (plot.y / 2) + 2;
        let label_y = marker_y - (line_height / 2) as i32;
        let mut lx = plot.x;
        let max_x = sz.width as i32 - 6;
        for (si, s) in series.iter().enumerate() {
            let rem_w = (max_x - (lx + 11)).max(0) as u32;
            if rem_w < 16 {
                break;
            }
            if mono {
                draw_series_marker(
                    canvas,
                    Point::new(lx + 4, marker_y),
                    SeriesMarker::for_series(si),
                    fg,
                    Some(bg),
                )?;
            } else {
                canvas.fill(Rect::new(lx, marker_y - 4, 8, 8), s.color)?;
            }
            let name_w = canvas
                .measure_text_full(
                    axis.caption_font,
                    s.name,
                    u32::MAX / 4,
                    1,
                    EllipsisMode::None,
                    TextAlign::Start,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width;
            let draw_w = name_w.max(16).min(rem_w);
            canvas.text_ellipsis(
                Rect::new(lx + 11, label_y, draw_w, line_height),
                s.name,
                fg,
                axis.caption_font,
                TextAlign::Start,
                EllipsisMode::End,
            )?;
            lx += 11 + draw_w as i32 + 8;
        }
    }
    Ok(())
}

/// Paint multi-series telemetry chart with axes, legend, thresholds, and interactive crosshair cursor.
#[allow(clippy::too_many_arguments)]
pub fn paint_telemetry_chart(
    series: &[ChartSeries<'_>],
    axis: ChartAxisSpec<'_>,
    threshold: Option<ThresholdBand>,
    cursor: ChartCursor,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width < 32 || sz.height < 24 || series.is_empty() {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;

    let mono = canvas.is_monochrome()
        || (series.len() > 1 && series.windows(2).all(|w| w[0].color == w[1].color));
    let (y_min, y_max) = axis.resolve_range(series);
    let line_height = canvas.line_height(axis.caption_font).max(1);
    let plot = telemetry_plot_rect(sz, &axis, series.len(), line_height);
    if plot.w < 4 || plot.h < 4 {
        return Ok(());
    }

    draw_chart_axes_and_legend(
        canvas,
        sz,
        plot,
        line_height,
        &axis,
        series,
        y_min,
        y_max,
        bg,
        props.fg,
        mono,
    )?;

    if let Some(th) = threshold {
        let warn_col = if mono { props.fg } else { th.warn_color };
        if let Some(hi) = th.upper_warn {
            let ty = value_to_y(plot, hi, y_min, y_max);
            if ty > plot.y && !mono {
                canvas.overlay(
                    Rect::new(plot.x, plot.y, plot.w, (ty - plot.y) as u32),
                    warn_col,
                    2,
                )?;
            }
            draw_dashed_line(
                canvas,
                Point::new(plot.x, ty),
                Point::new(plot.x + plot.w as i32 - 1, ty),
                warn_col,
                1,
                StrokeDash::Dashed { on: 8, off: 6 },
            )?;
        }
        if let Some(lo) = th.lower_warn {
            let by = value_to_y(plot, lo, y_min, y_max);
            draw_dashed_line(
                canvas,
                Point::new(plot.x, by),
                Point::new(plot.x + plot.w as i32 - 1, by),
                warn_col,
                1,
                StrokeDash::Dashed { on: 8, off: 6 },
            )?;
        }
    }

    let max_n = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    for (si, s) in series.iter().enumerate() {
        let n = s.values.len();
        if n == 0 {
            continue;
        }
        let col = if mono { props.fg } else { s.color };
        let dash = if mono {
            StrokeDash::for_series(si)
        } else {
            StrokeDash::Solid
        };
        let marker = if mono {
            SeriesMarker::for_series(si)
        } else {
            SeriesMarker::Circle
        };
        let mut prev = Point::new(
            sample_x(plot, 0, n),
            value_to_y(plot, s.values[0], y_min, y_max),
        );
        draw_series_marker(canvas, prev, marker, col, Some(bg))?;
        for i in 1..n {
            let cur = Point::new(
                sample_x(plot, i, n),
                value_to_y(plot, s.values[i], y_min, y_max),
            );
            if matches!(dash, StrokeDash::Solid) {
                canvas.line(prev, cur, col, 2, !mono)?;
            } else {
                draw_dashed_line(canvas, prev, cur, col, 1, dash)?;
            }
            draw_series_marker(canvas, cur, marker, col, Some(bg))?;
            prev = cur;
        }
    }

    if let Some(ci) = cursor.sample_index
        && max_n > 0
    {
        let idx = ci.min(max_n - 1);
        let cx = sample_x(plot, idx, max_n);
        let cur_col = if mono { props.fg } else { props.focus_color };
        draw_dashed_line(
            canvas,
            Point::new(cx, plot.y),
            Point::new(cx, plot.y + plot.h as i32 - 1),
            cur_col,
            1,
            StrokeDash::Dashed { on: 6, off: 6 },
        )?;
        if let Some(primary) = series.first()
            && let Some(&val) = primary.values.get(idx)
        {
            let cy = value_to_y(plot, val, y_min, y_max);
            canvas.circle(Point::new(cx, cy), 3, Some(cur_col), Some(bg), 1)?;
            if line_height > plot.h.saturating_sub(3) {
                return Ok(());
            }
            let mut rbuf = [0u8; 16];
            let rtxt = format_fixed_decimal(&mut rbuf, i32::from(val), 0, "", axis.unit);
            let txt_w = canvas
                .measure_text_full(
                    axis.caption_font,
                    rtxt,
                    u32::MAX / 4,
                    1,
                    EllipsisMode::None,
                    TextAlign::Center,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width;
            let pw = txt_w.saturating_add(8).max(16).min(plot.w);
            let px = (cx - (pw as i32) / 2).clamp(plot.x, plot.x + (plot.w - pw) as i32);
            let pill = Rect::new(px, plot.y + 1, pw, line_height + 2);
            let pill_fill = if mono { props.fg } else { props.accent };
            canvas.rounded_rect(pill, pill_fill, 3, Some(cur_col), 1)?;
            let tfg = contrast_text_on(pill_fill, props.fg, bg);
            canvas.text(
                Rect::new(px, pill.y + 1, pw, line_height),
                rtxt,
                tfg,
                axis.caption_font,
                TextAlign::Center,
            )?;
        }
    }
    Ok(())
}

// Every strip samples the same full-height gradient rectangle. Both the RGB565
// interpolation and its dither phase therefore agree across clips and display bands.
fn paint_area_strip(
    canvas: &mut WidgetCanvas<'_>,
    plot: Rect,
    strip: Rect,
    top: Rgb565,
    bottom: Rgb565,
) -> Result<(), BuildError> {
    if strip.is_empty() {
        return Ok(());
    }
    if !canvas.push_clip(strip) {
        return Err(BuildError::Depth);
    }
    let result = canvas.gradient_rect(plot, top, bottom, GRADIENT_VERTICAL, 0);
    canvas.pop_clip();
    result
}

/// Paint filled area chart (tonal gradient columns on color, clipped hatch pattern on `Monochrome1Bit`).
pub fn paint_area_chart(
    series: ChartSeries<'_>,
    axis: ChartAxisSpec<'_>,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let n = series.values.len();
    if sz.width < 24 || sz.height < 20 || n == 0 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;
    let mono = canvas.is_monochrome();
    let (y_min, y_max) = axis.resolve_range(&[series]);
    let line_height = canvas.line_height(axis.caption_font).max(1);
    let plot = telemetry_plot_rect(sz, &axis, 1, line_height);
    if plot.w < 4 || plot.h < 4 {
        return Ok(());
    }
    draw_chart_axes_and_legend(
        canvas,
        sz,
        plot,
        line_height,
        &axis,
        &[series],
        y_min,
        y_max,
        bg,
        props.fg,
        mono,
    )?;

    let baseline = plot.y + plot.h as i32 - 1;
    let strip_step = (plot.w as i32 / 36).max(2);
    let fill_col = if mono {
        props.fg
    } else {
        mix_rgb565(bg, series.color, 96)
    };
    let mut x = plot.x;
    while x < plot.x + plot.w as i32 {
        let sw = (strip_step as u32).min((plot.x + plot.w as i32 - x) as u32);
        let pw = u64::from(plot.w.saturating_sub(1).max(1));
        let scaled = (x - plot.x) as u64 * (n - 1).min(u32::MAX as usize) as u64;
        let i0 = (scaled / pw) as usize;
        let i1 = i0.saturating_add(1).min(n - 1);
        let frac = ((scaled % pw) * 256 / pw) as i32;
        let v = (i32::from(series.values[i0]) * (256 - frac) + i32::from(series.values[i1]) * frac)
            >> 8;
        let y_top = value_to_y(plot, v as i16, y_min, y_max);
        let h = (baseline - y_top).max(1) as u32;
        if mono {
            // Vertical hatch spacing preserves clarity in 1-bit without pattern over-commanding.
            if ((x - plot.x) % (strip_step * 2)) == 0 {
                canvas.fill(Rect::new(x, y_top, 1, h), fill_col)?;
            }
        } else {
            paint_area_strip(canvas, plot, Rect::new(x, y_top, sw, h), fill_col, bg)?;
        }
        x += strip_step;
    }

    let line_col = if mono { props.fg } else { series.color };
    let mut prev = Point::new(
        sample_x(plot, 0, n),
        value_to_y(plot, series.values[0], y_min, y_max),
    );
    for i in 1..n {
        let cur = Point::new(
            sample_x(plot, i, n),
            value_to_y(plot, series.values[i], y_min, y_max),
        );
        canvas.line(prev, cur, line_col, 2, !mono)?;
        prev = cur;
    }
    Ok(())
}

/// Paint stacked vertical bars across multiple [`ChartSeries`] (patterns distinguish series in 1bpp).
pub fn paint_stacked_bar_chart(
    series: &[ChartSeries<'_>],
    max_total: i16,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let pad = 6i32;
    let cw = sz.width.saturating_sub((pad * 2) as u32);
    let ch = sz.height.saturating_sub((pad * 2) as u32);
    if cw < 8 || ch < 8 || series.is_empty() || max_total <= 0 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;

    let groups = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    if groups == 0 {
        return Ok(());
    }
    let is_mono = canvas.is_monochrome();
    let count = groups.min(u32::MAX as usize) as u32;
    let base_y = pad + ch as i32;
    let span = i32::from(max_total);

    for g in 0..count as usize {
        let x = category_boundary(g as u32, cw, count);
        let slot_w = category_boundary(g as u32 + 1, cw, count) - x;
        if slot_w == 0 {
            continue;
        }
        let inset = (slot_w.saturating_sub(1) / 2).min(2);
        let bar_w = slot_w - inset * 2;
        let bx = pad + (x + inset) as i32;
        let mut cur_y = base_y;
        for (si, s) in series.iter().enumerate() {
            let v = i32::from(s.values.get(g).copied().unwrap_or(0).max(0));
            if v == 0 {
                continue;
            }
            let h = ((v * (ch.min(u16::MAX as u32) as i32)) / span).max(1);
            let top = (cur_y - h).max(pad);
            let eff_h = (cur_y - top) as u32;
            if eff_h == 0 {
                continue;
            }
            let r = Rect::new(bx, top, bar_w, eff_h);
            let col = if is_mono { props.fg } else { s.color };
            if is_mono && si > 0 {
                fill_pattern_rect(canvas, r, FillPattern::for_series(si), col, Some(bg))?;
                canvas.stroke_rect(r, col, 1)?;
            } else {
                canvas.fill(r, col)?;
            }
            if top > pad {
                canvas.fill(Rect::new(bx, top, bar_w, 1), bg)?;
            }
            cur_y = top;
        }
    }
    Ok(())
}

/// Category bar item for [`paint_horizontal_bar_chart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HBarItem<'a> {
    pub label: &'a str,
    pub value: i16,
    pub color: Rgb565,
}

/// Paint labeled horizontal comparison bars with inline numeric value labels.
pub fn paint_horizontal_bar_chart(
    items: &[HBarItem<'_>],
    max_val: i16,
    unit: &str,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_horizontal_bar_chart_with_font(items, max_val, unit, FontId::Small12, props, canvas)
}

/// Paint labeled horizontal comparison bars with an explicit caption font.
pub fn paint_horizontal_bar_chart_with_font(
    items: &[HBarItem<'_>],
    max_val: i16,
    unit: &str,
    caption_font: FontId,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if items.is_empty() || max_val <= 0 || sz.width < 24 || sz.height < 12 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;

    let is_mono = canvas.is_monochrome();
    let narrow = sz.width < 96;
    let pad = if narrow { 2i32 } else { 6i32 };
    let inner_h = sz.height.saturating_sub((pad * 2) as u32);
    let row_h = (inner_h / (items.len() as u32)).max(10);
    let show_val = sz.width >= 72;
    let val_w = if show_val { 38u32 } else { 0u32 };
    let gap = if narrow { 2u32 } else { 4u32 };
    let label_w = if narrow {
        (sz.width / 3).clamp(10, 72)
    } else {
        (sz.width / 4).clamp(32, 72)
    };
    let bar_x = pad + label_w as i32 + gap as i32;
    let overhead = (pad as u32) * 2 + label_w + val_w + gap * (1 + u32::from(show_val));
    let max_bar_w = sz.width.saturating_sub(overhead).max(6);

    for (i, item) in items.iter().enumerate() {
        let ry = pad + (i as i32) * (row_h as i32);
        let bh = row_h
            .saturating_sub(if row_h <= 12 { 2 } else { 4 })
            .clamp(4, 14);
        let by = ry + ((row_h.saturating_sub(bh)) / 2) as i32;
        canvas.text_ellipsis(
            Rect::new(pad, ry, label_w, row_h),
            item.label,
            props.fg,
            caption_font,
            TextAlign::Start,
            EllipsisMode::End,
        )?;
        let bw = (((item.value.clamp(0, max_val) as u32) * max_bar_w.min(u16::MAX as u32))
            / (max_val as u32))
            .max(1);
        let col = if is_mono { props.fg } else { item.color };
        canvas.rounded_rect(
            Rect::new(bar_x, by, max_bar_w, bh),
            bg,
            2,
            Some(if is_mono {
                props.fg
            } else {
                mix_rgb565(bg, props.fg, 60)
            }),
            1,
        )?;
        let fill_r = Rect::new(bar_x, by, bw, bh);
        if is_mono && i > 0 {
            fill_pattern_rect(canvas, fill_r, FillPattern::for_series(i), col, Some(bg))?;
            canvas.stroke_rect(fill_r, col, 1)?;
        } else {
            canvas.rounded_rect(fill_r, col, 2, None, 0)?;
        }
        if show_val {
            let mut vb = [0u8; 10];
            let vs = format_fixed_decimal(&mut vb, i32::from(item.value), 0, "", unit);
            canvas.text_ellipsis(
                Rect::new((sz.width as i32) - pad - (val_w as i32), ry, val_w, row_h),
                vs,
                props.fg,
                caption_font,
                TextAlign::End,
                EllipsisMode::End,
            )?;
        }
    }
    Ok(())
}

/// Sector entry for [`paint_donut_chart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DonutSlice {
    pub label: &'static str,
    pub value: u16,
    pub color: Rgb565,
}

/// Paint a proportional donut/ring chart with center readout and radial cut separators in monochrome.
pub fn paint_donut_chart(
    slices: &[DonutSlice],
    inner_ratio_pct: u8,
    center_text: &str,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_donut_chart_with_font(
        slices,
        inner_ratio_pct,
        center_text,
        FontId::Small12,
        props,
        canvas,
    )
}

/// Paint a proportional donut/ring chart with an explicit caption font for labels and center text.
pub fn paint_donut_chart_with_font(
    slices: &[DonutSlice],
    inner_ratio_pct: u8,
    center_text: &str,
    caption_font: FontId,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let min_dim = sz.width.min(sz.height);
    if min_dim < 20 || slices.is_empty() {
        return Ok(());
    }
    let mut total: u32 = 0;
    for s in slices {
        total = total.saturating_add(u32::from(s.value));
    }
    if total == 0 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let is_mono = canvas.is_monochrome();
    let has_labels = slices.iter().any(|s| s.value > 0 && !s.label.is_empty());
    let legend_wide = has_labels && sz.width >= min_dim + 48;
    let cx = if legend_wide {
        (min_dim / 2) as i32
    } else {
        (sz.width / 2) as i32
    };
    let cy = (sz.height / 2) as i32;
    let outer_r = (min_dim / 2).saturating_sub(4).max(6);
    let pct = inner_ratio_pct.clamp(0, 85);
    let ring_w = ((outer_r * u32::from(100 - pct)) / 100).clamp(3, outer_r) as u8;
    let mid_r = (outer_r.saturating_sub(u32::from(ring_w) / 2)).max(2) as u16;

    let mut shift = 0u32;
    while (total >> shift) > 11_000_000 {
        shift += 1;
    }
    let total_scaled = (total >> shift).max(1);
    let mut acc = 0u32;
    let mut start_deg = -90i16;
    for (idx, s) in slices.iter().enumerate() {
        if s.value == 0 {
            continue;
        }
        acc = acc.saturating_add(u32::from(s.value));
        let end_deg = if idx + 1 == slices.len() {
            270i16
        } else {
            (-90i32 + (((acc >> shift) * 360) / total_scaled) as i32) as i16
        };
        let sweep = (end_deg - start_deg).max(1);
        if is_mono && idx % 2 != 0 && ring_w >= 4 {
            let r_outer = mid_r.saturating_add(u16::from(ring_w / 2).saturating_sub(1));
            let r_inner = mid_r
                .saturating_sub(u16::from(ring_w / 2).saturating_sub(1))
                .max(2);
            canvas.arc(
                Point::new(cx, cy),
                r_outer,
                start_deg,
                sweep,
                1,
                false,
                props.fg,
            )?;
            canvas.arc(
                Point::new(cx, cy),
                r_inner,
                start_deg,
                sweep,
                1,
                false,
                props.fg,
            )?;
        } else {
            let col = if is_mono { props.fg } else { s.color };
            canvas.arc(
                Point::new(cx, cy),
                mid_r,
                start_deg,
                sweep,
                ring_w,
                false,
                col,
            )?;
        }
        if is_mono {
            let (sn, cs) = sin_cos_q12(i32::from(start_deg));
            let r_in = outer_r.saturating_sub(u32::from(ring_w)) as i32;
            let r_out = outer_r as i32;
            canvas.line(
                Point::new(cx + ((r_in * cs) >> 12), cy + ((r_in * sn) >> 12)),
                Point::new(cx + ((r_out * cs) >> 12), cy + ((r_out * sn) >> 12)),
                bg,
                2,
                false,
            )?;
        }
        start_deg = end_deg;
    }

    if !center_text.is_empty() && inner_ratio_pct >= 40 {
        let lh = canvas.line_height(caption_font).max(16);
        canvas.text(
            Rect::new(
                cx - (mid_r as i32),
                cy - (lh as i32) / 2,
                u32::from(mid_r) * 2,
                lh,
            ),
            center_text,
            props.fg,
            caption_font,
            TextAlign::Center,
        )?;
    }

    if legend_wide {
        let lx = (min_dim as i32) + 4;
        let lw = sz.width.saturating_sub(lx.max(0) as u32 + 2);
        let lh = canvas.line_height(caption_font).max(12);
        let mut ly = 2i32;
        for (idx, s) in slices.iter().enumerate() {
            if s.value == 0 || s.label.is_empty() {
                continue;
            }
            if ly + (lh as i32) > sz.height as i32 {
                break;
            }
            let sw = 6u32;
            let sw_y = ly + ((lh.saturating_sub(sw)) / 2) as i32;
            let col = if is_mono && idx % 2 != 0 {
                bg
            } else if is_mono {
                props.fg
            } else {
                s.color
            };
            canvas.rounded_rect(
                Rect::new(lx, sw_y, sw, sw),
                col,
                1,
                Some(props.fg),
                u8::from(is_mono),
            )?;
            let tx = lx + sw as i32 + 4;
            let tw = lw.saturating_sub(sw + 4);
            if tw > 4 {
                canvas.text_ellipsis(
                    Rect::new(tx, ly, tw, lh),
                    s.label,
                    props.fg,
                    caption_font,
                    TextAlign::Start,
                    EllipsisMode::End,
                )?;
            }
            ly += (lh + 2) as i32;
        }
    } else if has_labels && min_dim >= 56 {
        let mut acc2 = 0u32;
        let mut deg0 = -90i16;
        let lh = canvas.line_height(caption_font).max(12);
        for (idx, s) in slices.iter().enumerate() {
            if s.value == 0 {
                continue;
            }
            acc2 = acc2.saturating_add(u32::from(s.value));
            let deg1 = if idx + 1 == slices.len() {
                270i16
            } else {
                (-90i32 + (((acc2 >> shift) * 360) / total_scaled) as i32) as i16
            };
            let sweep = (deg1 - deg0).max(1);
            if !s.label.is_empty() && sweep >= 36 {
                let mid_deg = deg0 + sweep / 2;
                let (sn, cs) = sin_cos_q12(i32::from(mid_deg));
                let lx = cx + (((i32::from(mid_r)) * cs) >> 12);
                let ly = cy + (((i32::from(mid_r)) * sn) >> 12);
                let bw = 28u32.min(sz.width);
                let bx = (lx - (bw as i32) / 2).clamp(0, sz.width.saturating_sub(bw) as i32);
                let by = (ly - (lh as i32) / 2).clamp(0, sz.height.saturating_sub(lh) as i32);
                let slice_fill = if is_mono && idx % 2 != 0 {
                    bg
                } else if is_mono {
                    props.fg
                } else {
                    s.color
                };
                let ink = contrast_text_on(slice_fill, props.fg, bg);
                canvas.text_ellipsis(
                    Rect::new(bx, by, bw, lh),
                    s.label,
                    ink,
                    caption_font,
                    TextAlign::Center,
                    EllipsisMode::End,
                )?;
            }
            deg0 = deg1;
        }
    }
    Ok(())
}

/// Paint a discrete N-segment industrial arc bar gauge with threshold segments.
#[allow(clippy::too_many_arguments)]
pub fn paint_segmented_arc_gauge(
    active_segments: u8,
    total_segments: u8,
    warn_from: u8,
    danger_from: u8,
    label: &str,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let min_dim = sz.width.min(sz.height);
    let total = total_segments.clamp(3, 24);
    if min_dim < 20 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let is_mono = canvas.is_monochrome();
    let cx = (sz.width / 2) as i32;
    let cy = (sz.height / 2) as i32;
    let stroke_w = (min_dim / 9).clamp(3, 10) as u8;
    let rad = (min_dim / 2).saturating_sub(u32::from(stroke_w) + 2).max(4) as u16;

    let gap_deg = 4i16;
    let total_deg = 270i16;
    let step_deg = total_deg / i16::from(total);
    let seg_sweep = (step_deg - gap_deg).max(2);

    for i in 0..total {
        let start = 135i16 + i16::from(i) * step_deg;
        let lit = i < active_segments;
        let (col, seg_w) = if !lit {
            if is_mono {
                (props.fg, 1)
            } else {
                (bg, stroke_w)
            }
        } else if is_mono {
            (props.fg, stroke_w)
        } else if i >= danger_from {
            (Rgb565::new(28, 12, 10), stroke_w)
        } else if i >= warn_from {
            (Rgb565::new(30, 44, 6), stroke_w)
        } else {
            (props.accent, stroke_w)
        };
        canvas.arc(Point::new(cx, cy), rad, start, seg_sweep, seg_w, false, col)?;
    }

    if !label.is_empty() {
        let lh = canvas.line_height(props.font()).min(sz.height).max(8);
        let ly = cy - (lh as i32) / 2;
        canvas.text_ellipsis(
            Rect::new(cx - i32::from(rad), ly, u32::from(rad) * 2, lh),
            label,
            props.fg,
            props.font(),
            TextAlign::Center,
            EllipsisMode::End,
        )?;
    }
    Ok(())
}

/// `O(1)` ring-buffered telemetry oscilloscope / audio waveform buffer (`no_std`, zero shift).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveformBuffer<const N: usize> {
    samples: [i16; N],
    head: u16,
    len: u16,
    pub peak_hold: i16,
    rev: u32,
}

impl<const N: usize> Default for WaveformBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> WaveformBuffer<N> {
    pub const fn new() -> Self {
        Self {
            samples: [0; N],
            head: 0,
            len: 0,
            peak_hold: i16::MIN,
            rev: 1,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn push(&mut self, sample: i16) {
        if N == 0 {
            return;
        }
        let cap = N.min(u16::MAX as usize);
        let idx = (self.head as usize) % cap;
        self.samples[idx] = sample;
        self.head = ((idx + 1) % cap) as u16;
        if usize::from(self.len) < cap {
            self.len += 1;
        }
        if sample > self.peak_hold {
            self.peak_hold = sample;
        }
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    pub fn decay_peak(&mut self, step: i16) {
        let next = self.peak_hold.saturating_sub(step.max(1));
        if next != self.peak_hold {
            self.peak_hold = next;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
    }

    /// Copy the latest samples in chronological order into a caller's fixed buffer.
    pub fn copy_ordered(&self, dest: &mut [i16]) -> usize {
        let count = self.len().min(dest.len());
        if count == 0 {
            return 0;
        }
        let capacity = N.min(usize::from(u16::MAX));
        let first = (capacity + usize::from(self.head) - count) % capacity;
        let prefix = count.min(capacity - first);
        dest[..prefix].copy_from_slice(&self.samples[first..first + prefix]);
        dest[prefix..count].copy_from_slice(&self.samples[..count - prefix]);
        count
    }

    pub fn sample_at(&self, oldest_index: usize) -> Option<i16> {
        let len = usize::from(self.len);
        if N == 0 || oldest_index >= len {
            return None;
        }
        let cap = N.min(u16::MAX as usize);
        let start = (cap + (self.head as usize) - len) % cap;
        Some(self.samples[(start + oldest_index) % cap])
    }
}

/// Paint an `O(1)` scrolling oscilloscope strip chart with optional peak-hold dashed line.
pub fn paint_waveform<const N: usize>(
    buf: &WaveformBuffer<N>,
    min: i16,
    max: i16,
    show_peak_hold: bool,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width < 16 || sz.height < 12 || min >= max {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;
    let is_mono = canvas.is_monochrome();
    let plot = Rect::new(
        4,
        4,
        sz.width.saturating_sub(8),
        sz.height.saturating_sub(8),
    );
    if plot.w < 4 || plot.h < 4 {
        return Ok(());
    }

    let mid_v = ((i32::from(min) + i32::from(max)) / 2) as i16;
    let mid_y = value_to_y(plot, mid_v, min, max);
    draw_dashed_line(
        canvas,
        Point::new(plot.x, mid_y),
        Point::new(plot.x + plot.w as i32 - 1, mid_y),
        if is_mono {
            props.fg
        } else {
            mix_rgb565(bg, props.fg, 64)
        },
        1,
        StrokeDash::Dotted { step: 5 },
    )?;

    if show_peak_hold && buf.peak_hold > i16::MIN {
        let py = value_to_y(plot, buf.peak_hold, min, max);
        let peak_col = if is_mono { props.fg } else { props.focus_color };
        draw_dashed_line(
            canvas,
            Point::new(plot.x, py),
            Point::new(plot.x + plot.w as i32 - 1, py),
            peak_col,
            1,
            StrokeDash::Dashed { on: 4, off: 3 },
        )?;
    }

    let len = buf.len();
    if len == 0 {
        return Ok(());
    }
    let col = if is_mono { props.fg } else { props.accent };
    let mut prev = Point::new(
        sample_x(plot, 0, len),
        value_to_y(plot, buf.sample_at(0).unwrap_or(mid_v), min, max),
    );
    for i in 1..len {
        let s = buf.sample_at(i).unwrap_or(mid_v);
        let cur = Point::new(sample_x(plot, i, len), value_to_y(plot, s, min, max));
        canvas.line(prev, cur, col, 1, false)?;
        prev = cur;
    }
    Ok(())
}

/// Paint a segmented LED VU / level bar meter with peak hold (`1bpp` OLED or color panel).
#[allow(clippy::too_many_arguments)]
pub fn paint_vu_meter(
    level: u16,
    max_level: u16,
    peak: u16,
    segments: u8,
    vertical: bool,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let count = segments.clamp(4, 20);
    if sz.width < 8 || sz.height < 8 || max_level == 0 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let is_mono = canvas.is_monochrome();
    let pad = 2i32;
    let avail = if vertical {
        sz.height.saturating_sub((pad * 2) as u32)
    } else {
        sz.width.saturating_sub((pad * 2) as u32)
    };
    let eff_count = ((avail + 1) / 3).clamp(1, u32::from(count)) as u8;
    let gap = if avail < u32::from(eff_count) * 4 {
        1i32
    } else {
        2i32
    };
    let lit_count = ((u32::from(level.min(max_level)) * u32::from(eff_count)
        + u32::from(max_level) / 2)
        / u32::from(max_level)) as u8;
    let peak_idx = if peak > 0 {
        Some(
            (((u32::from(peak.min(max_level)) * u32::from(eff_count)) / u32::from(max_level))
                .saturating_sub(1)) as u8,
        )
    } else {
        None
    };

    if vertical {
        let seg_h = ((sz.height as i32 - pad * 2 - gap * (i32::from(eff_count) - 1))
            / i32::from(eff_count))
        .max(2) as u32;
        let seg_w = sz.width.saturating_sub((pad * 2) as u32);
        for i in 0..eff_count {
            let y = sz.height as i32 - pad - (i32::from(i) + 1) * (seg_h as i32 + gap) + gap;
            let lit = i < lit_count || peak_idx == Some(i);
            paint_vu_cell(
                canvas,
                Rect::new(pad, y, seg_w, seg_h),
                i,
                eff_count,
                lit,
                is_mono,
                bg,
                props,
            )?;
        }
    } else {
        let seg_w = ((sz.width as i32 - pad * 2 - gap * (i32::from(eff_count) - 1))
            / i32::from(eff_count))
        .max(2) as u32;
        let seg_h = sz.height.saturating_sub((pad * 2) as u32);
        for i in 0..eff_count {
            let x = pad + i32::from(i) * (seg_w as i32 + gap);
            let lit = i < lit_count || peak_idx == Some(i);
            paint_vu_cell(
                canvas,
                Rect::new(x, pad, seg_w, seg_h),
                i,
                eff_count,
                lit,
                is_mono,
                bg,
                props,
            )?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn paint_vu_cell(
    canvas: &mut WidgetCanvas<'_>,
    r: Rect,
    idx: u8,
    total: u8,
    lit: bool,
    mono: bool,
    bg: Rgb565,
    props: &StoredProps,
) -> Result<(), BuildError> {
    if lit {
        let col = if mono {
            props.fg
        } else if idx * 10 >= total * 8 {
            Rgb565::new(28, 12, 10)
        } else if idx * 10 >= total * 6 {
            Rgb565::new(30, 44, 6)
        } else {
            props.accent
        };
        canvas.fill(r, col)
    } else if mono {
        canvas.stroke_rect(r, props.fg, 1)
    } else {
        canvas.fill(r, mix_rgb565(bg, props.fg, 36))
    }
}

/// Paint a `rows × cols` matrix heatmap / BMS / IO channel status grid.
#[allow(clippy::too_many_arguments)]
pub fn paint_status_grid(
    rows: u8,
    cols: u8,
    values: &[i16],
    min: i16,
    max: i16,
    low_col: Rgb565,
    high_col: Rgb565,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let r = rows.max(1);
    let c = cols.max(1);
    if sz.width < u32::from(c) * 6 || sz.height < u32::from(r) * 6 || min >= max {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;
    let is_mono = canvas.is_monochrome();
    let pad = 4i32;
    let gap = 2i32;
    let cw = ((sz.width as i32 - pad * 2 - gap * (i32::from(c) - 1)) / i32::from(c)).max(4) as u32;
    let ch = ((sz.height as i32 - pad * 2 - gap * (i32::from(r) - 1)) / i32::from(r)).max(4) as u32;
    let span = (i32::from(max) - i32::from(min)) as u32;

    for row in 0..usize::from(r) {
        for col in 0..usize::from(c) {
            let idx = row * usize::from(c) + col;
            let Some(&val) = values.get(idx) else {
                break;
            };
            let x = pad + (col as i32) * (cw as i32 + gap);
            let y = pad + (row as i32) * (ch as i32 + gap);
            let cell = Rect::new(x, y, cw, ch);
            let t255 =
                ((((i32::from(val.clamp(min, max)) - i32::from(min)) as u32) * 255) / span) as u8;
            if is_mono {
                let tier = t255 / 64; // 0..=3
                match tier {
                    0 => canvas.stroke_rect(cell, props.fg, 1)?,
                    1 => {
                        fill_pattern_rect(
                            canvas,
                            cell,
                            FillPattern::SparseDots { step: 5 },
                            props.fg,
                            Some(bg),
                        )?;
                        canvas.stroke_rect(cell, props.fg, 1)?;
                    }
                    2 => {
                        fill_pattern_rect(
                            canvas,
                            cell,
                            FillPattern::DiagSlash { step: 4 },
                            props.fg,
                            Some(bg),
                        )?;
                        canvas.stroke_rect(cell, props.fg, 1)?;
                    }
                    _ => canvas.fill(cell, props.fg)?,
                }
            } else {
                let fill = mix_rgb565(low_col, high_col, t255);
                canvas.rounded_rect(cell, fill, 2, None, 0)?;
            }
        }
    }
    Ok(())
}
