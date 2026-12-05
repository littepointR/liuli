//! Scroll coordination and variable-height virtualization helpers (`design-system` feature).

use core::num::NonZeroU16;
use liuli::prelude::*;

use crate::Theme;

/// Coordinates a collapsible header with a scrollable child viewport via [`App::NESTED_SCROLL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollapsingHeader {
    min_height: u16,
    max_height: u16,
    collapsed_px: u16,
    expand_immediately: bool,
}

impl CollapsingHeader {
    /// Construct an initially expanded header sizing between `min_height` and `max_height`.
    #[inline]
    pub const fn new(min_height: u16, max_height: u16) -> Self {
        let lo = if min_height <= max_height {
            min_height
        } else {
            max_height
        };
        Self {
            min_height: lo,
            max_height,
            collapsed_px: 0,
            expand_immediately: false,
        }
    }

    /// Expand on any downward drag even while the child list still has positive scroll offset.
    #[inline]
    pub const fn with_immediate_expand(mut self, immediate: bool) -> Self {
        self.expand_immediately = immediate;
        self
    }

    #[inline]
    pub const fn min_height(&self) -> u16 {
        self.min_height
    }

    #[inline]
    pub const fn max_height(&self) -> u16 {
        self.max_height
    }

    #[inline]
    pub const fn range_px(&self) -> u16 {
        self.max_height.saturating_sub(self.min_height)
    }

    /// Visible header height in logical pixels.
    #[inline]
    pub const fn current_height(&self) -> u16 {
        self.max_height.saturating_sub(self.collapsed_px)
    }

    /// Collapse progress in thousandths (`0` = expanded, `1000` = fully collapsed).
    #[inline]
    pub const fn progress_permille(&self) -> u16 {
        let range = self.range_px();
        if range == 0 {
            0
        } else {
            ((self.collapsed_px as u32 * 1000) / range as u32) as u16
        }
    }

