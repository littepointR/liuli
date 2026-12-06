#[cfg(feature = "widget-behaviors")]
use liuli::core::layout::{TextMeasurer, intrinsic_text_height};
use liuli::prelude::*;

use crate::Theme;
use crate::canvas_ext::contrast_text_on;
use crate::numeric::{push_bytes, push_u32_dec};
use crate::wheel::{
    ColWheel, WheelParts, handle_multi_wheel_pointer, is_roller_picker, wheel_fade_color,
    wheel_pos_parts,
};

/// Locale column ordering for [`DatePickerState`] and [`paint_date_picker`].
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub enum DateOrder {
    #[default]
    Ymd,
    Mdy,
    Dmy,
}

#[inline]
const fn date_wheel_parts(order: DateOrder) -> WheelParts {
    match order {
        DateOrder::Ymd => WheelParts::weighted3([40, 30, 30], [20, 16, 16], 16),
        DateOrder::Mdy | DateOrder::Dmy => WheelParts::weighted3([30, 30, 40], [16, 16, 20], 16),
    }
}

const DURATION_WHEEL_PARTS: WheelParts = WheelParts::equal(3, 14, 16);

#[inline]
const fn time_wheel_parts(fc: u8) -> WheelParts {
    WheelParts::equal(fc, 14, 16)
}

#[cfg(feature = "widget-behaviors")]
fn measure_wheel_picker(
    _props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let h = intrinsic_text_height(measurer, font, 3, 12);
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
static WHEEL_PICKER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_wheel_picker),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static WHEEL_PICKER_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&WHEEL_PICKER_BEHAVIOR);

#[cfg(feature = "widget-behaviors")]
fn measure_calendar(
    _props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let h = intrinsic_text_height(measurer, font, 7, 12);
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
static CALENDAR_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_calendar),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static CALENDAR_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&CALENDAR_BEHAVIOR);

/// Pure `const` Gregorian calendar date (`1900..=2199`, validated month & leap-year day).
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub struct CalendarDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Default for CalendarDate {
    fn default() -> Self {
        Self::new(2026, 1, 1)
    }
}

impl CalendarDate {
    #[inline]
    pub const fn is_leap_year(year: u16) -> bool {
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
    }

    #[inline]
    pub const fn days_in_month(year: u16, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if Self::is_leap_year(year) {
                    29
                } else {
                    28
                }
            }
            _ => 31,
        }
    }

    #[inline]
    pub const fn new(year: u16, month: u8, day: u8) -> Self {
        let y = if year < 1900 {
            1900
        } else if year > 2199 {
            2199
        } else {
            year
        };
        let m = if month < 1 {
            1
        } else if month > 12 {
            12
        } else {
            month
        };
        let dim = Self::days_in_month(y, m);
        let d = if day < 1 {
            1
        } else if day > dim {
            dim
        } else {
            day
        };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }

    #[inline]
    pub const fn clamped(self, min: Self, max: Self) -> Self {
        let s_days = self.to_days();
        let min_days = min.to_days();
        let max_days = max.to_days();
        if s_days < min_days {
            min
        } else if s_days > max_days {
            max
        } else {
            self
        }
    }

    /// Days since Unix epoch (`1970-01-01 = 0`, `O(1)` Howard Hinnant civil-days transform).
    pub const fn to_days(self) -> i32 {
        let y = (self.year as i32) - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i32;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (self.day as i32) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Inverse of [`CalendarDate::to_days`].
    pub const fn from_days(days: i32) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        Self::new(year as u16, m as u8, d as u8)
    }

    /// ISO weekday index (`0 = Mon .. 6 = Sun`).
    #[inline]
    pub const fn weekday_mon0(self) -> u8 {
        // 1970-01-01 was Thursday (index 3 in Mon=0..Sun=6).
        let rem = (self.to_days() + 3).rem_euclid(7);
        rem as u8
    }

    /// Sunday-first weekday index (`0 = Sun .. 6 = Sat`).
    #[inline]
    pub const fn weekday_sun0(self) -> u8 {
        (self.weekday_mon0() + 1) % 7
    }

    #[inline]
    pub const fn add_days(self, delta: i32) -> Self {
        Self::from_days(self.to_days().saturating_add(delta))
    }

    pub const fn add_months(self, delta: i32) -> Self {
        let index = (self.year as i32 * 12 + self.month as i32 - 1).saturating_add(delta);
        let total = if index < 1900 * 12 {
            1900 * 12
        } else if index > 2199 * 12 + 11 {
            2199 * 12 + 11
        } else {
            index
        };
        let y = total.div_euclid(12);
        let m = (total.rem_euclid(12) + 1) as u8;
        Self::new(y as u16, m, self.day)
    }

    pub fn format_iso<'a>(self, out: &'a mut [u8; 10]) -> &'a str {
        let mut pos = 0usize;
        push_u32_dec(out, &mut pos, u32::from(self.year), 4);
        push_bytes(out, &mut pos, b"-");
        push_u32_dec(out, &mut pos, u32::from(self.month), 2);
        push_bytes(out, &mut pos, b"-");
        push_u32_dec(out, &mut pos, u32::from(self.day), 2);
        core::str::from_utf8(&out[..pos]).unwrap_or("2026-01-01")
    }
}

/// Time of day (`00:00:00 ..= 23:59:59`).
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Default)]
pub struct TimeOfDay {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl TimeOfDay {
    #[inline]
    pub const fn new(hour: u8, minute: u8, second: u8) -> Self {
        Self {
            hour: hour % 24,
            minute: minute % 60,
            second: second % 60,
        }
    }

    #[inline]
    pub const fn total_seconds(self) -> u32 {
        (self.hour as u32) * 3600 + (self.minute as u32) * 60 + (self.second as u32)
    }

    #[inline]
    pub const fn from_seconds(secs: u32) -> Self {
        let s = secs % 86_400;
        Self {
            hour: (s / 3600) as u8,
            minute: ((s % 3600) / 60) as u8,
            second: (s % 60) as u8,
        }
    }

    #[inline]
    pub const fn add_seconds(self, delta: i32) -> Self {
        let s = (self.total_seconds() as i64 + delta as i64).rem_euclid(86_400);
        Self::from_seconds(s as u32)
    }
}

/// Interactive multi-column/inline date picker state.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct DatePickerState {
    pub date: CalendarDate,
    pub min: CalendarDate,
    pub max: CalendarDate,
    /// Visual column index (`0..=2`), mapped to Year/Month/Day via [`DateOrder`].
    pub active_field: u8,
    order: DateOrder,
    pointer_active: bool,
    wheels: [ColWheel; 3],
    rev: u32,
}

impl Default for DatePickerState {
    fn default() -> Self {
        Self::new(CalendarDate::new(2026, 11, 30))
    }
}

impl DatePickerState {
    #[inline]
    pub const fn new(date: CalendarDate) -> Self {
        Self {
            date,
            min: CalendarDate::new(2000, 1, 1),
            max: CalendarDate::new(2099, 12, 31),
            active_field: 0,
            order: DateOrder::Ymd,
            pointer_active: false,
            wheels: [ColWheel::ZERO; 3],
            rev: 1,
        }
    }

    #[inline]
    pub const fn with_order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    #[inline]
    pub const fn order(&self) -> DateOrder {
        self.order
    }

    #[inline]
    const fn field_at(order: DateOrder, col: u8) -> u8 {
        match (order, col) {
            (DateOrder::Ymd, 0) | (DateOrder::Mdy, 2) | (DateOrder::Dmy, 2) => 0,
            (DateOrder::Ymd, 1) | (DateOrder::Mdy, 0) | (DateOrder::Dmy, 1) => 1,
            _ => 2,
        }
    }

