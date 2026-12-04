//! Spring-driven physics interaction wrappers (`design-system` feature).

use liuli::prelude::*;

/// Allowed horizontal swipe direction(s) for [`SwipeDismiss`] (`Start`/`End` mirror cleanly under RTL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwipeDirection {
    #[default]
    Both,
    Left,
    Right,
    Start,
    End,
}

impl SwipeDirection {
    #[inline]
    pub const fn allows_left(self, is_rtl: bool) -> bool {
        match self {
            Self::Both | Self::Left => true,
            Self::Right => false,
            Self::Start => !is_rtl,
            Self::End => is_rtl,
        }
    }

    #[inline]
    pub const fn allows_right(self, is_rtl: bool) -> bool {
        match self {
            Self::Both | Self::Right => true,
            Self::Left => false,
            Self::Start => is_rtl,
            Self::End => !is_rtl,
        }
    }
}

/// Completion behavior when a [`SwipeDismiss`] gesture passes its threshold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwipeMode {
    /// Slide completely offscreen (`±1120‰`) and collapse flow slot height to `0`.
    #[default]
    Dismiss,
    /// Settle at a fixed reveal offset (`±reveal_px`) without dismissing or collapsing height.
    RevealActions { reveal_px: u16 },
}

/// Horizontal swipe-to-dismiss / swipe-to-reveal gesture controller and spring wrapper (`no_std`, fixed-point).
///
/// Internally normalizes horizontal displacement into permille (`-1050..=1050` of the parent
/// viewport / laid-out card width via [`LayoutMotion`]) so dismissed items always slide 100% off
/// their real container width on any screen size, followed by a smooth vertical flow-slot collapse
/// (`0 -> 1000` permille) before unmounting so sibling rows glide up without a single-frame jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeDismiss {
    pub dismissed: bool,
    pub threshold_permille: u16,
    pub direction: SwipeDirection,
    pub mode: SwipeMode,
    revealed_dir: i8,
    is_rtl: bool,
    ref_width_px: u16,
    drag_permille: i16,
    drag_start_permille: i16,
    last_delta_x: i32,
    last_move_ms: InstantMs,
    vel_px_s: i32,
    dragging: bool,
    grabbed: bool,
    reduced: bool,
    collapse_permille: u16,
    collapse_ms: u16,
    collapse: Playback,
    pub spring: SpringDetents<3>,
}

impl Default for SwipeDismiss {
    fn default() -> Self {
        Self::default_card()
    }
}

impl SwipeDismiss {
    const RELEASE_WINDOW_MS: u64 = 100;
    const EXIT_PERMILLE: i32 = 1120;
    const COLLAPSE_START_PERMILLE: i32 = 1060;

    /// Create a layout-driven controller that triggers dismissal at `28%` (`280‰`) of card width
    /// and slides completely off the parent container (`±1050‰`) before collapsing row height.
    #[inline]
    pub const fn default_card() -> Self {
        Self::with_threshold_permille(280)
    }

    /// Create a layout-driven controller with an explicit fractional threshold (`80..=750` permille).
    #[inline]
    pub const fn with_threshold_permille(threshold_permille: u16) -> Self {
        let th = if threshold_permille < 80 {
            80
        } else if threshold_permille > 750 {
            750
        } else {
            threshold_permille
        };
        Self {
            dismissed: false,
            threshold_permille: th,
            direction: SwipeDirection::Both,
            mode: SwipeMode::Dismiss,
            revealed_dir: 0,
            is_rtl: false,
            ref_width_px: 160,
            drag_permille: 0,
            drag_start_permille: 0,
            last_delta_x: 0,
            last_move_ms: InstantMs(0),
            vel_px_s: 0,
            dragging: false,
            grabbed: false,
            reduced: false,
            collapse_permille: 0,
            collapse_ms: 140,
            collapse: Playback::IDLE,
            spring: SpringDetents::new([-Self::EXIT_PERMILLE, 0, Self::EXIT_PERMILLE], 1)
                .with_config(SpringConfig::DEFAULT.for_permille()),
        }
    }

