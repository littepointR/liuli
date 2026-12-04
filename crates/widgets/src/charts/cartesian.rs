//! Shared plot coordinates for fixed axes, scrolling series and sample selection.
use liuli::prelude::*;

use super::{ChartAxisSpec, ChartCursor};
use crate::ChartSeries;
use crate::canvas_ext::{FillPattern, StrokeDash, draw_dashed_line, fill_pattern_rect};
use crate::numeric::format_fixed_decimal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    GroupedBar,
    /// Positive and negative values accumulate separately from zero.
    StackedBar,
}

/// All coordinates are widget-local. Categories occupy half-open slots. When
/// several slots collapse onto one pixel, the last nonempty slot owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartGeometry {
    pub plot: Rect,
    samples: u32,
    content_width: u32,
    offset: u32,
    min: i16,
    max: i16,
    line_height: u32,
}

impl ChartGeometry {
    pub fn samples(self) -> usize {
        self.samples as usize
    }

    pub fn scroll_x(self) -> u32 {
        self.offset
    }

    pub fn max_scroll_x(self) -> u32 {
        self.content_width - self.plot.w
    }

    fn boundary(self, i: u32) -> u32 {
        super::category_boundary(i, self.content_width, self.samples)
    }

    fn index_at_x(self, x: i32) -> usize {
        let in_content = (i64::from(x) - i64::from(self.plot.x) + i64::from(self.offset))
            .clamp(0, i64::from(self.content_width.saturating_sub(1)))
            as u64;
        (((in_content + 1) * u64::from(self.samples) - 1) / u64::from(self.content_width)) as usize
    }

    fn visible_samples(self) -> core::ops::Range<usize> {
        if self.plot.is_empty() || self.samples == 0 {
            return 0..0;
        }
        self.index_at_x(self.plot.x)..self.index_at_x((self.plot.right64() - 1) as i32) + 1
    }

    /// Returns no sample on a fixed axis or outside the plot.
    pub fn sample_at(self, local: Point) -> Option<usize> {
        (self.samples != 0 && self.plot.contains_point(local)).then(|| self.index_at_x(local.x))
    }

    /// Slot in widget-local coordinates, including portions outside the viewport.
    pub fn sample_slot(self, index: usize) -> Option<Rect> {
        if index >= self.samples() {
            return None;
        }
        let left = self.boundary(index as u32);
        let right = self.boundary(index as u32 + 1);
        let x = i64::from(self.plot.x) + i64::from(left) - i64::from(self.offset);
        Some(Rect::new(x as i32, self.plot.y, right - left, self.plot.h))
    }

    /// Smallest offset that brings the selected sample slot into view.
    pub fn scroll_to_sample(self, index: usize) -> u32 {
        if index >= self.samples() || self.plot.w == 0 {
            return self.offset;
        }
        let left = self.boundary(index as u32);
        let right = self.boundary(index as u32 + 1);
        self.offset
            .clamp(right.saturating_sub(self.plot.w).min(left), left)
            .min(self.max_scroll_x())
    }

    pub fn value_y(self, value: i16) -> i32 {
        super::value_to_y(self.plot, value, self.min, self.max)
    }

    fn center(slot: Rect) -> i32 {
        slot.x + (slot.w.saturating_sub(1) / 2) as i32
    }

    fn bar_slot(self, group: usize, series: usize, count: usize) -> Option<Rect> {
        let slot = self.sample_slot(group)?;
        let count = u32::try_from(count).ok()?;
        if series >= count as usize {
            return None;
        }
        let pad = (slot.w.saturating_sub(count) / 2).min(2);
        let inner = u64::from(slot.w - 2 * pad);
        let left = (series as u64 * inner / u64::from(count)) as u32;
        let right = ((series as u64 + 1) * inner / u64::from(count)) as u32;
        Some(Rect::new(
            slot.x + (pad + left) as i32,
            slot.y,
            right - left,
            slot.h,
        ))
    }
}

/// A visible series reading and its actual endpoint on the plot. Anchors for
/// a partly visible group may lie outside the clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartReading<'a> {
    pub series_index: usize,
    pub name: &'a str,
    pub value: i16,
    pub anchor: Point,
}