    #[inline]
    pub const fn with_range(mut self, min: CalendarDate, max: CalendarDate) -> Self {
        self.min = min;
        self.max = max;
        self.date = self.date.clamped(min, max);
        self
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn select_field(&mut self, field: u8) -> bool {
        let f = field.min(2);
        if f != self.active_field {
            self.active_field = f;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn advance_field(&mut self) -> bool {
        let next = (self.active_field + 1) % 3;
        self.active_field = next;
        self.rev = self.rev.wrapping_add(1).max(1);
        next != 0
    }

    pub fn step_field(&mut self, delta: i32) -> bool {
        let clamped = Self::compute_step(
            self.date,
            self.min,
            self.max,
            Self::field_at(self.order, self.active_field),
            delta,
        );
        if clamped != self.date {
            self.date = clamped;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    fn compute_step(
        date: CalendarDate,
        min: CalendarDate,
        max: CalendarDate,
        field: u8,
        delta: i32,
    ) -> CalendarDate {
        let raw = match field {
            0 => {
                let ny = (i32::from(date.year) + delta)
                    .clamp(i32::from(min.year), i32::from(max.year))
                    as u16;
                CalendarDate::new(ny, date.month, date.day)
            }
            1 => {
                let nm = (i32::from(date.month) - 1 + delta).rem_euclid(12) + 1;
                CalendarDate::new(date.year, nm as u8, date.day)
            }
            _ => {
                let dim = CalendarDate::days_in_month(date.year, date.month) as i32;
                let nd = (i32::from(date.day) - 1 + delta).rem_euclid(dim) + 1;
                CalendarDate::new(date.year, date.month, nd as u8)
            }
        };
        raw.clamped(min, max)
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => self.step_field(i32::from(d)),
            ActionKind::SwipeRight => self.select_field((self.active_field + 1).min(2)),
            ActionKind::SwipeLeft => self.select_field(self.active_field.saturating_sub(1)),
            ActionKind::Activate => {
                self.advance_field();
                true
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        let (min, max, order) = (self.min, self.max, self.order);
        let mut date = self.date;
        let changed = handle_multi_wheel_pointer(
            date_wheel_parts(order),
            120,
            size,
            event,
            &mut self.active_field,
            &mut self.pointer_active,
            &mut self.wheels,
            &mut self.rev,
            |col, delta| {
                let next = Self::compute_step(date, min, max, Self::field_at(order, col), delta);
                if next != date {
                    date = next;
                    true
                } else {
                    false
                }
            },
        );
        if date != self.date {
            self.date = date;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }

    /// The three retained wheel animation channels, in declaration order.
    pub fn wheel_targets(&self) -> [(i32, u16, bool); 3] {
        core::array::from_fn(|col| self.col_target_and_ring(col))
    }

    fn col_target_and_ring(&self, col: usize) -> (i32, u16, bool) {
        let w = self.wheels[col];
        match Self::field_at(self.order, col as u8) {
            0 => (
                i32::from(self.date.year) * 1000 + i32::from(w.sub_milli),
                0,
                w.dragging,
            ),
            1 => (
                i32::from(self.date.month - 1) * 1000 + i32::from(w.sub_milli),
                12,
                w.dragging,
            ),
            _ => {
                let dim = u16::from(CalendarDate::days_in_month(self.date.year, self.date.month));
                (
                    i32::from(self.date.day - 1) * 1000 + i32::from(w.sub_milli),
                    dim,
                    w.dragging,
                )
            }
        }
    }
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn date_picker(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: DatePickerState,
    width: Length,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = height.max(
        theme
            .control_height()
            .min(crate::font_min_line_height(theme.font()).saturating_add(4)),
    );
    let cap = if height == 0 || h >= 54 {
        PointerCaptureMode::LockY
    } else {
        PointerCaptureMode::LockX
    };
    let h_len = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(h))
    };
    let props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(h_len)
            .bg(theme.surface)
            .fg(theme.text)
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .radius(theme.shape.radius_md)
            .font(theme.font())
            .input(
                InputSpec::WHEEL_Y
                    .with_pointer_capture(cap)
                    .with_segments(3),
            )
            .active_segment(Some(state.active_field.min(2)))
            .state_motion(theme.motion.state(MotionState::Value, None))
    };
    #[cfg(feature = "widget-behaviors")]
    let props = props.geometry(&WHEEL_PICKER_GEOMETRY);
    ui.custom(key, props)?;
    ui.set_custom_rev(key, state.revision())?;
    #[cfg(feature = "widget-behaviors")]
    for ch in 0..3u8 {
        let (target, ring, imm) = state.col_target_and_ring(usize::from(ch));
        ui.set_custom_target(key, ch, target, ring, imm)?;
    }
    Ok(())
}

fn format_2d(buf: &mut [u8; 4], v: u32, min_digits: usize) -> &str {
    let mut pos = 0usize;
    push_u32_dec(buf, &mut pos, v, min_digits);
    core::str::from_utf8(&buf[..pos]).unwrap_or("00")
}

/// Paint [`DatePickerState`], automatically adapting between a 3-column roller and a compact inline
/// `[YYYY]-[MM]-[DD]` segmented editor when space is tight (`height < 54 || width < 120`).
pub fn paint_date_picker(
    state: DatePickerState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if (paint_state.focused && !props.focus_ring().enabled) || paint_state.editing {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    if sz.width < 60 || sz.height < 14 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.body_surface(Some(bg), Some(border), 1)?;
            if sz.width >= 20 && sz.height >= 12 {
                let mut buf = [0u8; 10];
                let mut pos = 0usize;
                match state.order {
                    DateOrder::Ymd => {
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.year), 4);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.month), 2);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.day), 2);
                    }
                    DateOrder::Mdy => {
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.month), 2);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.day), 2);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.year), 4);
                    }
                    DateOrder::Dmy => {
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.day), 2);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.month), 2);
                        push_bytes(&mut buf, &mut pos, b"-");
                        push_u32_dec(&mut buf, &mut pos, u32::from(state.date.year), 4);
                    }
                }
                let s = core::str::from_utf8(&buf[..pos]).unwrap_or("");
                let lh = canvas.line_height(props.font()).min(sz.height);
                let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
                canvas.text_ellipsis(
                    Rect::new(2, ty, sz.width.saturating_sub(4), lh),
                    s,
                    props.fg,
                    props.font(),
                    TextAlign::Center,
                    EllipsisMode::End,
                )?;
            }
        }
        return Ok(());
    }
    canvas.body_surface(
        Some(bg),
        Some(border),
        if paint_state.editing { 2 } else { 1 },
    )?;

    let parts = date_wheel_parts(state.order);
    let part_map = PartMap::<6>::resolve(&parts, sz, false);

    if is_roller_picker(sz, 120) {
        let is_mono = canvas.is_monochrome();
        let band_center = part_map.rect(WheelParts::BAND_CENTER).unwrap_or_else(|| {
            Rect::new(0, ((sz.height.saturating_sub(16)) / 2) as i32, sz.width, 16)
        });
        let row_h = band_center.h.max(1);
        let row_hi = row_h as i32;
        let mid_y = band_center.y;
        let bar_rect = Rect::new(2, mid_y, sz.width.saturating_sub(4), row_h);
        if !is_mono {
            canvas.rounded_rect(bar_rect, props.accent, 4, None, 0)?;
        }
        let center_fg = contrast_text_on(props.accent, props.fg, bg);
        let dim = if is_mono {
            props.fg
        } else {
            mix_rgb565(bg, props.fg, 160)
        };
        let lh = canvas.line_height(props.font()).min(row_h);
        let voff = ((row_h.saturating_sub(lh)) / 2) as i32;
        let inner_clip = Rect::new(
            1,
            1,
            sz.width.saturating_sub(2),
            sz.height.saturating_sub(2),
        );
        let clipped = !inner_clip.is_empty() && canvas.push_clip(inner_clip);
        let mut res = Ok(());

        for col in 0..3u8 {
            let semantic = DatePickerState::field_at(state.order, col);
            let col_r = part_map.rect(WheelParts::col(col)).unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            if cx > 0 {
                let _ = canvas.fill(Rect::new(cx, 4, 1, sz.height.saturating_sub(8)), border);
            }
            let active = (paint_state.focused || paint_state.editing) && state.active_field == col;
            if active && !is_mono {
                let _ = canvas.fill(
                    Rect::new(cx + 3, mid_y + 1, cw.saturating_sub(6), 2),
                    contrast_text_on(props.accent, props.focus_color, bg),
                );
            }
            let (fallback, _, _) = state.col_target_and_ring(usize::from(col));
            let pos_milli = if props.has_state_motion() {
                canvas.custom_anim(col).unwrap_or(fallback)
            } else {
                fallback
            };
            let (nearest, shift_px, range) = wheel_pos_parts(pos_milli, row_hi);

            for row_off in range {
                let offset_px = row_off * row_hi - shift_px;
                let ry = mid_y + offset_px + voff;
                if ry + (lh as i32) <= 0 || ry >= sz.height as i32 {
                    continue;
                }
                let col_txt =
                    wheel_fade_color(is_mono, props.fg, center_fg, dim, offset_px, row_hi);
                let target_step = nearest + row_off;
                let mut tmp = [0u8; 4];
                let txt_opt = match semantic {
                    0 => {
                        if (i32::from(state.min.year)..=i32::from(state.max.year))
                            .contains(&target_step)
                        {
                            Some(format_2d(&mut tmp, target_step as u32, 4))
                        } else {
                            None
                        }
                    }
                    1 => {
                        let m = target_step.rem_euclid(12) + 1;
                        Some(format_2d(&mut tmp, m as u32, 2))
                    }
                    _ => {
                        let dim_days =
                            CalendarDate::days_in_month(state.date.year, state.date.month) as i32;
                        let d = target_step.rem_euclid(dim_days) + 1;
                        Some(format_2d(&mut tmp, d as u32, 2))
                    }
                };
                if let Some(txt) = txt_opt
                    && let Err(e) = canvas.text(
                        Rect::new(cx, ry, cw, lh),
                        txt,
                        col_txt,
                        props.font(),
                        TextAlign::Center,
                    )
                {
                    res = Err(e);
                    break;
                }
            }
            if res.is_err() {
                break;
            }
        }
        if clipped {
            canvas.pop_clip();
        }
        res?;
        if is_mono {
            canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
        }
    } else {
        // Micro/inline `[YYYY]-[MM]-[DD]` fallback for <= 64px screens or single-row forms.
        let lh = canvas
            .line_height(props.font())
            .min(sz.height.saturating_sub(2));
        let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
        let mono = canvas.is_monochrome();
        let edge_pad = i32::from((props.radius / 3).max(2));
        let pill_r = props.radius.saturating_sub(2).clamp(2, 6);
        for col in 0..3u8 {
            let semantic = DatePickerState::field_at(state.order, col);
            let col_r = part_map.rect(WheelParts::col(col)).unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            let active = (paint_state.focused || paint_state.editing) && state.active_field == col;
            let fg = if active {
                let pl = if col == 0 { edge_pad } else { 2 };
                let pr = if col == 2 { edge_pad } else { 2 };
                let fill_r = Rect::new(
                    cx + pl,
                    2,
                    cw.saturating_sub((pl + pr) as u32),
                    sz.height.saturating_sub(4),
                );
                canvas.rounded_rect(fill_r, props.accent, pill_r, None, 0)?;
                if !mono && paint_state.editing {
                    canvas.stroke_rounded_rect(fill_r, props.focus_color, 1, pill_r)?;
                }
                contrast_text_on(props.accent, props.fg, bg)
            } else {
                props.fg
            };
            let mut tmp = [0u8; 4];
            let txt = match semantic {
                0 => format_2d(&mut tmp, u32::from(state.date.year), 4),
                1 => format_2d(&mut tmp, u32::from(state.date.month), 2),
                _ => format_2d(&mut tmp, u32::from(state.date.day), 2),
            };
            canvas.text(
                Rect::new(cx + 2, ty, cw.saturating_sub(4), lh),
                txt,
                fg,
                props.font(),
                TextAlign::Center,
            )?;
            if col < 2 {
                canvas.fill(
                    Rect::new(cx + cw as i32 - 1, (sz.height / 2) as i32, 3, 1),
                    props.fg,
                )?;
            }
        }
    }
    Ok(())
}

