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

/// The selectable row key. Cell keys follow immediately in column order.
pub fn data_table_row_key(base: u32, columns: usize, row: usize) -> Option<Key> {
    let cols = u32::try_from(columns).ok()?;
    let offset = 10u32.checked_add(cols)?.max(100);
    let stride = cols.checked_add(1)?.max(16);
    let offset = u32::try_from(row)
        .ok()?
        .checked_mul(stride)?
        .checked_add(offset)?;
    Some(Key(base.checked_add(offset)?))
}

/// Background of a striped table row and foreground of its cell labels.
pub fn data_table_colors(theme: &Theme, row: usize, selected: bool) -> (Rgb565, Rgb565) {
    let bg = if selected {
        theme.accent
    } else if row.is_multiple_of(2) {
        theme.surface
    } else {
        theme.surface_alt
    };
    let fg = if selected {
        theme.on_accent
    } else {
        theme.text
    };
    (bg, fg)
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
    let first_row = data_table_row_key(base_key, col_count, 0)?.0;
    let stride = cols.checked_add(1)?.max(16);
    let rel = action.key.0.checked_sub(first_row)?;
    if !rel.is_multiple_of(stride) {
        return None;
    }
    let idx = (rel / stride) as usize;
    (idx < row_count).then_some(idx)
}

/// A table whose stable row and cell keys all project one model selection.
#[cfg(feature = "output-routing")]
pub struct SelectableTable {
    base: u32,
    columns: usize,
    row: &'static Output,
    cell: &'static Output,
}

/// Declare the key range and selection field once. Adding a row uses the same source.
#[macro_export]
#[cfg(feature = "output-routing")]
macro_rules! selectable_table {
    ($base:expr, $cols:expr, $source:expr) => {
        $crate::data::SelectableTable::new::<{ $base }, { $cols }, { ($source).address() }>($source)
    };
}

#[cfg(feature = "output-routing")]
struct Programs<const BASE: u32, const COLS: usize, const SOURCE: u16>;

#[cfg(feature = "output-routing")]
impl<const BASE: u32, const COLS: usize, const SOURCE: u16> Programs<BASE, COLS, SOURCE> {
    const SOURCE: Source<Option<u16>> = Source::from_address(SOURCE);
    // Key allocation is checked when mounting. For valid table leaves the quotient
    // is the owning row for both its surface and each of its cell labels.
    fn row(key: Key) -> Option<u16> {
        let first = data_table_row_key(BASE, COLS, 0)?.0;
        let stride = u32::try_from(COLS).ok()?.checked_add(1)?.max(16);
        u16::try_from(key.0.checked_sub(first)? / stride).ok()
    }
    fn changed(key: Key, old: u64, new: u64) -> bool {
        #[cfg(all(feature = "routing-trace", not(target_os = "none")))]
        {
            extern crate std;
            std::eprintln!("CANDIDATE {}", key.0);
        }
        use liuli::core::output::ScalarKey;
        let row = Self::row(key).key();
        old == row || new == row
    }
    const fn program(kind: NodeKind) -> Output {
        match kind {
            NodeKind::Row => Output::new(kind, Self::SOURCE.mask(), |_, inputs, key, out| {
                out.widget(
                    key,
                    NodeKind::Row,
                    LeafUpdate::new().checked(inputs.get(Self::SOURCE)? == Self::row(key)),
                )
            })
            .as_widget(),
            _ => Output::new(kind, Self::SOURCE.mask(), |_, inputs, key, out| {
                out.widget(
                    key,
                    NodeKind::Label,
                    LeafUpdate::new().checked(inputs.get(Self::SOURCE)? == Self::row(key)),
                )
            })
            .as_widget(),
        }
    }
    const ROW: Output = Self::program(NodeKind::Row);
    const CELL: Output = Self::program(NodeKind::Label);
    const ROW_SELECTION: Output = Self::ROW.when_key_changes(Self::SOURCE, Self::changed);
    const CELL_SELECTION: Output = Self::CELL.when_key_changes(Self::SOURCE, Self::changed);
}

