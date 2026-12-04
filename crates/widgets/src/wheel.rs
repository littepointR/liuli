//! Shared wheel-picker geometry, drag/fling kinematics, and painting helpers.

use liuli::prelude::*;

/// Check whether `size` has enough width and height for a 3-row rolling wheel instead of an inline strip.
#[inline]
pub(crate) const fn is_roller_picker(size: Size, min_w: u32) -> bool {
    size.height >= 54 && size.width >= min_w
}

/// Shared [`WidgetParts`] layout for 1-to-3-column rolling wheels and inline segmented pickers.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub(crate) struct WheelParts {
    pub cols: u8,
    pub weights: [u8; 3],
    pub min_col_w: [u16; 3],
    pub min_row_h: u16,
}

impl WheelParts {
    pub const BAND_TOP: PartId = PartId(3);
    pub const BAND_CENTER: PartId = PartId(4);
    pub const BAND_BOTTOM: PartId = PartId(5);

    #[inline]
    pub const fn col(idx: u8) -> PartId {
        PartId(idx as u16)
    }

    #[inline]
    pub const fn equal(cols: u8, min_col_w: u16, min_row_h: u16) -> Self {
        Self {
            cols,
            weights: [1, 1, 1],
            min_col_w: [min_col_w, min_col_w, min_col_w],
            min_row_h,
        }
    }

    #[inline]
    pub const fn weighted3(weights: [u8; 3], min_col_w: [u16; 3], min_row_h: u16) -> Self {
        Self {
            cols: 3,
            weights,
            min_col_w,
            min_row_h,
        }
    }

    #[inline]
    pub fn row_h(&self, size: Size) -> u32 {
        (size.height / 3)
            .max(u32::from(self.min_row_h))
            .min(size.height)
    }

    #[inline]
    pub fn col_at(&self, size: Size, x: i32) -> u8 {
        let count = usize::from(self.cols.clamp(1, 3));
        if size.width == 0 {
            return 0;
        }
        let cx = x.clamp(0, size.width.min(i32::MAX as u32) as i32 - 1);
        let parts = PartMap::<6>::resolve(self, size, false);
        for i in 0..count {
            if let Some(r) = parts.rect(Self::col(i as u8))
                && cx >= r.x
                && cx < r.x + r.w as i32
            {
                return i as u8;
            }
        }
        (count - 1) as u8
    }

    #[inline]
    pub fn tap_step_roller(&self, size: Size, local_y: i32) -> i32 {
        let parts = PartMap::<6>::resolve(self, size, false);
        if let Some(top) = parts.rect(Self::BAND_TOP)
            && local_y < top.y + top.h as i32
        {
            return -1;
        }
        if let Some(bot) = parts.rect(Self::BAND_BOTTOM)
            && local_y >= bot.y
        {
            return 1;
        }
        0
    }

    #[inline]
    pub const fn tap_step_inline(size: Size, local_y: i32) -> i32 {
        if local_y < (size.height as i32) / 2 {
            1
        } else {
            -1
        }
    }
}

impl WidgetParts for WheelParts {
    fn resolve_parts(&self, size: Size, _rtl: bool, out: &mut PartSlots<'_>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        let cols = usize::from(self.cols.clamp(1, 3));
        let total_w: u32 = self.weights[..cols]
            .iter()
            .map(|&w| u32::from(w.max(1)))
            .sum();
        let equal = self.weights[..cols].iter().all(|&w| w == self.weights[0]);
        let mut x = 0u32;
        let eq_w = if equal {
            (size.width / cols as u32).max(u32::from(self.min_col_w[0]))
        } else {
            0
        };
        for i in 0..cols {
            let cw = if i + 1 == cols {
                size.width
                    .saturating_sub(x)
                    .max(u32::from(self.min_col_w[i]))
            } else if equal {
                eq_w
            } else {
                (size.width * u32::from(self.weights[i].max(1)) / total_w.max(1))
                    .max(u32::from(self.min_col_w[i]))
            };
            let _ = out.push(Self::col(i as u8), Rect::new(x as i32, 0, cw, size.height));
            x = x.saturating_add(cw);
        }

        let row_h = self.row_h(size);
        let mid_y = ((size.height.saturating_sub(row_h)) / 2) as i32;
        let _ = out.push(
            Self::BAND_TOP,
            Rect::new(0, 0, size.width, mid_y.max(0) as u32),
        );
        let _ = out.push(Self::BAND_CENTER, Rect::new(0, mid_y, size.width, row_h));
        let bot_y = mid_y + row_h as i32;
        let _ = out.push(
            Self::BAND_BOTTOM,
            Rect::new(
                0,
                bot_y,
                size.width,
                size.height.saturating_sub(bot_y.max(0) as u32),
            ),
        );
    }
}