/// Resolved sub-part geometry for the `Calendar` widget in local coordinates.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct CalendarParts;

impl CalendarParts {
    pub const PREV: PartId = PartId(0);
    pub const NEXT: PartId = PartId(1);
    pub const HEADER: PartId = PartId(2);
    pub const WEEKDAY_BAND: PartId = PartId(3);
    pub const DAY_BASE: u16 = 4;

    #[inline]
    pub const fn day_cell(slot: u8) -> PartId {
        PartId(Self::DAY_BASE + slot as u16)
    }

    #[inline]
    pub const fn day_slot(id: PartId) -> Option<u8> {
        if id.0 >= Self::DAY_BASE && id.0 < Self::DAY_BASE + 42 {
            Some((id.0 - Self::DAY_BASE) as u8)
        } else {
            None
        }
    }
}

impl WidgetParts for CalendarParts {
    fn resolve_parts(&self, size: Size, rtl: bool, out: &mut PartSlots<'_>) {
        if size.width < 56 || size.height < 50 {
            return;
        }
        let micro_cal = size.height < 84;
        let header_h = if micro_cal {
            12
        } else {
            (size.height / 7).clamp(16, 28)
        };
        let weekday_h = if micro_cal {
            0
        } else {
            (size.height / 10).clamp(10, 16)
        };
        let icon_sz = (header_h.saturating_sub(4)).clamp(7, 12);
        // Reserve enough space between the arrows for the compact YYYY-MM (27 pixels).
        let arrow_region = (icon_sz + 6).min((size.width - 27) / 2);
        let left_arrow = Rect::new(0, 0, arrow_region, header_h);
        let right_arrow = Rect::new(
            (size.width - arrow_region) as i32,
            0,
            arrow_region,
            header_h,
        );
        if rtl {
            let _ = out.push(Self::NEXT, left_arrow);
            let _ = out.push(Self::PREV, right_arrow);
        } else {
            let _ = out.push(Self::PREV, left_arrow);
            let _ = out.push(Self::NEXT, right_arrow);
        }
        let _ = out.push(
            Self::HEADER,
            Rect::new(
                arrow_region as i32,
                0,
                size.width - arrow_region * 2,
                header_h,
            ),
        );
        let cell_w = (size.width / 7).max(6);
        let left_pad = ((size.width.saturating_sub(cell_w * 7)) / 2) as i32;
        let _ = out.push(
            Self::WEEKDAY_BAND,
            Rect::new(left_pad, header_h as i32, cell_w * 7, weekday_h),
        );
        let grid_y0 = (header_h + weekday_h) as i32;
        let cell_h = ((size.height.saturating_sub(header_h + weekday_h)) / 6).max(6);
        for slot in 0..42u8 {
            let r = u32::from(slot) / 7;
            let raw_c = u32::from(slot) % 7;
            let c = if rtl { 6 - raw_c } else { raw_c };
            let cx = left_pad + (c as i32) * (cell_w as i32);
            let cy = grid_y0 + (r as i32) * (cell_h as i32);
            let _ = out.push(Self::day_cell(slot), Rect::new(cx, cy, cell_w, cell_h));
        }
    }
}

/// Header title order for [`CalendarLabels`] and [`paint_calendar`].
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub enum CalendarTitleOrder {
    /// Numeric ISO `"YYYY-MM"` (or `"YYYY <Month>"` when `month_names` is supplied).
    #[default]
    IsoYearMonth,
    MonthYear,
    YearMonth,
}

/// Customizable month names and header title order for [`CalendarState`].
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub struct CalendarLabels<'a> {
    pub month_names: Option<&'a [&'a str; 12]>,
    pub title_order: CalendarTitleOrder,
}

impl CalendarLabels<'static> {
    pub const DEFAULT: Self = Self {
        month_names: None,
        title_order: CalendarTitleOrder::IsoYearMonth,
    };
}

impl<'a> CalendarLabels<'a> {
    #[inline]
    pub const fn with_month_names(mut self, month_names: &'a [&'a str; 12]) -> Self {
        self.month_names = Some(month_names);
        self
    }

    #[inline]
    pub const fn with_title_order(mut self, title_order: CalendarTitleOrder) -> Self {
        self.title_order = title_order;
        self
    }
}

/// Interactive month-grid calendar widget state.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct CalendarState {
    pub view_year: u16,
    pub view_month: u8,
    pub selected: CalendarDate,
    pub today: Option<CalendarDate>,
    pub min: Option<CalendarDate>,
    pub max: Option<CalendarDate>,
    pub monday_first: bool,
    pub weekday_labels: Option<[&'static str; 7]>,
    pub labels: CalendarLabels<'static>,
    rtl: bool,
    pointer_active: bool,
    rev: u32,
}

impl Default for CalendarState {
    fn default() -> Self {
        Self::new(CalendarDate::new(2026, 11, 30))
    }
}

impl CalendarState {
    #[inline]
    pub const fn new(selected: CalendarDate) -> Self {
        Self {
            view_year: selected.year,
            view_month: selected.month,
            selected,
            today: Some(selected),
            min: None,
            max: None,
            monday_first: true,
            weekday_labels: None,
            labels: CalendarLabels::DEFAULT,
            rtl: false,
            pointer_active: false,
            rev: 1,
        }
    }

    #[inline]
    pub const fn with_labels(mut self, labels: CalendarLabels<'static>) -> Self {
        self.labels = labels;
        self
    }

