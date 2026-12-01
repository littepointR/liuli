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
    last_move_ms: InstantMs,
    vel_px_s: i32,
    dragging: bool,
    grabbed: bool,
    reduced: bool,
    pub spring: SpringDetents<3>,
}

impl SwipeDismiss {
    const RELEASE_WINDOW_MS: u64 = 100;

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
            last_move_ms: InstantMs(0),
            vel_px_s: 0,
            dragging: false,
            grabbed: false,
            reduced: false,
            spring: SpringDetents::new([-ext, 0, ext], 1),
        }
    }

    /// Synchronize spring dynamics and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.spring.set_config(motion.spring_config());
        if self.reduced && self.spring.is_settling() {
            self.spring.cancel(now);
            self.drag_offset_px = self.spring.value() as i16;
        }
    }

    #[inline]
    fn damped_offset(raw: i32, ext: i32) -> i16 {
        let cap = (ext / 5).max(8);
        let v = if raw > ext {
            ext.saturating_add(((raw - ext) / 4).min(cap))
        } else if raw < -ext {
            (-ext).saturating_sub(((-ext - raw) / 4).min(cap))
        } else {
            raw
        };
        v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    }

    fn settle_detent_with_vel(&mut self, idx: usize, vel: i32, now: InstantMs) {
        let clamped = idx.min(2);
        if self.reduced {
            let v = self.spring.detents()[clamped];
            self.spring.snap_to(clamped, now);
            self.spring.set_drag(v);
            self.drag_offset_px = v as i16;
        } else {
            self.spring.release_to(clamped, vel, now);
        }
    }

    #[inline]
    pub fn reset(&mut self, now: InstantMs) {
        self.dismissed = false;
        self.dragging = false;
        self.grabbed = false;
        self.drag_offset_px = 0;
        self.drag_start_px = 0;
        self.last_delta_x = 0;
        self.vel_px_s = 0;
        self.settle_detent_with_vel(1, 0, now);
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
        self.dismissed && !self.dragging && !self.grabbed && !self.spring.is_settling()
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
                let _ = self.spring.grab_at(now);
                self.grabbed = false;
                let start =
                    self.spring
                        .value()
                        .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                self.dragging = true;
                self.drag_start_px = start;
                let next = Self::damped_offset(
                    i32::from(self.drag_start_px).saturating_add(ev.delta.x),
                    ext,
                );
                self.drag_offset_px = next;
                self.last_delta_x = ev.delta.x;
                self.last_move_ms = now;
                let init_vel = if ev.delta.x != 0 {
                    ev.delta.x.saturating_mul(60)
                } else {
                    0
                };
                self.vel_px_s = init_vel;
                self.spring.set_drag(i32::from(next));
                (false, Change::View)
            }
            PointerPhase::Move => {
                if !self.dragging {
                    let _ = self.spring.grab_at(now);
                    self.dragging = true;
                    self.grabbed = false;
                    self.drag_start_px = self
                        .spring
                        .value()
                        .clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                        as i16;
                    self.last_delta_x = 0;
                    self.last_move_ms = now;
                    self.vel_px_s = 0;
                }
                let step = ev.delta.x.saturating_sub(self.last_delta_x);
                if step != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(4, 120) as i32;
                    let inst_vel = (step * 1000) / dt;
                    self.vel_px_s = if self.vel_px_s == 0
                        || now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS
                    {
                        inst_vel
                    } else {
                        (self.vel_px_s + inst_vel * 2) / 3
                    };
                    self.last_move_ms = now;
                } else if now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS {
                    self.vel_px_s = 0;
                }
                self.last_delta_x = ev.delta.x;
                let next = Self::damped_offset(
                    i32::from(self.drag_start_px).saturating_add(ev.delta.x),
                    ext,
                );
                if next != self.drag_offset_px {
                    self.drag_offset_px = next;
                    self.spring.set_drag(i32::from(next));
                    (false, Change::View)
                } else {
                    (false, Change::Unchanged)
                }
            }
            PointerPhase::Up => {
                let was_dragging = self.dragging;
                self.dragging = false;
                self.grabbed = false;
                let next = Self::damped_offset(
                    i32::from(self.drag_start_px).saturating_add(ev.delta.x),
                    ext,
                );
                if !was_dragging && ev.delta.x == 0 && next == 0 && !self.spring.is_settling() {
                    return (false, Change::Unchanged);
                }
                let final_dx = ev.delta.x.saturating_sub(self.last_delta_x);
                let vel = if final_dx != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(8, 120) as i32;
                    (final_dx * 1000) / dt
                } else if now.saturating_sub(self.last_move_ms) <= Self::RELEASE_WINDOW_MS {
                    self.vel_px_s
                } else {
                    0
                };
                self.drag_offset_px = next;
                self.vel_px_s = 0;
                let off = i32::from(next);
                self.spring.set_drag(off);
                let fling_vel = if vel.abs() >= 180 { vel } else { 0 };
                let projected = off.saturating_add(fling_vel * 150 / 1000);
                let thresh = i32::from(self.threshold_px);
                let target_idx = if projected <= -thresh {
                    0
                } else if projected >= thresh {
                    2
                } else {
                    1
                };
                self.settle_detent_with_vel(target_idx, fling_vel, now);
                let did_dismiss = target_idx != 1;
                let newly_dismissed = did_dismiss && !self.dismissed;
                self.dismissed = did_dismiss;
                (newly_dismissed, Change::View)
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.grabbed = false;
                self.dismissed = false;
                self.drag_offset_px = 0;
                self.drag_start_px = 0;
                self.last_delta_x = 0;
                self.vel_px_s = 0;
                self.settle_detent_with_vel(1, 0, now);
                (false, Change::View)
            }
        }
    }

    /// Keyboard / rotary fallback supporting `Dismiss`, `SwipeLeft`, and `SwipeRight`.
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
                self.grabbed = false;
                self.settle_detent_with_vel(2, 0, now);
                (newly, Change::View)
            }
            ActionKind::SwipeLeft => {
                let newly = !self.dismissed;
                self.dismissed = true;
                self.dragging = false;
                self.grabbed = false;
                self.settle_detent_with_vel(0, 0, now);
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
        let is_mono = props.monochrome == Some(true);
        ui.column(
            key,
            NodeProps {
                pointer_capture: InputSpec::PAN_X.pointer_capture,
                ..props
            },
            f,
        )?;
        let dx = self.current_offset();
        if dx != 0 {
            ui.set_offset(key, dx, 0)?;
        }
        let alpha = self.opacity_alpha();
        if alpha < 15 && !is_mono {
            ui.animate_layer(key, alpha, 0)?;
        }
        Ok(())
    }
}