    /// Snap the header directly to expanded (`false`) or collapsed (`true`).
    #[inline]
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed_px = if collapsed { self.range_px() } else { 0 };
    }

    /// Handle keypad/rotary [`ActionKind::Activate`] (toggle expand/collapse) and [`ActionKind::Adjust`].
    pub fn handle_action(&mut self, action: ActionKind) -> bool {
        let range = self.range_px();
        if range == 0 {
            return false;
        }
        match action {
            ActionKind::Activate => {
                let next = if self.collapsed_px >= range / 2 {
                    0
                } else {
                    range
                };
                if next != self.collapsed_px {
                    self.collapsed_px = next;
                    true
                } else {
                    false
                }
            }
            ActionKind::Adjust(steps) => {
                let next = (i32::from(self.collapsed_px) + i32::from(steps) * 8)
                    .clamp(0, i32::from(range)) as u16;
                if next != self.collapsed_px {
                    self.collapsed_px = next;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Feed incremental `delta` from [`App::on_pre_scroll`], returning `(consumed_delta, change)`.
    pub fn on_pre_scroll(&mut self, delta: i32, scroll_offset: i32) -> (i32, Change) {
        let range = i32::from(self.range_px());
        if range == 0 || delta == 0 {
            return (0, Change::Unchanged);
        }
        if delta > 0 {
            let avail = range.saturating_sub(i32::from(self.collapsed_px));
            let take = delta.min(avail).max(0);
            if take == 0 {
                return (0, Change::Unchanged);
            }
            self.collapsed_px = (i32::from(self.collapsed_px) + take) as u16;
            (take, Change::View)
        } else if self.expand_immediately || scroll_offset <= 0 {
            let avail = i32::from(self.collapsed_px);
            let take = (-delta).min(avail).max(0);
            if take == 0 {
                return (0, Change::Unchanged);
            }
            self.collapsed_px = (i32::from(self.collapsed_px) - take) as u16;
            (-take, Change::View)
        } else {
            (0, Change::Unchanged)
        }
    }

    /// Render the header container sized to [`Self::current_height`], passing `progress_permille` to `f`.
    pub fn view<F>(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>, u16) -> Result<(), BuildError>,
    {
        let p = self.progress_permille();
        ui.container(
            key,
            NodeKind::Column,
            NodeProps {
                height: Length::Px(u32::from(self.current_height())),
                ..props
            },
            |col| f(col, p),
        )
    }
}

/// Top-edge pull-to-refresh state and animated indicator helper backed by [`App::on_overscroll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullToRefresh {
    threshold_px: u16,
    max_pull_px: u16,
    pull_q8: i32,
    start_q8: i32,
    target_q8: i32,
    refreshing: bool,
    settle_ms: u16,
    playback: Playback,
}

impl PullToRefresh {
    #[inline]
    pub const fn new(threshold_px: u16, max_pull_px: u16) -> Self {
        let th = if threshold_px == 0 { 1 } else { threshold_px };
        let mx = if max_pull_px < th { th } else { max_pull_px };
        Self {
            threshold_px: th,
            max_pull_px: mx,
            pull_q8: 0,
            start_q8: 0,
            target_q8: 0,
            refreshing: false,
            settle_ms: 200,
            playback: Playback::IDLE,
        }
    }

    /// Construct a pull-to-refresh controller whose trigger threshold and maximum pull derive from `theme.density`.
    #[inline]
    pub fn for_theme(theme: &Theme) -> Self {
        let ch = u16::from(theme.density.control_height);
        let threshold_px = if ch <= 18 {
            18
        } else {
            ch.saturating_add(u16::from(theme.density.pad_y) * 2)
                .clamp(24, 56)
        };
        let max_pull_px = (threshold_px * 3 / 2).max(threshold_px + 12);
        Self::new(threshold_px, max_pull_px)
    }

    /// Synchronize snap-back duration and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.settle_ms = motion.duration_ms(200).min(u32::from(u16::MAX)) as u16;
        if self.settle_ms == 0 && self.playback.running() {
            self.cancel(now);
        }
    }

    #[inline]
    pub const fn pull_px(&self) -> u16 {
        let px = (self.pull_q8 + 128) >> 8;
        if px <= 0 { 0 } else { px as u16 }
    }

    #[inline]
    pub const fn threshold_px(&self) -> u16 {
        self.threshold_px
    }

    #[inline]
    pub const fn max_pull_px(&self) -> u16 {
        self.max_pull_px
    }

    #[inline]
    pub const fn is_refreshing(&self) -> bool {
        self.refreshing
    }

    /// Pull progress toward trigger threshold (`0..=1000`).
    #[inline]
    pub const fn progress_permille(&self) -> u16 {
        let p = (self.pull_px() as u32 * 1000) / self.threshold_px as u32;
        if p > 1000 { 1000 } else { p as u16 }
    }

    fn animate_to(&mut self, target_px: u16, now: InstantMs) {
        self.start_q8 = self.pull_q8;
        self.target_q8 = i32::from(target_px.min(self.max_pull_px)) * 256;
        if self.start_q8 == self.target_q8 || self.settle_ms == 0 {
            self.pull_q8 = self.target_q8;
            self.playback = Playback::IDLE;
        } else {
            self.playback
                .play(now, Timing::once(u32::from(self.settle_ms)));
        }
    }

    /// Retract any active non-refreshing pull displacement when the user pushes back upward
    /// (`delta > 0`) inside [`App::on_pre_scroll`] before scrolling the list content.
    pub fn on_pre_scroll(&mut self, delta: i32, now: InstantMs) -> (i32, Change) {
        if delta <= 0 || self.pull_q8 <= 0 || self.refreshing {
            return (0, Change::Unchanged);
        }
        if self.playback.running() {
            let _ = self.advance(now);
            self.playback = Playback::IDLE;
        }
        let prev_px = self.pull_px();
        let avail_px = i32::from(prev_px);
        let take = delta.min(avail_px.max(1));
        self.pull_q8 = self.pull_q8.saturating_sub(take.saturating_mul(256)).max(0);
        let ch = if self.pull_px() != prev_px {
            Change::View
        } else {
            Change::Unchanged
        };
        (take, ch)
    }

    /// Consume top overscroll delta from [`App::on_overscroll`].
    /// Returns `(triggered_refresh, change)`.
    pub fn on_overscroll(
        &mut self,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> (bool, Change) {
        let max_q8 = i32::from(self.max_pull_px) * 256;
        let thresh_q8 = i32::from(self.threshold_px) * 256;
        if matches!(phase, ScrollPhase::Begin | ScrollPhase::Move) && self.playback.running() {
            let _ = self.advance(now);
        }
        let prev_px = self.pull_px();
        match phase {
            ScrollPhase::Begin | ScrollPhase::Move => {
                if !at_end && unconsumed_delta < 0 {
                    self.playback = Playback::IDLE;
                    let step_q8 = (-unconsumed_delta).saturating_mul(256);
                    let damped_q8 = if self.pull_q8 >= thresh_q8 {
                        step_q8 / 2
                    } else {
                        step_q8
                    };
                    self.pull_q8 = self.pull_q8.saturating_add(damped_q8).min(max_q8);
                } else if unconsumed_delta > 0 && self.pull_q8 > 0 {
                    self.playback = Playback::IDLE;
                    self.pull_q8 = self
                        .pull_q8
                        .saturating_sub(unconsumed_delta.saturating_mul(256))
                        .max(0);
                } else if phase == ScrollPhase::Begin && self.pull_q8 > 0 && !self.refreshing {
                    self.playback = Playback::IDLE;
                }
                let changed = if self.pull_px() != prev_px {
                    Change::View
                } else {
                    Change::Unchanged
                };
                (false, changed)
            }
            ScrollPhase::Release => {
                if !self.refreshing && self.pull_px() >= self.threshold_px {
                    self.refreshing = true;
                    self.animate_to(self.threshold_px, now);
                    (true, Change::View)
                } else if self.pull_q8 > 0 {
                    let target = if self.refreshing {
                        self.threshold_px
                    } else {
                        0
                    };
                    self.animate_to(target, now);
                    (false, Change::View)
                } else {
                    (false, Change::Unchanged)
                }
            }
            ScrollPhase::Cancel => {
                if self.pull_q8 > 0 {
                    let target = if self.refreshing {
                        self.threshold_px
                    } else {
                        0
                    };
                    self.animate_to(target, now);
                    (false, Change::View)
                } else {
                    (false, Change::Unchanged)
                }
            }
        }
    }

    /// Complete an active refresh cycle and animate the indicator closed.
    pub fn finish_refresh(&mut self, now: InstantMs) {
        self.refreshing = false;
        self.animate_to(0, now);
    }

    /// Keyboard / rotary fallback: `Activate` triggers refresh, `Dismiss` finishes/cancels.
    pub fn handle_action(&mut self, action: ActionKind, now: InstantMs) -> (bool, Change) {
        match action {
            ActionKind::Activate if !self.refreshing => {
                self.refreshing = true;
                self.animate_to(self.threshold_px, now);
                (true, Change::View)
            }
            ActionKind::Dismiss if self.refreshing || self.pull_px() > 0 => {
                self.finish_refresh(now);
                (false, Change::View)
            }
            _ => (false, Change::Unchanged),
        }
    }

    /// Render the compact pull indicator strip when pulled or actively refreshing.
    pub fn indicator_view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        label_key: Key,
        idle_text: TextRef,
        refreshing_text: TextRef,
        theme: impl core::borrow::Borrow<crate::Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let h = self.pull_px();
        if h == 0 && !self.refreshing {
            return Ok(());
        }
        let min_refresh_h = if self.refreshing {
            self.threshold_px
                .max(crate::font_min_line_height(theme.font()).saturating_add(4))
        } else {
            0
        };
        ui.row(
            key,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Px(u32::from(h.max(min_refresh_h))),
                align_cross: Align::Center,
                justify: Justify::Center,
                gap: theme.spacing(),
                bg: Some(theme.surface_alt),
                ..NodeProps::new()
            },
            |row| {
                row.label(
                    label_key,
                    Props::new()
                        .text(if self.refreshing {
                            refreshing_text
                        } else {
                            idle_text
                        })
                        .fg(theme.accent)
                        .font(theme.font()),
                )
            },
        )
    }
}