    #[inline]
    pub const fn with_month_names(mut self, names: &'static [&'static str; 12]) -> Self {
        self.labels.month_names = Some(names);
        self
    }

    #[inline]
    pub const fn with_title_order(mut self, order: CalendarTitleOrder) -> Self {
        self.labels.title_order = order;
        self
    }

    #[inline]
    pub const fn labels(&self) -> CalendarLabels<'static> {
        self.labels
    }

    #[inline]
    pub const fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    #[inline]
    pub const fn with_weekday_labels(mut self, labels: [&'static str; 7]) -> Self {
        self.weekday_labels = Some(labels);
        self
    }

    #[inline]
    pub const fn with_today(mut self, today: Option<CalendarDate>) -> Self {
        self.today = today;
        self
    }

    #[inline]
    pub const fn with_bounds(
        mut self,
        min: Option<CalendarDate>,
        max: Option<CalendarDate>,
    ) -> Self {
        self.min = min;
        self.max = max;
        let sel = match min {
            Some(lo) if self.selected.to_days() < lo.to_days() => lo,
            _ => self.selected,
        };
        let sel = match max {
            Some(hi) if sel.to_days() > hi.to_days() => hi,
            _ => sel,
        };
        self.selected = sel;
        self.view_year = sel.year;
        self.view_month = sel.month;
        self
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    pub fn is_enabled(&self, d: CalendarDate) -> bool {
        if let Some(min) = self.min
            && d < min
        {
            return false;
        }
        if let Some(max) = self.max
            && d > max
        {
            return false;
        }
        true
    }

    pub fn shift_month(&mut self, delta: i32) {
        let next = CalendarDate::new(self.view_year, self.view_month, 1).add_months(delta);
        self.view_year = next.year;
        self.view_month = next.month;
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    pub fn select_date(&mut self, date: CalendarDate) -> bool {
        if !self.is_enabled(date) {
            return false;
        }
        self.selected = date;
        self.view_year = date.year;
        self.view_month = date.month;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        let delta = match action.kind {
            ActionKind::Adjust(d) => i32::from(d),
            ActionKind::Nav(NavDir::Up) => -7,
            ActionKind::Nav(NavDir::Down) => 7,
            ActionKind::Nav(NavDir::Left) => {
                if self.rtl {
                    1
                } else {
                    -1
                }
            }
            ActionKind::Nav(NavDir::Right) => {
                if self.rtl {
                    -1
                } else {
                    1
                }
            }
            ActionKind::SwipeLeft => {
                self.shift_month(if self.rtl { -1 } else { 1 });
                return true;
            }
            ActionKind::SwipeRight => {
                self.shift_month(if self.rtl { 1 } else { -1 });
                return true;
            }
            _ => return false,
        };
        // After browsing by month or year, a keyboard/rotary step acts on the visible month.
        let anchor = CalendarDate::new(self.view_year, self.view_month, self.selected.day);
        self.select_date(anchor.add_days(delta))
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        let rtl = self.rtl || event.rtl;
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                return false;
            }
            PointerPhase::Move => return false,
            PointerPhase::Up => {
                let was_down = self.pointer_active;
                self.pointer_active = false;
                let swipe_px = (i32::from(event.drag_threshold_px) * 3).max(18);
                if event.delta.x.abs() >= swipe_px && event.delta.x.abs() > event.delta.y.abs() {
                    let forward = (event.delta.x < 0) ^ rtl;
                    self.shift_month(if forward { 1 } else { -1 });
                    return true;
                }
                if was_down {
                    return false;
                }
            }
            PointerPhase::Down => {
                self.pointer_active = true;
                if event.drag_exceeded_x() {
                    return false;
                }
            }
        }
        let Some(hit) = PartMap::<46>::resolve(&CalendarParts, size, rtl).hit(event.local) else {
            return false;
        };
        if hit == CalendarParts::PREV {
            self.shift_month(-1);
            return true;
        }
        if hit == CalendarParts::NEXT {
            self.shift_month(1);
            return true;
        }
        if let Some(slot) = CalendarParts::day_slot(hit) {
            let first = CalendarDate::new(self.view_year, self.view_month, 1);
            let lead = if self.monday_first {
                first.weekday_mon0() as i32
            } else {
                first.weekday_sun0() as i32
            };
            let day_num = i32::from(slot) - lead + 1;
            let dim = CalendarDate::days_in_month(self.view_year, self.view_month) as i32;
            if (1..=dim).contains(&day_num) {
                let candidate = CalendarDate::new(self.view_year, self.view_month, day_num as u8);
                return self.select_date(candidate);
            }
        }
        false
    }
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn calendar(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: CalendarState,
    width: Length,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h_len = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(height.max(52)))
    };
    let mut node_props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(h_len)
            .bg(theme.surface)
            .fg(theme.text)
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .radius(theme.shape.radius_md)
            .font(theme.typography.caption)
            .input(InputSpec::SCRUB_X.with_editable(true).with_nav_2d(true))
            .mirror_rtl_actions(!state.rtl)
    };
    #[cfg(feature = "widget-behaviors")]
    {
        node_props = node_props.geometry(&CALENDAR_GEOMETRY);
    }
    if state.rtl {
        node_props = node_props.dir(LayoutDir::Rtl);
    }
    ui.custom(key, node_props)?;
    ui.set_custom_rev(key, state.revision())
}

// Each row is a three-pixel mask, most significant bit on the left.
// The compact numerals keep a full month usable when the caption font cannot fit.
const COMPACT_CALENDAR_DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b010, 0b010, 0b010], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
];

fn format_calendar_title<'a>(
    year: u16,
    month: u8,
    labels: CalendarLabels<'_>,
    buf: &'a mut [u8; 40],
) -> &'a str {
    let mut pos = 0usize;
    let m_idx = usize::from(month.clamp(1, 12) - 1);
    match (labels.title_order, labels.month_names) {
        (CalendarTitleOrder::IsoYearMonth, None) | (CalendarTitleOrder::YearMonth, None) => {
            push_u32_dec(buf, &mut pos, u32::from(year), 4);
            push_bytes(buf, &mut pos, b"-");
            push_u32_dec(buf, &mut pos, u32::from(month), 2);
        }
        (CalendarTitleOrder::MonthYear, None) => {
            push_u32_dec(buf, &mut pos, u32::from(month), 2);
            push_bytes(buf, &mut pos, b"-");
            push_u32_dec(buf, &mut pos, u32::from(year), 4);
        }
        (CalendarTitleOrder::IsoYearMonth | CalendarTitleOrder::YearMonth, Some(names)) => {
            push_u32_dec(buf, &mut pos, u32::from(year), 4);
            push_bytes(buf, &mut pos, b" ");
            push_bytes(buf, &mut pos, names[m_idx].as_bytes());
        }
        (CalendarTitleOrder::MonthYear, Some(names)) => {
            push_bytes(buf, &mut pos, names[m_idx].as_bytes());
            push_bytes(buf, &mut pos, b" ");
            push_u32_dec(buf, &mut pos, u32::from(year), 4);
        }
    }
    core::str::from_utf8(&buf[..pos]).unwrap_or("")
}

/// The text is a formatted day or calendar header title.
fn paint_calendar_number(
    canvas: &mut WidgetCanvas<'_>,
    rect: Rect,
    text: &str,
    fg: Rgb565,
    font: FontId,
    line_height: u32,
) -> Result<(), BuildError> {
    if line_height <= rect.h && canvas.measure_text(font, text, u16::MAX.into()).width <= rect.w {
        return canvas.text(
            Rect::new(
                rect.x,
                rect.y + ((rect.h - line_height) / 2) as i32,
                rect.w,
                line_height,
            ),
            text,
            fg,
            font,
            TextAlign::Center,
        );
    }
    if text.is_empty()
        || text.len() > 7
        || !text.bytes().all(|ch| ch.is_ascii_digit() || ch == b'-')
    {
        let h = line_height.min(rect.h);
        let y = rect.y + (rect.h.saturating_sub(h) / 2) as i32;
        return canvas.text_ellipsis(
            Rect::new(rect.x, y, rect.w, h),
            text,
            fg,
            font,
            TextAlign::Center,
            EllipsisMode::End,
        );
    }
    let cols = text.len() * 4 - 1;
    let mut bits = [0u8; 21];
    for (i, ch) in text.bytes().enumerate() {
        let glyph = if ch == b'-' {
            &[0, 0, 0b111, 0, 0]
        } else {
            &COMPACT_CALENDAR_DIGITS[usize::from(ch - b'0')]
        };
        for (y, &row) in glyph.iter().enumerate() {
            for x in 0..3 {
                if row & (0b100 >> x) != 0 {
                    let bit = y * cols + i * 4 + x;
                    bits[bit / 8] |= 1 << (bit % 8);
                }
            }
        }
    }
    let pos = Point::new(
        rect.x + (rect.w.saturating_sub(cols as u32) / 2) as i32,
        rect.y + (rect.h.saturating_sub(5) / 2) as i32,
    );
    canvas.bit_matrix_chunk(pos, cols as u8, 5, 1, fg, bits)
}

