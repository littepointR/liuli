#[cfg(feature = "widget-behaviors")]
use liuli::core::layout::{TextMeasurer, intrinsic_text_height};
use liuli::prelude::*;

use crate::Theme;
use crate::canvas_ext::{FillPattern, contrast_text_on, fill_pattern_rect};

#[inline]
pub(crate) fn push_bytes(buf: &mut [u8], pos: &mut usize, bytes: &[u8]) {
    let take = bytes.len().min(buf.len().saturating_sub(*pos));
    if take > 0 {
        buf[*pos..*pos + take].copy_from_slice(&bytes[..take]);
        *pos += take;
    }
}

#[inline]
pub(crate) fn push_str_utf8(buf: &mut [u8], pos: &mut usize, s: &str) {
    let mut take = s.len().min(buf.len().saturating_sub(*pos));
    while take > 0 && !s.is_char_boundary(take) {
        take -= 1;
    }
    if take > 0 {
        buf[*pos..*pos + take].copy_from_slice(&s.as_bytes()[..take]);
        *pos += take;
    }
}

pub(crate) fn push_u32_dec(buf: &mut [u8], pos: &mut usize, mut val: u32, min_digits: usize) {
    let mut tmp = [0u8; 12];
    let mut len = 0usize;
    if val == 0 {
        tmp[0] = b'0';
        len = 1;
    } else {
        while val > 0 && len < tmp.len() {
            tmp[len] = b'0' + (val % 10) as u8;
            val /= 10;
            len += 1;
        }
    }
    while len < min_digits && len < tmp.len() {
        tmp[len] = b'0';
        len += 1;
    }
    for i in (0..len).rev() {
        push_bytes(buf, pos, &[tmp[i]]);
    }
}

/// Format an `i32` fixed-point decimal with `decimals` fractional places without `core::fmt`.
pub fn format_fixed_decimal<'a>(
    out: &'a mut [u8],
    value: i32,
    decimals: u8,
    prefix: &str,
    suffix: &str,
) -> &'a str {
    format_decimal_digits(out, value, decimals, prefix, suffix, 1)
}

fn format_decimal_digits<'a>(
    out: &'a mut [u8],
    value: i32,
    decimals: u8,
    prefix: &str,
    suffix: &str,
    integer_digits: usize,
) -> &'a str {
    let mut pos = 0usize;
    push_str_utf8(out, &mut pos, prefix);
    let neg = value < 0;
    let abs_val = value.unsigned_abs();
    if neg {
        push_bytes(out, &mut pos, b"-");
    }
    let dec = decimals.min(4);
    if dec == 0 {
        push_u32_dec(out, &mut pos, abs_val, integer_digits);
    } else {
        let mut scale = 1u32;
        for _ in 0..dec {
            scale *= 10;
        }
        let whole = abs_val / scale;
        let frac = abs_val % scale;
        push_u32_dec(out, &mut pos, whole, integer_digits);
        push_bytes(out, &mut pos, b".");
        push_u32_dec(out, &mut pos, frac, usize::from(dec));
    }
    push_str_utf8(out, &mut pos, suffix);
    core::str::from_utf8(&out[..pos]).unwrap_or("")
}

#[inline]
pub(crate) fn paint_chunked_text(
    canvas: &mut WidgetCanvas<'_>,
    rect: Rect,
    s: &str,
    color: Rgb565,
    font: FontId,
    align: TextAlign,
) -> Result<(), BuildError> {
    if s.len() <= 12 {
        return canvas.text(rect, s, color, font, align);
    }
    let total_w = canvas.measure_text(font, s, rect.w).width;
    let start_x = match align {
        TextAlign::Start => rect.x,
        TextAlign::Center => rect.x + ((rect.w.saturating_sub(total_w)) / 2) as i32,
        TextAlign::End => rect.x + (rect.w.saturating_sub(total_w)) as i32,
    };
    let mut x = start_x;
    let mut rem = s;
    while !rem.is_empty() {
        let mut take = 0usize;
        for (idx, ch) in rem.char_indices() {
            let end = idx + ch.len_utf8();
            if end <= 12 {
                take = end;
            } else {
                break;
            }
        }
        if take == 0 {
            break;
        }
        let chunk = &rem[..take];
        let cw = canvas.measure_text(font, chunk, rect.w).width.max(1);
        canvas.text(
            Rect::new(x, rect.y, cw.saturating_add(4), rect.h),
            chunk,
            color,
            font,
            TextAlign::Start,
        )?;
        x = x.saturating_add(cw as i32);
        rem = &rem[take..];
    }
    Ok(())
}

/// Interactive numeric parameter editor state supporting integer or fixed-point decimal values
/// and optional per-digit cursor editing on rotary/key inputs.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct SpinBoxState {
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub decimals: u8,
    /// `None` uses fixed `step`; `Some(k)` steps by `10^k` (place-value cursor editing).
    pub cursor_digit: Option<u8>,
    pub wrap: bool,
    pub prefix: &'static str,
    pub suffix: &'static str,
    pub show_buttons: bool,
    rtl: bool,
    pointer_active: bool,
    scrub_steps: i16,
    rev: u32,
}

impl Default for SpinBoxState {
    fn default() -> Self {
        Self::new(0, 0, 100, 1)
    }
}