#[cfg(feature = "output-routing")]
impl SelectableTable {
    #[doc(hidden)]
    pub const fn new<const BASE: u32, const COLS: usize, const S: u16>(
        source: Source<Option<u16>>,
    ) -> Self {
        assert!(source.address() == S);
        Self {
            base: BASE,
            columns: COLS,
            row: &Programs::<BASE, COLS, S>::ROW_SELECTION,
            cell: &Programs::<BASE, COLS, S>::CELL_SELECTION,
        }
    }
    pub fn row_action(&self, rows: usize, event: UiAction) -> Option<u16> {
        u16::try_from(data_table_row_action(self.base, self.columns, rows, event)?).ok()
    }
    pub fn show<C: Copy + Into<TextRef>>(
        &'static self,
        ui: &mut Children<'_, '_>,
        values: OutputValues<'_>,
        cols: &[TableColumn],
        rows: &[&[C]],
        row_height: u16,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        if cols.len() != self.columns || rows.len() > usize::from(u16::MAX) + 1 {
            return Err(BuildError::InvalidRange);
        }
        table_body(
            ui,
            self.base,
            cols,
            rows,
            None,
            row_height,
            theme.borrow(),
            Some((self, values)),
        )
    }
}

/// Declare a structured fixed-column header + selectable striped rows table.
#[track_caller]
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn data_table<C: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    cols: &[TableColumn],
    rows: &[&[C]],
    selected_row: Option<usize>,
    row_height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    table_body(
        ui,
        base_key,
        cols,
        rows,
        selected_row,
        row_height,
        theme.borrow(),
        #[cfg(feature = "output-routing")]
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn table_body<C: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    cols: &[TableColumn],
    rows: &[&[C]],
    selected_row: Option<usize>,
    row_height: u16,
    theme: &Theme,
    #[cfg(feature = "output-routing")] binding: Option<(
        &'static SelectableTable,
        OutputValues<'_>,
    )>,
) -> Result<(), BuildError> {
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
    ui.container(Key(base_key), NodeKind::Column, table_props, |tbl| {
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
                    Row::parts()
                        .background(PartStyle::new().corners(CornerRadii::top(inner_r)))
                        .resolved(),
                );
            }
        }
        tbl.row(Key(base_key + 1), hdr_props, |hdr| {
            for (ci, col) in cols.iter().enumerate() {
                hdr.label(
                    Key(base_key + 10 + ci as u32),
                    Props::new()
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
            let (row_bg, row_fg) = data_table_colors(theme, ri, is_sel);
            let rbase = data_table_row_key(base_key, cols.len(), ri)
                .ok_or(BuildError::InvalidRange)?
                .0;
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
            #[cfg(feature = "output-routing")]
            let row_props = if binding.is_some() {
                row_props.with_parts(
                    Row::parts()
                        .background(
                            PartStyle::new()
                                .on(VisualState::CHECKED, PartStyle::new().solid(theme.accent)),
                        )
                        .resolved(),
                )
            } else {
                row_props
            };
            #[cfg(feature = "surfaces")]
            let row_props = if ri + 1 == rows.len() && inner_r > 0 {
                row_props.with_parts(
                    Row::parts()
                        .background(PartStyle::new().corners(CornerRadii::bottom(inner_r)))
                        .resolved(),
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
                    let key = Key(rbase + 1 + ci as u32);
                    let props = NodeProps::new()
                        .width(col.width)
                        .height(Length::Content)
                        .fg(row_fg)
                        .font(theme.font())
                        .text(cell)
                        .text_align(col.align)
                        .max_lines(1)
                        .ellipsis(EllipsisMode::End);
                    #[cfg(feature = "output-routing")]
                    if let Some((table, values)) = binding {
                        let props = props.with_parts(
                            Label::parts()
                                .content(PartStyle::new().on(
                                    VisualState::CHECKED,
                                    PartStyle::new().solid(theme.on_accent),
                                ))
                                .resolved(),
                        );
                        r.output(key, props, values, table.cell)?;
                        continue;
                    }
                    r.leaf(key, NodeKind::Label, props)?;
                }
                Ok(())
            })?;
            #[cfg(feature = "output-routing")]
            if let Some((table, values)) = binding {
                tbl.bind_output(Key(rbase), values, table.row)?;
            }
        }
        Ok(())
    })
}