pub fn paint_calendar(
    state: CalendarState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if paint_state.focused && !props.focus_ring().enabled {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    if sz.width < 56 || sz.height < 50 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.rounded_rect(
                Rect::new(0, 0, sz.width, sz.height),
                bg,
                props.radius,
                Some(border),
                1,
            )?;
            if sz.width >= 20 && sz.height >= 12 {
                let mut ym_buf = [0u8; 40];
                let ym_str = format_calendar_title(
                    state.view_year,
                    state.view_month,
                    state.labels,
                    &mut ym_buf,
                );
                let lh = canvas.line_height(props.font()).min(sz.height);
                let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
                canvas.text_ellipsis(
                    Rect::new(2, ty, sz.width.saturating_sub(4), lh),
                    ym_str,
                    props.fg,
                    props.font(),
                    TextAlign::Center,
                    EllipsisMode::End,
                )?;
            }
        }
        return Ok(());
    }
    let rtl = state.rtl || props.is_rtl();
    canvas.rounded_rect(
        Rect::new(0, 0, sz.width, sz.height),
        bg,
        props.radius,
        Some(border),
        1,
    )?;

    let micro_cal = sz.height < 84;
    let parts = PartMap::<46>::resolve(&CalendarParts, sz, rtl);
    let prev_rect = parts.rect(CalendarParts::PREV).unwrap_or(Rect::ZERO);
    let next_rect = parts.rect(CalendarParts::NEXT).unwrap_or(Rect::ZERO);
    let left_rect = if rtl { next_rect } else { prev_rect };
    let right_rect = if rtl { prev_rect } else { next_rect };
    let header_h = left_rect.h;
    let icon_sz = (header_h.saturating_sub(4)).clamp(7, 12);
    let iy = ((header_h.saturating_sub(icon_sz)) / 2) as i32;
    canvas.icon(
        Rect::new(
            left_rect.x + left_rect.w.saturating_sub(icon_sz) as i32,
            iy,
            icon_sz,
            icon_sz,
        ),
        IconKind::ChevronLeft,
        props.fg,
    )?;
    canvas.icon(
        Rect::new(right_rect.x, iy, icon_sz, icon_sz),
        IconKind::ChevronRight,
        props.fg,
    )?;

    let mut ym_buf = [0u8; 40];
    let ym_str =
        format_calendar_title(state.view_year, state.view_month, state.labels, &mut ym_buf);
    let font = props.font();
    let lh = canvas.line_height(font);
    paint_calendar_number(
        canvas,
        parts.rect(CalendarParts::HEADER).unwrap_or(Rect::ZERO),
        ym_str,
        props.fg,
        font,
        lh,
    )?;

    let weekday_rect = parts
        .rect(CalendarParts::WEEKDAY_BAND)
        .unwrap_or(Rect::ZERO);
    let weekday_h = weekday_rect.h;
    let cell_w = weekday_rect.w / 7;
    let left_pad = weekday_rect.x;
    const MON_HDR: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
    const SUN_HDR: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
    let custom_hdrs;
    let hdrs = if let Some(labels) = state.weekday_labels {
        custom_hdrs = labels;
        &custom_hdrs
    } else if state.monday_first {
        &MON_HDR
    } else {
        &SUN_HDR
    };
    let is_mono = canvas.is_monochrome();
    let mut_col = if is_mono {
        props.fg
    } else {
        mix_rgb565(bg, props.fg, 170)
    };
    if weekday_h > 0 {
        let wty = weekday_rect.y + ((weekday_h.saturating_sub(lh)) / 2) as i32;
        for (c, &lbl) in hdrs.iter().enumerate() {
            let vis_c = if rtl { 6 - c } else { c };
            canvas.text(
                Rect::new(
                    left_pad + (vis_c as i32) * (cell_w as i32),
                    wty,
                    cell_w,
                    lh.min(weekday_h),
                ),
                lbl,
                mut_col,
                font,
                TextAlign::Center,
            )?;
        }
    }

    let first = CalendarDate::new(state.view_year, state.view_month, 1);
    let lead = if state.monday_first {
        first.weekday_mon0() as usize
    } else {
        first.weekday_sun0() as usize
    };
    let dim = CalendarDate::days_in_month(state.view_year, state.view_month) as usize;
    let disabled_col = if is_mono {
        props.fg
    } else {
        mix_rgb565(bg, props.fg, 96)
    };
    let day_r = props.radius.min(3);

    for d in 1..=dim {
        let slot = lead + d - 1;
        if slot >= 42 {
            break;
        }
        let cell = parts
            .rect(CalendarParts::day_cell(slot as u8))
            .unwrap_or(Rect::ZERO);
        let cx = cell.x;
        let cy = cell.y;
        let cell_w = cell.w;
        let cell_h = cell.h;
        let date = CalendarDate::new(state.view_year, state.view_month, d as u8);
        let is_sel = date == state.selected;
        let is_today = state.today == Some(date);
        let enabled = state.is_enabled(date);

        let fg = if is_sel {
            canvas.rounded_rect(
                Rect::new(
                    cx + 1,
                    cy,
                    cell_w.saturating_sub(2),
                    cell_h.saturating_sub(u32::from(!micro_cal)),
                ),
                props.accent,
                day_r,
                if paint_state.editing {
                    Some(props.focus_color)
                } else {
                    None
                },
                1,
            )?;
            contrast_text_on(props.accent, props.fg, bg)
        } else {
            if is_today {
                canvas.stroke_rounded_rect(
                    Rect::new(
                        cx + 1,
                        cy,
                        cell_w.saturating_sub(2),
                        cell_h.saturating_sub(u32::from(!micro_cal)),
                    ),
                    props.fg,
                    1,
                    day_r,
                )?;
            }
            if enabled { props.fg } else { disabled_col }
        };

        let mut db = [0u8; 4];
        let ds = format_2d(&mut db, d as u32, 1);
        paint_calendar_number(canvas, Rect::new(cx, cy, cell_w, cell_h), ds, fg, font, lh)?;
        if is_mono && !enabled && !is_sel {
            canvas.fill(
                Rect::new(
                    cx + 2,
                    cy + (cell_h as i32) / 2,
                    cell_w.saturating_sub(4),
                    1,
                ),
                props.fg,
            )?;
        }
    }
    Ok(())
}

/// Interactive `HH:MM(:SS)` / `12h AM-PM` time picker state.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct TimePickerState {
    pub time: TimeOfDay,
    pub use_24h: bool,
    pub show_seconds: bool,
    /// `0 = Hour`, `1 = Minute`, `2 = Second (or AM/PM)`.
    pub active_field: u8,
    pub am_pm_labels: [&'static str; 2],
    pointer_active: bool,
    wheels: [ColWheel; 3],
    rev: u32,
}

impl Default for TimePickerState {
    fn default() -> Self {
        Self::new(TimeOfDay::new(12, 30, 0), true, true)
    }
}

impl TimePickerState {
    #[inline]
    pub const fn new(time: TimeOfDay, use_24h: bool, show_seconds: bool) -> Self {
        Self {
            time,
            use_24h,
            show_seconds,
            active_field: 0,
            am_pm_labels: ["AM", "PM"],
            pointer_active: false,
            wheels: [ColWheel::ZERO; 3],
            rev: 1,
        }
    }

