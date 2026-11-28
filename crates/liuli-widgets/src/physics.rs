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