impl Animation for PullToRefresh {
    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.playback.advance(now);
        let p = Easing::EaseOutCubic.apply(i64::from(self.playback.progress()));
        let next = i64::from(self.start_q8)
            + (i64::from(self.target_q8) - i64::from(self.start_q8)) * p / 1000;
        let prev = self.pull_q8;
        self.pull_q8 = next.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        if self.playback.finished_at(now) {
            self.pull_q8 = self.target_q8;
            self.playback = Playback::IDLE;
        }
        changed || self.pull_q8 != prev
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.playback.cancel(now);
        self.pull_q8 = self.target_q8;
    }
}

/// Edge-glow intensity tracker (`0..=1000`) for overscroll boundaries with smooth fade decay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverscrollGlow {
    top_permille: u16,
    bottom_permille: u16,
    start_top: u16,
    start_bottom: u16,
    decay_ms: u16,
    reduced: bool,
    decay: Playback,
}

fn paint_overscroll_glow_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_overscroll_glow(
        canvas,
        canvas.size(),
        props.accent,
        props.min.max(0) as u16,
        props.max.max(0) as u16,
    )?;
    Ok(PaintOverride::Handled)
}

static OVERSCROLL_GLOW_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_overscroll_glow_behavior),
    on_pointer: None,
};

static OVERSCROLL_GLOW_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&OVERSCROLL_GLOW_BEHAVIOR);