/// A shareable gauge face. Its geometry lives in ROM, independent of the reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GaugeDial(WidgetGeometry);

impl GaugeDial {
    pub const DEFAULT: Self = Self::new(135, 270);

    pub const fn new(start_deg: i16, sweep_deg: i16) -> Self {
        let geometry = WidgetGeometry {
            dial: crate::DialAngles::new(start_deg, sweep_deg),
            ..WidgetGeometry::new(Outline::Circle)
        };
        #[cfg(feature = "widget-behaviors")]
        let geometry = geometry.with_behavior(&GAUGE_BEHAVIOR);
        Self(geometry)
    }
}

/// Dial gauge control with radial ticks, arc indicator, and needle.
#[derive(Clone, Copy, Debug)]
pub struct Gauge<'a> {
    pub dial: &'a GaugeDial,
    pub min: i16,
    pub max: i16,
    pub value: i16,
    pub ticks: u8,
    pub diameter: u16,
    pub label: TextRef,
    pub parts: Parts<liuli::core::part_style::Gauge>,
    pub transitions: Option<&'static liuli::core::view::Transitions>,
}

impl Default for Gauge<'_> {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Gauge<'static> {
    /// Typed part overrides for a [`Gauge`] (`background`, `track`, `indicator`).
    #[inline]
    pub const fn parts() -> Parts<liuli::core::part_style::Gauge> {
        liuli::core::part_style::Gauge::parts()
    }

    /// Mount this dial gauge (`NodeKind::Custom`) painted with [`paint_gauge`].
    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let mut props = gauge_props(self, theme)?;
        if let Some(transitions) = self.transitions {
            transitions.apply(NodeKind::Custom, &mut props, theme.transition_defaults());
        }
        ui.custom(key, props)
    }
}

impl<'a> Gauge<'a> {
    #[inline]
    pub const fn new(value: i16) -> Self {
        Self {
            dial: &GaugeDial::DEFAULT,
            min: 0,
            max: 100,
            value,
            ticks: 6,
            diameter: 88,
            label: TextRef::Static(""),
            parts: liuli::core::part_style::Gauge::parts(),
            transitions: None,
        }
    }

    #[inline]
    pub const fn range(mut self, range: core::ops::RangeInclusive<i16>) -> Self {
        self.min = *range.start();
        self.max = *range.end();
        self
    }

    #[inline]
    pub const fn dial(mut self, dial: &'a GaugeDial) -> Self {
        self.dial = dial;
        self
    }

    #[inline]
    pub const fn diameter(mut self, diameter: u16) -> Self {
        self.diameter = diameter;
        self
    }

    #[inline]
    pub const fn ticks(mut self, ticks: u8) -> Self {
        self.ticks = ticks;
        self
    }

    #[inline]
    pub fn label(mut self, label: impl Into<TextRef>) -> Self {
        self.label = label.into();
        self
    }

    #[inline]
    pub const fn with_parts(mut self, parts: Parts<liuli::core::part_style::Gauge>) -> Self {
        self.parts = parts;
        self
    }

    #[inline]
    pub const fn transitions(
        mut self,
        transitions: &'static liuli::core::view::Transitions,
    ) -> Self {
        self.transitions = Some(transitions);
        self
    }
}

#[cfg(feature = "widget-behaviors")]
fn paint_gauge_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let sz = canvas.size();
    let gauge = Gauge {
        dial: &GaugeDial(*props.geometry.unwrap_or(&GaugeDial::DEFAULT.0)),
        min: props.min,
        max: props.max,
        value: props.value,
        ticks: props.series.max(2),
        diameter: sz.width.min(sz.height).min(u16::MAX as u32) as u16,
        label: props.text(),
        parts: liuli::core::part_style::Gauge::parts(),
        transitions: None,
    };
    paint_gauge(gauge, props, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static GAUGE_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_gauge_behavior),
    on_pointer: None,
};