    #[inline]
    pub const fn with_am_pm_labels(mut self, labels: [&'static str; 2]) -> Self {
        self.am_pm_labels = labels;
        self
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    fn field_count(self) -> u8 {
        if self.show_seconds || !self.use_24h {
            3
        } else {
            2
        }
    }

    pub fn step_field(&mut self, delta: i32) -> bool {
        let next = Self::compute_step(
            self.time,
            self.use_24h,
            self.show_seconds,
            self.active_field,
            delta,
        );
        if next != self.time {
            self.time = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    fn compute_step(
        time: TimeOfDay,
        use_24h: bool,
        show_seconds: bool,
        field: u8,
        delta: i32,
    ) -> TimeOfDay {
        match field {
            0 => TimeOfDay::new(
                (i32::from(time.hour) + delta).rem_euclid(24) as u8,
                time.minute,
                time.second,
            ),
            1 => TimeOfDay::new(
                time.hour,
                (i32::from(time.minute) + delta).rem_euclid(60) as u8,
                time.second,
            ),
            _ if !use_24h && !show_seconds => {
                if delta.rem_euclid(2) != 0 {
                    TimeOfDay::new((time.hour + 12) % 24, time.minute, time.second)
                } else {
                    time
                }
            }
            _ => TimeOfDay::new(
                time.hour,
                time.minute,
                (i32::from(time.second) + delta).rem_euclid(60) as u8,
            ),
        }
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        let fc = self.field_count();
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => self.step_field(i32::from(d)),
            ActionKind::SwipeRight => {
                self.active_field = (self.active_field + 1).min(fc - 1);
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            ActionKind::SwipeLeft => {
                self.active_field = self.active_field.saturating_sub(1);
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            ActionKind::Activate => {
                self.active_field = (self.active_field + 1) % fc;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        let parts = time_wheel_parts(self.field_count());
        let (use_24h, show_seconds) = (self.use_24h, self.show_seconds);
        let mut time = self.time;
        let changed = handle_multi_wheel_pointer(
            parts,
            100,
            size,
            event,
            &mut self.active_field,
            &mut self.pointer_active,
            &mut self.wheels,
            &mut self.rev,
            |col, delta| {
                let next = Self::compute_step(time, use_24h, show_seconds, col, delta);
                if next != time {
                    time = next;
                    true
                } else {
                    false
                }
            },
        );
        if time != self.time {
            self.time = time;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }

    /// The three retained wheel animation channels, in declaration order.
    pub fn wheel_targets(&self) -> [(i32, u16, bool); 3] {
        core::array::from_fn(|col| self.col_target_and_ring(col))
    }

    fn col_target_and_ring(&self, col: usize) -> (i32, u16, bool) {
        let w = self.wheels[col.min(2)];
        match col {
            0 => (
                i32::from(self.time.hour) * 1000 + i32::from(w.sub_milli),
                24,
                w.dragging,
            ),
            1 => (
                i32::from(self.time.minute) * 1000 + i32::from(w.sub_milli),
                60,
                w.dragging,
            ),
            _ if !self.use_24h && !self.show_seconds => (
                i32::from(self.time.hour >= 12) * 1000 + i32::from(w.sub_milli),
                2,
                w.dragging,
            ),
            _ => (
                i32::from(self.time.second) * 1000 + i32::from(w.sub_milli),
                60,
                w.dragging,
            ),
        }
    }
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn time_picker(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: TimePickerState,
    width: Length,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = height.max(
        theme
            .control_height()
            .min(crate::font_min_line_height(theme.font()).saturating_add(4)),
    );
    let cap = if height == 0 || h >= 54 {
        PointerCaptureMode::LockY
    } else {
        PointerCaptureMode::LockX
    };
    let h_len = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(h))
    };
    let fc = state.field_count();
    let props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(h_len)
            .bg(theme.surface)
            .fg(theme.text)
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .radius(theme.shape.radius_md)
            .font(theme.font())
            .input(
                InputSpec::WHEEL_Y
                    .with_pointer_capture(cap)
                    .with_segments(fc),
            )
            .active_segment(Some(state.active_field.min(fc.saturating_sub(1))))
            .state_motion(theme.motion.state(MotionState::Value, None))
    };
    #[cfg(feature = "widget-behaviors")]
    let props = props.geometry(&WHEEL_PICKER_GEOMETRY);
    ui.custom(key, props)?;
    ui.set_custom_rev(key, state.revision())?;
    #[cfg(feature = "widget-behaviors")]
    for ch in 0..fc {
        let (target, ring, imm) = state.col_target_and_ring(usize::from(ch));
        ui.set_custom_target(key, ch, target, ring, imm)?;
    }
    Ok(())
}

pub fn paint_time_picker(
    state: TimePickerState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if (paint_state.focused && !props.focus_ring().enabled) || paint_state.editing {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    if sz.width < 48 || sz.height < 14 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.body_surface(Some(bg), Some(border), 1)?;
            if sz.width >= 20 && sz.height >= 12 {
                let mut hm_buf = [0u8; 6];
                let mut pos = 0usize;
                push_u32_dec(&mut hm_buf, &mut pos, u32::from(state.time.hour), 2);
                push_bytes(&mut hm_buf, &mut pos, b":");
                push_u32_dec(&mut hm_buf, &mut pos, u32::from(state.time.minute), 2);
                let s = core::str::from_utf8(&hm_buf[..pos]).unwrap_or("00:00");
                let lh = canvas.line_height(props.font()).min(sz.height);
                let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
                canvas.text_ellipsis(
                    Rect::new(2, ty, sz.width.saturating_sub(4), lh),
                    s,
                    props.fg,
                    props.font(),
                    TextAlign::Center,
                    EllipsisMode::End,
                )?;
            }
        }
        return Ok(());
    }
    canvas.body_surface(
        Some(bg),
        Some(border),
        if paint_state.editing { 2 } else { 1 },
    )?;

    let fc_u8 = state.field_count();
    let fc = u32::from(fc_u8);
    let parts = time_wheel_parts(fc_u8);
    let part_map = PartMap::<6>::resolve(&parts, sz, false);
    let lh = canvas
        .line_height(props.font())
        .min(sz.height.saturating_sub(2));
    let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;

    if is_roller_picker(sz, 100) {
        let is_mono = canvas.is_monochrome();
        let band_center = part_map.rect(WheelParts::BAND_CENTER).unwrap_or_else(|| {
            Rect::new(0, ((sz.height.saturating_sub(16)) / 2) as i32, sz.width, 16)
        });
        let row_h = band_center.h.max(1);
        let row_hi = row_h as i32;
        let mid_y = band_center.y;
        let bar_rect = Rect::new(2, mid_y, sz.width.saturating_sub(4), row_h);
        if !is_mono {
            canvas.rounded_rect(bar_rect, props.accent, 4, None, 0)?;
        }
        let center_fg = contrast_text_on(props.accent, props.fg, bg);
        let dim = if is_mono {
            props.fg
        } else {
            mix_rgb565(bg, props.fg, 160)
        };
        let voff = ((row_h.saturating_sub(lh)) / 2) as i32;
        let inner_clip = Rect::new(
            1,
            1,
            sz.width.saturating_sub(2),
            sz.height.saturating_sub(2),
        );
        let clipped = !inner_clip.is_empty() && canvas.push_clip(inner_clip);
        let mut res = Ok(());

        for f in 0..fc {
            let col_r = part_map
                .rect(WheelParts::col(f as u8))
                .unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            if f > 0 {
                let _ = canvas.fill(Rect::new(cx, 4, 1, sz.height.saturating_sub(8)), border);
            }
            let active =
                (paint_state.focused || paint_state.editing) && state.active_field == (f as u8);
            if active && !is_mono {
                let _ = canvas.fill(
                    Rect::new(cx + 3, mid_y + 1, cw.saturating_sub(6), 2),
                    contrast_text_on(props.accent, props.focus_color, bg),
                );
            }
            let (fallback, _, _) = state.col_target_and_ring(f as usize);
            let pos_milli = if props.has_state_motion() {
                canvas.custom_anim(f as u8).unwrap_or(fallback)
            } else {
                fallback
            };
            let (nearest, shift_px, range) = wheel_pos_parts(pos_milli, row_hi);

            for ro in range {
                let offset_px = ro * row_hi - shift_px;
                let ry = mid_y + offset_px + voff;
                if ry + (lh as i32) <= 0 || ry >= sz.height as i32 {
                    continue;
                }
                let col = wheel_fade_color(is_mono, props.fg, center_fg, dim, offset_px, row_hi);
                let step_val = nearest + ro;
                let mut tmp = [0u8; 4];
                let txt = time_step_str(state, f as u8, step_val, &mut tmp);
                if let Err(e) = canvas.text(
                    Rect::new(cx, ry, cw, lh),
                    txt,
                    col,
                    props.font(),
                    TextAlign::Center,
                ) {
                    res = Err(e);
                    break;
                }
            }
            if res.is_err() {
                break;
            }
        }
        if clipped {
            canvas.pop_clip();
        }
        res?;
        if is_mono {
            canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
        }
    } else {
        let edge_pad = i32::from((props.radius / 3).max(2));
        let pill_r = props.radius.saturating_sub(2).clamp(2, 6);
        for f in 0..fc {
            let col_r = part_map
                .rect(WheelParts::col(f as u8))
                .unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            let active =
                (paint_state.focused || paint_state.editing) && state.active_field == (f as u8);
            let fg = if active {
                let pl = if f == 0 { edge_pad } else { 2 };
                let pr = if f + 1 == fc { edge_pad } else { 2 };
                canvas.rounded_rect(
                    Rect::new(
                        cx + pl,
                        2,
                        cw.saturating_sub((pl + pr) as u32),
                        sz.height.saturating_sub(4),
                    ),
                    props.accent,
                    pill_r,
                    None,
                    0,
                )?;
                contrast_text_on(props.accent, props.fg, bg)
            } else {
                props.fg
            };
            let mut tmp = [0u8; 4];
            let txt = time_field_str(state, f as u8, 0, &mut tmp);
            canvas.text(
                Rect::new(cx + 2, ty, cw.saturating_sub(4), lh),
                txt,
                fg,
                props.font(),
                TextAlign::Center,
            )?;
            if f == 0 || (f == 1 && state.show_seconds) {
                let sx = cx + cw as i32 - 1;
                let cy = (sz.height / 2) as i32;
                canvas.fill(Rect::new(sx, cy - 3, 2, 2), props.fg)?;
                canvas.fill(Rect::new(sx, cy + 2, 2, 2), props.fg)?;
            }
        }
    }
    Ok(())
}

fn time_step_str<'a>(
    state: TimePickerState,
    field: u8,
    step_val: i32,
    buf: &'a mut [u8; 4],
) -> &'a str {
    match field {
        0 => {
            let h24 = step_val.rem_euclid(24) as u32;
            let disp = if state.use_24h {
                h24
            } else {
                let h12 = h24 % 12;
                if h12 == 0 { 12 } else { h12 }
            };
            format_2d(buf, disp, 2)
        }
        1 => format_2d(buf, step_val.rem_euclid(60) as u32, 2),
        _ if !state.use_24h && !self_show_secs(state) => {
            if step_val.rem_euclid(2) != 0 {
                state.am_pm_labels[1]
            } else {
                state.am_pm_labels[0]
            }
        }
        _ => format_2d(buf, step_val.rem_euclid(60) as u32, 2),
    }
}

#[inline]
const fn self_show_secs(state: TimePickerState) -> bool {
    state.show_seconds
}

fn time_field_str<'a>(
    state: TimePickerState,
    field: u8,
    offset: i32,
    buf: &'a mut [u8; 4],
) -> &'a str {
    let base = match field {
        0 => i32::from(state.time.hour),
        1 => i32::from(state.time.minute),
        _ if !state.use_24h && !state.show_seconds => i32::from(state.time.hour >= 12),
        _ => i32::from(state.time.second),
    };
    time_step_str(state, field, base + offset, buf)
}

/// Countdown / timer duration editor state (`HH:MM:SS` up to `max_seconds`).
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct DurationPickerState {
    pub total_seconds: u32,
    pub max_seconds: u32,
    pub active_field: u8,
    pointer_active: bool,
    wheels: [ColWheel; 3],
    rev: u32,
}

impl Default for DurationPickerState {
    fn default() -> Self {
        Self::new(900, 359_999)
    }
}

impl DurationPickerState {
    #[inline]
    pub const fn new(total_seconds: u32, max_seconds: u32) -> Self {
        let clamped = if total_seconds > max_seconds {
            max_seconds
        } else {
            total_seconds
        };
        Self {
            total_seconds: clamped,
            max_seconds,
            active_field: 0,
            pointer_active: false,
            wheels: [ColWheel::ZERO; 3],
            rev: 1,
        }
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn step(&mut self, delta: i32) -> bool {
        let next = Self::compute_step(
            self.total_seconds,
            self.max_seconds,
            self.active_field,
            delta,
        );
        if next != self.total_seconds {
            self.total_seconds = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    fn compute_step(total_seconds: u32, max_seconds: u32, field: u8, delta: i32) -> u32 {
        let unit = match field {
            0 => 3600i64,
            1 => 60i64,
            _ => 1i64,
        };
        (i64::from(total_seconds) + i64::from(delta) * unit).clamp(0, i64::from(max_seconds)) as u32
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => self.step(i32::from(d)),
            ActionKind::SwipeRight => {
                let next = (self.active_field + 1).min(2);
                if next != self.active_field {
                    self.active_field = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::SwipeLeft => {
                let next = self.active_field.saturating_sub(1);
                if next != self.active_field {
                    self.active_field = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::Activate => {
                self.active_field = (self.active_field + 1) % 3;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            _ => false,
        }
    }

    /// Select `HH`/`MM`/`SS` column on touch down, drag vertically in roller mode, or step in upper/lower bands.
    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        let max_seconds = self.max_seconds;
        let mut total = self.total_seconds;
        let changed = handle_multi_wheel_pointer(
            DURATION_WHEEL_PARTS,
            100,
            size,
            event,
            &mut self.active_field,
            &mut self.pointer_active,
            &mut self.wheels,
            &mut self.rev,
            |col, delta| {
                let next = Self::compute_step(total, max_seconds, col, delta);
                if next != total {
                    total = next;
                    true
                } else {
                    false
                }
            },
        );
        if total != self.total_seconds {
            self.total_seconds = total;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }

    /// The three retained wheel animation channels, in declaration order.
    pub fn wheel_targets(&self) -> [(i32, u16, bool); 3] {
        core::array::from_fn(|col| self.col_target_and_ring(col))
    }

    fn col_target_and_ring(&self, col: usize) -> (i32, u16, bool) {
        let w = self.wheels[col.min(2)];
        match col {
            0 => {
                let h = (self.total_seconds / 3600).min(99) as i32;
                (h * 1000 + i32::from(w.sub_milli), 0, w.dragging)
            }
            1 => {
                let total_m = (self.total_seconds / 60).min(5_999) as i32;
                (total_m * 1000 + i32::from(w.sub_milli), 0, w.dragging)
            }
            _ => {
                let s = self.total_seconds.min(359_999) as i32;
                (s * 1000 + i32::from(w.sub_milli), 0, w.dragging)
            }
        }
    }
}

/// Interactive duration picker (`HH:MM:SS`); explicit `height >= 54` renders a 3-column roller.
#[derive(Clone, Copy, Debug)]
pub struct DurationPicker {
    pub state: DurationPickerState,
    pub width: Length,
    pub height: Option<u16>,
}

impl DurationPicker {
    #[inline]
    pub const fn new(state: DurationPickerState, width: Length) -> Self {
        Self {
            state,
            width,
            height: None,
        }
    }

    #[inline]
    pub const fn height(mut self, height: u16) -> Self {
        self.height = Some(height);
        self
    }

    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let height = self.height.unwrap_or_else(|| theme.control_height());
        let h = height.max(
            theme
                .control_height()
                .min(crate::font_min_line_height(theme.font()).saturating_add(4)),
        );
        let cap = if height == 0 || h >= 54 {
            PointerCaptureMode::LockY
        } else {
            PointerCaptureMode::LockX
        };
        let h_len = if height == 0 {
            Length::Content
        } else {
            Length::Px(u32::from(h))
        };
        let props = NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .width(self.width)
                .height(h_len)
                .bg(theme.surface)
                .fg(theme.text)
                .border(theme.border, theme.shape.border_width.max(1))
                .accent(theme.accent)
                .radius(theme.shape.radius_md)
                .font(theme.font())
                .input(
                    InputSpec::WHEEL_Y
                        .with_pointer_capture(cap)
                        .with_segments(3),
                )
                .active_segment(Some(self.state.active_field.min(2)))
                .state_motion(theme.motion.state(MotionState::Value, None))
        };
        #[cfg(feature = "widget-behaviors")]
        let props = props.geometry(&WHEEL_PICKER_GEOMETRY);
        ui.custom(key, props)?;
        ui.set_custom_rev(key, self.state.revision())?;
        #[cfg(feature = "widget-behaviors")]
        for ch in 0..3u8 {
            let (target, ring, imm) = self.state.col_target_and_ring(usize::from(ch));
            ui.set_custom_target(key, ch, target, ring, imm)?;
        }
        Ok(())
    }
}

pub fn paint_duration_picker(
    state: DurationPickerState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if (paint_state.focused && !props.focus_ring().enabled) || paint_state.editing {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    if sz.width < 48 || sz.height < 14 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.body_surface(Some(bg), Some(border), 1)?;
            if sz.width >= 20 && sz.height >= 12 {
                let hours = (state.total_seconds / 3600).min(99);
                let mins = (state.total_seconds % 3600) / 60;
                let mut hm_buf = [0u8; 6];
                let mut pos = 0usize;
                push_u32_dec(&mut hm_buf, &mut pos, hours, 2);
                push_bytes(&mut hm_buf, &mut pos, b":");
                push_u32_dec(&mut hm_buf, &mut pos, mins, 2);
                let s = core::str::from_utf8(&hm_buf[..pos]).unwrap_or("00:00");
                let lh = canvas.line_height(props.font()).min(sz.height);
                let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
                canvas.text_ellipsis(
                    Rect::new(2, ty, sz.width.saturating_sub(4), lh),
                    s,
                    props.fg,
                    props.font(),
                    TextAlign::Center,
                    EllipsisMode::End,
                )?;
            }
        }
        return Ok(());
    }
    canvas.body_surface(
        Some(bg),
        Some(border),
        if paint_state.editing { 2 } else { 1 },
    )?;

    let hours = (state.total_seconds / 3600).min(99);
    let mins = (state.total_seconds % 3600) / 60;
    let secs = state.total_seconds % 60;
    let max_hours = (state.max_seconds / 3600).min(99) as i32;
    let max_total_mins = (state.max_seconds / 60).min(5_999) as i32;
    let max_total_secs = state.max_seconds.min(359_999) as i32;
    let part_map = PartMap::<6>::resolve(&DURATION_WHEEL_PARTS, sz, false);
    let lh = canvas
        .line_height(props.font())
        .min(sz.height.saturating_sub(2));
    let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;

    if is_roller_picker(sz, 100) {
        let is_mono = canvas.is_monochrome();
        let band_center = part_map.rect(WheelParts::BAND_CENTER).unwrap_or_else(|| {
            Rect::new(0, ((sz.height.saturating_sub(16)) / 2) as i32, sz.width, 16)
        });
        let row_h = band_center.h.max(1);
        let row_hi = row_h as i32;
        let mid_y = band_center.y;
        let bar_rect = Rect::new(2, mid_y, sz.width.saturating_sub(4), row_h);
        if !is_mono {
            canvas.rounded_rect(bar_rect, props.accent, 4, None, 0)?;
        }
        let center_fg = contrast_text_on(props.accent, props.fg, bg);
        let dim = if is_mono {
            props.fg
        } else {
            mix_rgb565(bg, props.fg, 160)
        };
        let voff = ((row_h.saturating_sub(lh)) / 2) as i32;
        let inner_clip = Rect::new(
            1,
            1,
            sz.width.saturating_sub(2),
            sz.height.saturating_sub(2),
        );
        let clipped = !inner_clip.is_empty() && canvas.push_clip(inner_clip);
        let mut res = Ok(());

        for f in 0..3u32 {
            let col_r = part_map
                .rect(WheelParts::col(f as u8))
                .unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            if f > 0 {
                let _ = canvas.fill(Rect::new(cx, 4, 1, sz.height.saturating_sub(8)), border);
            }
            let active =
                (paint_state.focused || paint_state.editing) && state.active_field == (f as u8);
            if active && !is_mono {
                let _ = canvas.fill(
                    Rect::new(cx + 3, mid_y + 1, cw.saturating_sub(6), 2),
                    contrast_text_on(props.accent, props.focus_color, bg),
                );
            }
            let (fallback, _, _) = state.col_target_and_ring(f as usize);
            let pos_milli = if props.has_state_motion() {
                canvas.custom_anim(f as u8).unwrap_or(fallback)
            } else {
                fallback
            };
            let (nearest, shift_px, range) = wheel_pos_parts(pos_milli, row_hi);

            for ro in range {
                let offset_px = ro * row_hi - shift_px;
                let ry = mid_y + offset_px + voff;
                if ry + (lh as i32) <= 0 || ry >= sz.height as i32 {
                    continue;
                }
                let col = wheel_fade_color(is_mono, props.fg, center_fg, dim, offset_px, row_hi);
                let step_val = nearest + ro;
                let val_opt = match f {
                    0 => (0..=max_hours)
                        .contains(&step_val)
                        .then_some(step_val as u32),
                    1 => (0..=max_total_mins)
                        .contains(&step_val)
                        .then_some((step_val.rem_euclid(60)) as u32),
                    _ => (0..=max_total_secs)
                        .contains(&step_val)
                        .then_some((step_val.rem_euclid(60)) as u32),
                };
                let mut tmp = [0u8; 4];
                if let Some(val) = val_opt
                    && let Err(e) = canvas.text(
                        Rect::new(cx, ry, cw, lh),
                        format_2d(&mut tmp, val, 2),
                        col,
                        props.font(),
                        TextAlign::Center,
                    )
                {
                    res = Err(e);
                    break;
                }
            }
            if res.is_err() {
                break;
            }
        }
        if clipped {
            canvas.pop_clip();
        }
        res?;
        if is_mono {
            canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
        }
    } else {
        let edge_pad = i32::from((props.radius / 3).max(2));
        let pill_r = props.radius.saturating_sub(2).clamp(2, 6);
        for f in 0..3u32 {
            let col_r = part_map
                .rect(WheelParts::col(f as u8))
                .unwrap_or(Rect::ZERO);
            let (cx, cw) = (col_r.x, col_r.w);
            let active =
                (paint_state.focused || paint_state.editing) && state.active_field == (f as u8);
            let fg = if active {
                let pl = if f == 0 { edge_pad } else { 2 };
                let pr = if f == 2 { edge_pad } else { 2 };
                canvas.rounded_rect(
                    Rect::new(
                        cx + pl,
                        2,
                        cw.saturating_sub((pl + pr) as u32),
                        sz.height.saturating_sub(4),
                    ),
                    props.accent,
                    pill_r,
                    None,
                    0,
                )?;
                contrast_text_on(props.accent, props.fg, bg)
            } else {
                props.fg
            };
            let mut tmp = [0u8; 4];
            let val = match f {
                0 => hours,
                1 => mins,
                _ => secs,
            };
            let txt = format_2d(&mut tmp, val, 2);
            canvas.text(
                Rect::new(cx + 2, ty, cw.saturating_sub(4), lh),
                txt,
                fg,
                props.font(),
                TextAlign::Center,
            )?;
            if f < 2 {
                let sx = cx + cw as i32 - 1;
                let cy = (sz.height / 2) as i32;
                canvas.fill(Rect::new(sx, cy - 3, 2, 2), props.fg)?;
                canvas.fill(Rect::new(sx, cy + 2, 2, 2), props.fg)?;
            }
        }
    }
    Ok(())
}

/// Compact 7-day bitmask (`Mon = bit 0 .. Sun = bit 6`).
#[derive(Clone, Copy, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct WeekdayRepeat(pub u8);

impl WeekdayRepeat {
    pub const NONE: Self = Self(0);
    pub const WEEKDAYS: Self = Self(0b001_1111);
    pub const WEEKENDS: Self = Self(0b110_0000);
    pub const EVERY_DAY: Self = Self(0b111_1111);

    #[inline]
    pub const fn has(self, mon0_day: u8) -> bool {
        mon0_day < 7 && (self.0 & (1 << mon0_day)) != 0
    }

    #[inline]
    pub const fn toggled(self, mon0_day: u8) -> Self {
        if mon0_day < 7 {
            Self(self.0 ^ (1 << mon0_day))
        } else {
            self
        }
    }

    #[inline]
    pub const fn with_day(self, mon0_day: u8, enabled: bool) -> Self {
        if mon0_day >= 7 {
            self
        } else if enabled {
            Self(self.0 | (1 << mon0_day))
        } else {
            Self(self.0 & !(1 << mon0_day))
        }
    }
}

/// Interactive weekday bitmask selector state (`touch` + `rotary` cursor).
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct WeekdayRepeatState {
    pub mask: WeekdayRepeat,
    pub cursor: u8,
    pub labels: Option<[&'static str; 7]>,
    rtl: bool,
    pointer_active: bool,
    drag_paint: Option<bool>,
    last_drag_day: u8,
    rev: u32,
}

impl Default for WeekdayRepeatState {
    fn default() -> Self {
        Self::new(WeekdayRepeat::WEEKDAYS)
    }
}

#[inline]
fn weekday_cell_layout(width: u32) -> (u32, u32) {
    let gap = if width < 112 { 1u32 } else { 3u32 };
    let cell_w = ((width.saturating_sub(gap * 6)) / 7).max(5);
    (cell_w, gap)
}

impl WeekdayRepeatState {
    /// Selected weekday in the rendered control.
    pub fn active_segment(&self) -> u8 {
        self.cursor.min(6)
    }

    #[inline]
    pub const fn new(mask: WeekdayRepeat) -> Self {
        Self {
            mask,
            cursor: 0,
            labels: None,
            rtl: false,
            pointer_active: false,
            drag_paint: None,
            last_drag_day: u8::MAX,
            rev: 1,
        }
    }

    #[inline]
    pub const fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    #[inline]
    pub const fn with_labels(mut self, labels: [&'static str; 7]) -> Self {
        self.labels = Some(labels);
        self
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn toggle(&mut self, day: u8) -> bool {
        if day < 7 {
            self.mask = self.mask.toggled(day);
            self.cursor = day;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => {
                self.cursor = (i32::from(self.cursor) + i32::from(d)).rem_euclid(7) as u8;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            ActionKind::SwipeLeft => {
                let d = if self.rtl { 1 } else { -1 };
                self.cursor = (i32::from(self.cursor) + d).rem_euclid(7) as u8;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            ActionKind::SwipeRight => {
                let d = if self.rtl { -1 } else { 1 };
                self.cursor = (i32::from(self.cursor) + d).rem_euclid(7) as u8;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            ActionKind::Activate => self.toggle(self.cursor),
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        if size.width < 42 || size.height < 12 {
            return false;
        }
        let (cell_w, gap) = weekday_cell_layout(size.width);
        let stride = cell_w + gap;
        let total_w = cell_w * 7 + gap * 6;
        let rtl = self.rtl || event.rtl;
        let day_strict = |x: i32| -> Option<u8> {
            if x < 0 || (x as u32) >= total_w {
                return None;
            }
            let lx = x as u32;
            let idx = lx / stride;
            let off = lx % stride;
            if idx < 7 && off < cell_w {
                Some(if rtl { 6 - idx as u8 } else { idx as u8 })
            } else {
                None
            }
        };
        let day_drag = |x: i32| -> u8 {
            let clamped = x.clamp(0, total_w.saturating_sub(1) as i32) as u32;
            let raw = (clamped / stride).min(6) as u8;
            if rtl { 6 - raw } else { raw }
        };
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                self.drag_paint = None;
                self.last_drag_day = u8::MAX;
                false
            }
            PointerPhase::Down => {
                let Some(day) = day_strict(event.local.x - event.delta.x) else {
                    return false;
                };
                self.pointer_active = true;
                let next_val = !self.mask.has(day);
                self.drag_paint = Some(next_val);
                self.last_drag_day = day;
                let mut changed = self.toggle(day);
                let cur_day = day_strict(event.local.x).unwrap_or(day);
                if cur_day != day {
                    self.last_drag_day = cur_day;
                    let next_mask = self.mask.with_day(cur_day, next_val);
                    if next_mask != self.mask || self.cursor != cur_day {
                        self.mask = next_mask;
                        self.cursor = cur_day;
                        self.rev = self.rev.wrapping_add(1).max(1);
                        changed = true;
                    }
                }
                changed
            }
            PointerPhase::Move => {
                let day = day_drag(event.local.x);
                let target_val = match self.drag_paint {
                    Some(v) => v,
                    None => {
                        let Some(start_day) = day_strict(event.local.x - event.delta.x) else {
                            return false;
                        };
                        let v = !self.mask.has(start_day);
                        self.drag_paint = Some(v);
                        self.pointer_active = true;
                        let _ = self.toggle(start_day);
                        v
                    }
                };
                if day != self.last_drag_day {
                    self.last_drag_day = day;
                    let next_mask = self.mask.with_day(day, target_val);
                    if next_mask != self.mask || self.cursor != day {
                        self.mask = next_mask;
                        self.cursor = day;
                        self.rev = self.rev.wrapping_add(1).max(1);
                        return true;
                    }
                }
                false
            }
            PointerPhase::Up => {
                let was_active = self.pointer_active;
                self.pointer_active = false;
                self.drag_paint = None;
                self.last_drag_day = u8::MAX;
                if was_active {
                    false
                } else {
                    day_strict(event.local.x).is_some_and(|day| self.toggle(day))
                }
            }
        }
    }
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn weekday_repeat(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: WeekdayRepeatState,
    width: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let min_h = crate::font_min_line_height(theme.typography.caption).saturating_add(4);
    let h = theme.control_height().clamp(min_h, 38);
    let mut node_props = NodeProps {
        focus_color: theme.focus,
        focus_ring: FocusRingStyle::OFF,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(Length::Px(u32::from(h)))
            .bg(theme.surface_alt)
            .fg(theme.text)
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .radius(theme.shape.radius_md)
            .font(theme.typography.caption)
            .input(InputSpec::SCRUB_X.with_segments(7))
            .active_segment(Some(state.active_segment()))
            .stay_editing_on_activate(true)
            .mirror_rtl_actions(!state.rtl)
    };
    if state.rtl {
        node_props = node_props.dir(LayoutDir::Rtl);
    }
    ui.custom(key, node_props)?;
    ui.set_custom_rev(key, state.revision())
}

pub fn paint_weekday_repeat(
    state: WeekdayRepeatState,
    labels: Option<[&str; 7]>,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    const EN_DAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    if sz.width < 42 || sz.height < 12 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.rounded_rect(
                Rect::new(0, 0, sz.width, sz.height),
                bg,
                props.radius.min(6),
                Some(props.border_color().unwrap_or(props.fg)),
                1,
            )?;
        }
        return Ok(());
    }
    let rtl = state.rtl || props.is_rtl();
    let (cell_w, gap) = weekday_cell_layout(sz.width);
    let days = labels.or(state.labels).unwrap_or(EN_DAYS);
    let lh = canvas.line_height(props.font()).min(sz.height);
    let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;

    for (i, lbl) in days.iter().enumerate() {
        let vis_idx = if rtl { 6 - i } else { i };
        let x = (vis_idx as i32) * ((cell_w + gap) as i32);
        let active = state.mask.has(i as u8);
        let focused =
            (paint_state.focused || paint_state.editing) && usize::from(state.cursor) == i;
        let fill = if active { props.accent } else { bg };
        let bcol = if focused {
            props.focus_color
        } else if active {
            props.accent
        } else {
            props.border_color().unwrap_or(props.fg)
        };
        canvas.rounded_rect(
            Rect::new(x, 0, cell_w, sz.height),
            fill,
            props.radius.min(6),
            Some(bcol),
            if focused { 2 } else { 1 },
        )?;
        let fg = contrast_text_on(fill, props.fg, bg);
        canvas.text(
            Rect::new(x, ty, cell_w, lh),
            lbl,
            fg,
            props.font(),
            TextAlign::Center,
        )?;
    }
    Ok(())
}
