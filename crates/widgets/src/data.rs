use liuli::prelude::*;
use liuli::render::vector::sin_cos_q12;

use crate::Theme;

/// Column descriptor for [`data_table`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableColumn {
    pub title: TextRef,
    pub width: Length,
    pub align: TextAlign,
}

impl TableColumn {
    #[inline]
    pub const fn new(title: &'static str, width: Length, align: TextAlign) -> Self {
        Self {
            title: TextRef::Static(title),
            width,
            align,
        }
    }

    #[inline]
    pub const fn with_text(title: TextRef, width: Length, align: TextAlign) -> Self {
        Self {
            title,
            width,
            align,
        }
    }
}

/// Decode a row-click `UiAction` from [`data_table`] into its 0-based row index.
#[inline]
pub fn data_table_row_action(
    base_key: u32,
    col_count: usize,
    row_count: usize,
    action: UiAction,
) -> Option<usize> {
    if action.kind != ActionKind::Activate || row_count == 0 {
        return None;
    }
    let cols = u32::try_from(col_count).ok()?;
    let first_row = 10u32.checked_add(cols)?.max(100);
    let stride = cols.checked_add(1)?.max(16);
    let rel = action.key.0.checked_sub(base_key)?.checked_sub(first_row)?;
    if !rel.is_multiple_of(stride) {
        return None;
    }
    let idx = (rel / stride) as usize;
    (idx < row_count).then_some(idx)
}