impl Animation for SwipeDismiss {
    fn grab(&mut self, now: InstantMs) -> bool {
        if self.is_fully_dismissed() {
            return false;
        }
        let changed = self.spring.grab_at(now);
        self.grabbed = true;
        self.drag_offset_px = self.spring.value() as i16;
        changed
    }

    fn release_grab(&mut self, now: InstantMs) -> bool {
        if !self.grabbed {
            return false;
        }
        self.grabbed = false;
        if self.dragging || self.spring.is_settling() {
            return false;
        }
        let idx = self.spring.active_detent().min(2);
        let prev = self.spring.value();
        self.settle_detent_with_vel(idx, 0, now);
        self.spring.is_settling() || self.spring.value() != prev
    }

    fn advance(&mut self, now: InstantMs) -> bool {
        let prev = self.current_offset();
        let changed = self.spring.advance(now);
        if !self.dragging && !self.grabbed {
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
        self.grabbed = false;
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
    trail_cfg: SpringConfig,
    lead_cfg: SpringConfig,
    reduced: bool,
    rev: u32,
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
            trail_cfg: SpringConfig::DEFAULT,
            lead_cfg: SpringConfig::BOUNCY,
            reduced: false,
            rev: 1,
        }
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    /// Synchronize leading/trailing spring stiffness and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.trail_cfg = motion.spring_config();
        self.lead_cfg = motion.bouncy_spring_config();
        self.start.set_config(self.trail_cfg);
        self.end.set_config(self.lead_cfg);
        self.press.set_config(self.trail_cfg);
        if self.reduced && self.is_settling() {
            self.cancel(now);
            self.rev = self.rev.wrapping_add(1).max(1);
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
        self.rev = self.rev.wrapping_add(1).max(1);
        let _ = now;
    }

    /// Retarget cursor edges smoothly (`BOUNCY` leading edge, `DEFAULT` trailing edge),
    /// preserving live position and velocity on mid-flight reversals.
    pub fn aim(&mut self, pos: i16, len: u16, now: InstantMs) {
        if self.reduced {
            self.snap(pos, len, now);
            return;
        }
        let p = i32::from(pos);
        let e = p.saturating_add(i32::from(len));
        self.start.advance(now);
        self.end.advance(now);
        if p >= self.start.value() {
            self.start.set_config(self.trail_cfg);
            self.end.set_config(self.lead_cfg);
        } else {
            self.start.set_config(self.lead_cfg);
            self.end.set_config(self.trail_cfg);
        }
        self.start.follow(p, now);
        self.end.follow(e, now);
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    /// Trigger inward horizontal squeeze (`0..=4 px`) on press and spring back on release.
    pub fn set_pressed(&mut self, pressed: bool, now: InstantMs) {
        let target = if pressed { 4 } else { 0 };
        if self.reduced {
            self.press.set_detents([target]);
            self.press.set_drag(target);
        } else {
            self.press.follow(target, now);
        }
        self.rev = self.rev.wrapping_add(1).max(1);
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
        let changed = a || b || c;
        if changed {
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.start
            .next_wakeup(now)
            .earlier(self.end.next_wakeup(now))
            .earlier(self.press.next_wakeup(now))
    }

    fn cancel(&mut self, now: InstantMs) {
        self.start.cancel(now);
        self.end.cancel(now);
        self.press.cancel(now);
    }
}