    #[inline]
    pub const fn with_direction(mut self, direction: SwipeDirection) -> Self {
        self.direction = direction;
        self
    }

    #[inline]
    pub fn with_mode(mut self, mode: SwipeMode) -> Self {
        self.mode = mode;
        self.sync_detents();
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    #[inline]
    pub const fn is_revealed(&self) -> bool {
        self.revealed_dir != 0
    }

    #[inline]
    pub const fn revealed_direction(&self) -> i8 {
        self.revealed_dir
    }

    #[inline]
    fn effective_exit_permille(&self) -> i32 {
        match self.mode {
            SwipeMode::Dismiss => Self::EXIT_PERMILLE,
            SwipeMode::RevealActions { reveal_px } => {
                let ref_w = i64::from(self.ref_width_px.max(1));
                ((i64::from(reveal_px.max(8)) * 1000) / ref_w).clamp(80, 850) as i32
            }
        }
    }

    fn sync_detents(&mut self) {
        let ext = self.effective_exit_permille();
        self.spring.set_detents([-ext, 0, ext]);
    }

    /// Create an undismissed controller from a reference `(threshold_px, reference_extent_px)` ratio.
    ///
    /// At runtime, pointer drags and layout exit automatically adapt to the card's actual laid-out
    /// width (`PointerEvent::size` and [`LayoutMotion`]) rather than stopping at `reference_extent_px`.
    #[inline]
    pub const fn new(threshold_px: u16, dismiss_extent_px: u16) -> Self {
        let extent = if dismiss_extent_px == 0 {
            160
        } else if dismiss_extent_px < threshold_px {
            threshold_px
        } else {
            dismiss_extent_px
        };
        let raw_th = ((threshold_px as u32) * 1000) / (extent as u32);
        let th = if raw_th < 80 {
            80
        } else if raw_th > 750 {
            750
        } else {
            raw_th as u16
        };
        let mut s = Self::with_threshold_permille(th);
        s.ref_width_px = extent;
        s
    }

    /// Synchronize spring dynamics and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.collapse_ms = motion.duration_ms(140).min(u32::from(u16::MAX)) as u16;
        self.spring
            .set_config(motion.spring_config().for_permille());
        if self.reduced {
            if self.spring.is_settling() {
                self.spring.cancel(now);
                self.drag_permille = self.spring.value() as i16;
            }
            if self.dismissed {
                self.collapse = Playback::IDLE;
                self.collapse_permille = 1000;
            }
        }
    }

    #[inline]
    fn damped_permille_for(&self, raw: i32) -> i16 {
        let ext = self.effective_exit_permille();
        let cap = 220;
        let v = if raw > 0 && !self.direction.allows_right(self.is_rtl) {
            (raw / 5).min(60)
        } else if raw < 0 && !self.direction.allows_left(self.is_rtl) {
            (raw / 5).max(-60)
        } else if raw > ext {
            ext.saturating_add(((raw - ext) / 4).min(cap))
        } else if raw < -ext {
            (-ext).saturating_sub(((-ext - raw) / 4).min(cap))
        } else {
            raw
        };
        v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    }

    fn settle_detent_with_vel(&mut self, idx: usize, vel_permille_s: i32, now: InstantMs) {
        self.sync_detents();
        let clamped = idx.min(2);
        let is_reveal = matches!(self.mode, SwipeMode::RevealActions { .. });
        if clamped == 1 || is_reveal {
            self.collapse = Playback::IDLE;
            self.collapse_permille = 0;
        }
        if self.reduced || self.collapse_ms == 0 {
            let v = self.spring.detents()[clamped];
            self.spring.snap_to(clamped, now);
            self.spring.set_drag(v);
            self.drag_permille = v as i16;
            if clamped != 1 && !is_reveal {
                self.collapse = Playback::IDLE;
                self.collapse_permille = 1000;
            }
        } else {
            self.spring.release_to(clamped, vel_permille_s, now);
            if clamped != 1
                && !is_reveal
                && self.spring.value().abs() >= Self::COLLAPSE_START_PERMILLE
            {
                self.start_collapse_if_needed(now);
            }
        }
    }