#[inline]
pub(crate) fn fling_sample_dy(dy: i32, last_dy: i16, last_step_dy: i16, row_h: i32) -> i32 {
    let d = dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let final_dy = d.saturating_sub(last_dy);
    let sample_dy = if final_dy != 0 {
        i32::from(final_dy)
    } else {
        i32::from(last_step_dy)
    };
    let fling_min = ((row_h * 3) / 4).max(12);
    if sample_dy.abs() >= fling_min {
        sample_dy
    } else {
        0
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub(crate) struct ColWheel {
    pub sub_milli: i16,
    pub step_accum: i32,
    pub last_dy: i16,
    pub last_step_dy: i16,
    pub dragging: bool,
}

impl ColWheel {
    pub const ZERO: Self = Self {
        sub_milli: 0,
        step_accum: 0,
        last_dy: 0,
        last_step_dy: 0,
        dragging: false,
    };

    pub fn reset(&mut self) {
        *self = Self::ZERO;
    }

    pub fn begin(&mut self, dy: i32) {
        let d = dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        self.sub_milli = 0;
        self.step_accum = 0;
        self.last_dy = d;
        self.last_step_dy = 0;
        self.dragging = false;
    }

    pub fn update_drag(
        &mut self,
        dy: i32,
        drag_threshold_px: u16,
        row_h: i32,
        mut step_fn: impl FnMut(i32) -> bool,
    ) -> bool {
        let d = dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let step_dy = d.saturating_sub(self.last_dy);
        if step_dy != 0 {
            self.last_step_dy = step_dy;
        }
        self.last_dy = d;
        if !self.dragging && dy.abs() < i32::from(drag_threshold_px.max(1)) {
            return false;
        }
        let was_dragging = self.dragging;
        self.dragging = true;
        let prev_sub = self.sub_milli;
        let total_milli = (-dy * 1000) / row_h.max(8);
        let mut rem = total_milli - self.step_accum.saturating_mul(1000);
        let mut stepped = false;
        while rem >= 500 {
            if step_fn(1) {
                self.step_accum = self.step_accum.saturating_add(1);
                rem -= 1000;
                stepped = true;
            } else {
                rem = rem.min(350);
                break;
            }
        }
        while rem <= -500 {
            if step_fn(-1) {
                self.step_accum = self.step_accum.saturating_sub(1);
                rem += 1000;
                stepped = true;
            } else {
                rem = rem.max(-350);
                break;
            }
        }
        self.sub_milli = rem.clamp(-499, 499) as i16;
        !was_dragging || stepped || self.sub_milli != prev_sub
    }

    pub fn finish_drag(
        &mut self,
        dy: i32,
        row_h: i32,
        mut step_fn: impl FnMut(i32) -> bool,
    ) -> bool {
        let fling_dy = fling_sample_dy(dy, self.last_dy, self.last_step_dy, row_h);
        let fling_milli = ((-fling_dy * 1500) / row_h.max(8)).clamp(-4000, 4000);
        let projected = i32::from(self.sub_milli).saturating_add(fling_milli);
        let extra_steps = if projected >= 0 {
            (projected + 500) / 1000
        } else {
            (projected - 500) / 1000
        };
        if extra_steps > 0 {
            for _ in 0..extra_steps {
                if !step_fn(1) {
                    break;
                }
            }
        } else if extra_steps < 0 {
            for _ in 0..(-extra_steps) {
                if !step_fn(-1) {
                    break;
                }
            }
        }
        let had_offset = self.dragging || self.sub_milli != 0 || extra_steps != 0;
        self.reset();
        had_offset
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_multi_wheel_pointer(
    parts: WheelParts,
    min_roller_w: u32,
    size: Size,
    event: PointerEvent,
    active_field: &mut u8,
    pointer_active: &mut bool,
    wheels: &mut [ColWheel; 3],
    rev: &mut u32,
    mut step_fn: impl FnMut(u8, i32) -> bool,
) -> bool {
    if size.width == 0 || size.height == 0 {
        return false;
    }
    let bump = |rev: &mut u32| {
        *rev = rev.wrapping_add(1).max(1);
    };
    let select = |active: &mut u8, rev: &mut u32, col: u8| -> bool {
        let col = col.min(parts.cols.saturating_sub(1));
        if col != *active {
            *active = col;
            bump(rev);
            true
        } else {
            false
        }
    };
    let roller_mode = is_roller_picker(size, min_roller_w);
    let row_h = parts.row_h(size) as i32;

    if roller_mode {
        match event.phase {
            PointerPhase::Down => {
                *pointer_active = true;
                let col = parts.col_at(size, event.local.x - event.delta.x);
                let mut changed = select(active_field, rev, col);
                let idx = usize::from(*active_field);
                wheels[idx].begin(event.delta.y);
                if event.drag_exceeded_y() {
                    let mut w = wheels[idx];
                    let af = *active_field;
                    changed |= w.update_drag(event.delta.y, event.drag_threshold_px, row_h, |d| {
                        step_fn(af, d)
                    });
                    wheels[idx] = w;
                    if changed {
                        bump(rev);
                    }
                }
                return changed;
            }
            PointerPhase::Move => {
                if !*pointer_active {
                    *pointer_active = true;
                    let col = parts.col_at(size, event.local.x - event.delta.x);
                    *active_field = col.min(parts.cols.saturating_sub(1));
                    wheels[usize::from(*active_field)].begin(0);
                }
                let af = *active_field;
                let idx = usize::from(af.min(2));
                let mut w = wheels[idx];
                let changed = w.update_drag(event.delta.y, event.drag_threshold_px, row_h, |d| {
                    step_fn(af, d)
                });
                wheels[idx] = w;
                if changed {
                    bump(rev);
                }
                return changed;
            }
            PointerPhase::Up => {
                let af = *active_field;
                let idx = usize::from(af.min(2));
                let was_dragging = wheels[idx].dragging;
                *pointer_active = false;
                if was_dragging || event.drag_exceeded_y() {
                    let mut w = wheels[idx];
                    let changed = w.finish_drag(event.delta.y, row_h, |d| step_fn(af, d));
                    wheels[idx] = w;
                    if changed {
                        bump(rev);
                    }
                    return changed;
                }
                wheels[idx].reset();
                let col = parts.col_at(size, event.local.x);
                let changed_col = select(active_field, rev, col);
                let step_delta = parts.tap_step_roller(size, event.local.y);
                let stepped = if step_delta != 0 {
                    step_fn(*active_field, step_delta)
                } else {
                    false
                };
                return changed_col || stepped;
            }
            PointerPhase::Cancel => {
                *pointer_active = false;
                let mut changed = false;
                for w in wheels.iter_mut() {
                    if w.dragging || w.sub_milli != 0 {
                        w.reset();
                        changed = true;
                    }
                }
                if changed {
                    bump(rev);
                }
                return changed;
            }
        }
    }

    match event.phase {
        PointerPhase::Cancel => {
            *pointer_active = false;
            return false;
        }
        PointerPhase::Move => return false,
        PointerPhase::Up => {
            if *pointer_active {
                *pointer_active = false;
                return false;
            }
        }
        PointerPhase::Down => {
            *pointer_active = true;
        }
    }
    let col = parts.col_at(size, event.local.x);
    let changed_col = select(active_field, rev, col);
    let stepped = if !changed_col {
        step_fn(
            *active_field,
            WheelParts::tap_step_inline(size, event.local.y),
        )
    } else {
        false
    };
    changed_col || stepped
}

#[inline]
pub(crate) fn wheel_pos_parts(
    pos_milli: i32,
    row_hi: i32,
) -> (i32, i32, core::ops::RangeInclusive<i32>) {
    let nearest = if pos_milli >= 0 {
        (pos_milli + 500) / 1000
    } else {
        (pos_milli - 500) / 1000
    };
    let frac_milli = pos_milli - nearest * 1000;
    let shift_px = (frac_milli * row_hi) / 1000;
    let range = if shift_px != 0 { -2..=2 } else { -1..=1 };
    (nearest, shift_px, range)
}

#[inline]
pub(crate) fn wheel_fade_color(
    is_mono: bool,
    fg: Rgb565,
    center_fg: Rgb565,
    dim: Rgb565,
    offset_px: i32,
    row_hi: i32,
) -> Rgb565 {
    if is_mono {
        fg
    } else {
        let dist = offset_px.abs();
        if dist == 0 {
            center_fg
        } else if dist >= row_hi {
            dim
        } else {
            let w = (((row_hi - dist) * 255) / row_hi.max(1)) as u8;
            mix_rgb565(dim, center_fg, w)
        }
    }
}