/// Declare a structured fixed-column header + selectable striped rows table.
#[track_caller]
#[allow(clippy::too_many_arguments)]
pub fn data_table<C: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    cols: &[TableColumn],
    rows: &[&[C]],
    selected_row: Option<usize>,
    row_height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let columns = u32::try_from(cols.len()).map_err(|_| BuildError::InvalidRange)?;
    let header_end = 10u32.checked_add(columns).ok_or(BuildError::InvalidRange)?;
    let first_row = header_end.max(100);
    let stride = columns
        .checked_add(1)
        .ok_or(BuildError::InvalidRange)?
        .max(16);
    let last_row = u32::try_from(rows.len()).map_err(|_| BuildError::InvalidRange)?;
    let end = if last_row == 0 {
        header_end
    } else {
        (last_row - 1)
            .checked_mul(stride)
            .and_then(|n| n.checked_add(first_row))
            .and_then(|n| n.checked_add(columns))
            .ok_or(BuildError::InvalidRange)?
    };
    base_key.checked_add(end).ok_or(BuildError::InvalidRange)?;
    let rh = u32::from(row_height.max(14));
    let cell_pad = EdgeInsets::symmetric(if rh < 20 { 4 } else { 6 }, if rh < 20 { 0 } else { 2 });
    let bw = theme.shape.border_width.max(1);
    let inner_r = theme.shape.radius_md.saturating_sub(bw);
    let table_props = NodeProps::new()
        .width(Length::Fill(1))
        .height(Length::Content)
        .padding(EdgeInsets::all(u16::from(bw)))
        .bg(theme.surface)
        .border(theme.border, bw)
        .radius(theme.shape.radius_md)
        .monochrome(theme.is_monochrome());
    ui.column(Key(base_key), table_props, |tbl| {
        let mut hdr_props = NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(rh))
            .padding(cell_pad)
            .gap(4)
            .bg(theme.surface_alt)
            .align_cross(Align::Center);
        if rows.is_empty() {
            hdr_props = hdr_props.radius(inner_r);
        } else {
            #[cfg(feature = "surfaces")]
            {
                hdr_props = hdr_props.with_parts(
                    WidgetPartStyle::new().with_corner_radii(CornerRadii::top(inner_r)),
                );
            }
        }
        tbl.row(Key(base_key + 1), hdr_props, |hdr| {
            for (ci, col) in cols.iter().enumerate() {
                hdr.label(
                    Key(base_key + 10 + ci as u32),
                    NodeProps::new()
                        .width(col.width)
                        .height(Length::Content)
                        .fg(theme.accent)
                        .font(theme.typography.caption)
                        .text(col.title)
                        .text_align(col.align)
                        .max_lines(1)
                        .ellipsis(EllipsisMode::End),
                )?;
            }
            Ok(())
        })?;

        for (ri, row_cells) in rows.iter().enumerate() {
            let is_sel = selected_row == Some(ri);
            let row_bg = if is_sel {
                theme.accent
            } else if !ri.is_multiple_of(2) {
                theme.surface_alt
            } else {
                theme.surface
            };
            let row_fg = if is_sel { theme.on_accent } else { theme.text };
            let rbase = base_key + first_row + (ri as u32) * stride;
            let row_props = NodeProps {
                focus_color: theme.focus,
                focus_ring: theme.interaction.focus,
                ..NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(rh))
                    .padding(cell_pad)
                    .gap(4)
                    .bg(row_bg)
                    .align_cross(Align::Center)
                    .checked(is_sel)
                    .focusable(true)
                    .clickable(true)
            };
            #[cfg(feature = "surfaces")]
            let row_props = if ri + 1 == rows.len() && inner_r > 0 {
                row_props.with_parts(
                    WidgetPartStyle::new().with_corner_radii(CornerRadii::bottom(inner_r)),
                )
            } else {
                row_props
            };
            tbl.row(Key(rbase), row_props, |r| {
                for (ci, col) in cols.iter().enumerate() {
                    let cell = row_cells
                        .get(ci)
                        .copied()
                        .map_or(TextRef::Static(""), Into::into);
                    r.label(
                        Key(rbase + 1 + ci as u32),
                        NodeProps::new()
                            .width(col.width)
                            .height(Length::Content)
                            .fg(row_fg)
                            .font(theme.font())
                            .text(cell)
                            .text_align(col.align)
                            .max_lines(1)
                            .ellipsis(EllipsisMode::End),
                    )?;
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

/// Configuration for a dial [`gauge`] with radial ticks and indicator needle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GaugeSpec {
    pub min: i16,
    pub max: i16,
    pub value: i16,
    pub ticks: u8,
    pub diameter: u16,
    pub label: TextRef,
}

#[cfg(feature = "widget-behaviors")]
fn paint_gauge_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let sz = canvas.size();
    let spec = GaugeSpec {
        min: props.min,
        max: props.max,
        value: props.value,
        ticks: props.series.max(2),
        diameter: sz.width.min(sz.height).min(u16::MAX as u32) as u16,
        label: props.text(),
    };
    paint_gauge(spec, props, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static GAUGE_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_gauge_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static GAUGE_GEOMETRY: WidgetGeometry =
    WidgetGeometry::new(Outline::Circle).with_behavior(&GAUGE_BEHAVIOR);

#[cfg(not(feature = "widget-behaviors"))]
static GAUGE_GEOMETRY: WidgetGeometry = WidgetGeometry::new(Outline::Circle);

/// Declare a dial gauge widget (`NodeKind::Custom`) painted with [`paint_gauge`].
#[track_caller]
pub fn gauge(
    ui: &mut Children<'_, '_>,
    key: Key,
    spec: GaugeSpec,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    if spec.min > spec.max {
        return Err(BuildError::InvalidRange);
    }
    ui.custom(
        key,
        NodeProps {
            series: spec.ticks,
            geometry: Some(&GAUGE_GEOMETRY),
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .width(Length::Px(u32::from(spec.diameter)))
                .height(Length::Px(u32::from(spec.diameter)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .accent(theme.accent)
                .font(theme.font())
                .text(spec.label)
                .range(spec.min, spec.max, 1)
                .value(spec.value.clamp(spec.min, spec.max))
                .state_motion(theme.motion.state(MotionState::Value, None))
        },
    )
}

/// Render a 270-degree dial gauge with ticks, arc indicator, and needle.
pub fn paint_gauge(
    spec: GaugeSpec,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let min_dim = sz.width.min(sz.height);
    if min_dim < 12 {
        return Ok(());
    }
    let cx = (sz.width / 2) as i32;
    let cy = (sz.height / 2) as i32;
    let stroke_w = (min_dim / 12).clamp(2, 8) as u8;
    let radius = ((min_dim / 2).saturating_sub(u32::from(stroke_w) + 2)).max(4) as u16;
    let track = props
        .bg()
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));
    let mono_track = canvas.is_monochrome()
        || track == props.accent
        || contrast_ratio_x10(track, props.accent) < 12;

    if mono_track {
        canvas.circle(Point::new(cx, cy), radius, None, Some(props.fg), 1)?;
    } else {
        canvas.arc(Point::new(cx, cy), radius, 135, 270, stroke_w, true, track)?;
    }
    let sweep = if props.has_state_motion() {
        ((270 * canvas.state.anim_progress.clamp(0, 1000) + 500) / 1000) as i16
    } else {
        let span = spec.max.abs_diff(spec.min).max(1) as u32;
        let rel = spec.value.clamp(spec.min, spec.max).abs_diff(spec.min) as u32;
        ((270 * rel + span / 2) / span) as i16
    };
    if sweep > 0 {
        canvas.arc(
            Point::new(cx, cy),
            radius,
            135,
            sweep,
            stroke_w,
            true,
            props.accent,
        )?;
    }

    let tick_count = spec.ticks.max(2);
    let r_out = i32::from(radius);
    let r_in = (r_out - 5).max(1);
    for t in 0..tick_count {
        let deg = 135 + (270 * i32::from(t)) / i32::from(tick_count - 1);
        let (s, c) = sin_cos_q12(deg);
        let p0 = Point::new(cx + ((r_in * c) >> 12), cy + ((r_in * s) >> 12));
        let p1 = Point::new(cx + ((r_out * c) >> 12), cy + ((r_out * s) >> 12));
        canvas.line(p0, p1, props.fg, 1, false)?;
    }

    let needle_deg = 135 + i32::from(sweep);
    let (ns, nc) = sin_cos_q12(needle_deg);
    let r_needle = (r_out - 4).max(2);
    let tip = Point::new(cx + ((r_needle * nc) >> 12), cy + ((r_needle * ns) >> 12));
    canvas.line(Point::new(cx, cy), tip, props.fg, 2, true)?;
    canvas.circle(Point::new(cx, cy), 3, Some(props.accent), Some(props.fg), 1)?;

    if !matches!(spec.label, TextRef::Static("")) {
        let ly = cy + (r_out / 2);
        canvas.node_text(
            Rect::new(0, ly, sz.width, sz.height.saturating_sub(ly as u32)),
            props,
            props.fg,
            TextAlign::Center,
        )?;
    }
    Ok(())
}

/// Single series for [`paint_bar_chart`] and [`paint_multi_line_chart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartSeries<'a> {
    pub name: &'a str,
    pub color: Rgb565,
    pub values: &'a [i16],
}

/// Paint grouped vertical bars across one or more series into `WidgetCanvas`.
pub fn paint_bar_chart(
    series: &[ChartSeries<'_>],
    min: i16,
    max: i16,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let pad = 6i32;
    let cw = sz.width.saturating_sub((pad * 2) as u32);
    let ch = sz.height.saturating_sub((pad * 2) as u32);
    if cw < 4 || ch < 4 || min >= max || series.is_empty() {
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
    let mono_series = series.len() > 1
        && (canvas.is_monochrome() || series.windows(2).all(|w| w[0].color == w[1].color));
    let span = (i32::from(max) - i32::from(min)) as u32;
    let count = groups.min(u32::MAX as usize) as u32;
    let base_y = pad + ch as i32;
    let ch_clamped = ch.min(u16::MAX as u32);

    for g in 0..count as usize {
        let x = crate::charts::category_boundary(g as u32, cw, count);
        let slot_w = crate::charts::category_boundary(g as u32 + 1, cw, count) - x;
        let inner_w = slot_w.saturating_sub(2).max(slot_w.min(1));
        let gx = pad + x as i32;
        for (si, s) in series.iter().enumerate() {
            let Some(&val) = s.values.get(g) else {
                continue;
            };
            let norm = (i32::from(val.clamp(min, max)) - i32::from(min)) as u32;
            let bh = ((norm * ch_clamped) / span).clamp(1, ch_clamped);
            let left = crate::charts::category_boundary(si as u32, inner_w, series.len() as u32);
            let right =
                crate::charts::category_boundary(si as u32 + 1, inner_w, series.len() as u32);
            let bar_w = right - left;
            if bar_w == 0 {
                continue;
            }
            let bx = gx + left as i32;
            let r = Rect::new(bx, base_y - bh as i32, bar_w, bh);
            if mono_series && si > 0 {
                crate::canvas_ext::fill_pattern_rect(
                    canvas,
                    r,
                    crate::canvas_ext::FillPattern::for_series(si),
                    s.color,
                    Some(bg),
                )?;
                if bh >= 4 && bar_w >= 4 {
                    canvas.stroke_rect(r, s.color, 1)?;
                }
            } else {
                canvas.fill(r, s.color)?;
            }
        }
    }
    Ok(())
}

/// Paint multi-series anti-aliased polylines with gridlines and sample points into `WidgetCanvas`.
pub fn paint_multi_line_chart(
    series: &[ChartSeries<'_>],
    min: i16,
    max: i16,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let pad = 8i32;
    let cw = sz.width.saturating_sub((pad * 2) as u32);
    let ch = sz.height.saturating_sub((pad * 2) as u32);
    if cw < 4 || ch < 4 || min >= max || series.is_empty() {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;

    let high_contrast = canvas.is_monochrome();
    let grid_col = if high_contrast {
        props.fg
    } else {
        mix_rgb565(bg, props.fg, 36)
    };
    let grid_dash = if high_contrast {
        crate::canvas_ext::StrokeDash::Dotted { step: 6 }
    } else {
        crate::canvas_ext::StrokeDash::Solid
    };
    for r in 0..3 {
        let gy = pad + ((ch as i32) * r) / 2;
        crate::canvas_ext::draw_dashed_line(
            canvas,
            Point::new(pad, gy),
            Point::new(pad + cw as i32, gy),
            grid_col,
            1,
            grid_dash,
        )?;
    }

    let mono_series =
        series.len() > 1 && (high_contrast || series.windows(2).all(|w| w[0].color == w[1].color));
    let span = (i32::from(max) - i32::from(min)) as u32;
    let base_y = pad + ch as i32;
    let cw_clamped = cw.min(u16::MAX as u32);
    let ch_clamped = ch.min(u16::MAX as u32);
    for (si, s) in series.iter().enumerate() {
        let n = s.values.len();
        if n == 0 {
            continue;
        }
        let dash = if mono_series {
            crate::canvas_ext::StrokeDash::for_series(si)
        } else {
            crate::canvas_ext::StrokeDash::Solid
        };
        let marker = if mono_series {
            crate::canvas_ext::SeriesMarker::for_series(si)
        } else {
            crate::canvas_ext::SeriesMarker::Circle
        };
        let point_at = |i: usize| -> Point {
            let x = if n <= 1 {
                pad + (cw as i32) / 2
            } else {
                pad + (((i.min(u16::MAX as usize) as u32) * cw_clamped)
                    / ((n - 1).min(u16::MAX as usize) as u32)) as i32
            };
            let norm = (i32::from(s.values[i].clamp(min, max)) - i32::from(min)) as u32;
            let y_off = ((norm * ch_clamped) / span).clamp(0, ch_clamped) as i32;
            Point::new(x, base_y - y_off)
        };
        let mut prev = point_at(0);
        crate::canvas_ext::draw_series_marker(canvas, prev, marker, s.color, Some(bg))?;
        for i in 1..n {
            let cur = point_at(i);
            if matches!(dash, crate::canvas_ext::StrokeDash::Solid) {
                canvas.line(prev, cur, s.color, 2, !high_contrast)?;
            } else {
                crate::canvas_ext::draw_dashed_line(canvas, prev, cur, s.color, 1, dash)?;
            }
            crate::canvas_ext::draw_series_marker(canvas, cur, marker, s.color, Some(bg))?;
            prev = cur;
        }
    }
    Ok(())
}

#[cfg(feature = "widget-behaviors")]
fn paint_spinner_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_spinner_angles(props.value, props.max, props, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static SPINNER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_spinner_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static SPINNER_GEOMETRY: WidgetGeometry =
    WidgetGeometry::new(Outline::Circle).with_behavior(&SPINNER_BEHAVIOR);

#[cfg(not(feature = "widget-behaviors"))]
static SPINNER_GEOMETRY: WidgetGeometry = WidgetGeometry::new(Outline::Circle);

/// Declare an animated circular [`spinner`] backed by `NodeKind::Custom`.
#[track_caller]
pub fn spinner(
    ui: &mut Children<'_, '_>,
    key: Key,
    diameter: u16,
    now: InstantMs,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let (start, sweep) = if theme.motion.reduced {
        (270i16, 240i16)
    } else {
        (spinner_start_deg(now) as i16, spinner_sweep_deg(now))
    };
    ui.custom(
        key,
        NodeProps {
            geometry: Some(&SPINNER_GEOMETRY),
            monochrome: Some(theme.is_monochrome()),
            value: start,
            min: 0,
            max: sweep,
            ..NodeProps::new()
                .width(Length::Px(u32::from(diameter)))
                .height(Length::Px(u32::from(diameter)))
                .bg(theme.surface_alt)
                .accent(theme.accent)
        },
    )
}

/// Smooth triangle-wave sweep angle (`60..=240` deg) over a 2.88 s period.
#[inline]
pub fn spinner_sweep_deg(now: InstantMs) -> i16 {
    let cycle = ((now.0 / 8) % 360) as i16;
    let tri = if cycle <= 180 { cycle } else { 360 - cycle };
    60 + tri
}

fn spinner_start_deg(now: InstantMs) -> u16 {
    ((now.0 % 1000) * 360 / 1000) as u16
}

/// Paint an animated indeterminate circular comet arc driven purely by `now`.
pub fn paint_spinner(
    now: InstantMs,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_spinner_angles(
        spinner_start_deg(now) as i16,
        spinner_sweep_deg(now),
        props,
        canvas,
    )
}

fn paint_spinner_angles(
    start_deg: i16,
    sweep: i16,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let min_dim = sz.width.min(sz.height);
    if min_dim < 8 {
        return Ok(());
    }
    let cx = (sz.width / 2) as i32;
    let cy = (sz.height / 2) as i32;
    let stroke_w = (min_dim / 8).clamp(2, 6) as u8;
    let rad = ((min_dim / 2).saturating_sub(u32::from(stroke_w) / 2 + 1)).max(2) as u16;
    let track = props
        .bg()
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));

    if contrast_ratio_x10(track, props.accent) >= 12 {
        canvas.arc(Point::new(cx, cy), rad, 0, 360, stroke_w, false, track)?;
    } else {
        canvas.circle(Point::new(cx, cy), rad, None, Some(props.accent), 1)?;
    }
    canvas.arc(
        Point::new(cx, cy),
        rad,
        start_deg,
        sweep,
        stroke_w,
        true,
        props.accent,
    )
}

pub use crate::rich_text::{
    RichTextLinkPress, RichTextOptions, TextSpan, hit_test_rich_text, measure_rich_text,
    paint_rich_text, paint_rich_text_with, rich_text, rich_text_with_input,
};

/// Fixed-point multi-point series interpolator for smooth chart and sparkline updates (`no_std`, zero-alloc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimatedSeries<const N: usize> {
    from: [i16; N],
    current: [i16; N],
    target: [i16; N],
    playback: Playback,
    curve: Curve,
    rev: u32,
}

impl<const N: usize> AnimatedSeries<N> {
    #[inline]
    pub const fn new(initial: [i16; N]) -> Self {
        Self {
            from: initial,
            current: initial,
            target: initial,
            playback: Playback::IDLE,
            curve: Curve::Builtin(Easing::EaseOutCubic),
            rev: 1,
        }
    }

    #[inline]
    pub const fn values(&self) -> &[i16; N] {
        &self.current
    }

    #[inline]
    pub const fn targets(&self) -> &[i16; N] {
        &self.target
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn set_targets(&mut self, next: [i16; N], duration_ms: u32, curve: Curve, now: InstantMs) {
        self.curve = curve;
        self.from = self.current;
        self.target = next;
        if duration_ms == 0 || self.current == next {
            self.current = next;
            self.playback = Playback::IDLE;
            self.rev = self.rev.wrapping_add(1).max(1);
        } else {
            self.playback.play(now, Timing::once(duration_ms));
        }
    }

    pub fn set_last(&mut self, value: i16, duration_ms: u32, curve: Curve, now: InstantMs) {
        let mut next = self.target;
        if N > 0 {
            next[N - 1] = value;
        }
        self.set_targets(next, duration_ms, curve, now);
    }

    pub fn push_sample(&mut self, sample: i16, duration_ms: u32, curve: Curve, now: InstantMs) {
        let mut next = self.target;
        if N > 0 {
            next.rotate_left(1);
            next[N - 1] = sample;
        }
        self.set_targets(next, duration_ms, curve, now);
    }
}

impl<const N: usize> Animation for AnimatedSeries<N> {
    fn advance(&mut self, now: InstantMs) -> bool {
        if !self.playback.running() {
            return false;
        }
        let stepped = self.playback.advance(now);
        let next_cur = if !self.playback.running() {
            self.target
        } else {
            let eased = i32::from(self.curve.sample(self.playback.progress()));
            let mut out = self.current;
            for i in 0..N {
                let d = i32::from(self.target[i]) - i32::from(self.from[i]);
                out[i] = (i32::from(self.from[i]) + d * eased / 1000)
                    .clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16;
            }
            out
        };
        let vals_changed = next_cur != self.current;
        if vals_changed {
            self.current = next_cur;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        stepped || vals_changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }

    fn cancel(&mut self, _now: InstantMs) {
        self.current = self.target;
        self.from = self.target;
        self.playback = Playback::IDLE;
        self.rev = self.rev.wrapping_add(1).max(1);
    }
}