impl OverscrollGlow {
    #[inline]
    pub const fn new() -> Self {
        Self {
            top_permille: 0,
            bottom_permille: 0,
            start_top: 0,
            start_bottom: 0,
            decay_ms: 220,
            reduced: false,
            decay: Playback::IDLE,
        }
    }

    /// Synchronize decay duration and reduced-motion suppression with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.decay_ms = motion.duration_ms(220).min(u32::from(u16::MAX)) as u16;
        if self.reduced {
            self.cancel(now);
        }
    }

    #[inline]
    pub const fn intensity(&self) -> (u16, u16) {
        (self.top_permille, self.bottom_permille)
    }

    /// Declare a self-contained overscroll edge-glow overlay node without `App::paint_model`.
    #[track_caller]
    pub fn view(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        width: Length,
        height: Length,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        ui.custom(
            key,
            NodeProps {
                min: self.top_permille.min(1000) as i16,
                max: self.bottom_permille.min(1000) as i16,
                ..NodeProps::new()
                    .width(width)
                    .height(height)
                    .accent(theme.accent)
                    .geometry(&OVERSCROLL_GLOW_GEOMETRY)
                    .monochrome(theme.is_monochrome())
            },
        )
    }

    /// Accumulate edge overscroll intensity and decay smoothly on release/cancel.
    pub fn on_overscroll(
        &mut self,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if self.reduced {
            if self.top_permille > 0 || self.bottom_permille > 0 {
                self.top_permille = 0;
                self.bottom_permille = 0;
                self.decay = Playback::IDLE;
                return Change::View;
            }
            return Change::Unchanged;
        }
        match phase {
            ScrollPhase::Begin | ScrollPhase::Move => {
                let mag = unconsumed_delta.saturating_abs().min(80) as u16;
                let boost = mag.saturating_mul(16);
                let prev = self.intensity();
                if !at_end && unconsumed_delta < 0 {
                    self.decay = Playback::IDLE;
                    self.top_permille = self.top_permille.saturating_add(boost).min(1000);
                } else if at_end && unconsumed_delta > 0 {
                    self.decay = Playback::IDLE;
                    self.bottom_permille = self.bottom_permille.saturating_add(boost).min(1000);
                }
                if self.intensity() != prev {
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
            ScrollPhase::Release | ScrollPhase::Cancel => {
                if self.top_permille > 0 || self.bottom_permille > 0 {
                    self.start_top = self.top_permille;
                    self.start_bottom = self.bottom_permille;
                    if self.decay_ms == 0 {
                        self.top_permille = 0;
                        self.bottom_permille = 0;
                        self.decay = Playback::IDLE;
                    } else {
                        self.decay.play(now, Timing::once(u32::from(self.decay_ms)));
                    }
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
        }
    }
}

impl Animation for OverscrollGlow {
    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.decay.advance(now);
        let p = 1000
            - Easing::EaseOutCubic
                .apply(i64::from(self.decay.progress()))
                .clamp(0, 1000) as i32;
        let prev = self.intensity();
        self.top_permille = ((i32::from(self.start_top) * p) / 1000) as u16;
        self.bottom_permille = ((i32::from(self.start_bottom) * p) / 1000) as u16;
        if self.decay.finished_at(now) {
            self.top_permille = 0;
            self.bottom_permille = 0;
            self.decay = Playback::IDLE;
        }
        changed || self.intensity() != prev
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.decay.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.decay.cancel(now);
        self.top_permille = 0;
        self.bottom_permille = 0;
    }
}

/// Draw subtle translucent overscroll glow bands along the top and/or bottom edges of `size`.
pub fn paint_overscroll_glow(
    canvas: &mut WidgetCanvas<'_>,
    size: Size,
    color: Rgb565,
    top_permille: u16,
    bottom_permille: u16,
) -> Result<(), BuildError> {
    if size.width == 0 || size.height == 0 {
        return Ok(());
    }
    let is_mono = canvas.is_monochrome();
    let paint_edge = |c: &mut WidgetCanvas<'_>, permille: u16, at_bottom: bool| {
        if permille == 0 {
            return Ok(());
        }
        let max_h = if is_mono {
            (size.height / 10).clamp(2, 5)
        } else {
            (size.height / 6).clamp(4, 18)
        };
        let band_h =
            ((u32::from(permille) * max_h) / 1000).clamp(if is_mono { 1 } else { 2 }, max_h);
        let y = if at_bottom {
            size.height.saturating_sub(band_h) as i32
        } else {
            0
        };
        let rect = Rect::new(0, y, size.width, band_h);
        if is_mono {
            c.invert_rounded_rect(rect, 0)
        } else {
            let alpha = ((u32::from(permille) * 6 + 500) / 1000).clamp(1, 6) as u8;
            c.overlay(rect, color, alpha)
        }
    };
    paint_edge(canvas, top_permille, false)?;
    paint_edge(canvas, bottom_permille, true)
}

/// Fixed-capacity Fenwick-tree (`O(log N)`) prefix-height cache for variable-height virtualized scroll lists (`no_std`, zero heap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeightCache<const N: usize> {
    default_height: u16,
    heights: [u16; N],
    bit: [i32; N],
}