#[derive(Clone, Copy)]
pub struct CartesianChart<'a> {
    kind: ChartKind,
    series: &'a [ChartSeries<'a>],
    axis: ChartAxisSpec<'a>,
    visible: usize,
    major_every: u8,
    area_fill: bool,
}

impl<'a> CartesianChart<'a> {
    pub const fn new(
        kind: ChartKind,
        series: &'a [ChartSeries<'a>],
        axis: ChartAxisSpec<'a>,
    ) -> Self {
        Self {
            kind,
            series,
            axis,
            visible: 0,
            major_every: 1,
            area_fill: false,
        }
    }

    /// Maximum number of equally spaced categories that fit in one viewport.
    /// Zero fits all data.
    pub const fn with_visible_samples(mut self, visible: usize) -> Self {
        self.visible = visible;
        self
    }

    pub const fn with_major_tick_every(mut self, n: u8) -> Self {
        self.major_every = if n == 0 { 1 } else { n };
        self
    }

    /// Fill beneath the first line series. Color fades to the background at
    /// the lower plot edge. Monochrome displays use vertical hatching.
    pub const fn with_area_fill(mut self, enabled: bool) -> Self {
        self.area_fill = enabled;
        self
    }

    /// Use the current caption font slot's line height (`axis.caption_font`), also for hit testing.
    pub fn geometry(&self, size: Size, line_height: u32, offset: u32) -> ChartGeometry {
        let w = size.width.min(i32::MAX as u32);
        let h = size.height.min(i32::MAX as u32);
        let line_height = line_height.clamp(1, u32::from(u16::MAX));
        let (min, max) = self.range();
        let mut a = [0; 8];
        let mut b = [0; 8];
        let digits = format_fixed_decimal(&mut a, i32::from(min), 0, "", "")
            .len()
            .max(format_fixed_decimal(&mut b, i32::from(max), 0, "", "").len())
            as u32;
        let axis_w = line_height * digits + 5;
        // Omit axis inscriptions when their reserved space would consume the plot.
        let left = if self.axis.y_ticks != 0 && w >= axis_w + 8 {
            axis_w
        } else {
            0
        };
        let top = if self.axis.show_legend && !self.series.is_empty() && h >= 3 * line_height + 4 {
            line_height + 3
        } else {
            0
        };
        let bottom = if !self.axis.x_labels.is_empty() && h >= top + 2 * line_height + 3 {
            line_height + 2
        } else {
            0
        };
        let plot = Rect::new(left as i32, top as i32, w - left, h - top - bottom);
        let samples = self
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
            .min(u32::MAX as usize) as u32;
        let visible = self.visible.min(samples as usize) as u32;
        let content_width = if visible == 0 {
            plot.w
        } else {
            (u64::from(plot.w) * u64::from(samples))
                .div_ceil(u64::from(visible))
                .min((i32::MAX as u32 - left) as u64) as u32
        };
        ChartGeometry {
            plot,
            samples,
            content_width,
            offset: offset.min(content_width - plot.w),
            min,
            max,
            line_height,
        }
    }

    fn range(&self) -> (i16, i16) {
        if !(self.axis.auto_range && self.kind == ChartKind::StackedBar) {
            let (lo, hi) = self.axis.resolve_range(self.series);
            return if hi > lo {
                (lo, hi)
            } else if lo == i16::MAX {
                (lo - 1, lo)
            } else {
                (lo, lo + 1)
            };
        }
        let mut lo = 0i16;
        let mut hi = 0i16;
        for group in 0..self
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
        {
            let mut pos = 0i16;
            let mut neg = 0i16;
            for &v in self.series.iter().filter_map(|s| s.values.get(group)) {
                if v >= 0 {
                    pos = pos.saturating_add(v);
                } else {
                    neg = neg.saturating_add(v);
                }
            }
            lo = lo.min(neg);
            hi = hi.max(pos);
        }
        (lo, hi.max(if lo == 0 { 1 } else { 0 }))
    }

    // Give bars, hit testing and the external readout the same source for their
    // endpoint, including ragged series and mixed-sign stacks.
    fn items(
        &self,
        geo: ChartGeometry,
        group: usize,
    ) -> impl Iterator<Item = (ChartReading<'a>, Rect)> + '_ {
        let mut positive = 0i16;
        let mut negative = 0i16;
        self.series.iter().enumerate().filter_map(move |(si, s)| {
            let &value = s.values.get(group)?;
            let (slot, from, to) = match self.kind {
                ChartKind::Line => (geo.sample_slot(group)?, value, value),
                ChartKind::GroupedBar => (geo.bar_slot(group, si, self.series.len())?, 0, value),
                ChartKind::StackedBar => {
                    let total = if value >= 0 {
                        &mut positive
                    } else {
                        &mut negative
                    };
                    let from = *total;
                    *total = total.saturating_add(value);
                    (geo.bar_slot(group, 0, 1)?, from, *total)
                }
            };
            let y = geo.value_y(to);
            let base = geo.value_y(from);
            let rect = Rect::new(slot.x, y.min(base), slot.w, y.abs_diff(base));
            Some((
                ChartReading {
                    series_index: si,
                    name: s.name,
                    value,
                    anchor: Point::new(ChartGeometry::center(slot), y),
                },
                rect,
            ))
        })
    }

    pub fn readings(
        &self,
        geo: ChartGeometry,
        group: usize,
    ) -> impl Iterator<Item = ChartReading<'a>> + '_ {
        self.items(geo, group).map(|(reading, _)| reading)
    }

    /// Identify an individual bar or stack segment under the pointer. For
    /// line series only a sample's exact endpoint counts as a series hit.
    pub fn series_at(&self, geo: ChartGeometry, local: Point) -> Option<ChartReading<'a>> {
        let group = geo.sample_at(local)?;
        self.items(geo, group).find_map(|(reading, rect)| {
            (rect.contains_point(local)
                || (self.kind == ChartKind::Line && reading.anchor == local))
                .then_some(reading)
        })
    }

    pub fn paint(
        &self,
        geo: ChartGeometry,
        cursor: ChartCursor,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let bg = props
            .bg()
            .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
        canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;
        if geo.plot.is_empty() {
            return Ok(());
        }
        self.paint_y_axis(geo, props, canvas)?;
        self.paint_plot(geo, cursor, props, canvas)?;
        self.paint_x_axis(geo, props, canvas)?;
        self.paint_legend(geo, cursor, props, canvas)
    }

    /// Fixed ticks and labels. Their positions depend only on the vertical scale.
    pub fn paint_y_axis(
        &self,
        geo: ChartGeometry,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let plot = geo.plot;
        if plot.is_empty() || self.axis.y_ticks == 0 {
            return Ok(());
        }
        let count = u32::from(self.axis.y_ticks);
        let den = count.saturating_sub(1).max(1);
        let bg = props
            .bg()
            .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
        let grid = if canvas.is_monochrome() {
            props.fg
        } else {
            mix_rgb565(bg, props.fg, 45)
        };
        let mut last_bottom = i32::MIN;
        for i in 0..count {
            let value = i32::from(geo.max)
                - (i32::from(geo.max) - i32::from(geo.min)) * i as i32 / den as i32;
            let y = geo.value_y(value as i16);
            let endpoint = i == 0 || i + 1 == count;
            let major = endpoint || i % u32::from(self.major_every) == 0;
            if plot.x >= 4 {
                let tick_w = if major { 4 } else { 2 };
                canvas.fill(Rect::new(plot.x - tick_w as i32, y, tick_w, 1), props.fg)?;
            }
            if major {
                canvas.fill(Rect::new(plot.x, y, plot.w, 1), grid)?;
                if plot.x < 5 || geo.line_height > plot.h {
                    continue;
                }
                let bottom_label_y = plot.bottom64() as i32 - geo.line_height as i32;
                let ly = (y - (geo.line_height / 2) as i32).clamp(plot.y, bottom_label_y);
                if ly < last_bottom || (!endpoint && ly + geo.line_height as i32 > bottom_label_y) {
                    continue;
                }
                let mut buf = [0; 8];
                let label = format_fixed_decimal(&mut buf, value, 0, "", "");
                canvas.aligned_text_ellipsis(
                    Rect::new(0, ly, plot.x as u32 - 4, geo.line_height),
                    label,
                    props.fg,
                    self.axis.caption_font,
                    TextAlign::End,
                    EllipsisMode::None,
                )?;
                last_bottom = ly + geo.line_height as i32;
            }
        }
        Ok(())
    }

    /// Keep the first and last fully visible categories. Intermediate labels use
    /// the sample centers and only appear when their full measured width fits
    /// between neighbours. Endpoints share the row if both cannot fit in full.
    pub fn paint_x_axis(
        &self,
        geo: ChartGeometry,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let y = geo.plot.bottom64() + 2;
        if y + i64::from(geo.line_height) > i64::from(canvas.size().height) {
            return Ok(());
        }
        let mut visible = geo.visible_samples().filter_map(|i| {
            let label = *self.axis.x_labels.get(i)?;
            let slot = geo.sample_slot(i)?;
            (slot.w > 0 && slot.intersect(geo.plot).w == slot.w && !label.is_empty())
                .then_some((slot, label))
        });
        let Some(first) = visible.next() else {
            return Ok(());
        };
        let last = visible.next_back();
        let caption_font = self.axis.caption_font;
        let label_rect = |canvas: &WidgetCanvas<'_>, (slot, label): (Rect, &str)| {
            let measured = canvas.measure_line(caption_font, label);
            // A centered run may paint left of its advance (e.g. J) or beyond
            // its right edge. Reserve both bearings before checking neighbours.
            let side = (-i64::from(measured.ink.x))
                .max(measured.ink.right64() - i64::from(measured.size.width))
                .max(0) as u32;
            let width = measured
                .size
                .width
                .saturating_add(side.saturating_mul(2))
                .min(geo.plot.w);
            let center = i64::from(ChartGeometry::center(slot));
            let x = (center - i64::from(width / 2))
                .clamp(i64::from(geo.plot.x), geo.plot.right64() - i64::from(width));
            Rect::new(x as i32, y as i32, width, geo.line_height)
        };
        let draw = |canvas: &mut WidgetCanvas<'_>, r: Rect, s: &str| {
            canvas.aligned_text_ellipsis(
                r,
                s,
                props.fg,
                caption_font,
                TextAlign::Center,
                EllipsisMode::End,
            )
        };
        let mut head = label_rect(canvas, first);
        let Some(last) = last else {
            return draw(canvas, head, first.1);
        };
        let mut tail = label_rect(canvas, last);
        if head.right64() + 2 > i64::from(tail.x) {
            let split = i64::from(ChartGeometry::center(first.0))
                + (i64::from(ChartGeometry::center(last.0))
                    - i64::from(ChartGeometry::center(first.0)))
                    / 2;
            let left = Rect::new(
                geo.plot.x,
                y as i32,
                (split - i64::from(geo.plot.x)) as u32,
                geo.line_height,
            );
            let right = Rect::new(
                split as i32,
                y as i32,
                (geo.plot.right64() - split) as u32,
                geo.line_height,
            );
            head = head.intersect(left);
            tail = tail.intersect(right);
        }
        draw(canvas, head, first.1)?;
        let mut edge = head.right64();
        for item in visible {
            let r = label_rect(canvas, item);
            if i64::from(r.x) >= edge + 2 && r.right64() + 2 <= i64::from(tail.x) {
                draw(canvas, r, item.1)?;
                edge = r.right64();
            }
        }
        draw(canvas, tail, last.1)
    }

    pub fn paint_plot(
        &self,
        geo: ChartGeometry,
        cursor: ChartCursor,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if geo.plot.is_empty() || geo.samples == 0 {
            return Ok(());
        }
        if !canvas.push_clip(geo.plot) {
            return Err(BuildError::Depth);
        }
        let result = self.paint_series(geo, cursor, props, canvas);
        canvas.pop_clip();
        result
    }

    fn paint_area_segment(
        &self,
        geo: ChartGeometry,
        a: Point,
        b: Point,
        color: Rgb565,
        bg: Rgb565,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let begin = a.x.max(geo.plot.x);
        let end = b.x.min(geo.plot.right64() as i32);
        if begin >= end {
            return Ok(());
        }
        let dx = i64::from(b.x) - i64::from(a.x);
        let dy = i64::from(b.y) - i64::from(a.y);
        let y_at = |x: i32| (i64::from(a.y) + (i64::from(x) - i64::from(a.x)) * dy / dx) as i32;
        let bottom = geo.plot.bottom64();
        if canvas.is_monochrome() {
            // Anchor hatch phase to data, including when a segment starts behind the viewport.
            let mut x = i64::from(begin)
                + (i64::from(geo.plot.x) - i64::from(geo.scroll_x()) - i64::from(begin))
                    .rem_euclid(6);
            while x < i64::from(end) {
                let y = y_at(x as i32);
                canvas.fill(
                    Rect::new(x as i32, y, 1, (bottom - i64::from(y)) as u32),
                    color,
                )?;
                x += 6;
            }
            return Ok(());
        }
        #[cfg(feature = "surfaces")]
        {
            canvas.gradient_under_line(geo.plot, a, b, color, bg)
        }
        #[cfg(not(feature = "surfaces"))]
        {
            // Merge successive columns with identical top pixels. A flat span
            // consumes one command irrespective of its width.
            let mut x = begin;
            while x < end {
                let y = y_at(x);
                let next = if dy == 0 {
                    end
                } else {
                    let rise = u64::from(y.abs_diff(a.y)) + 1;
                    let dx_to_next = (rise * dx as u64).div_ceil(dy.unsigned_abs());
                    (i64::from(a.x) + dx_to_next as i64).min(i64::from(end)) as i32
                };
                super::paint_area_strip(
                    canvas,
                    geo.plot,
                    Rect::new(x, y, (next - x) as u32, (bottom - i64::from(y)) as u32),
                    color,
                    bg,
                )?;
                x = next;
            }
            Ok(())
        }
    }

    fn paint_series(
        &self,
        geo: ChartGeometry,
        cursor: ChartCursor,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let visible = geo.visible_samples();
        let mono = canvas.is_monochrome();
        let bg = props
            .bg()
            .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
        if let Some(group) = cursor.sample_index
            && let Some(slot) = geo.sample_slot(group)
        {
            canvas.stroke_rect(slot, props.focus_color, 1)?;
        }
        if self.kind == ChartKind::Line {
            let start = visible.start.saturating_sub(1);
            let end = visible.end.saturating_add(1).min(geo.samples());
            if self.area_fill
                && let Some(series) = self.series.first()
            {
                let color = if mono {
                    props.fg
                } else {
                    mix_rgb565(bg, series.color, 150)
                };
                let mut prev = None;
                for index in start..end.min(series.values.len()) {
                    let x = ChartGeometry::center(geo.sample_slot(index).unwrap());
                    let point = Point::new(x, geo.value_y(series.values[index]));
                    if let Some(before) = prev {
                        self.paint_area_segment(geo, before, point, color, bg, canvas)?;
                    }
                    prev = Some(point);
                }
            }
            for (si, series) in self.series.iter().enumerate() {
                let color = if mono { props.fg } else { series.color };
                let mut prev = None;
                for index in start..end.min(series.values.len()) {
                    let x = ChartGeometry::center(geo.sample_slot(index).unwrap());
                    let point = Point::new(x, geo.value_y(series.values[index]));
                    if let Some(before) = prev {
                        draw_dashed_line(
                            canvas,
                            before,
                            point,
                            color,
                            1,
                            if mono {
                                StrokeDash::for_series(si)
                            } else {
                                StrokeDash::Solid
                            },
                        )?;
                    }
                    if geo.plot.contains_point(point) {
                        canvas.fill(Rect::new(x, point.y, 2, 2), color)?;
                    }
                    prev = Some(point);
                }
            }
        } else {
            for i in visible {
                for (reading, rect) in self.items(geo, i) {
                    let si = reading.series_index;
                    let rect = rect.intersect(geo.plot);
                    if rect.is_empty() {
                        continue;
                    }
                    if mono {
                        fill_pattern_rect(
                            canvas,
                            rect,
                            FillPattern::for_series(si),
                            props.fg,
                            Some(bg),
                        )?;
                    } else {
                        canvas.fill(rect, self.series[si].color)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn paint_legend(
        &self,
        geo: ChartGeometry,
        cursor: ChartCursor,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if geo.plot.y == 0 {
            return Ok(());
        }
        let count = self.series.len();
        let width = geo.plot.right64() as u32;
        for (i, series) in self.series.iter().enumerate() {
            let left = (i as u64 * u64::from(width) / count as u64) as u32;
            let right = ((i as u64 + 1) * u64::from(width) / count as u64) as u32;
            let slot_w = right - left;
            if slot_w < 8 {
                continue;
            }
            let color = if canvas.is_monochrome() {
                props.fg
            } else {
                series.color
            };
            canvas.fill(
                Rect::new(left as i32, (geo.line_height / 2) as i32, 4, 2),
                color,
            )?;
            let mut label_width = slot_w - 7;
            if let Some(value) = cursor
                .sample_index
                .and_then(|group| series.values.get(group))
            {
                // Measure the number and unit separately. Units are borrowed UTF-8
                // and can outgrow the numeric formatter or an individual legend cell.
                let mut buf = [0; 8];
                let text = format_fixed_decimal(&mut buf, i32::from(*value), 0, "", "");
                let caption_font = self.axis.caption_font;
                let width = |s: &str| canvas.measure_line(caption_font, s).size.width;
                let value_w = width(text).min(label_width);
                let spare = label_width - value_w;
                let name_min = width(series.name).min(spare / 2);
                let unit_width = width(self.axis.unit);
                let unit_w = unit_width.min(spare.saturating_sub(name_min + 2));
                let x = (right - unit_w - value_w) as i32;
                if unit_w == unit_width && text.len() + self.axis.unit.len() <= 12 {
                    let mut inline = [0; 12];
                    let reading =
                        format_fixed_decimal(&mut inline, i32::from(*value), 0, "", self.axis.unit);
                    canvas.aligned_text_ellipsis(
                        Rect::new(x, 0, value_w + unit_w, geo.line_height),
                        reading,
                        props.fg,
                        caption_font,
                        TextAlign::End,
                        EllipsisMode::End,
                    )?;
                } else {
                    canvas.aligned_text_ellipsis(
                        Rect::new(x, 0, value_w, geo.line_height),
                        text,
                        props.fg,
                        caption_font,
                        TextAlign::Center,
                        EllipsisMode::End,
                    )?;
                    if unit_w > 0 {
                        canvas.aligned_text_ellipsis(
                            Rect::new((right - unit_w) as i32, 0, unit_w, geo.line_height),
                            self.axis.unit,
                            props.fg,
                            caption_font,
                            TextAlign::Start,
                            EllipsisMode::End,
                        )?;
                    }
                }
                label_width = spare.saturating_sub(unit_w + 2);
            }
            if label_width > 0 {
                canvas.aligned_text_ellipsis(
                    Rect::new(left as i32 + 6, 0, label_width, geo.line_height),
                    series.name,
                    props.fg,
                    self.axis.caption_font,
                    TextAlign::Start,
                    EllipsisMode::End,
                )?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChartPress {
    sample: Option<usize>,
    initial_offset: u32,
    panning: bool,
}

/// Pointer, key and encoder navigation over the same sample selection.
/// Use [`ChartNavigation::INPUT`] so an enclosing vertical scroll view can claim
/// vertical drags. The input profile should match the engine's active profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartNavigation {
    pub cursor: ChartCursor,
    pub scroll_x: u32,
    press: Option<ChartPress>,
    threshold: u16,
}

impl Default for ChartNavigation {
    fn default() -> Self {
        Self::new(InputProfile::HYBRID)
    }
}

impl ChartNavigation {
    /// Preview a sample immediately, own horizontal panning, and yield vertical
    /// drags to an enclosing scroll container.
    pub const INPUT: InputSpec = InputSpec {
        pointer_capture: PointerCaptureMode::TapLockX,
        ..InputSpec::SCRUB_X
    };

    pub const fn new(profile: InputProfile) -> Self {
        Self {
            cursor: ChartCursor { sample_index: None },
            scroll_x: 0,
            press: None,
            threshold: profile.drag_threshold_px,
        }
    }

    /// Preview while held. Releasing commits to `cursor`. An application that
    /// wants momentary selection can clear its cursor on release.
    pub fn display_cursor(&self) -> ChartCursor {
        match self.press {
            Some(ChartPress {
                sample: Some(i),
                panning: false,
                ..
            }) => ChartCursor {
                sample_index: Some(i),
            },
            _ => self.cursor,
        }
    }

    /// Apply a resized viewport or a replacement data set. Keep an existing
    /// category selection only while that index exists. Drop an in-flight
    /// gesture whose coordinates belonged to the preceding layout.
    pub fn reconcile(&mut self, geo: ChartGeometry) -> bool {
        let before = *self;
        if self.cursor.sample_index.is_some_and(|i| i >= geo.samples()) {
            self.cursor.sample_index = None;
        }
        if self.press.is_some() {
            // Consume the pending release even when it lands on a valid slot in
            // the replacement data; it belonged to the previous layout.
            self.press = Some(ChartPress {
                sample: None,
                panning: false,
                initial_offset: geo.scroll_x(),
            });
        }
        self.scroll_x = geo.scroll_x();
        *self != before
    }

    /// Select using a signed key or encoder step, and reveal the result.
    pub fn step(&mut self, geo: ChartGeometry, delta: i32) -> bool {
        if delta == 0 || geo.samples == 0 {
            return false;
        }
        let last = geo.samples() - 1;
        let index = match self.cursor.sample_index {
            Some(i) => i.min(last).saturating_add_signed(delta as isize).min(last),
            None if delta > 0 => 0,
            None => last,
        };
        let before = (self.display_cursor(), self.cursor, self.scroll_x);
        self.cursor.sample_index = Some(index);
        self.scroll_x = geo.scroll_to_sample(index);
        self.press = None;
        before != (self.display_cursor(), self.cursor, self.scroll_x)
    }

    /// `PointerEvent::delta` is measured from physical contact, including when
    /// the scroll arbiter delivers the first Down after the drag threshold.
    pub fn pointer(&mut self, geo: ChartGeometry, event: PointerEvent) -> bool {
        let before = (self.display_cursor(), self.cursor, self.scroll_x);
        if event.phase == PointerPhase::Cancel {
            self.press = None;
        } else {
            let origin = Point::new(
                event.local.x.saturating_sub(event.delta.x),
                event.local.y.saturating_sub(event.delta.y),
            );
            let crossed = event
                .delta
                .x
                .unsigned_abs()
                .max(event.delta.y.unsigned_abs())
                >= u32::from(self.threshold.max(1));
            if event.phase == PointerPhase::Down {
                self.press = Some(ChartPress {
                    sample: geo.sample_at(origin),
                    initial_offset: geo.scroll_x(),
                    panning: false,
                });
            }
            if let Some(press) = &mut self.press {
                if crossed && press.sample.is_some() {
                    press.sample = None;
                    press.panning = event.delta.x.unsigned_abs() > event.delta.y.unsigned_abs();
                }
                if press.panning {
                    let x = i64::from(press.initial_offset) - i64::from(event.delta.x);
                    self.scroll_x = x.clamp(0, i64::from(geo.max_scroll_x())) as u32;
                } else if event.phase == PointerPhase::Up
                    && press.sample.is_some()
                    && press.sample == geo.sample_at(event.local)
                {
                    self.cursor.sample_index = press.sample;
                }
            } else if event.phase == PointerPhase::Up
                && !crossed
                && let Some(i) = geo.sample_at(event.local)
                && geo.sample_at(origin) == Some(i)
            {
                // An axis-locked child inside a scroll view can receive only Up for a tap.
                self.cursor.sample_index = Some(i);
            }
            if event.phase == PointerPhase::Up {
                self.press = None;
            }
        }
        before != (self.display_cursor(), self.cursor, self.scroll_x)
    }
}