    fn start_collapse_if_needed(&mut self, now: InstantMs) {
        if !self.dismissed
            || matches!(self.mode, SwipeMode::RevealActions { .. })
            || self.collapse_permille >= 1000
            || self.collapse.running()
        {
            return;
        }
        if self.reduced || self.collapse_ms == 0 {
            self.collapse_permille = 1000;
            self.collapse = Playback::IDLE;
        } else {
            self.collapse
                .play(now, Timing::once(u32::from(self.collapse_ms)));
        }
    }

    #[inline]
    pub fn reset(&mut self, now: InstantMs) {
        self.dismissed = false;
        self.revealed_dir = 0;
        self.dragging = false;
        self.grabbed = false;
        self.drag_permille = 0;
        self.drag_start_permille = 0;
        self.last_delta_x = 0;
        self.vel_px_s = 0;
        self.collapse_permille = 0;
        self.collapse = Playback::IDLE;
        self.settle_detent_with_vel(1, 0, now);
    }

    /// Current horizontal displacement in permille of container width (`-1270..=1270`).
    #[inline]
    pub const fn current_permille(&self) -> i16 {
        if self.dragging {
            self.drag_permille
        } else {
            self.spring.value() as i16
        }
    }

    /// Current vertical flow-slot collapse progress (`0..=1000`).
    #[inline]
    pub const fn collapse_progress(&self) -> u16 {
        self.collapse_permille
    }

    /// Estimated pixel displacement relative to the most recently observed card width.
    #[inline]
    pub const fn current_offset(&self) -> i16 {
        ((self.current_permille() as i32 * self.ref_width_px as i32) / 1000) as i16
    }

    #[inline]
    pub const fn is_fully_dismissed(&self) -> bool {
        self.dismissed
            && !self.dragging
            && !self.grabbed
            && !self.spring.is_settling()
            && self.collapse_permille >= 1000
    }

    /// 4-bit layer opacity fading smoothly as horizontal displacement approaches `1000‰`.
    #[inline]
    pub fn opacity_alpha(&self) -> u8 {
        let mag = u32::from(self.current_permille().unsigned_abs());
        if mag >= 1000 || self.is_fully_dismissed() {
            return 0;
        }
        let remain = 1000u32.saturating_sub(mag);
        ((remain * 15) / 1000).clamp(1, 15) as u8
    }

    #[inline]
    fn observe_width(&mut self, size: Size) -> i32 {
        if size.width > 0 {
            let next = size.width.min(u32::from(u16::MAX)) as u16;
            if next != self.ref_width_px {
                self.ref_width_px = next;
                self.sync_detents();
            }
        }
        i32::from(self.ref_width_px.max(1))
    }