pub(crate) fn gauge_props(gauge: Gauge<'static>, theme: &Theme) -> Result<NodeProps, BuildError> {
    if gauge.min > gauge.max {
        return Err(BuildError::InvalidRange);
    }
    Ok(NodeProps {
        series: gauge.ticks,
        parts: theme
            .parts
            .resolve(crate::WidgetClass::GAUGE)
            .merge(gauge.parts.resolved()),
        geometry: Some(&gauge.dial.0),
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(Length::Px(u32::from(gauge.diameter)))
            .height(Length::Px(u32::from(gauge.diameter)))
            .bg(theme.surface_alt)
            .fg(theme.text)
            .accent(theme.accent)
            .font(theme.font())
            .text(gauge.label)
            .range(gauge.min, gauge.max, 1)
            .value(gauge.value.clamp(gauge.min, gauge.max))
            .state_motion(theme.motion.state(MotionState::Value, None))
    })
}

/// Render a dial gauge with ticks, arc indicator, and needle.
pub fn paint_gauge(
    spec: Gauge<'_>,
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
    let stroke_w = canvas
        .parts()
        .track_thickness()
        .unwrap_or((min_dim / 12).clamp(2, 8) as u8);
    let radius = ((min_dim / 2).saturating_sub(u32::from(stroke_w) + 2)).max(4) as u16;
    let center = Point::new(cx, cy);
    let track = canvas
        .parts()
        .track_color()
        .or_else(|| props.bg())
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));
    let indicator = canvas.parts().indicator_color().unwrap_or(props.accent);
    let mono_track = canvas.is_monochrome()
        || (canvas.parts().track_color().is_none() && contrast_ratio_x10(track, indicator) < 12);

    let angles = spec.dial.0.dial;
    canvas.part_disc(
        WidgetPart::Background,
        center,
        (min_dim.saturating_sub(1) / 2) as u16,
        canvas.parts().body_color(),
        None,
        0,
    )?;
    canvas.dial_band(
        WidgetPart::Track,
        center,
        radius,
        angles,
        angles.sweep_deg(),
        stroke_w,
        track,
        mono_track,
    )?;
    let sweep = if props.has_state_motion() {
        angles.travel(canvas.state.anim_progress.clamp(0, 1000) as u16, 1000)
    } else {
        let span = spec.max.abs_diff(spec.min);
        let rel = spec.value.clamp(spec.min, spec.max).abs_diff(spec.min);
        angles.travel(rel, span)
    };
    canvas.dial_band(
        WidgetPart::Indicator,
        center,
        radius,
        angles,
        sweep,
        stroke_w,
        indicator,
        false,
    )?;

    let tick_count = spec.ticks.max(2);
    let r_out = i32::from(radius);
    let r_in = (r_out - 5).max(1);
    let intervals = if angles.sweep_deg().unsigned_abs() == 360 {
        tick_count
    } else {
        tick_count - 1
    };
    for t in 0..tick_count {
        let deg = i32::from(angles.start_deg())
            + i32::from(angles.sweep_deg()) * i32::from(t) / i32::from(intervals);
        let (s, c) = sin_cos_q12(deg);
        let p0 = Point::new(cx + ((r_in * c) >> 12), cy + ((r_in * s) >> 12));
        let p1 = Point::new(cx + ((r_out * c) >> 12), cy + ((r_out * s) >> 12));
        canvas.line(p0, p1, props.fg, 1, false)?;
    }

    let needle_deg = i32::from(angles.start_deg()) + i32::from(sweep);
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
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn spinner(
    ui: &mut Children<'_, '_>,
    key: Key,
    diameter: u16,
    now: InstantMs,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let (start, sweep) = spinner_arc(now, theme.motion.reduced);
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

/// Start and sweep in degrees for an animated or reduced-motion spinner.
pub fn spinner_arc(now: InstantMs, reduced_motion: bool) -> (i16, i16) {
    if reduced_motion {
        (270, 240)
    } else {
        (spinner_start_deg(now) as i16, spinner_sweep_deg(now))
    }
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
    RichText, RichTextInteraction, RichTextLinkPress, RichTextOptions, TextSpan,
    hit_test_rich_text, measure_rich_text, paint_rich_text, paint_rich_text_with,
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