impl SpinBoxState {
    #[inline]
    pub const fn new(value: i32, min: i32, max: i32, step: i32) -> Self {
        let lo = if min <= max { min } else { max };
        let hi = if min <= max { max } else { min };
        let clamped = if value < lo {
            lo
        } else if value > hi {
            hi
        } else {
            value
        };
        Self {
            value: clamped,
            min: lo,
            max: hi,
            step: if step <= 0 { 1 } else { step },
            decimals: 0,
            cursor_digit: None,
            wrap: false,
            prefix: "",
            suffix: "",
            show_buttons: true,
            rtl: false,
            pointer_active: false,
            scrub_steps: 0,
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
    pub const fn with_decimals(mut self, decimals: u8) -> Self {
        self.decimals = if decimals > 4 { 4 } else { decimals };
        self
    }

    #[inline]
    pub const fn with_digit_cursor(mut self, place_power10: u8) -> Self {
        let top = self.max_power_10();
        self.cursor_digit = Some(if place_power10 > top {
            top
        } else {
            place_power10
        });
        self
    }

    #[inline]
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    #[inline]
    pub const fn with_prefix(mut self, prefix: &'static str) -> Self {
        self.prefix = prefix;
        self
    }

    #[inline]
    pub const fn with_suffix(mut self, suffix: &'static str) -> Self {
        self.suffix = suffix;
        self
    }

    #[inline]
    pub const fn with_buttons(mut self, show: bool) -> Self {
        self.show_buttons = show;
        self
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    pub const fn max_power_10(&self) -> u8 {
        let a = self.min.unsigned_abs();
        let b = self.max.unsigned_abs();
        let mag = if a > b { a } else { b };
        let power = if mag == 0 { 0 } else { mag.ilog10() } as u8;
        if self.decimals > power {
            self.decimals
        } else {
            power
        }
    }

    /// Index of the focused digit in visual order, when digit editing is enabled.
    pub fn active_segment(&self) -> Option<u8> {
        self.cursor_digit
            .map(|power| self.max_power_10().saturating_sub(power))
    }

    #[inline]
    const fn segment_count(&self) -> u8 {
        match self.cursor_digit {
            Some(p) => {
                let mp = self.max_power_10();
                let top = if p > mp { p } else { mp };
                top + 1
            }
            None => 1,
        }
    }

    fn effective_step(&self) -> i64 {
        if let Some(pow) = self.cursor_digit {
            let mut s = 1i64;
            for _ in 0..pow.min(9) {
                s *= 10;
            }
            s
        } else {
            i64::from(self.step.max(1))
        }
    }

    pub fn set_value(&mut self, next: i32) -> bool {
        self.set_wide_value(i64::from(next))
    }

    fn set_wide_value(&mut self, next: i64) -> bool {
        let min = i64::from(self.min);
        let max = i64::from(self.max);
        let clamped = if self.wrap && max > min {
            min + (next - min).rem_euclid(max - min + 1)
        } else {
            next.clamp(min, max)
        } as i32;
        if clamped != self.value {
            self.value = clamped;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn step_by(&mut self, delta: i32) -> bool {
        self.set_wide_value(i64::from(self.value) + i64::from(delta) * self.effective_step())
    }

    pub fn cycle_digit_cursor(&mut self, max_power: u8) -> bool {
        let top = max_power.min(self.max_power_10());
        let cur = self.cursor_digit.unwrap_or(0);
        let next = if cur == 0 || cur > top { top } else { cur - 1 };
        if self.cursor_digit == Some(next) {
            return false;
        }
        self.cursor_digit = Some(next);
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(delta) => self.step_by(i32::from(delta)),
            ActionKind::SwipeLeft if self.cursor_digit.is_some() => {
                let cur = self.cursor_digit.unwrap_or(0);
                let top = self.max_power_10().max(cur);
                let next = (cur + 1).min(top);
                if next != cur {
                    self.cursor_digit = Some(next);
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::SwipeRight if self.cursor_digit.is_some() => {
                let cur = self.cursor_digit.unwrap_or(0);
                let next = cur.saturating_sub(1);
                if next != cur {
                    self.cursor_digit = Some(next);
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::SwipeRight => self.step_by(if self.rtl { -1 } else { 1 }),
            ActionKind::SwipeLeft => self.step_by(if self.rtl { 1 } else { -1 }),
            ActionKind::Activate if self.cursor_digit.is_some() => {
                let top = self.max_power_10().max(self.cursor_digit.unwrap_or(0));
                self.cycle_digit_cursor(top)
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        let rtl = self.rtl || event.rtl;
        let scrub_dx = if rtl { -event.delta.x } else { event.delta.x };
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                self.scrub_steps = 0;
                return false;
            }
            PointerPhase::Move => {
                let target = (scrub_dx / 12).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                let diff = i32::from(target) - i32::from(self.scrub_steps);
                if diff != 0 {
                    self.scrub_steps = target;
                    return self.step_by(diff);
                }
                return false;
            }
            PointerPhase::Up => {
                let was_active = self.pointer_active;
                let had_scrub = self.scrub_steps != 0 || event.drag_exceeded_x();
                self.pointer_active = false;
                self.scrub_steps = 0;
                if was_active || had_scrub {
                    return false;
                }
            }
            PointerPhase::Down => {
                if event.drag_exceeded_x() {
                    self.pointer_active = true;
                    let target =
                        (scrub_dx / 12).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                    let steps = if target != 0 {
                        i32::from(target)
                    } else if scrub_dx > 0 {
                        1
                    } else {
                        -1
                    };
                    self.scrub_steps = steps as i16;
                    return self.step_by(steps);
                }
                self.pointer_active = true;
                self.scrub_steps = 0;
            }
        }
        let has_btns = self.show_buttons && size.width >= 76;
        let left_delta = if rtl { 1 } else { -1 };
        let right_delta = -left_delta;
        if has_btns {
            let btn_w = (size.height.clamp(16, 34)) as i32;
            if event.local.x < btn_w {
                return self.step_by(left_delta);
            }
            if event.local.x >= (size.width as i32) - btn_w {
                return self.step_by(right_delta);
            }
            if self.cursor_digit.is_some() {
                return self.cycle_digit_cursor(self.max_power_10());
            }
            false
        } else if event.local.x < (size.width as i32) / 2 {
            self.step_by(left_delta)
        } else {
            self.step_by(right_delta)
        }
    }
}

/// Declare an interactive [`spin_box`] numeric editor backed by `NodeKind::Custom`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn spin_box(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: SpinBoxState,
    width: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme
        .control_height()
        .max(crate::font_min_line_height(theme.font()).saturating_add(4));
    let mut node_props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(Length::Px(u32::from(h)))
            .bg(theme.surface_alt)
            .fg(theme.text)
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .radius(theme.shape.radius_md)
            .font(theme.font())
            .input(InputSpec::SCRUB_X.with_segments(state.segment_count()))
            .active_segment(state.active_segment())
            .mirror_rtl_actions(!state.rtl)
    };
    if state.rtl {
        node_props = node_props.dir(LayoutDir::Rtl);
    }
    ui.custom(key, node_props)?;
    #[cfg(feature = "interactive-overlays")]
    if h < 28 {
        ui.set_hit_slop(key, 6)?;
    }
    ui.set_custom_rev(key, state.revision())
}

/// Render [`SpinBoxState`] onto `WidgetCanvas` with +/- buttons, fixed-point text, and active digit cue.
pub fn paint_spin_box(
    state: SpinBoxState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width < 12 || sz.height < 10 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if (paint_state.focused && !props.focus_ring().enabled) || paint_state.editing {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    let bw = if paint_state.editing {
        2
    } else {
        props.border_width.max(1)
    };
    canvas.body_surface(Some(bg), Some(border), bw)?;

    let rtl = state.rtl || props.is_rtl();
    let has_btns = state.show_buttons && sz.width >= 76;
    let btn_w = if has_btns { sz.height.clamp(16, 34) } else { 0 };
    if has_btns {
        let icon_inset = ((btn_w.saturating_sub(12)) / 2) as i32;
        let iy = ((sz.height.saturating_sub(12)) / 2) as i32;
        let div_inset = u32::from(bw);
        let div_h = sz.height.saturating_sub(div_inset * 2);
        canvas.fill(Rect::new(btn_w as i32, div_inset as i32, 1, div_h), border)?;
        canvas.fill(
            Rect::new((sz.width - btn_w) as i32 - 1, div_inset as i32, 1, div_h),
            border,
        )?;
        let (left_icon, right_icon) = if rtl {
            (IconKind::Plus, IconKind::Minus)
        } else {
            (IconKind::Minus, IconKind::Plus)
        };
        canvas.icon(Rect::new(icon_inset, iy, 12, 12), left_icon, props.fg)?;
        canvas.icon(
            Rect::new((sz.width - btn_w) as i32 + icon_inset, iy, 12, 12),
            right_icon,
            props.fg,
        )?;
    }

    let center_x = (btn_w as i32) + 2;
    let center_w = sz.width.saturating_sub(btn_w * 2 + 4);
    let mut txt_buf = [0u8; 32];
    let text = format_decimal_digits(
        &mut txt_buf,
        state.value,
        state.decimals,
        state.prefix,
        state.suffix,
        usize::from(
            state
                .cursor_digit
                .unwrap_or(0)
                .saturating_sub(state.decimals),
        ) + 1,
    );
    let mono = canvas.is_monochrome();
    let highlight = paint_state.editing && (mono || state.cursor_digit.is_some());
    let text_col = if highlight {
        let pill = Rect::new(center_x, 2, center_w, sz.height.saturating_sub(4));
        if mono {
            canvas.fill(pill, props.accent)?;
            contrast_text_on(props.accent, bg, props.fg)
        } else {
            canvas.rounded_rect(pill, props.accent, 3, None, 0)?;
            contrast_text_on(props.accent, props.fg, bg)
        }
    } else {
        props.fg
    };
    let line_h = canvas.line_height(props.font()).min(sz.height);
    let ty = ((sz.height.saturating_sub(line_h)) / 2) as i32;
    paint_chunked_text(
        canvas,
        Rect::new(center_x, ty, center_w, line_h),
        text,
        text_col,
        props.font(),
        TextAlign::Center,
    )?;

    if let Some(pow) = state.cursor_digit
        && (paint_state.focused || paint_state.editing)
        && center_w >= 8
    {
        let prefix_len = state.prefix.len().min(text.len());
        let suffix_len = state
            .suffix
            .len()
            .min(text.len().saturating_sub(prefix_len));
        let num_end = text.len().saturating_sub(suffix_len);
        let bytes = text.as_bytes();
        let mut seen = 0u8;
        let mut digit_idx = None;
        let mut idx = num_end;
        while idx > prefix_len {
            idx -= 1;
            if bytes[idx].is_ascii_digit() {
                if seen == pow {
                    digit_idx = Some(idx);
                    break;
                }
                seen = seen.saturating_add(1);
            }
        }
        let total_w = canvas.measure_text(props.font(), text, center_w).width;
        let start_x = center_x + ((center_w.saturating_sub(total_w)) / 2) as i32;
        if let Some(di) = digit_idx {
            let pre_w = canvas
                .measure_text(props.font(), &text[..di], center_w)
                .width;
            let ch_w = canvas
                .measure_text(props.font(), &text[di..di + 1], center_w)
                .width
                .clamp(4, center_w);
            let ux = start_x + pre_w as i32;
            let uy = (ty + line_h as i32).min(sz.height as i32 - 3);
            let ul_col = if highlight {
                text_col
            } else {
                props.focus_color
            };
            canvas.fill(Rect::new(ux, uy, ch_w, 2), ul_col)?;
        }
    }

    if paint_state.editing && !has_btns && sz.width >= 36 {
        let arrow_y = (sz.height / 2) as i32;
        canvas.line(
            Point::new(3, arrow_y),
            Point::new(6, arrow_y - 3),
            text_col,
            1,
            false,
        )?;
        canvas.line(
            Point::new(3, arrow_y),
            Point::new(6, arrow_y + 3),
            text_col,
            1,
            false,
        )?;
        let rx = sz.width as i32 - 4;
        canvas.line(
            Point::new(rx, arrow_y),
            Point::new(rx - 3, arrow_y - 3),
            text_col,
            1,
            false,
        )?;
        canvas.line(
            Point::new(rx, arrow_y),
            Point::new(rx - 3, arrow_y + 3),
            text_col,
            1,
            false,
        )?;
    }
    Ok(())
}

/// Fixed-length numeric PIN / passcode input state (`N = 4` or `6`), operable by touch or rotary knob.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct PinInputState<const N: usize> {
    digits: [u8; N],
    len: u8,
    pub pending_digit: u8,
    pub masked: bool,
    pointer_active: bool,
    rev: u32,
}

impl<const N: usize> Default for PinInputState<N> {
    fn default() -> Self {
        Self::new(true)
    }
}

impl<const N: usize> PinInputState<N> {
    /// Whether committing this digit keeps the control in editing mode.
    pub fn stays_editing(&self) -> bool {
        self.pending_digit >= 10 || self.len().saturating_add(1) < N
    }

    #[inline]
    pub const fn new(masked: bool) -> Self {
        Self {
            digits: [0; N],
            len: 0,
            pending_digit: 0,
            masked,
            pointer_active: false,
            rev: 1,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        usize::from(self.len).min(N)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn is_complete(&self) -> bool {
        usize::from(self.len) >= N
    }

    #[inline]
    pub fn digits(&self) -> &[u8] {
        &self.digits[..self.len()]
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn push_digit(&mut self, digit: u8) -> bool {
        let idx = usize::from(self.len);
        if idx >= N {
            return false;
        }
        self.digits[idx] = digit % 10;
        self.len += 1;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        self.len -= 1;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.pending_digit = 0;
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    pub fn set_at(&mut self, index: usize, digit: u8) -> bool {
        if index >= N {
            return false;
        }
        self.digits[index] = digit % 10;
        if index >= usize::from(self.len) {
            self.len = (index + 1) as u8;
        }
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn step_pending(&mut self, delta: i32) -> bool {
        let cur = i32::from(self.pending_digit);
        let next = ((cur + delta.rem_euclid(11)) % 11) as u8; // 0..=9 + 10 (backspace)
        if next != self.pending_digit {
            self.pending_digit = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn commit_pending(&mut self) -> bool {
        if self.pending_digit >= 10 {
            self.backspace()
        } else {
            self.push_digit(self.pending_digit)
        }
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(delta) => self.step_pending(i32::from(delta)),
            ActionKind::Activate | ActionKind::SwipeRight => self.commit_pending(),
            ActionKind::Dismiss | ActionKind::SwipeLeft => self.backspace(),
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                return false;
            }
            PointerPhase::Move => return false,
            PointerPhase::Up => {
                if self.pointer_active {
                    self.pointer_active = false;
                    return false;
                }
            }
            PointerPhase::Down => {
                self.pointer_active = true;
            }
        }
        let Some((cell_w, gap)) = pin_cell_layout::<N>(size.width) else {
            return false;
        };
        let pin_h = if size.height >= 52 && size.width >= 96 {
            (size.height * 45 / 100).clamp(20, 34)
        } else {
            size.height
        };
        if size.height >= 52 && size.width >= 96 && event.local.y >= (pin_h + 4) as i32 {
            let strip_w = size.width;
            let key_gap = if strip_w < 140 { 1u32 } else { 2u32 };
            let key_w = (strip_w.saturating_sub(key_gap * 10)) / 11;
            if key_w == 0 || event.local.x < 0 {
                return false;
            }
            let key_stride = key_w + key_gap;
            let k_idx = ((event.local.x as u32) / key_stride).min(10);
            return if k_idx < 10 {
                self.push_digit(k_idx as u8)
            } else {
                self.backspace()
            };
        }
        let stride = cell_w + gap;
        if event.local.x < 0 {
            return false;
        }
        let lx = event.local.x as u32;
        let slot = (lx / stride) as usize;
        if slot >= N || (lx % stride) >= cell_w {
            return false;
        }
        if slot < self.len() {
            let next = (self.digits[slot] + 1) % 10;
            self.set_at(slot, next)
        } else {
            self.push_digit(self.pending_digit % 10)
        }
    }
}

#[inline]
fn pin_cell_layout<const N: usize>(width: u32) -> Option<(u32, u32)> {
    if N == 0 || width < (N as u32) * 8 {
        return None;
    }
    let gap = if width < 96 { 2u32 } else { 6u32 };
    let cell_w = ((width.saturating_sub(gap * (N as u32 - 1))) / (N as u32)).max(6);
    Some((cell_w, gap))
}

/// Segmented PIN/passcode entry control with optional explicit pixel height.
#[derive(Clone, Copy, Debug)]
pub struct PinInput<'a, const N: usize> {
    pub state: &'a PinInputState<N>,
    pub width: Length,
    pub height: Option<u16>,
}

impl<'a, const N: usize> PinInput<'a, N> {
    #[inline]
    pub const fn new(state: &'a PinInputState<N>, width: Length) -> Self {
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
        let min_h = crate::font_min_line_height(theme.font()).saturating_add(4);
        let h = self
            .height
            .unwrap_or_else(|| theme.control_height())
            .max(min_h);
        let segs = N.clamp(1, 16) as u8;
        let active_seg = self.state.len().min(usize::from(segs.saturating_sub(1))) as u8;
        ui.custom(
            key,
            NodeProps {
                focus_color: theme.focus,
                focus_ring: FocusRingStyle::OFF,
                monochrome: Some(theme.is_monochrome()),
                ..NodeProps::new()
                    .width(self.width)
                    .height(Length::Px(u32::from(h)))
                    .bg(theme.surface_alt)
                    .fg(theme.text)
                    .border(theme.border, theme.shape.border_width.max(1))
                    .accent(theme.accent)
                    .radius(theme.shape.radius_md)
                    .font(theme.font())
                    .input(InputSpec::SCRUB_X.with_segments(segs))
                    .active_segment(Some(active_seg))
                    .stay_editing_on_activate(self.state.stays_editing())
            },
        )?;
        #[cfg(feature = "interactive-overlays")]
        if h < 28 {
            ui.set_hit_slop(key, 6)?;
        }
        ui.set_custom_rev(key, self.state.revision())
    }
}

pub fn paint_pin_input<const N: usize>(
    state: &PinInputState<N>,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_pin_input_with_caption(state, FontId::Small12, props, paint_state, canvas)
}

/// Paint [`PinInputState`] with an explicit caption font for the touch keypad strip.
pub fn paint_pin_input_with_caption<const N: usize>(
    state: &PinInputState<N>,
    caption_font: FontId,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let Some((cell_w, gap)) = pin_cell_layout::<N>(sz.width) else {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.body_surface(props.bg(), props.border_color(), 1)?;
        }
        return Ok(());
    };
    let show_strip = sz.height >= 52 && sz.width >= 96;
    let cell_h = if show_strip {
        (sz.height * 45 / 100).clamp(20, 34)
    } else {
        sz.height
    };
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let mono = canvas.is_monochrome();
    let cursor = state.len();

    for i in 0..N {
        let x = (i as i32) * ((cell_w + gap) as i32);
        let is_cur = (paint_state.focused || paint_state.editing) && i == cursor.min(N - 1);
        let filled = i < cursor;
        let fill_col = if is_cur && paint_state.editing && mono {
            props.accent
        } else {
            bg
        };
        let border_col = if is_cur {
            props.focus_color
        } else if filled {
            props.accent
        } else {
            props.border_color().unwrap_or(props.fg)
        };
        canvas.rounded_rect(
            Rect::new(x, 0, cell_w, cell_h),
            fill_col,
            props.radius.min(6),
            Some(border_col),
            if is_cur { 2 } else { 1 },
        )?;
        let ink = contrast_text_on(fill_col, props.fg, bg);
        if filled {
            if state.masked {
                let cx = x + (cell_w / 2) as i32;
                let cy = (cell_h / 2) as i32;
                let r = ((cell_w.min(cell_h)) / 6).clamp(2, 5) as u16;
                canvas.circle(Point::new(cx, cy), r, Some(ink), None, 0)?;
            } else {
                let d_ch = [b'0' + (state.digits[i] % 10)];
                let s = core::str::from_utf8(&d_ch).unwrap_or("0");
                let lh = canvas.line_height(props.font()).min(cell_h);
                let ty = ((cell_h.saturating_sub(lh)) / 2) as i32;
                canvas.text(
                    Rect::new(x, ty, cell_w, lh),
                    s,
                    ink,
                    props.font(),
                    TextAlign::Center,
                )?;
            }
        } else if is_cur && paint_state.editing {
            let sym = if state.pending_digit >= 10 {
                "<"
            } else {
                let b = [b'0' + (state.pending_digit % 10)];
                return_digit_or_sym(canvas, x, cell_w, cell_h, b[0], ink, props.font())?;
                continue;
            };
            let lh = canvas.line_height(props.font()).min(cell_h);
            let ty = ((cell_h.saturating_sub(lh)) / 2) as i32;
            canvas.text(
                Rect::new(x, ty, cell_w, lh),
                sym,
                ink,
                props.font(),
                TextAlign::Center,
            )?;
        }
    }
    if show_strip {
        let strip_y = (cell_h + 4) as i32;
        let strip_h = sz.height.saturating_sub(cell_h + 4);
        let key_gap = if sz.width < 140 { 1u32 } else { 2u32 };
        let key_w = ((sz.width.saturating_sub(key_gap * 10)) / 11).max(6);
        let key_lh = canvas.line_height(caption_font).min(strip_h);
        let key_ty = strip_y + ((strip_h.saturating_sub(key_lh)) / 2) as i32;
        const STRIP_LABELS: [&str; 11] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "<"];
        for (idx, &lbl) in STRIP_LABELS.iter().enumerate() {
            let kx = (idx as i32) * ((key_w + key_gap) as i32);
            canvas.rounded_rect(
                Rect::new(kx, strip_y, key_w, strip_h),
                bg,
                props.radius.min(4),
                Some(props.border_color().unwrap_or(props.fg)),
                1,
            )?;
            canvas.text(
                Rect::new(kx, key_ty, key_w, key_lh),
                lbl,
                props.fg,
                caption_font,
                TextAlign::Center,
            )?;
        }
    }
    Ok(())
}

fn return_digit_or_sym(
    canvas: &mut WidgetCanvas<'_>,
    x: i32,
    w: u32,
    h: u32,
    ch: u8,
    color: Rgb565,
    font: FontId,
) -> Result<(), BuildError> {
    let arr = [ch];
    let s = core::str::from_utf8(&arr).unwrap_or("0");
    let lh = canvas.line_height(font).min(h);
    let ty = ((h.saturating_sub(lh)) / 2) as i32;
    canvas.text(Rect::new(x, ty, w, lh), s, color, font, TextAlign::Center)
}

/// Four-octet IPv4 address editor with per-octet segment selection (`touch` + `rotary`).
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct Ipv4InputState {
    pub octets: [u8; 4],
    pub active_octet: u8,
    pointer_active: bool,
    rev: u32,
}

impl Default for Ipv4InputState {
    fn default() -> Self {
        Self::new([192, 168, 1, 100])
    }
}

impl Ipv4InputState {
    /// Selected input segment in the rendered control.
    pub fn active_segment(&self) -> u8 {
        self.active_octet.min(3)
    }

    #[inline]
    pub const fn new(octets: [u8; 4]) -> Self {
        Self {
            octets,
            active_octet: 0,
            pointer_active: false,
            rev: 1,
        }
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn select_octet(&mut self, index: u8) -> bool {
        let idx = index.min(3);
        if idx != self.active_octet {
            self.active_octet = idx;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn step(&mut self, delta: i32) -> bool {
        let idx = usize::from(self.active_octet.min(3));
        let next = self.octets[idx].wrapping_add(delta as u8);
        if next != self.octets[idx] {
            self.octets[idx] = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn advance_octet(&mut self) -> bool {
        let next = (self.active_octet + 1) % 4;
        self.active_octet = next;
        self.rev = self.rev.wrapping_add(1).max(1);
        next != 0
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => self.step(i32::from(d)),
            ActionKind::SwipeRight => self.select_octet((self.active_octet + 1).min(3)),
            ActionKind::SwipeLeft => self.select_octet(self.active_octet.saturating_sub(1)),
            ActionKind::Activate => {
                self.advance_octet();
                true
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                return false;
            }
            PointerPhase::Move => return false,
            PointerPhase::Up => {
                if self.pointer_active {
                    self.pointer_active = false;
                    return false;
                }
            }
            PointerPhase::Down => {
                self.pointer_active = true;
            }
        }
        if size.width == 0 {
            return false;
        }
        let pad_x = (size.width / 32).clamp(3, 6) as i32;
        let inner_w = size.width.saturating_sub((pad_x as u32) * 2);
        let seg_w = (inner_w / 4).max(10) as i32;
        let seg = ((event.local.x - pad_x).max(0) / seg_w).clamp(0, 3) as u8;
        if seg != self.active_octet {
            self.select_octet(seg)
        } else if event.local.y < (size.height as i32) / 2 {
            self.step(1)
        } else {
            self.step(-1)
        }
    }
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn ipv4_input(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: Ipv4InputState,
    width: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme
        .control_height()
        .max(crate::font_min_line_height(theme.font()).saturating_add(4));
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .width(width)
                .height(Length::Px(u32::from(h)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .border(theme.border, theme.shape.border_width.max(1))
                .accent(theme.accent)
                .radius(theme.shape.radius_md)
                .font(theme.font())
                .input(InputSpec::SCRUB_X.with_segments(4))
                .active_segment(Some(state.active_segment()))
        },
    )?;
    #[cfg(feature = "interactive-overlays")]
    if h < 28 {
        ui.set_hit_slop(key, 6)?;
    }
    ui.set_custom_rev(key, state.revision())
}

pub fn paint_ipv4_input(
    state: Ipv4InputState,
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
    if sz.width < 48 || sz.height < 12 {
        if sz.width >= 8 && sz.height >= 8 {
            canvas.body_surface(Some(bg), Some(border), 1)?;
            if sz.width >= 20 && sz.height >= 12 {
                let lh = canvas.line_height(props.font()).min(sz.height);
                let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
                let mut compact = [0u8; 4];
                let mut cp = 0usize;
                push_u32_dec(&mut compact, &mut cp, u32::from(state.octets[0]), 1);
                let s = core::str::from_utf8(&compact[..cp]).unwrap_or("0");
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

    let pad_x = (sz.width / 32).clamp(3, 6) as i32;
    let inner_x = pad_x;
    let inner_w = sz.width.saturating_sub((pad_x as u32) * 2);
    let seg_w = (inner_w / 4).max(10);
    let pill_r = props.radius.saturating_sub(2).clamp(2, 6);
    let line_h = canvas
        .line_height(props.font())
        .min(sz.height.saturating_sub(2));
    let ty = ((sz.height.saturating_sub(line_h)) / 2) as i32;

    for (i, &oct) in state.octets.iter().enumerate() {
        let sx = inner_x + (i as i32) * (seg_w as i32);
        let active = (paint_state.focused || paint_state.editing)
            && usize::from(state.active_octet.min(3)) == i;
        let seg_fg = if active {
            canvas.rounded_rect(
                Rect::new(sx, 2, seg_w.saturating_sub(2), sz.height.saturating_sub(4)),
                props.accent,
                pill_r,
                None,
                0,
            )?;
            contrast_text_on(props.accent, props.fg, bg)
        } else {
            props.fg
        };
        let mut buf = [0u8; 4];
        let mut p = 0usize;
        push_u32_dec(&mut buf, &mut p, u32::from(oct), 1);
        let txt = core::str::from_utf8(&buf[..p]).unwrap_or("0");
        canvas.text(
            Rect::new(sx, ty, seg_w.saturating_sub(2), line_h),
            txt,
            seg_fg,
            props.font(),
            TextAlign::Center,
        )?;
        if i < 3 {
            let dx = sx + (seg_w as i32) - 2;
            canvas.fill(Rect::new(dx, (sz.height as i32) - 6, 2, 2), props.fg)?;
        }
    }
    Ok(())
}

/// Fixed-width hexadecimal register editor (`2`, `4`, or `8` nibbles, formatted `0x...`).
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct HexInputState {
    pub value: u32,
    pub nibbles: u8,
    pub active_nibble: u8,
    pointer_active: bool,
    rev: u32,
}

impl Default for HexInputState {
    fn default() -> Self {
        Self::new(0x1A2F, 4)
    }
}

impl HexInputState {
    #[inline]
    pub const fn new(value: u32, nibbles: u8) -> Self {
        let n = if nibbles <= 2 {
            2
        } else if nibbles <= 4 {
            4
        } else {
            8
        };
        let mask = if n == 8 {
            u32::MAX
        } else {
            (1u32 << (n * 4)) - 1
        };
        Self {
            value: value & mask,
            nibbles: n,
            active_nibble: 0,
            pointer_active: false,
            rev: 1,
        }
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn step_active_nibble(&mut self, delta: i32) -> bool {
        let idx = self.active_nibble.min(self.nibbles - 1);
        let shift = u32::from(self.nibbles - 1 - idx) * 4;
        let cur = ((self.value >> shift) & 0x0F) as i32;
        let next = (cur.wrapping_add(delta) & 0x0f) as u32;
        if next != cur as u32 {
            self.value = (self.value & !(0x0Fu32 << shift)) | (next << shift);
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
            ActionKind::Adjust(d) => self.step_active_nibble(i32::from(d)),
            ActionKind::SwipeRight => {
                let next = (self.active_nibble + 1).min(self.nibbles.saturating_sub(1));
                if next != self.active_nibble {
                    self.active_nibble = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::SwipeLeft => {
                let next = self.active_nibble.saturating_sub(1);
                if next != self.active_nibble {
                    self.active_nibble = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::Activate => {
                self.active_nibble = (self.active_nibble + 1) % self.nibbles;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        match event.phase {
            PointerPhase::Cancel => {
                self.pointer_active = false;
                return false;
            }
            PointerPhase::Move => return false,
            PointerPhase::Up => {
                if self.pointer_active {
                    self.pointer_active = false;
                    return false;
                }
            }
            PointerPhase::Down => {
                self.pointer_active = true;
            }
        }
        let Some((x0, cell_w)) = hex_cell_layout(size.width, self.nibbles) else {
            return false;
        };
        let nib_x0 = x0 + (cell_w * 2) as i32;
        let nib_end = nib_x0 + (cell_w * u32::from(self.nibbles)) as i32;
        if event.local.x < nib_x0 || event.local.x >= nib_end {
            return false;
        }
        let rel = event.local.x - nib_x0;
        let idx = (rel as u32 / cell_w).min(u32::from(self.nibbles.saturating_sub(1))) as u8;
        if idx != self.active_nibble {
            self.active_nibble = idx;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else if event.local.y < (size.height as i32) / 2 {
            self.step_active_nibble(1)
        } else {
            self.step_active_nibble(-1)
        }
    }
}

#[inline]
fn hex_cell_layout(width: u32, nibbles: u8) -> Option<(i32, u32)> {
    if width <= 8 || nibbles == 0 {
        return None;
    }
    let pad_x = (width / 16).clamp(4, 6);
    let total_chars = 2 + usize::from(nibbles);
    let cell_w = ((width.saturating_sub(pad_x * 2)) / (total_chars as u32)).max(6);
    let x0 =
        pad_x as i32 + ((width.saturating_sub(pad_x * 2 + cell_w * total_chars as u32)) / 2) as i32;
    Some((x0, cell_w))
}

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn hex_input(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: HexInputState,
    width: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme
        .control_height()
        .max(crate::font_min_line_height(theme.font()).saturating_add(4));
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .width(width)
                .height(Length::Px(u32::from(h)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .border(theme.border, theme.shape.border_width.max(1))
                .accent(theme.accent)
                .radius(theme.shape.radius_md)
                .font(theme.font())
                .input(InputSpec::SCRUB_X.with_segments(state.nibbles))
                .active_segment(Some(
                    state.active_nibble.min(state.nibbles.saturating_sub(1)),
                ))
        },
    )?;
    #[cfg(feature = "interactive-overlays")]
    if h < 28 {
        ui.set_hit_slop(key, 6)?;
    }
    ui.set_custom_rev(key, state.revision())
}

pub fn paint_hex_input(
    state: HexInputState,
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
    canvas.body_surface(
        Some(bg),
        Some(border),
        if paint_state.editing { 2 } else { 1 },
    )?;

    let Some((x0, cell_w)) = hex_cell_layout(sz.width, state.nibbles) else {
        return Ok(());
    };
    let pill_r = props.radius.saturating_sub(2).clamp(2, 5);
    let lh = canvas.line_height(props.font()).min(sz.height);
    let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
    let prefix_col = if canvas.is_monochrome() {
        props.fg
    } else {
        mix_rgb565(bg, props.fg, 175)
    };
    canvas.text(
        Rect::new(x0, ty, cell_w * 2, lh),
        "0x",
        prefix_col,
        props.font(),
        TextAlign::Center,
    )?;

    const HEX_DIGITS: [u8; 16] = *b"0123456789ABCDEF";
    for i in 0..state.nibbles {
        let shift = u32::from(state.nibbles - 1 - i) * 4;
        let nib = ((state.value >> shift) & 0x0F) as usize;
        let nx = x0 + ((2 + i as u32) * cell_w) as i32;
        let active = (paint_state.focused || paint_state.editing) && i == state.active_nibble;
        let fg = if active {
            canvas.rounded_rect(
                Rect::new(nx, 2, cell_w, sz.height.saturating_sub(4)),
                props.accent,
                pill_r,
                None,
                0,
            )?;
            contrast_text_on(props.accent, props.fg, bg)
        } else {
            props.fg
        };
        let b = [HEX_DIGITS[nib]];
        let s = core::str::from_utf8(&b).unwrap_or("0");
        canvas.text(
            Rect::new(nx, ty, cell_w, lh),
            s,
            fg,
            props.font(),
            TextAlign::Center,
        )?;
    }
    Ok(())
}

/// Dual-thumb bounded `[low..=high]` range slider state (`touch` + `rotary`).
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct RangeSliderState {
    pub low: i16,
    pub high: i16,
    pub min: i16,
    pub max: i16,
    pub step: i16,
    /// `0` edits low thumb, `1` edits high thumb.
    pub active_thumb: u8,
    rtl: bool,
    pointer_active: bool,
    rev: u32,
}

impl Default for RangeSliderState {
    fn default() -> Self {
        Self::new(25, 75, 0, 100, 5)
    }
}

impl RangeSliderState {
    /// Selected input segment in the rendered control.
    pub fn active_segment(&self) -> u8 {
        self.active_thumb.min(1)
    }

    #[inline]
    pub const fn new(low: i16, high: i16, min: i16, max: i16, step: i16) -> Self {
        let lo_bound = if min <= max { min } else { max };
        let hi_bound = if min <= max { max } else { min };
        let a = if low < lo_bound {
            lo_bound
        } else if low > hi_bound {
            hi_bound
        } else {
            low
        };
        let b = if high < a {
            a
        } else if high > hi_bound {
            hi_bound
        } else {
            high
        };
        Self {
            low: a,
            high: b,
            min: lo_bound,
            max: hi_bound,
            step: if step <= 0 { 1 } else { step },
            active_thumb: 0,
            rtl: false,
            pointer_active: false,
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
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    pub fn set_low(&mut self, next: i16) -> bool {
        let v = next.clamp(self.min, self.high);
        if v != self.low {
            self.low = v;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn set_high(&mut self, next: i16) -> bool {
        let v = next.clamp(self.low, self.max);
        if v != self.high {
            self.high = v;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn step_active(&mut self, delta: i32) -> bool {
        let value = if self.active_thumb == 0 {
            self.low
        } else {
            self.high
        };
        let next =
            liuli::core::input::advance_stepped_value(self.min, self.max, self.step, value, delta);
        if self.active_thumb == 0 {
            self.set_low(next)
        } else {
            self.set_high(next)
        }
    }

    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Activate if self.pointer_active => {
                self.pointer_active = false;
                false
            }
            ActionKind::Adjust(d) => self.step_active(i32::from(d)),
            ActionKind::SwipeLeft => {
                let target = u8::from(self.rtl);
                if self.active_thumb != target {
                    self.active_thumb = target;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::SwipeRight => {
                let target = u8::from(!self.rtl);
                if self.active_thumb != target {
                    self.active_thumb = target;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            ActionKind::Activate => {
                self.active_thumb ^= 1;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            _ => false,
        }
    }

    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        if size.width <= 12 || self.min >= self.max {
            return false;
        }
        let rtl = self.rtl || event.rtl;
        let parts = RangeSliderParts::from_state(self);
        let select_and_move = |this: &mut Self, lx: i32| -> bool {
            let parts = RangeSliderParts::from_state(this);
            let x_lo = parts.x_of(size, rtl, this.low);
            let x_hi = parts.x_of(size, rtl, this.high);
            let d_lo = (lx - x_lo).abs();
            let d_hi = (lx - x_hi).abs();
            this.active_thumb = if d_lo == d_hi {
                u8::from(if rtl { lx <= x_hi } else { lx >= x_hi })
            } else if d_lo < d_hi {
                0
            } else {
                1
            };
            let v = parts.value_from_x(size, rtl, lx);
            let _ = if this.active_thumb == 0 {
                this.set_low(v)
            } else {
                this.set_high(v)
            };
            this.rev = this.rev.wrapping_add(1).max(1);
            true
        };

        match event.phase {
            PointerPhase::Down => {
                self.pointer_active = true;
                select_and_move(self, event.local.x)
            }
            PointerPhase::Move => {
                let v = parts.value_from_x(size, rtl, event.local.x);
                if self.low == self.high {
                    if v < self.low {
                        self.active_thumb = 0;
                    } else if v > self.high {
                        self.active_thumb = 1;
                    }
                }
                if self.active_thumb == 0 {
                    self.set_low(v)
                } else {
                    self.set_high(v)
                }
            }
            PointerPhase::Up => {
                if self.pointer_active {
                    self.pointer_active = false;
                    false
                } else {
                    select_and_move(self, event.local.x)
                }
            }
            PointerPhase::Cancel => {
                self.pointer_active = false;
                false
            }
        }
    }
}

/// Shared [`WidgetParts`] geometry for [`RangeSliderState`] hit-testing and [`paint_range_slider`].
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
struct RangeSliderParts {
    min: i16,
    max: i16,
    step: i16,
    low: i16,
    high: i16,
    pad_x: u16,
}

impl RangeSliderParts {
    const TRACK: PartId = PartId(0);
    const SELECTED: PartId = PartId(1);
    const LOW_THUMB: PartId = PartId(2);
    const HIGH_THUMB: PartId = PartId(3);
    const DEFAULT_PAD_X: u16 = 8;

    #[inline]
    const fn from_state(state: &RangeSliderState) -> Self {
        Self {
            min: state.min,
            max: state.max,
            step: state.step,
            low: state.low,
            high: state.high,
            pad_x: Self::DEFAULT_PAD_X,
        }
    }

    #[inline]
    fn track_w(&self, width: u32) -> i32 {
        (width as i32 - i32::from(self.pad_x) * 2).max(1)
    }

    #[inline]
    fn x_of(&self, size: Size, rtl: bool, v: i16) -> i32 {
        let pad = i32::from(self.pad_x);
        let track_w = self.track_w(size.width);
        let span = (i32::from(self.max) - i32::from(self.min)).max(1) as u32;
        let rel = (i32::from(v.clamp(self.min, self.max)) - i32::from(self.min)) as u32;
        let px = ((rel * (track_w as u32).min(u16::MAX as u32)) / span) as i32;
        if rtl { pad + track_w - px } else { pad + px }
    }

    #[inline]
    fn value_from_x(&self, size: Size, rtl: bool, lx: i32) -> i16 {
        liuli::core::input::map_linear_x_value(
            lx,
            size.width,
            u32::from(self.pad_x),
            self.min,
            self.max,
            self.step,
            rtl,
        )
    }

    #[inline]
    fn thumb_radius(height: u32) -> u16 {
        ((height / 2).saturating_sub(2)).clamp(4, 8) as u16
    }
}

impl WidgetParts for RangeSliderParts {
    fn resolve_parts(&self, size: Size, rtl: bool, out: &mut PartSlots<'_>) {
        let pad = i32::from(self.pad_x);
        let track_w = self.track_w(size.width) as u32;
        let track_h = (size.height / 5).clamp(4, 8);
        let cy = (size.height / 2) as i32;
        let ty = cy - (track_h / 2) as i32;
        let _ = out.push(Self::TRACK, Rect::new(pad, ty, track_w, track_h));

        let lx = self.x_of(size, rtl, self.low);
        let hx = self.x_of(size, rtl, self.high);
        let (sel_x, sel_w) = if rtl {
            let rx = hx.min(lx);
            (rx, ((lx - hx).max(0) as u32).max(2))
        } else {
            let rx = hx.max(lx);
            (lx, ((rx - lx) as u32).max(2))
        };
        let _ = out.push(Self::SELECTED, Rect::new(sel_x, ty, sel_w, track_h));

        let thumb_r = i32::from(Self::thumb_radius(size.height));
        let thumb_d = (thumb_r * 2) as u32;
        let _ = out.push(
            Self::LOW_THUMB,
            Rect::new(lx - thumb_r, cy - thumb_r, thumb_d, thumb_d),
        );
        let _ = out.push(
            Self::HIGH_THUMB,
            Rect::new(hx - thumb_r, cy - thumb_r, thumb_d, thumb_d),
        );
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_slider_row(
    _props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let h = intrinsic_text_height(measurer, font, 1, 6);
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
static RANGE_SLIDER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_slider_row),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static RANGE_SLIDER_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&RANGE_SLIDER_BEHAVIOR);

#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn range_slider(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: RangeSliderState,
    width: Length,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let ctrl_h = theme.control_height();
    let h = ctrl_h.max(crate::font_min_line_height(theme.font()).saturating_add(4));
    let h_len = if ctrl_h == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(h))
    };
    let mut node_props = NodeProps {
        focus_color: theme.focus,
        focus_ring: FocusRingStyle::OFF,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(h_len)
            .bg(theme.surface_alt)
            .fg(theme.knob_or_text())
            .border(theme.border, theme.shape.border_width.max(1))
            .accent(theme.accent)
            .font(theme.font())
            .input(InputSpec::SCRUB_X.with_segments(2))
            .active_segment(Some(state.active_segment()))
            .mirror_rtl_actions(!state.rtl)
    };
    #[cfg(feature = "widget-behaviors")]
    {
        node_props = node_props.geometry(&RANGE_SLIDER_GEOMETRY);
    }
    if state.rtl {
        node_props = node_props.dir(LayoutDir::Rtl);
    }
    ui.custom(key, node_props)?;
    #[cfg(feature = "interactive-overlays")]
    if h < 28 {
        ui.set_hit_slop(key, 6)?;
    }
    ui.set_custom_rev(key, state.revision())
}

pub fn paint_range_slider(
    state: RangeSliderState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width < 16 || sz.height < 10 {
        return Ok(());
    }
    let rtl = state.rtl || props.is_rtl();
    let parts = RangeSliderParts::from_state(&state);
    let part_map = PartMap::<4>::resolve(&parts, sz, rtl);
    let track_r = part_map.rect(RangeSliderParts::TRACK).unwrap_or(Rect::ZERO);
    let sel_r = part_map
        .rect(RangeSliderParts::SELECTED)
        .unwrap_or(Rect::ZERO);
    let lo_r = part_map
        .rect(RangeSliderParts::LOW_THUMB)
        .unwrap_or(Rect::ZERO);
    let hi_r = part_map
        .rect(RangeSliderParts::HIGH_THUMB)
        .unwrap_or(Rect::ZERO);
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let mono = canvas.is_monochrome();

    canvas.rounded_rect(
        track_r,
        bg,
        (track_r.h / 2) as u8,
        Some(props.border_color().unwrap_or(props.fg)),
        1,
    )?;
    canvas.fill(sel_r, props.accent)?;

    let cy = (sz.height / 2) as i32;
    let lx = lo_r.x + (lo_r.w as i32) / 2;
    let hx = hi_r.x + (hi_r.w as i32) / 2;
    let thumb_r = RangeSliderParts::thumb_radius(sz.height);
    let order = if state.active_thumb == 0 {
        [(1u8, hx), (0u8, lx)]
    } else {
        [(0u8, lx), (1u8, hx)]
    };
    for (idx, tx) in order {
        let active = (paint_state.focused || paint_state.editing) && state.active_thumb == idx;
        let fill = if mono && !active { bg } else { props.fg };
        let mut border = if active {
            props.focus_color
        } else {
            props.accent
        };
        let mut border_w = if active { 2 } else { 1 };
        if !mono && crate::tokens::contrast_ratio_x10(fill, border) < 30 {
            border = contrast_text_on(fill, bg, Rgb565::new(0, 0, 0));
            border_w = 2;
        }
        canvas.circle(
            Point::new(tx, cy),
            thumb_r,
            Some(fill),
            Some(border),
            border_w,
        )?;
    }
    Ok(())
}

#[cfg(feature = "widget-behaviors")]
fn paint_color_temp_slider_behavior(
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_color_temp_slider(props, paint_state, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
fn color_temp_slider_on_pointer_behavior(
    props: &StoredProps,
    ev: PointerEvent,
) -> Option<ActionKind> {
    if !matches!(
        ev.phase,
        PointerPhase::Down | PointerPhase::Move | PointerPhase::Up
    ) {
        return None;
    }
    let rtl = props.is_rtl();
    let pad = 6i32;
    let readout_w = if ev.size.width >= 96 { 48u32 } else { 0 };
    let bar_w = ev
        .size
        .width
        .saturating_sub(readout_w + (pad as u32) * 2)
        .max(12) as i32;
    let bar_x = if rtl && readout_w > 0 {
        pad + readout_w as i32 + 4
    } else {
        pad
    };
    let in_readout = if rtl {
        readout_w > 0 && ev.local.x < bar_x - 4
    } else {
        readout_w > 0 && ev.local.x > pad + bar_w + 8
    };
    if in_readout && !ev.drag_exceeded_x() {
        return if ev.phase == PointerPhase::Up {
            let next = props
                .value
                .saturating_add(props.step.max(100))
                .clamp(props.min, props.max.max(props.min));
            Some(ActionKind::SetValue(next))
        } else {
            None
        };
    }
    Some(ActionKind::SetValue(
        liuli::core::input::map_linear_x_value(
            ev.local.x - bar_x,
            bar_w as u32,
            0,
            props.min,
            props.max,
            props.step,
            rtl,
        ),
    ))
}

#[cfg(feature = "widget-behaviors")]
static COLOR_TEMP_SLIDER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_slider_row),
    layout: None,
    paint: Some(paint_color_temp_slider_behavior),
    on_pointer: Some(color_temp_slider_on_pointer_behavior),
};

#[cfg(feature = "widget-behaviors")]
static COLOR_TEMP_SLIDER_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&COLOR_TEMP_SLIDER_BEHAVIOR);

/// Declare a Kelvin color-temperature slider (`min_k..=max_k`, e.g. `2700..=6500`).
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn color_temp_slider(
    ui: &mut Children<'_, '_>,
    key: Key,
    kelvin: i16,
    min_k: i16,
    max_k: i16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let ctrl_h = theme.control_height();
    let h = ctrl_h.max(crate::font_min_line_height(theme.font()).saturating_add(4));
    let h_len = if ctrl_h == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(h))
    };
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            #[cfg(feature = "widget-behaviors")]
            geometry: Some(&COLOR_TEMP_SLIDER_GEOMETRY),
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .width(Length::Fill(1))
                .height(h_len)
                .bg(theme.surface_alt)
                .fg(theme.text)
                .border(theme.border, theme.shape.border_width.max(1))
                .accent(theme.accent)
                .font(theme.font())
                .range(min_k, max_k, 100)
                .ranged_value(true)
                .value(kelvin.clamp(min_k, max_k.max(min_k)))
                .input(InputSpec::SCRUB_X)
                .state_motion(theme.motion.state(MotionState::Value, None))
        },
    )
}

/// Paint a warm-to-cool Kelvin color-temperature bar with stippled monochrome degradation and readout.
pub fn paint_color_temp_slider(
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_color_temp_slider_with_caption(FontId::Small12, props, paint_state, canvas)
}

/// Paint a warm-to-cool Kelvin color-temperature bar with an explicit readout caption font.
pub fn paint_color_temp_slider_with_caption(
    caption_font: FontId,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    if sz.width < 24 || sz.height < 12 {
        if sz.width >= 6 && sz.height >= 6 {
            canvas.body_surface(Some(bg), props.border_color(), 1)?;
        }
        return Ok(());
    }
    let rtl = props.is_rtl();
    let readout_w = if sz.width >= 96 { 48u32 } else { 0 };
    let pad = 6i32;
    let bar_w = sz
        .width
        .saturating_sub(readout_w + (pad as u32) * 2)
        .max(12);
    let bar_x = if rtl && readout_w > 0 {
        pad + readout_w as i32 + 4
    } else {
        pad
    };
    let bar_h = (sz.height / 2).clamp(8, 16);
    let bar_y = ((sz.height.saturating_sub(bar_h)) / 2) as i32;
    let mono = canvas.is_monochrome();

    if mono {
        let half = bar_w / 2;
        canvas.rounded_rect(
            Rect::new(bar_x, bar_y, bar_w, bar_h),
            bg,
            3,
            Some(props.fg),
            1,
        )?;
        let (warm_pat, cool_pat) = if rtl {
            (
                FillPattern::DiagSlash { step: 4 },
                FillPattern::SparseDots { step: 4 },
            )
        } else {
            (
                FillPattern::SparseDots { step: 4 },
                FillPattern::DiagSlash { step: 4 },
            )
        };
        fill_pattern_rect(
            canvas,
            Rect::new(
                bar_x + 1,
                bar_y + 1,
                half.saturating_sub(1),
                bar_h.saturating_sub(2),
            ),
            warm_pat,
            props.fg,
            None,
        )?;
        fill_pattern_rect(
            canvas,
            Rect::new(
                bar_x + half as i32,
                bar_y + 1,
                (bar_w - half).saturating_sub(1),
                bar_h.saturating_sub(2),
            ),
            cool_pat,
            props.fg,
            None,
        )?;
    } else {
        let half = bar_w / 2;
        let warm = Rgb565::new(31, 38, 8);
        let neutral = Rgb565::new(31, 61, 29);
        let cool = Rgb565::new(18, 52, 31);
        let (left_start, right_end) = if rtl { (cool, warm) } else { (warm, cool) };
        let left_clip = Rect::new(bar_x, bar_y, half.max(1), bar_h);
        if canvas.push_clip(left_clip) {
            let res = canvas.gradient_rect(
                Rect::new(bar_x, bar_y, (half + 3).min(bar_w).max(1), bar_h),
                left_start,
                neutral,
                GRADIENT_HORIZONTAL,
                3,
            );
            canvas.pop_clip();
            res?;
        }
        let right_w = bar_w.saturating_sub(half);
        let right_clip = Rect::new(bar_x + half as i32, bar_y, right_w, bar_h);
        if right_w > 0 && canvas.push_clip(right_clip) {
            let overlap = 3.min(half);
            let res = canvas.gradient_rect(
                Rect::new(
                    bar_x + half as i32 - overlap as i32,
                    bar_y,
                    right_w + overlap,
                    bar_h,
                ),
                neutral,
                right_end,
                GRADIENT_HORIZONTAL,
                3,
            );
            canvas.pop_clip();
            res?;
        }
        canvas.stroke_rounded_rect(
            Rect::new(bar_x, bar_y, bar_w, bar_h),
            props.border_color().unwrap_or(props.fg),
            1,
            3,
        )?;
    }

    let offset = if props.has_state_motion() {
        let p = paint_state.anim_progress.clamp(0, 1000) as u32;
        ((p * bar_w.min(u16::MAX as u32) + 500) / 1000) as i32
    } else {
        let span = u32::from(props.max.abs_diff(props.min)).max(1);
        let rel = u32::from(
            props
                .value
                .clamp(props.min, props.max.max(props.min))
                .abs_diff(props.min),
        );
        ((rel * bar_w.min(u16::MAX as u32)) / span) as i32
    };
    let tx = if rtl {
        bar_x + bar_w as i32 - offset
    } else {
        bar_x + offset
    };
    let cy = (sz.height / 2) as i32;
    let r = ((sz.height / 2).saturating_sub(2)).clamp(4, 8) as u16;
    canvas.circle(
        Point::new(tx, cy),
        r,
        Some(if paint_state.editing {
            props.focus_color
        } else {
            props.fg
        }),
        Some(bg),
        2,
    )?;

    if readout_w > 0 {
        let mut buf = [0u8; 10];
        let s = format_fixed_decimal(&mut buf, props.value as i32, 0, "", "K");
        let lh = canvas.line_height(caption_font).min(sz.height);
        let ty = ((sz.height.saturating_sub(lh)) / 2) as i32;
        let rx = if rtl { 2 } else { bar_x + bar_w as i32 + 4 };
        canvas.text(
            Rect::new(rx, ty, readout_w, lh),
            s,
            props.fg,
            caption_font,
            if rtl {
                TextAlign::Start
            } else {
                TextAlign::End
            },
        )?;
    }
    Ok(())
}

trait ThemeKnobExt {
    fn knob_or_text(self) -> Rgb565;
}

impl ThemeKnobExt for Theme {
    #[inline]
    fn knob_or_text(self) -> Rgb565 {
        if self.is_monochrome() {
            self.text
        } else {
            self.colors.knob
        }
    }
}