impl<const N: usize> HeightCache<N> {
    #[inline]
    pub const fn new(default_height: NonZeroU16) -> Self {
        Self {
            default_height: default_height.get(),
            heights: [0; N],
            bit: [0; N],
        }
    }

    #[inline]
    pub const fn default_height(&self) -> u16 {
        self.default_height
    }

    #[inline]
    pub fn row_height(&self, index: usize) -> u16 {
        self.heights
            .get(index)
            .copied()
            .filter(|&h| h > 0)
            .unwrap_or(self.default_height)
    }

    #[inline]
    pub fn set_height(&mut self, index: usize, height: u16) {
        if index < N {
            let next = height.max(1);
            let old = i32::from(self.row_height(index));
            self.heights[index] = next;
            let diff = i32::from(next) - old;
            if diff != 0 {
                let mut i = index + 1;
                while i <= N {
                    self.bit[i - 1] = self.bit[i - 1].saturating_add(diff);
                    i += i & i.wrapping_neg();
                }
            }
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.heights.fill(0);
        self.bit.fill(0);
    }

    #[inline]
    fn cached_prefix_sum(&self, cached_len: usize) -> u32 {
        let mut delta_sum = 0i64;
        let mut i = cached_len.min(N);
        while i > 0 {
            delta_sum += i64::from(self.bit[i - 1]);
            i -= i & i.wrapping_neg();
        }
        let base = (cached_len.min(N) as i64) * i64::from(self.default_height);
        (base + delta_sum).clamp(0, i64::from(u32::MAX)) as u32
    }

    /// Total pixel height of `count` rows in `O(log N)`.
    pub fn total_height(&self, count: usize) -> u32 {
        let cached = count.min(N);
        let mut total = self.cached_prefix_sum(cached);
        if count > N {
            total = total.saturating_add(
                (count - N)
                    .min(u32::MAX as usize)
                    .saturating_mul(usize::from(self.default_height))
                    .min(u32::MAX as usize) as u32,
            );
        }
        total
    }

    /// Vertical start coordinate of row `index` in `O(log N)`.
    pub fn offset_of(&self, index: usize) -> u32 {
        self.total_height(index)
    }

    /// Find `(first_index, row_start_y)` covering vertical `offset` within `count` rows in `O(log N)`.
    pub fn index_at_offset(&self, offset: u32, count: usize) -> (usize, u32) {
        if count == 0 {
            return (0, 0);
        }
        let cached = count.min(N);
        let cached_total = self.cached_prefix_sum(cached);
        if cached > 0 && offset < cached_total {
            let target = i64::from(offset);
            let mut pos = 0usize;
            let mut acc = 0i64;
            let mut step = 1usize << (usize::BITS - 1 - cached.leading_zeros());
            let dh = i64::from(self.default_height);
            while step > 0 {
                let next = pos + step;
                if next <= cached {
                    let block = (step as i64) * dh + i64::from(self.bit[next - 1]);
                    if acc + block <= target {
                        acc += block;
                        pos = next;
                    }
                }
                step >>= 1;
            }
            return (pos.min(cached - 1), acc.max(0) as u32);
        }
        if count > N {
            let total = self.total_height(count);
            if offset >= total {
                let last_h = u32::from(self.default_height);
                return (count - 1, total.saturating_sub(last_h));
            }
            let dh = u32::from(self.default_height.max(1));
            let rem = offset.saturating_sub(cached_total);
            let extra = (rem / dh) as usize;
            let idx = (N + extra).min(count - 1);
            let start = cached_total.saturating_add((idx - N) as u32 * dh);
            return (idx, start);
        }
        let last = count - 1;
        let last_h = u32::from(self.row_height(last));
        (last, cached_total.saturating_sub(last_h))
    }
}

#[allow(clippy::too_many_arguments)]
fn variable_virtual_window<const N: usize>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    height: Length,
    count: u32,
    cache: &HeightCache<N>,
    offset: i32,
    viewport_px: u32,
    policy: ScrollPolicy,
    mut row: impl FnMut(&mut Children<'_, '_>, u32, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let total_count = count as usize;
    let total_h = cache.total_height(total_count);
    let max_scroll = total_h.saturating_sub(viewport_px);
    let y = (offset.max(0) as u32).min(max_scroll);
    let (vis_start, _) = if total_count == 0 {
        (0, 0)
    } else {
        cache.index_at_offset(y, total_count)
    };
    let first = vis_start.saturating_sub(1);
    let first_y = cache.offset_of(first);
    let view_bottom = y.saturating_add(viewport_px);
    let mut end = vis_start;
    let mut cur_y = cache.offset_of(end);
    while end < total_count && cur_y < view_bottom {
        cur_y = cur_y.saturating_add(u32::from(cache.row_height(end)));
        end += 1;
    }
    if end < total_count {
        end += 1;
    }
    let after_h = total_h.saturating_sub(cache.offset_of(end));

    let mut list_props = NodeProps {
        scroll: Some(policy),
        width: Length::Fill(1),
        height,
        align_cross: Align::Stretch,
        ..NodeProps::new()
    }
    .initial_scroll_offset(y.min(i32::MAX as u32) as i32);
    if list_props.focus_scope == FocusScope::None {
        list_props = list_props.focus_scope(FocusScope::ScopeRemember);
    }

    ui.scroll_y(keys[0], list_props, |list| {
        let spacer = |height| Props::new().size(Length::Px(1), Length::Px(height));
        list.label(keys[1], spacer(first_y))?;
        for idx in first..end {
            let rh = cache.row_height(idx);
            row(list, idx as u32, rh)?;
        }
        list.label(keys[2], spacer(after_h))
    })
}

/// Variable-height virtualized scroll list backed by [`HeightCache`].
/// Materializes visible rows plus one overscan row on each side between leading and trailing spacers.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn variable_virtual_list<const N: usize>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    cache: &HeightCache<N>,
    offset: i32,
    viewport: u16,
    policy: ScrollPolicy,
    row: impl FnMut(&mut Children<'_, '_>, u32, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    variable_virtual_window(
        ui,
        keys,
        Length::Px(u32::from(viewport)),
        count,
        cache,
        offset,
        u32::from(viewport),
        policy,
        row,
    )
}

/// Layout-driven variable-height virtualized scroll list that fills its parent
/// (`Length::Fill(1)`) and sizes its materialized row window from `state.viewport_height`
/// (populated via [`VirtualListState::sync_layout`](crate::VirtualListState::sync_layout) in `App::resolve_layout`).
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn variable_virtual_list_fill<const N: usize>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    count: u32,
    cache: &HeightCache<N>,
    state: &crate::VirtualListState,
    policy: ScrollPolicy,
    row: impl FnMut(&mut Children<'_, '_>, u32, u16) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let dh = u32::from(cache.default_height().max(1));
    let fallback_vp = dh.saturating_mul(4).min(u32::from(u16::MAX));
    let current_vp = if state.viewport_height == 0 {
        fallback_vp
    } else {
        u32::from(state.viewport_height)
    };
    let viewport = ui.for_capacity(current_vp, current_vp.max(dh.saturating_mul(8)));
    let offset = ui.for_capacity(state.offset, (2 * dh - 1) as i32);
    variable_virtual_window(
        ui,
        keys,
        Length::Fill(1),
        count,
        cache,
        offset,
        viewport,
        policy,
        row,
    )
}