    /// Update swipe drag or release physics from a widget-local [`PointerEvent`]
    /// (`ev.delta` is cumulative relative to gesture start). Returns `(became_dismissed_now, change)`.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> (bool, Change) {
        let ref_w = self.observe_width(ev.size);
        let px_to_permille = |dx: i32| ((i64::from(dx) * 1000) / i64::from(ref_w)) as i32;
        match ev.phase {
            PointerPhase::Down => {
                let _ = self.spring.grab_at(now);
                self.grabbed = false;
                let start =
                    self.spring
                        .value()
                        .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                self.dragging = true;
                self.drag_start_permille = start;
                let next = self.damped_permille_for(
                    i32::from(self.drag_start_permille).saturating_add(px_to_permille(ev.delta.x)),
                );
                self.drag_permille = next;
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
                    self.drag_start_permille = self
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
                let next = self.damped_permille_for(
                    i32::from(self.drag_start_permille).saturating_add(px_to_permille(ev.delta.x)),
                );
                if next != self.drag_permille {
                    self.drag_permille = next;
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
                let next = self.damped_permille_for(
                    i32::from(self.drag_start_permille).saturating_add(px_to_permille(ev.delta.x)),
                );
                if !was_dragging
                    && ev.delta.x == 0
                    && next == 0
                    && !self.spring.is_settling()
                    && !self.collapse.running()
                {
                    return (false, Change::Unchanged);
                }
                let final_dx = ev.delta.x.saturating_sub(self.last_delta_x);
                let vel_px = if final_dx != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(8, 120) as i32;
                    (final_dx * 1000) / dt
                } else if now.saturating_sub(self.last_move_ms) <= Self::RELEASE_WINDOW_MS {
                    self.vel_px_s
                } else {
                    0
                };
                self.drag_permille = next;
                self.vel_px_s = 0;
                let off_permille = i32::from(next);
                self.spring.set_drag(off_permille);
                let vel_permille = px_to_permille(vel_px);
                let fling_vel = if vel_px.abs() >= 180 || vel_permille.abs() >= 900 {
                    vel_permille
                } else {
                    0
                };
                let projected = off_permille.saturating_add(fling_vel * 150 / 1000);
                let thresh = i32::from(self.threshold_permille);
                let target_idx = if projected <= -thresh && self.direction.allows_left(self.is_rtl)
                {
                    0
                } else if projected >= thresh && self.direction.allows_right(self.is_rtl) {
                    2
                } else {
                    1
                };
                match self.mode {
                    SwipeMode::Dismiss => {
                        let did_dismiss = target_idx != 1;
                        let newly_dismissed = did_dismiss && !self.dismissed;
                        self.dismissed = did_dismiss;
                        self.revealed_dir = 0;
                        self.settle_detent_with_vel(target_idx, fling_vel, now);
                        (newly_dismissed, Change::View)
                    }
                    SwipeMode::RevealActions { .. } => {
                        self.dismissed = false;
                        self.revealed_dir = match target_idx {
                            0 => -1,
                            2 => 1,
                            _ => 0,
                        };
                        self.settle_detent_with_vel(target_idx, fling_vel, now);
                        (false, Change::View)
                    }
                }
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.grabbed = false;
                self.dismissed = false;
                self.revealed_dir = 0;
                self.drag_permille = 0;
                self.drag_start_permille = 0;
                self.last_delta_x = 0;
                self.vel_px_s = 0;
                self.collapse_permille = 0;
                self.collapse = Playback::IDLE;
                self.settle_detent_with_vel(1, 0, now);
                (false, Change::View)
            }
        }
    }

    /// Keyboard / rotary fallback supporting `Dismiss`, `SwipeLeft`, and `SwipeRight` filtered by [`SwipeDirection`] and [`SwipeMode`].
    pub fn handle_action(
        &mut self,
        target_key: Key,
        action: UiAction,
        now: InstantMs,
    ) -> (bool, Change) {
        if action.key != target_key {
            return (false, Change::Unchanged);
        }
        let trigger_side = |this: &mut Self, idx: usize| -> (bool, Change) {
            this.dragging = false;
            this.grabbed = false;
            match this.mode {
                SwipeMode::Dismiss => {
                    let newly = !this.dismissed;
                    this.dismissed = true;
                    this.revealed_dir = 0;
                    this.settle_detent_with_vel(idx, 0, now);
                    (newly, Change::View)
                }
                SwipeMode::RevealActions { .. } => {
                    this.dismissed = false;
                    let dir = if idx == 0 { -1 } else { 1 };
                    this.revealed_dir = dir;
                    this.settle_detent_with_vel(idx, 0, now);
                    (false, Change::View)
                }
            }
        };
        match action.kind {
            ActionKind::Activate => {
                if matches!(self.mode, SwipeMode::RevealActions { .. }) {
                    if self.revealed_dir != 0 {
                        self.revealed_dir = 0;
                        self.dragging = false;
                        self.grabbed = false;
                        self.settle_detent_with_vel(1, 0, now);
                        return (false, Change::View);
                    }
                    if self.direction.allows_right(self.is_rtl) {
                        trigger_side(self, 2)
                    } else if self.direction.allows_left(self.is_rtl) {
                        trigger_side(self, 0)
                    } else {
                        (false, Change::Unchanged)
                    }
                } else if self.direction.allows_right(self.is_rtl) {
                    trigger_side(self, 2)
                } else if self.direction.allows_left(self.is_rtl) {
                    trigger_side(self, 0)
                } else {
                    (false, Change::Unchanged)
                }
            }
            ActionKind::Dismiss => {
                if matches!(self.mode, SwipeMode::RevealActions { .. }) && self.revealed_dir != 0 {
                    self.revealed_dir = 0;
                    self.dragging = false;
                    self.grabbed = false;
                    self.settle_detent_with_vel(1, 0, now);
                    return (false, Change::View);
                }
                if self.direction.allows_right(self.is_rtl) {
                    trigger_side(self, 2)
                } else if self.direction.allows_left(self.is_rtl) {
                    trigger_side(self, 0)
                } else {
                    (false, Change::Unchanged)
                }
            }
            ActionKind::SwipeRight if self.direction.allows_right(self.is_rtl) => {
                trigger_side(self, 2)
            }
            ActionKind::SwipeLeft if self.direction.allows_left(self.is_rtl) => {
                trigger_side(self, 0)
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
        ui.container(
            key,
            NodeKind::Column,
            NodeProps {
                pointer_capture: InputSpec::PAN_X.pointer_capture,
                ..props
            },
            f,
        )?;
        let p = self.current_permille();
        if p != 0 {
            ui.set_layout_motion(key, LayoutMotion::IDENTITY.with_offset(p, 0))?;
        }
        if liuli::core::capacity::HAS_LAYOUT_PLUS && self.collapse_permille > 0 {
            ui.set_flow_collapse_y(key, self.collapse_permille)?;
        }
        let alpha = self.opacity_alpha();
        if alpha < 15 && !is_mono && SurfaceStyle::has_layers_support() {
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
        self.drag_permille = self.spring.value() as i16;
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
        let prev_p = self.current_permille();
        let prev_c = self.collapse_permille;
        let mut changed = self.spring.advance(now);
        if !self.dragging && !self.grabbed {
            self.drag_permille = self.spring.value() as i16;
            if self.dismissed
                && (!self.spring.is_settling()
                    || self.spring.value().abs() >= Self::COLLAPSE_START_PERMILLE)
            {
                self.start_collapse_if_needed(now);
            }
        }
        if self.collapse.running() {
            changed |= self.collapse.advance(now);
            let eased = Easing::EaseOutCubic.apply(i64::from(self.collapse.progress()));
            self.collapse_permille = eased.clamp(0, 1000) as u16;
            if self.collapse.finished_at(now) {
                self.collapse_permille = 1000;
                self.collapse = Playback::IDLE;
            }
        }
        if self.dismissed
            && !self.dragging
            && !self.grabbed
            && self.collapse_permille >= 1000
            && self.spring.value().abs() >= 1020
            && self.spring.is_settling()
        {
            self.spring.cancel(now);
            self.drag_permille = self.spring.value() as i16;
            changed = true;
        }
        changed || self.current_permille() != prev_p || self.collapse_permille != prev_c
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.spring
            .next_wakeup(now)
            .earlier(self.collapse.next_wakeup(now))
    }

    fn cancel(&mut self, now: InstantMs) {
        self.spring.cancel(now);
        self.collapse.cancel(now);
        self.dragging = false;
        self.grabbed = false;
        self.drag_permille = self.spring.value() as i16;
        if self.dismissed {
            self.collapse_permille = 1000;
        }
    }
}

/// Dual-edge spring selection cursor (`DEFAULT` trailing edge + `BOUNCY` leading edge + inward press squeeze).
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
    has_resolved: bool,
    rev: u32,
}

impl Default for SpringCursor {
    fn default() -> Self {
        Self::new(0, 0)
    }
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
            has_resolved: false,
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

    /// Resolve target `(origin, extent)` directly from `target_key`'s laid-out rectangle
    /// relative to its parent container (`horizontal = true` tracks X/width; `false` tracks Y/height).
    pub fn resolve_target(
        &mut self,
        target_key: Key,
        parent_key: Key,
        horizontal: bool,
        cx: &LayoutContext<'_>,
        now: InstantMs,
    ) -> bool {
        let (Some(tr), Some(pr)) = (cx.current_rect(target_key), cx.current_rect(parent_key))
        else {
            return false;
        };
        let (pos, len) = if horizontal {
            (
                (tr.x - pr.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                tr.w.clamp(2, u32::from(u16::MAX)) as u16,
            )
        } else {
            (
                (tr.y - pr.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                tr.h.clamp(2, u32::from(u16::MAX)) as u16,
            )
        };
        let cur_p = self.start.detents()[0];
        let cur_e = self.end.detents()[0];
        if self.has_resolved
            && cur_p == i32::from(pos)
            && cur_e == i32::from(pos).saturating_add(i32::from(len))
        {
            return false;
        }
        if !self.has_resolved {
            self.has_resolved = true;
            self.snap(pos, len, now);
        } else {
            self.aim(pos, len, now);
        }
        true
    }

    /// Trigger proportional inward squeeze on press and spring back on release.
    pub fn set_pressed(&mut self, pressed: bool, now: InstantMs) {
        let span_len = (self.end.detents()[0] - self.start.detents()[0]).abs();
        let squeeze_px = ((span_len / 9).clamp(1, 5)) as i32;
        let target = if pressed { squeeze_px } else { 0 };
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

/// Viewport-relative edge swipe-back navigation controller with RTL mirroring and spring rebound (`mono-design-system` feature).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeBack {
    pub spring: SpringDetents<2>,
    drag_origin_permille: i16,
    drag_px: i16,
    pub threshold_permille: u16,
    pub bezel_px: u8,
    is_rtl: bool,
    dragging: bool,
    reduced: bool,
}

impl Default for SwipeBack {
    fn default() -> Self {
        Self::new()
    }
}

impl SwipeBack {
    /// Create an interactive edge swipe-back controller defaulting to a `180‰` pop threshold and adaptive bezel.
    #[inline]
    pub const fn new() -> Self {
        Self {
            spring: SpringDetents::new([0, 1050], 0)
                .with_config(SpringConfig::DEFAULT.for_permille()),
            drag_origin_permille: 0,
            drag_px: 0,
            threshold_permille: 180,
            bezel_px: 0,
            is_rtl: false,
            dragging: false,
            reduced: false,
        }
    }

    #[inline]
    pub const fn with_threshold_permille(mut self, permille: u16) -> Self {
        self.threshold_permille = if permille < 80 {
            80
        } else if permille > 750 {
            750
        } else {
            permille
        };
        self
    }

    #[inline]
    pub const fn with_bezel_px(mut self, px: u8) -> Self {
        self.bezel_px = px;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    #[inline]
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.spring
            .set_config(motion.spring_config().for_permille());
        if self.reduced && self.spring.is_settling() {
            self.spring.cancel(now);
        }
    }

    #[inline]
    pub fn reset(&mut self, now: InstantMs) {
        self.dragging = false;
        self.drag_origin_permille = 0;
        self.drag_px = 0;
        self.spring.snap_to(0, now);
    }

    #[inline]
    pub fn is_settling(&self) -> bool {
        self.spring.is_settling()
    }

    #[inline]
    pub const fn drag_px(&self) -> i16 {
        self.drag_px
    }

    #[inline]
    pub fn offset_permille(&self) -> i16 {
        let p = self.spring.value().clamp(0, 1050) as i16;
        if self.is_rtl { -p } else { p }
    }

    /// Process edge pointer events (`Down` / `Move` / `Up` / `Cancel`), returning `(popped, change)`.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> (bool, Change) {
        let ref_w = ev.size.width.max(1) as i32;
        let raw_dx = if self.is_rtl { -ev.delta.x } else { ev.delta.x };
        let to_permille = |dx: i32| ((i64::from(dx) * 1000) / i64::from(ref_w)) as i32;
        match ev.phase {
            PointerPhase::Down => {
                let _ = self.spring.grab_at(now);
                let origin = self.spring.value().clamp(0, 1050) as i16;
                self.drag_origin_permille = origin;
                self.dragging = true;
                let p = (i32::from(origin) + to_permille(raw_dx)).clamp(0, 1050);
                self.drag_px = ((p * ref_w) / 1000).clamp(0, i32::from(i16::MAX)) as i16;
                self.spring.set_drag(p);
                (false, Change::View)
            }
            PointerPhase::Move => {
                let p = (i32::from(self.drag_origin_permille) + to_permille(raw_dx)).clamp(0, 1050);
                let dx = ((p * ref_w) / 1000).clamp(0, i32::from(i16::MAX)) as i16;
                if dx != self.drag_px || self.spring.value() != p {
                    self.drag_px = dx;
                    self.spring.set_drag(p);
                    (false, Change::View)
                } else {
                    (false, Change::Unchanged)
                }
            }
            PointerPhase::Up => {
                let total_p =
                    (i32::from(self.drag_origin_permille) + to_permille(raw_dx)).clamp(0, 1050);
                self.dragging = false;
                self.drag_origin_permille = 0;
                self.drag_px = 0;
                self.spring.set_drag(total_p);
                if total_p >= i32::from(self.threshold_permille) {
                    if self.reduced {
                        self.spring.snap_to(1, now);
                    } else {
                        self.spring.release_to(1, 0, now);
                    }
                    (true, Change::View)
                } else {
                    if self.reduced {
                        self.spring.snap_to(0, now);
                    } else {
                        self.spring.release_to(0, 0, now);
                    }
                    (false, Change::View)
                }
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.drag_origin_permille = 0;
                self.drag_px = 0;
                if self.reduced {
                    self.spring.snap_to(0, now);
                } else {
                    self.spring.release_to(0, 0, now);
                }
                (false, Change::View)
            }
        }
    }

    /// Attach edge-pan preemption (`LEFT` in LTR, `RIGHT` in RTL) and live slide offset to `detail_key`.
    pub fn attach(
        &self,
        ui: &mut Children<'_, '_>,
        detail_key: Key,
        interactive: bool,
    ) -> Result<(), BuildError> {
        if interactive {
            let bezel = if self.bezel_px > 0 {
                self.bezel_px
            } else {
                let vw = ui.viewport_size().width;
                if vw > 0 {
                    (vw / 14).clamp(10, 24) as u8
                } else {
                    24
                }
            };
            let edge = if self.is_rtl {
                EdgeMask::RIGHT
            } else {
                EdgeMask::LEFT
            };
            ui.set_edge_pan(detail_key, edge, bezel)?;
        }
        let off = self.offset_permille();
        if off != 0 {
            ui.set_layout_motion(detail_key, LayoutMotion::IDENTITY.with_offset(off, 0))?;
        }
        Ok(())
    }
}

impl Animation for SwipeBack {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.spring.advance(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.spring.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.spring.cancel(now);
    }
}
