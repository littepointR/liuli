//! Spring-driven physics interaction wrappers (`design-system` feature).

use liuli::prelude::*;

/// Horizontal swipe-to-dismiss gesture controller and spring wrapper (`no_std`, fixed-point).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeDismiss {
    pub dismissed: bool,
    pub threshold_px: u16,
    pub dismiss_extent_px: u16,
    pub drag_offset_px: i16,
    drag_start_px: i16,
    last_delta_x: i32,
    dragging: bool,
    pub spring: SpringDetents<3>,
}

impl SwipeDismiss {
    /// Create an undismissed controller that snaps at `threshold_px` out to `±dismiss_extent_px`.
    #[inline]
    pub const fn new(threshold_px: u16, dismiss_extent_px: u16) -> Self {
        let extent = if dismiss_extent_px < threshold_px {
            threshold_px
        } else {
            dismiss_extent_px
        };
        let ext = extent as i32;
        Self {
            dismissed: false,
            threshold_px: if threshold_px == 0 { 1 } else { threshold_px },
            dismiss_extent_px: extent,
            drag_offset_px: 0,
            drag_start_px: 0,
            last_delta_x: 0,
            dragging: false,
            spring: SpringDetents::new([-ext, 0, ext], 1),
        }
    }

    #[inline]
    pub fn reset(&mut self, now: InstantMs) {
        self.dismissed = false;
        self.dragging = false;
        self.drag_offset_px = 0;
        self.drag_start_px = 0;
        self.last_delta_x = 0;
        self.spring.snap_to(1, now);
    }

    #[inline]
    pub const fn current_offset(&self) -> i16 {
        if self.dragging {
            self.drag_offset_px
        } else {
            self.spring.value() as i16
        }
    }

    #[inline]
    pub const fn is_fully_dismissed(&self) -> bool {
        self.dismissed && !self.dragging && !self.spring.is_settling()
    }

    /// 4-bit layer opacity fading smoothly as horizontal displacement approaches `dismiss_extent_px`.
    #[inline]
    pub fn opacity_alpha(&self) -> u8 {
        if self.dismiss_extent_px == 0 {
            return 15;
        }
        let mag = u32::from(self.current_offset().unsigned_abs());
        let ext = u32::from(self.dismiss_extent_px);
        let remain = ext.saturating_sub(mag);
        ((remain * 15) / ext).clamp(if self.is_fully_dismissed() { 0 } else { 2 }, 15) as u8
    }

    /// Update swipe drag or release physics from a widget-local [`PointerEvent`]
    /// (`ev.delta` is cumulative relative to gesture start). Returns `(became_dismissed_now, change)`.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> (bool, Change) {
        let ext = i32::from(self.dismiss_extent_px);
        match ev.phase {
            PointerPhase::Down => {
                self.dragging = true;
                self.drag_start_px = self.current_offset();
                self.drag_offset_px = self.drag_start_px;
                self.last_delta_x = ev.delta.x;
                (false, Change::Unchanged)
            }
            PointerPhase::Move => {
                if !self.dragging {
                    self.dragging = true;
                    self.drag_start_px = self.current_offset();
                    self.last_delta_x = 0;
                }
                self.last_delta_x = ev.delta.x;
                let next = (i32::from(self.drag_start_px).saturating_add(ev.delta.x))
                    .clamp(-ext, ext) as i16;
                if next != self.drag_offset_px {
                    self.drag_offset_px = next;
                    self.spring.set_drag(i32::from(next));
                    (false, Change::View)
                } else {
                    (false, Change::Unchanged)
                }
            }
            PointerPhase::Up => {
                self.dragging = false;
                let next = (i32::from(self.drag_start_px).saturating_add(ev.delta.x))
                    .clamp(-ext, ext) as i16;
                let step_dx = ev.delta.x.saturating_sub(self.last_delta_x);
                self.drag_offset_px = next;
                let off = i32::from(next);
                let vel = step_dx.saturating_mul(60);
                self.spring.set_drag(off);
                let target_idx = if off.abs() >= i32::from(self.threshold_px) {
                    if off < 0 { 0 } else { 2 }
                } else {
                    self.spring.release(vel, now)
                };
                self.spring.snap_to(target_idx, now);
                let did_dismiss = target_idx != 1;
                let newly_dismissed = did_dismiss && !self.dismissed;
                self.dismissed = did_dismiss;
                (newly_dismissed, Change::View)
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.drag_offset_px = 0;
                self.drag_start_px = 0;
                self.last_delta_x = 0;
                self.spring.snap_to(1, now);
                (false, Change::View)
            }
        }
    }

    /// Keyboard / rotary fallback supporting `Dismiss`, `SwipeLeft`, `SwipeRight`, and `Adjust`.
    pub fn handle_action(
        &mut self,
        target_key: Key,
        action: UiAction,
        now: InstantMs,
    ) -> (bool, Change) {
        if action.key != target_key {
            return (false, Change::Unchanged);
        }
        match action.kind {
            ActionKind::Dismiss | ActionKind::SwipeRight => {
                let newly = !self.dismissed;
                self.dismissed = true;
                self.dragging = false;
                self.spring.snap_to(2, now);
                (newly, Change::View)
            }
            ActionKind::SwipeLeft => {
                let newly = !self.dismissed;
                self.dismissed = true;
                self.dragging = false;
                self.spring.snap_to(0, now);
                (newly, Change::View)
            }
            ActionKind::Adjust(delta) if delta != 0 => {
                let idx = if delta < 0 { 0 } else { 2 };
                let newly = !self.dismissed;
                self.dismissed = true;
                self.dragging = false;
                self.spring.snap_to(idx, now);
                (newly, Change::View)
            }
            _ => (false, Change::Unchanged),
        }
    }

    /// Wrap child content in a horizontally-lock-captured swipe container.
    pub fn view<F>(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        if !ui.optional(!self.is_fully_dismissed()) {
            return Ok(());
        }
        ui.column(
            key,
            NodeProps {
                pointer_capture: PointerCaptureMode::LockX,
                ..props
            },
            f,
        )?;
        let dx = self.current_offset();
        if dx != 0 {
            ui.set_offset(key, dx, 0)?;
        }
        let alpha = self.opacity_alpha();
        if alpha < 15 {
            ui.animate_layer(key, alpha, 0)?;
        }
        Ok(())
    }
}

impl Animation for SwipeDismiss {
    fn advance(&mut self, now: InstantMs) -> bool {
        let prev = self.current_offset();
        let changed = self.spring.advance(now);
        if !self.dragging {
            self.drag_offset_px = self.spring.value() as i16;
        }
        changed || self.current_offset() != prev
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.spring.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.spring.cancel(now);
        self.dragging = false;
        self.drag_offset_px = self.spring.value() as i16;
    }
}

/// Dual-edge U545 spring selection cursor (`DEFAULT` trailing edge + `BOUNCY` leading edge + inward press squeeze).
///
/// Tracks `start` and `end` independently so moving the cursor stretches mid-flight,
/// bounces softly at settle, and preserves both position and velocity on rapid reversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpringCursor {
    start: SpringDetents<1>,
    end: SpringDetents<1>,
    press: SpringDetents<1>,
}

impl SpringCursor {
    #[inline]
    pub const fn new(initial_pos: i16, initial_len: u16) -> Self {
        let pos = initial_pos as i32;
        let end = pos.saturating_add(initial_len as i32);
        Self {
            start: SpringDetents::new([pos], 0).with_config(SpringConfig::DEFAULT),
            end: SpringDetents::new([end], 0).with_config(SpringConfig::BOUNCY),
            press: SpringDetents::new([0], 0).with_config(SpringConfig::DEFAULT),
        }
    }

    /// Snap immediately without spring animation.
    pub fn snap(&mut self, pos: i16, len: u16, now: InstantMs) {
        let p = i32::from(pos);
        let e = p.saturating_add(i32::from(len));
        self.start.set_detents([p]);
        self.start.set_drag(p);
        self.end.set_detents([e]);
        self.end.set_drag(e);
        self.press.set_detents([0]);
        self.press.set_drag(0);
        let _ = now;
    }

    /// Retarget cursor edges smoothly (`BOUNCY` leading edge, `DEFAULT` trailing edge),
    /// preserving live position and velocity on mid-flight reversals.
    pub fn aim(&mut self, pos: i16, len: u16, now: InstantMs) {
        let p = i32::from(pos);
        let e = p.saturating_add(i32::from(len));
        self.start.advance(now);
        self.end.advance(now);
        if p >= self.start.value() {
            self.start.set_config(SpringConfig::DEFAULT);
            self.end.set_config(SpringConfig::BOUNCY);
        } else {
            self.start.set_config(SpringConfig::BOUNCY);
            self.end.set_config(SpringConfig::DEFAULT);
        }
        self.start.follow(p, now);
        self.end.follow(e, now);
    }

    /// Trigger inward horizontal squeeze (`0..=4 px`) on press and spring back on release.
    pub fn set_pressed(&mut self, pressed: bool, now: InstantMs) {
        self.press.follow(if pressed { 4 } else { 0 }, now);
    }

    #[inline]
    pub const fn is_settling(&self) -> bool {
        self.start.is_settling() || self.end.is_settling() || self.press.is_settling()
    }

    /// Return current cursor `(origin, extent)` with inward press contraction applied.
    pub fn span(&self) -> (i16, u16) {
        let s = self.start.value();
        let e = self.end.value();
        let lo = s.min(e);
        let hi = s.max(e);
        let raw_w = (hi - lo).max(2);
        let squeeze = self.press.value().clamp(0, (raw_w - 2) / 2);
        let origin = lo
            .saturating_add(squeeze)
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let extent = (raw_w - squeeze * 2).clamp(2, i32::from(u16::MAX)) as u16;
        (origin, extent)
    }

    /// Draw the live cursor onto `canvas` using bitwise XOR inversion (`INVERT_ALPHA`).
    pub fn paint_invert(
        &self,
        cross_origin: i32,
        cross_extent: u32,
        horizontal: bool,
        radius: u8,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if cross_extent == 0 {
            return Ok(());
        }
        let (origin, extent) = self.span();
        let rect = if horizontal {
            Rect::new(
                i32::from(origin),
                cross_origin,
                u32::from(extent),
                cross_extent,
            )
        } else {
            Rect::new(
                cross_origin,
                i32::from(origin),
                cross_extent,
                u32::from(extent),
            )
        };
        canvas.invert_rounded_rect(rect, radius)
    }
}

impl Animation for SpringCursor {
    fn advance(&mut self, now: InstantMs) -> bool {
        let a = self.start.advance(now);
        let b = self.end.advance(now);
        let c = self.press.advance(now);
        a || b || c
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        let mut earliest: Option<InstantMs> = None;
        for w in [
            self.start.next_wakeup(now),
            self.end.next_wakeup(now),
            self.press.next_wakeup(now),
        ] {
            if let NextWakeup::At(t) = w {
                earliest = Some(earliest.map_or(t, |cur| cur.min(t)));
            }
        }
        earliest.map_or(NextWakeup::OnEvent, NextWakeup::At)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.start.cancel(now);
        self.end.cancel(now);
        self.press.cancel(now);
    }
}
