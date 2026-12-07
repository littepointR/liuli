use liuli::prelude::*;

/// The output of a transition mapping. Opacity is 0..=15, a full Y turn is 256 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionFrame {
    pub layout: LayoutMotion,
    pub opacity: u8,
    pub turn: u8,
}
impl TransitionFrame {
    pub const IDENTITY: Self = Self {
        layout: LayoutMotion::IDENTITY,
        opacity: 15,
        turn: 0,
    };
    /// Call after declaring and decorating the target. Layout motion also moves its hit region.
    pub fn apply(self, ui: &mut Children<'_, '_>, key: Key) -> Result<(), BuildError> {
        ui.set_layout_motion(key, self.layout)?;
        if SurfaceStyle::has_layers_support() && (self.opacity < 15 || self.turn != 0) {
            ui.animate_layer(key, self.opacity, self.turn)?;
        }
        Ok(())
    }
}

/// Theme-level timing, preset and curve for an entrance, exit or page change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionStyle {
    pub kind: TransitionKind,
    pub duration_ms: u32,
    pub curve: Curve,
}
impl TransitionStyle {
    pub const fn new(kind: TransitionKind, duration_ms: u32, easing: Easing) -> Self {
        Self {
            kind,
            duration_ms,
            curve: Curve::Builtin(easing),
        }
    }
    pub const fn with_kind(self, kind: TransitionKind) -> Self {
        Self { kind, ..self }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionRole {
    Page,
    Entrance,
    Exit,
}

/// Presets can also be sampled directly for custom drawing.
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub enum TransitionKind {
    #[default]
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    Fade,
    FloatUp,
    FloatDown,
    FloatLeft,
    FloatRight,
    ZoomIn,
    ZoomOut,
    Pop,
    Pulse,
    Shake,
    Bounce,
    Flip,
}

impl TransitionKind {
    pub const ALL: [Self; 16] = [
        Self::SlideLeft,
        Self::SlideRight,
        Self::SlideUp,
        Self::SlideDown,
        Self::Fade,
        Self::FloatUp,
        Self::FloatDown,
        Self::FloatLeft,
        Self::FloatRight,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Pop,
        Self::Pulse,
        Self::Shake,
        Self::Bounce,
        Self::Flip,
    ];
    pub fn frame(self, progress: i16) -> TransitionFrame {
        let p = i32::from(progress);
        let rem = (1000 - p).clamp(-32767, 32767) as i16;
        let mut f = TransitionFrame::IDENTITY;
        let fade = (3 + (12 * p + 500) / 1000).clamp(0, 15) as u8;
        let t = p.clamp(0, 1000);
        match self {
            Self::SlideLeft => f.layout.x = rem,
            Self::SlideRight => f.layout.x = -rem,
            Self::SlideUp => f.layout.y = rem,
            Self::SlideDown => f.layout.y = -rem,
            Self::Fade => {
                f.opacity = fade;
                if !SurfaceStyle::has_layers_support() {
                    f.layout.grow = -rem / 8;
                }
            }
            Self::FloatUp | Self::FloatDown | Self::FloatLeft | Self::FloatRight => {
                f.opacity = fade;
                match self {
                    Self::FloatUp => f.layout.y = rem / 4,
                    Self::FloatDown => f.layout.y = -rem / 4,
                    Self::FloatLeft => f.layout.x = rem / 4,
                    _ => f.layout.x = -rem / 4,
                }
            }
            Self::ZoomIn => f.layout.grow = -rem / 2,
            Self::ZoomOut => f.layout.grow = rem / 2,
            Self::Pop => f.layout.grow = ((Easing::EaseOutBack.apply(t.into()) - 1000) / 2) as i16,
            Self::Pulse => f.layout.grow = (t * (1000 - t) / 1250) as i16,
            Self::Bounce => {
                f.layout.y = ((Easing::EaseOutBounce.apply(t.into()) - 1000) / 3) as i16
            }
            Self::Shake => {
                // Four alternating excursions, tapering to rest.
                let phase = t * 8 % 2000;
                let wave = if phase < 500 {
                    phase
                } else if phase < 1500 {
                    1000 - phase
                } else {
                    phase - 2000
                };
                f.layout.x = (wave * (1000 - t) / 4000) as i16;
            }
            Self::Flip => {
                f.turn = (i32::from(rem) * 60 / 1000) as u8;
                if !SurfaceStyle::has_layers_support() {
                    f.layout.grow = -rem / 2;
                }
            }
        }
        f
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PageTransition {
    kind: TransitionKind,
    clock: Playback,
    curve: Curve,
    mapping: Option<fn(i16) -> TransitionFrame>,
    scale_permille: i16,
}
impl PartialEq for PageTransition {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.clock == other.clock
            && self.curve == other.curve
            && self.scale_permille == other.scale_permille
            && match (self.mapping, other.mapping) {
                (Some(a), Some(b)) => core::ptr::fn_addr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}
impl Eq for PageTransition {}
impl PageTransition {
    pub const IDLE: Self = Self {
        kind: TransitionKind::SlideLeft,
        clock: Playback::IDLE,
        curve: Curve::Builtin(Easing::EaseOutCubic),
        mapping: None,
        scale_permille: 1000,
    };
    pub const fn new() -> Self {
        Self::IDLE
    }
    pub const fn kind(&self) -> TransitionKind {
        self.kind
    }
    pub const fn with_easing(mut self, easing: Easing) -> Self {
        self.curve = Curve::Builtin(easing);
        self
    }
    pub const fn with_curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
    /// Apply a live preference change to an already playing transition.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        if motion.reduced {
            self.clock.finish(now);
        }
    }
    pub fn play_styled(
        &mut self,
        motion: crate::Motion,
        role: TransitionRole,
        local: Option<TransitionStyle>,
        now: InstantMs,
    ) {
        let spec = local.unwrap_or(match role {
            TransitionRole::Page => motion.page,
            TransitionRole::Entrance => motion.entrance,
            TransitionRole::Exit => motion.exit,
        });
        self.curve = spec.curve;
        let timing = Timing {
            reverse: role == TransitionRole::Exit,
            ..Timing::once(if motion.reduced { 0 } else { spec.duration_ms })
        };
        self.play(spec.kind, now, timing);
    }

    pub fn start(&mut self, kind: TransitionKind, now: InstantMs, duration_ms: u32) {
        self.play(kind, now, Timing::once(duration_ms));
    }
    pub fn play(&mut self, kind: TransitionKind, now: InstantMs, mut timing: Timing) {
        let mut scale = 1000i16;
        if self.mapping.is_none()
            && self.clock.running()
            && !timing.reverse
            && timing.duration_ms > 0
        {
            let prev_p = self.clock.progress_at(now);
            if (1..1000).contains(&prev_p) {
                let reversed = matches!(
                    (self.kind, kind),
                    (TransitionKind::SlideLeft, TransitionKind::SlideRight)
                        | (TransitionKind::SlideRight, TransitionKind::SlideLeft)
                        | (TransitionKind::SlideUp, TransitionKind::SlideDown)
                        | (TransitionKind::SlideDown, TransitionKind::SlideUp)
                );
                if reversed {
                    let covered = self.curve.sample(prev_p).clamp(250, 1000);
                    scale = ((i32::from(covered) * i32::from(self.scale_permille)) / 1000)
                        .clamp(250, 1000) as i16;
                    timing.duration_ms = ((u64::from(timing.duration_ms) * u64::from(scale as u16))
                        .div_ceil(1000))
                    .max(16) as u32;
                }
            }
        }
        self.kind = kind;
        self.mapping = None;
        self.scale_permille = scale;
        self.clock.play(now, timing);
    }
    pub fn play_custom(&mut self, map: fn(i16) -> TransitionFrame, now: InstantMs, timing: Timing) {
        self.mapping = Some(map);
        self.scale_permille = 1000;
        self.clock.play(now, timing);
    }
    fn frame_at_progress(&self, p: u16) -> TransitionFrame {
        let eased = self.curve.sample(p);
        match self.mapping {
            Some(map) => map(eased),
            None => {
                let mut f = self.kind.frame(eased);
                if self.scale_permille != 1000 {
                    f.layout.x =
                        ((i32::from(f.layout.x) * i32::from(self.scale_permille)) / 1000) as i16;
                    f.layout.y =
                        ((i32::from(f.layout.y) * i32::from(self.scale_permille)) / 1000) as i16;
                }
                f
            }
        }
    }
    /// Most recent engine sample. Suitable for declaring the whole animated subtree.
    pub fn frame(&self) -> TransitionFrame {
        self.frame_at_progress(self.clock.progress())
    }
    pub fn is_active(&self, now: InstantMs) -> bool {
        !self.clock.finished_at(now)
    }
    pub fn progress_per_mille(&self, now: InstantMs) -> i32 {
        self.curve.sample(self.clock.progress_at(now)).into()
    }
    pub fn offset_for(&self, screen: Size, now: InstantMs) -> (i16, i16) {
        let m = self.frame_at_progress(self.clock.progress_at(now)).layout;
        let px = |fraction, extent| {
            (i64::from(fraction) * i64::from(extent) / 1000).clamp(i16::MIN.into(), i16::MAX.into())
                as i16
        };
        (px(m.x, screen.width), px(m.y, screen.height))
    }
    pub fn alpha_for(&self, now: InstantMs) -> u8 {
        self.frame_at_progress(self.clock.progress_at(now)).opacity
    }
    pub fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.clock
            .next_sample_at(now)
            .map_or(NextWakeup::OnEvent, NextWakeup::At)
    }
    /// Compatibility with callers supplying a pixel viewport. For all properties use frame().apply().
    pub fn apply(
        &self,
        ui: &mut Children<'_, '_>,
        target_key: Key,
        screen: Size,
        now: InstantMs,
    ) -> Result<(), BuildError> {
        let (dx, dy) = self.offset_for(screen, now);
        ui.set_offset(target_key, dx, dy)
    }
}
impl Animation for PageTransition {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.clock.advance(now)
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.clock.next_wakeup(now)
    }
    fn cancel(&mut self, now: InstantMs) {
        self.clock.cancel(now);
    }
}
impl Default for PageTransition {
    fn default() -> Self {
        Self::IDLE
    }
}

/// Bidirectional enter/exit presence controller for dialogs, popovers, and toasts.
///
/// Uses zero-layer `LayoutMotion` transforms and scrim alpha interpolation so floating
/// overlays animate cleanly on both open and close without offscreen layer pressure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayPresence {
    pub presence: Presence,
}

impl OverlayPresence {
    pub const IDLE: Self = Self::new(180, 150);

    #[inline]
    pub const fn new(enter_ms: u32, exit_ms: u32) -> Self {
        Self {
            presence: Presence::new(
                false,
                enter_ms,
                exit_ms,
                DualCurve::new(
                    Curve::Builtin(Easing::EaseOutCubic),
                    Curve::Builtin(Easing::SmoothStep),
                ),
            ),
        }
    }

    /// Construct an initially closed [`OverlayPresence`] parameterized by [`crate::Motion`].
    #[inline]
    pub const fn from_motion(motion: crate::Motion) -> Self {
        let enter_ms = motion.duration_ms(180);
        let exit_ms = motion.duration_ms(150);
        let enter_curve = match motion.state_curve {
            Some(&StyleCurve::Bezier(b)) => Curve::Bezier(b),
            Some(&StyleCurve::Samples(s)) => Curve::Samples(s),
            None => Curve::Builtin(motion.toggle_easing),
        };
        let exit_curve = Curve::Builtin(Self::paired_exit_easing(motion.toggle_easing));
        Self {
            presence: Presence::new(
                false,
                enter_ms,
                exit_ms,
                DualCurve::new(enter_curve, exit_curve),
            ),
        }
    }

    const fn paired_exit_easing(enter: Easing) -> Easing {
        match enter {
            Easing::EaseOutCubic | Easing::EaseOutBack | Easing::EaseOutQuad => Easing::SmoothStep,
            Easing::EaseInCubic => Easing::EaseOutCubic,
            Easing::EaseInQuad => Easing::EaseOutQuad,
            other => other,
        }
    }

    pub fn set_timing(&mut self, enter_ms: u32, exit_ms: u32, easing: Easing, now: InstantMs) {
        self.presence.set_timing(
            enter_ms,
            exit_ms,
            DualCurve::new(
                Curve::Builtin(easing),
                Curve::Builtin(Self::paired_exit_easing(easing)),
            ),
            now,
        );
    }

    /// Synchronize enter/exit durations, easing/bouncy curves, and reduced-motion snap from `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.sync_motion(motion, None, None, now);
    }

    /// Synchronize enter/exit durations, optional preset transition styles, and curves from `motion`.
    pub fn sync_motion(
        &mut self,
        motion: crate::Motion,
        enter: Option<TransitionStyle>,
        exit: Option<TransitionStyle>,
        now: InstantMs,
    ) {
        let enter_ms = motion.duration_ms(enter.map_or(180, |s| s.duration_ms));
        let exit_ms = motion.duration_ms(exit.map_or(150, |s| s.duration_ms));
        let enter_curve = match enter {
            Some(s) => s.curve,
            None => match motion.state_curve {
                Some(&curve) => Curve::from(curve),
                None => Curve::Builtin(motion.toggle_easing),
            },
        };
        let exit_curve = match exit {
            Some(s) => s.curve,
            None => Curve::Builtin(Self::paired_exit_easing(motion.toggle_easing)),
        };
        self.presence.set_timing(
            enter_ms,
            exit_ms,
            DualCurve::new(enter_curve, exit_curve),
            now,
        );
    }

    pub fn set_open(&mut self, open: bool, now: InstantMs) {
        self.presence.set_present(open, now);
    }

    #[inline]
    pub const fn is_open(&self) -> bool {
        matches!(
            self.presence.phase(),
            PresencePhase::Entering | PresencePhase::Visible
        )
    }

    #[inline]
    pub const fn is_closing(&self) -> bool {
        matches!(self.presence.phase(), PresencePhase::Exiting)
    }

    #[inline]
    pub const fn is_mounted(&self) -> bool {
        self.presence.is_mounted()
    }

    /// Closing overlays drop to [`OverlayPolicy::Modeless`] so underlying buttons stay clickable.
    #[inline]
    pub const fn policy(&self, active_policy: OverlayPolicy) -> OverlayPolicy {
        if self.is_open() {
            active_policy
        } else {
            OverlayPolicy::Modeless
        }
    }

    #[inline]
    pub fn scrim_alpha(&self, max_alpha: u8) -> u8 {
        let p = i32::from(self.presence.progress()).clamp(0, 1000);
        ((i32::from(max_alpha) * p + 500) / 1000).clamp(0, 15) as u8
    }

    fn emit_layout_motion(
        ui: &mut Children<'_, '_>,
        key: Key,
        motion: LayoutMotion,
    ) -> Result<(), BuildError> {
        if motion != LayoutMotion::IDENTITY {
            ui.set_layout_motion(key, motion)?;
        }
        Ok(())
    }

    pub fn apply_dialog(
        &self,
        ui: &mut Children<'_, '_>,
        panel_key: Key,
    ) -> Result<(), BuildError> {
        let prog = i32::from(self.presence.progress()).clamp(0, 1200);
        let rem = 1000 - prog;
        let alpha = ((prog.clamp(0, 1000) * 15 + 500) / 1000).clamp(0, 15) as u8;
        if alpha < 15 && SurfaceStyle::has_layers_support() {
            ui.animate_layer(panel_key, alpha, 0)?;
        }
        let grow_scale = if SurfaceStyle::has_layers_support() {
            -rem * 180 / 1000
        } else {
            -rem * 750 / 1000
        };
        let motion = LayoutMotion {
            grow: grow_scale.clamp(-950, 140) as i16,
            y: (rem * 28 / 1000).clamp(-80, 80) as i16,
            ..LayoutMotion::IDENTITY
        };
        Self::emit_layout_motion(ui, panel_key, motion)
    }

    pub fn apply_popover(
        &self,
        ui: &mut Children<'_, '_>,
        portal_key: Key,
    ) -> Result<(), BuildError> {
        let prog = i32::from(self.presence.progress()).clamp(0, 1200);
        let rem = 1000 - prog;
        let alpha = ((prog.clamp(0, 1000) * 15 + 500) / 1000).clamp(0, 15) as u8;
        if alpha < 15 && SurfaceStyle::has_layers_support() {
            ui.animate_layer(portal_key, alpha, 0)?;
        }
        let grow = (-rem * 120 / 1000).clamp(-300, 100) as i16;
        let grow_x = (rem * 40 / 1000).clamp(-60, 120) as i16;
        let grow_y_span = if SurfaceStyle::has_layers_support() {
            240
        } else {
            860
        };
        let grow_y = (-rem * grow_y_span / 1000).clamp(-960, 120) as i16;
        let y = (-rem * 18 / 1000).clamp(-60, 40) as i16;
        if grow == 0 && grow_x == 0 && grow_y == 0 && y == 0 {
            return Ok(());
        }
        let motion = LayoutMotion {
            x: 0,
            y,
            grow,
            grow_x,
            grow_y,
            ..LayoutMotion::IDENTITY
        }
        .with_pivot(500, 0);
        Self::emit_layout_motion(ui, portal_key, motion)
    }

    pub fn apply_toast(&self, ui: &mut Children<'_, '_>, toast_key: Key) -> Result<(), BuildError> {
        let prog = i32::from(self.presence.progress()).clamp(0, 1200);
        let rem = 1000 - prog;
        let alpha = ((prog.clamp(0, 1000) * 15 + 500) / 1000).clamp(0, 15) as u8;
        if alpha < 15 && SurfaceStyle::has_layers_support() {
            ui.animate_layer(toast_key, alpha, 0)?;
        }
        let motion = LayoutMotion {
            grow: (-rem * 120 / 1000).clamp(-250, 100) as i16,
            y: (rem * 140 / 1000).clamp(-80, 220) as i16,
            ..LayoutMotion::IDENTITY
        };
        Self::emit_layout_motion(ui, toast_key, motion)?;
        let vh = ui.viewport_size().height.clamp(48, 1024) as i32;
        let exit_px = ((rem * (vh / 6).clamp(28, 64)) / 1000).clamp(-32, 96) as i16;
        if exit_px != 0 {
            ui.set_offset(toast_key, 0, exit_px)?;
        }
        Ok(())
    }
}

impl Default for OverlayPresence {
    fn default() -> Self {
        Self::IDLE
    }
}

impl Animation for OverlayPresence {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.presence.advance(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.presence.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.presence.cancel(now);
    }
}

/// Coordinates exclusive overlay state `K`, exit animation [`OverlayPresence`], and pointer/modal unblocking during close.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlaySlot<K: Copy + Eq> {
    active: Option<K>,
    closing: Option<K>,
    queued: Option<K>,
    presence: OverlayPresence,
}

impl<K: Copy + Eq> Default for OverlaySlot<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Eq> OverlaySlot<K> {
    #[inline]
    pub const fn new() -> Self {
        Self {
            active: None,
            closing: None,
            queued: None,
            presence: OverlayPresence::IDLE,
        }
    }

    #[inline]
    pub const fn active(&self) -> Option<K> {
        self.active
    }

    #[inline]
    pub fn rendered(&self) -> Option<K> {
        if self.active.is_some() {
            self.active
        } else if self.presence.is_mounted() {
            self.closing
        } else {
            None
        }
    }

    #[inline]
    pub fn is_mounted(&self) -> bool {
        self.rendered().is_some()
    }

    #[inline]
    pub const fn presence(&self) -> &OverlayPresence {
        &self.presence
    }

    #[inline]
    pub const fn presence_mut(&mut self) -> &mut OverlayPresence {
        &mut self.presence
    }

    /// Open `id`, queuing it behind an ongoing exit animation if another modal is currently closing.
    pub fn open(&mut self, id: K, now: InstantMs) {
        if self.active == Some(id) {
            self.queued = None;
            self.closing = None;
            self.presence.set_open(true, now);
            return;
        }
        if self.rendered().is_some() && self.rendered() != Some(id) {
            if let Some(prev) = self.active.take() {
                self.closing = Some(prev);
            }
            self.presence.set_open(false, now);
            if self.presence.is_mounted() {
                self.queued = Some(id);
                return;
            }
        }
        self.closing = None;
        self.queued = None;
        self.active = Some(id);
        self.presence.set_open(true, now);
    }

    pub fn close(&mut self, now: InstantMs) {
        self.queued = None;
        if let Some(prev) = self.active.take() {
            self.closing = Some(prev);
            self.presence.set_open(false, now);
            if !self.presence.is_mounted() {
                self.closing = None;
            }
        }
    }

    pub fn cancel(&mut self, now: InstantMs) {
        self.active = None;
        self.closing = None;
        self.queued = None;
        self.presence.cancel(now);
    }

    pub fn sync_motion(
        &mut self,
        motion: crate::Motion,
        enter: Option<TransitionStyle>,
        exit: Option<TransitionStyle>,
        now: InstantMs,
    ) {
        self.presence.sync_motion(motion, enter, exit, now);
        if self.active.is_none() && !self.presence.is_mounted() {
            self.closing = None;
            if let Some(next) = self.queued.take() {
                self.active = Some(next);
                self.presence.set_open(true, now);
            }
        }
    }
}

impl<K: Copy + Eq> Animation for OverlaySlot<K> {
    fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = self.presence.advance(now);
        if self.active.is_none() && !self.presence.is_mounted() {
            if self.closing.take().is_some() {
                changed = true;
            }
            if let Some(next) = self.queued.take() {
                self.active = Some(next);
                self.presence.set_open(true, now);
                changed = true;
            }
        }
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.presence.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        OverlaySlot::cancel(self, now);
    }
}

/// Timed ephemeral toast lifecycle combining show deadline + [`OverlayPresence`] enter/exit fade.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ToastController<T: Copy = TextRef> {
    payload: Option<T>,
    until: Option<InstantMs>,
    presence: OverlayPresence,
}

impl<T: Copy> Default for ToastController<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy> ToastController<T> {
    #[inline]
    pub const fn new() -> Self {
        Self {
            payload: None,
            until: None,
            presence: OverlayPresence::IDLE,
        }
    }

    #[inline]
    pub const fn instant() -> Self {
        Self {
            payload: None,
            until: None,
            presence: OverlayPresence::new(0, 0),
        }
    }

    #[inline]
    pub const fn deadline(&self) -> Option<InstantMs> {
        self.until
    }

    pub fn tick(&mut self, now: InstantMs) -> bool {
        let mut changed = false;
        if let Some(deadline) = self.until
            && now >= deadline
        {
            self.until = None;
            self.presence.set_open(false, now);
            changed = true;
        }
        changed |= self.presence.advance(now);
        if !self.presence.is_mounted() && self.payload.take().is_some() {
            changed = true;
        }
        changed
    }

    pub fn show(&mut self, payload: T, duration_ms: u64, now: InstantMs) {
        self.payload = Some(payload);
        self.until = Some(InstantMs(now.0.saturating_add(duration_ms)));
        self.presence.set_open(true, now);
    }

    pub fn dismiss(&mut self, now: InstantMs) {
        self.until = None;
        self.presence.set_open(false, now);
        if !self.presence.is_mounted() {
            self.payload = None;
        }
    }

    #[inline]
    pub fn current(&self) -> Option<T> {
        self.presence.is_mounted().then_some(self.payload).flatten()
    }

    #[inline]
    pub fn is_open(&self) -> bool {
        self.presence.is_open()
    }

    #[inline]
    pub const fn presence(&self) -> &OverlayPresence {
        &self.presence
    }

    pub fn sync_motion(
        &mut self,
        motion: crate::Motion,
        enter: Option<TransitionStyle>,
        exit: Option<TransitionStyle>,
        now: InstantMs,
    ) {
        self.presence.sync_motion(motion, enter, exit, now);
        if !self.presence.is_mounted() {
            self.payload = None;
        }
    }
}

impl<T: Copy> Animation for ToastController<T> {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.tick(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        let anim_wake = self.presence.next_wakeup(now);
        match (self.until, anim_wake) {
            (None, w) => w,
            (Some(t), NextWakeup::OnEvent) => {
                if now >= t {
                    NextWakeup::Now
                } else {
                    NextWakeup::At(t)
                }
            }
            (Some(t), NextWakeup::Now) => {
                let _ = t;
                NextWakeup::Now
            }
            (Some(t), NextWakeup::At(a)) => NextWakeup::At(if t < a { t } else { a }),
        }
    }

    fn cancel(&mut self, now: InstantMs) {
        self.until = None;
        self.payload = None;
        self.presence.cancel(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_roles_resolve_local_curves_and_finish_in_the_correct_direction() {
        let mut motion = crate::Motion::SNAPPY;
        motion.exit = TransitionStyle::new(TransitionKind::SlideDown, 200, Easing::Linear);
        let mut t = PageTransition::new();
        t.play_styled(motion, TransitionRole::Exit, None, InstantMs(10));
        assert_eq!(t.frame(), TransitionFrame::IDENTITY);
        t.advance(InstantMs(110));
        assert_eq!(t.frame().layout.y, -500);
        t.apply_motion(motion.with_reduced(true), InstantMs(111));
        assert_eq!(t.frame().layout.y, -1000);
        assert_eq!(t.next_wakeup(InstantMs(111)), NextWakeup::OnEvent);
        let local = TransitionStyle {
            kind: TransitionKind::FloatLeft,
            curve: Curve::Custom(|_| 250),
            duration_ms: 800,
        };
        t.play_styled(
            motion,
            TransitionRole::Entrance,
            Some(local),
            InstantMs(120),
        );
        t.advance(InstantMs(170));
        assert_eq!(t.frame(), TransitionKind::FloatLeft.frame(250));
        t.play_styled(
            crate::Motion::REDUCED,
            TransitionRole::Entrance,
            Some(local),
            InstantMs(200),
        );
        assert_eq!(t.frame(), TransitionFrame::IDENTITY);
        assert_eq!(t.next_wakeup(InstantMs(200)), NextWakeup::OnEvent);
    }

    #[test]
    fn custom_curve_and_mapping_share_the_clock_and_freeze_at_event_time() {
        fn lift(p: i16) -> TransitionFrame {
            TransitionFrame {
                layout: LayoutMotion {
                    y: (1000 - p) / 2,
                    ..LayoutMotion::IDENTITY
                },
                opacity: (i32::from(p) * 15 / 1000) as u8,
                turn: (p / 20) as u8,
            }
        }
        let mut t = PageTransition::new()
            .with_curve(Curve::Custom(|p| (u32::from(p).pow(2) / 1000) as i16));
        t.play_custom(lift, InstantMs(10), Timing::once(100));
        t.advance(InstantMs(50));
        assert_eq!(t.frame(), lift(160));
        assert_eq!(t.offset_for(Size::new(300, 100), InstantMs(50)), (0, 42));
        t.cancel(InstantMs(60));
        assert_eq!(t.frame(), lift(250));
        assert_eq!(t.next_wakeup(InstantMs(70)), NextWakeup::OnEvent);
        t.start(TransitionKind::SlideDown, InstantMs(100), 0);
        assert_eq!(t.frame(), TransitionFrame::IDENTITY);
    }

    #[test]
    fn transition_frame_apply_succeeds_across_presets_with_and_without_layers() {
        struct NoopSink;
        impl liuli::render::DisplaySink for NoopSink {
            type Error = core::convert::Infallible;
            fn flush_rect(&mut self, _: Rect, _: &[u16]) -> Result<(), Self::Error> {
                Ok(())
            }
        }
        struct TrApp;
        impl App for TrApp {
            type Model = TransitionFrame;
            type ViewState = ();
            type Msg = ();
            fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
                Change::Unchanged
            }
            fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
                None
            }
            fn view(frame: &Self::Model) -> impl Scene {
                layout(
                    Key(1),
                    Props::new().size(Length::Fill(1), Length::Fill(1)),
                    move |ui| {
                        ui.column(
                            Key(2),
                            Props::new().size(Length::Px(120), Length::Px(80)),
                            |_| Ok(()),
                        )?;
                        frame.apply(ui, Key(2))
                    },
                )
            }
        }
        let font = liuli::text::misc_fixed::medium_6x10();
        let mut storage = Storage::new();
        for kind in [
            TransitionKind::FloatUp,
            TransitionKind::Fade,
            TransitionKind::Flip,
        ] {
            let mut tr = PageTransition::new();
            tr.start(kind, InstantMs(0), 200);
            tr.advance(InstantMs(60));
            let f = tr.frame();
            assert!(
                f.opacity < 15 || f.turn != 0,
                "{kind:?} mid-flight frame should carry opacity/turn"
            );
            let mut eng = Engine::<TrApp, _>::new_in_place(
                &mut storage,
                f,
                font,
                Rect::new(0, 0, 160, 120),
                InstantMs(0),
            )
            .expect("TransitionFrame::apply must succeed regardless of liuli/layers");
            let mut sink = NoopSink;
            let mut band = [0u16; 160 * 8];
            let _ = eng.present(&mut sink, &mut band);
        }
    }

    #[cfg(feature = "page-transitions")]
    #[test]
    fn navigation_transition_push_swipe_pop_and_reduced_motion() {
        #[derive(Copy, Clone, Eq, PartialEq, Debug)]
        enum Route {
            Home,
            Detail(u8),
        }
        let tok = |r: Route| match r {
            Route::Home => PageToken::new(0, 0),
            Route::Detail(id) => PageToken::new(1, u32::from(id)),
        };

        let mut nav = NavigationTransition::<Route, 4>::new(Route::Home);
        assert_eq!(nav.current(), Route::Home);
        assert!(!nav.can_pop());
        assert!(nav.active_transition(tok).is_none());

        // Animated push Home -> Detail(1)
        let ch = nav
            .push(Route::Detail(1), crate::Motion::default(), InstantMs(0))
            .unwrap();
        assert_eq!(ch, Change::View);
        assert_eq!(nav.current(), Route::Detail(1));
        assert!(nav.is_active());
        let tr0 = nav.active_transition(tok).unwrap();
        assert_eq!(tr0.underlay, tok(Route::Home));
        assert_eq!(tr0.overlay, tok(Route::Detail(1)));
        assert!(tr0.live_underlay);

        // Advance partway -> progress must be strictly between 0 and 1000!
        nav.tick(InstantMs(48));
        let mid_push = nav.active_transition(tok).unwrap();
        assert!(
            (50..=950).contains(&mid_push.progress_permille),
            "push spring must interpolate smoothly, got {}",
            mid_push.progress_permille
        );
        // Advance until settled
        let mut t = 64u64;
        while nav.is_active() && t < 2000 {
            nav.tick(InstantMs(t));
            t += 16;
        }
        assert!(!nav.is_active());
        assert!(nav.active_transition(tok).is_none());

        // Interactive swipe-back past threshold -> springs to pop
        let ev_down = PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(8, 50),
            delta: Point::zero(),
            size: Size::new(200, 100),
            drag_threshold_px: 8,
        };
        assert_eq!(
            nav.handle_swipe_pointer(ev_down, crate::Motion::default(), InstantMs(t)),
            Change::Unchanged
        );
        let ev_move = PointerEvent {
            phase: PointerPhase::Move,
            delta: Point::new(100, 0),
            ..ev_down
        };
        assert_eq!(
            nav.handle_swipe_pointer(ev_move, crate::Motion::default(), InstantMs(t + 16)),
            Change::Unchanged
        );
        let mid = nav.active_transition(tok).unwrap();
        assert_eq!(mid.progress_permille, 500);
        assert_eq!(mid.underlay, tok(Route::Home));
        assert_eq!(mid.overlay, tok(Route::Detail(1)));

        let ev_up = PointerEvent {
            phase: PointerPhase::Up,
            delta: Point::new(100, 0),
            ..ev_down
        };
        nav.handle_swipe_pointer(ev_up, crate::Motion::default(), InstantMs(t + 32));
        let mut t2 = t + 48;
        while nav.is_active() && t2 < t + 2000 {
            nav.tick(InstantMs(t2));
            t2 += 16;
        }
        assert!(!nav.is_active());
        assert_eq!(nav.current(), Route::Home);

        // Reduced motion pushes and pops immediately without entering dual flight
        nav.push(Route::Detail(2), crate::Motion::REDUCED, InstantMs(t2))
            .unwrap();
        assert!(!nav.is_active());
        assert_eq!(nav.current(), Route::Detail(2));
        nav.pop(crate::Motion::REDUCED, InstantMs(t2 + 16));
        assert!(!nav.is_active());
        assert_eq!(nav.current(), Route::Home);
    }

    #[cfg(feature = "page-transitions")]
    #[test]
    fn tab_transition_picks_direction_and_settles() {
        let mut tt = TabTransition::<u8>::new();
        tt.switch_indexed(0, 0, 2, 2, crate::Motion::default(), InstantMs(0));
        let tr = tt.active_transition(PageToken::from_page_id).unwrap();
        assert_eq!(tr.style, DualTransitionStyle::PushLeft);
        assert_eq!(tr.underlay, PageToken::from_page_id(0));
        assert_eq!(tr.overlay, PageToken::from_page_id(2));
        assert!(tt.tick(InstantMs(120)));
        assert!(tt.tick(InstantMs(500)));
        assert!(!tt.is_active());

        // Switching backward picks PushRight
        tt.switch_indexed(2, 2, 0, 0, crate::Motion::default(), InstantMs(600));
        let tr_back = tt.active_transition(PageToken::from_page_id).unwrap();
        assert_eq!(tr_back.style, DualTransitionStyle::PushRight);
        assert_eq!(tr_back.underlay, PageToken::from_page_id(2));
        assert_eq!(tr_back.overlay, PageToken::from_page_id(0));

        // Reduced motion completes immediately
        tt.switch_indexed(0, 0, 1, 1, crate::Motion::REDUCED, InstantMs(700));
        assert!(!tt.is_active());
    }
}

/// Container builder marking the page transition stage so surrounding chrome stays stationary.
#[cfg(feature = "page-transitions")]
#[derive(Clone, Copy, Debug)]
pub struct PageStage {
    props: NodeProps,
}

#[cfg(feature = "page-transitions")]
impl Default for PageStage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "page-transitions")]
impl PageStage {
    #[inline]
    pub const fn new() -> Self {
        let mut props = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        props.clip_children = true;
        Self { props }
    }

    #[inline]
    pub const fn from_props(mut props: NodeProps) -> Self {
        props.clip_children = true;
        Self { props }
    }

    #[inline]
    pub const fn width(mut self, w: Length) -> Self {
        self.props.width = w;
        self
    }

    #[inline]
    pub const fn height(mut self, h: Length) -> Self {
        self.props.height = h;
        self
    }

    #[inline]
    pub const fn bg(mut self, color: Rgb565) -> Self {
        self.props.bg = Some(color);
        self
    }

    #[inline]
    pub const fn padding(mut self, padding: EdgeInsets) -> Self {
        self.props.padding = padding;
        self
    }

    #[inline]
    pub const fn gap(mut self, gap: u16) -> Self {
        self.props.gap = gap;
        self
    }

    #[inline]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        content: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        ui.page_stage(key, self.props, content)
    }
}

#[cfg(feature = "page-transitions")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavPhase {
    Idle,
    Pushing,
    Popping,
    Dragging,
    SettlingPop,
    SettlingBack,
}

/// Dual-page stack navigation controller combining [`crate::Navigator`], spring-driven push/pop
/// transitions, and interruptible interactive edge swipe-back (`page-transitions` feature).
///
/// Both pages remain live during transitions with zero extra node budget (`1x MAX_NODES` per tree)
/// and zero full-screen pixel framebuffers.
#[cfg(feature = "page-transitions")]
pub struct NavigationTransition<R: Copy + Eq, const N: usize> {
    navigator: crate::Navigator<R, N>,
    underlay: R,
    overlay: R,
    phase: NavPhase,
    style: DualTransitionStyle,
    live_underlay: bool,
    threshold_permille: u16,
    bezel_px: u8,
    is_rtl: bool,
    drag_origin_permille: i32,
    last_dx_px: i32,
    last_move_ms: InstantMs,
    vel_permille_s: i32,
    spring: SpringDetents<2>,
}

#[cfg(feature = "page-transitions")]
impl<R: Copy + Eq, const N: usize> NavigationTransition<R, N> {
    /// Create a stack transition controller starting at `root` with iOS/Android-style
    /// [`DualTransitionStyle::COVER_LEFT`] motion and live underlay updates enabled.
    pub const fn new(root: R) -> Self {
        Self {
            navigator: crate::Navigator::new(root),
            underlay: root,
            overlay: root,
            phase: NavPhase::Idle,
            style: DualTransitionStyle::COVER_LEFT,
            live_underlay: true,
            threshold_permille: 250,
            bezel_px: 0,
            is_rtl: false,
            drag_origin_permille: 1000,
            last_dx_px: 0,
            last_move_ms: InstantMs(0),
            vel_permille_s: 0,
            spring: SpringDetents::new([0, 1000], 1)
                .with_config(SpringConfig::DEFAULT.for_permille()),
        }
    }

    #[inline]
    pub const fn style(mut self, style: DualTransitionStyle) -> Self {
        self.style = style;
        self
    }

    #[inline]
    pub const fn live_underlay(mut self, live: bool) -> Self {
        self.live_underlay = live;
        self
    }

    #[inline]
    pub const fn threshold_permille(mut self, permille: u16) -> Self {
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
    pub const fn bezel_px(mut self, px: u8) -> Self {
        self.bezel_px = px;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    #[inline]
    pub fn current(&self) -> R {
        self.navigator.current()
    }

    #[inline]
    pub fn previous(&self) -> Option<R> {
        self.navigator.previous()
    }

    #[inline]
    pub const fn depth(&self) -> usize {
        self.navigator.depth()
    }

    #[inline]
    pub const fn can_pop(&self) -> bool {
        self.navigator.can_pop()
    }

    #[inline]
    pub const fn navigator(&self) -> &crate::Navigator<R, N> {
        &self.navigator
    }

    #[inline]
    pub fn navigator_mut(&mut self) -> &mut crate::Navigator<R, N> {
        &mut self.navigator
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        !matches!(self.phase, NavPhase::Idle)
    }

    #[inline]
    pub const fn is_dragging(&self) -> bool {
        matches!(self.phase, NavPhase::Dragging)
    }

    #[inline]
    pub fn progress_permille(&self) -> u16 {
        self.spring.value().clamp(0, 1000) as u16
    }

    /// Synchronize spring dynamics and reduced-motion immediate completion with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.spring
            .set_config(motion.spring_config().for_permille());
        if (motion.reduced || motion.state_ms == 0) && self.is_active() {
            if matches!(self.phase, NavPhase::Popping | NavPhase::SettlingPop) {
                let _ = self.navigator.pop();
            }
            self.spring.cancel(now);
            self.spring.set_drag(1000);
            self.spring.snap_to(1, now);
            self.phase = NavPhase::Idle;
        }
    }

    /// Push `page` onto the stack with an animated dual-page transition (or instantly when `motion.reduced`).
    pub fn push(&mut self, page: R, motion: crate::Motion, now: InstantMs) -> Result<Change, R> {
        if matches!(self.phase, NavPhase::Popping | NavPhase::SettlingPop) {
            let _ = self.navigator.pop();
            self.phase = NavPhase::Idle;
        }
        let prev = self.navigator.current();
        self.navigator.push(page)?;
        if motion.reduced || motion.state_ms == 0 || prev == page {
            self.phase = NavPhase::Idle;
            self.spring.set_drag(1000);
            self.spring.snap_to(1, now);
            return Ok(Change::View);
        }
        self.underlay = prev;
        self.overlay = page;
        self.phase = NavPhase::Pushing;
        self.spring
            .set_config(motion.spring_config().for_permille());
        self.spring.set_drag(0);
        self.spring.release_to(1, 0, now);
        Ok(Change::View)
    }

    /// Pop the top route with an animated dual-page transition (or instantly when `motion.reduced`).
    pub fn pop(&mut self, motion: crate::Motion, now: InstantMs) -> Option<Change> {
        let prev = self.navigator.previous()?;
        let cur = self.navigator.current();
        if motion.reduced || motion.state_ms == 0 {
            let _ = self.navigator.pop();
            self.phase = NavPhase::Idle;
            self.spring.set_drag(1000);
            self.spring.snap_to(1, now);
            return Some(Change::View);
        }
        let start_val = if self.is_active() && self.underlay == prev && self.overlay == cur {
            self.spring.value().clamp(0, 1000)
        } else {
            1000
        };
        self.underlay = prev;
        self.overlay = cur;
        self.phase = NavPhase::Popping;
        self.spring
            .set_config(motion.spring_config().for_permille());
        self.spring.set_drag(start_val);
        self.spring.release_to(0, 0, now);
        Some(Change::Unchanged)
    }

    /// Handle edge-pan pointer events for interactive swipe-back.
    ///
    /// Returns `Change::Unchanged` during continuous dragging and spring settling so the engine
    /// updates the split offset with zero tree rebuilds, and `Change::View` if a reduced-motion
    /// pop commits immediately.
    pub fn handle_swipe_pointer(
        &mut self,
        ev: PointerEvent,
        motion: crate::Motion,
        now: InstantMs,
    ) -> Change {
        let Some(prev) = self.navigator.previous() else {
            return Change::Unchanged;
        };
        let cur = self.navigator.current();
        self.is_rtl = ev.rtl;
        let ref_w = ev.size.width.max(1) as i32;
        let raw_dx = if ev.rtl { -ev.delta.x } else { ev.delta.x };
        let to_permille = |dx: i32| ((i64::from(dx) * 1000) / i64::from(ref_w)) as i32;
        let reduced = motion.reduced || motion.state_ms == 0;

        match ev.phase {
            PointerPhase::Down => {
                let _ = self.spring.grab_at(now);
                let origin = if self.is_active() && self.underlay == prev && self.overlay == cur {
                    self.spring.value().clamp(0, 1000)
                } else {
                    1000
                };
                self.underlay = prev;
                self.overlay = cur;
                self.drag_origin_permille = origin;
                self.last_dx_px = raw_dx;
                self.last_move_ms = now;
                self.vel_permille_s = 0;
                self.phase = NavPhase::Dragging;
                let p = (origin - to_permille(raw_dx)).clamp(0, 1000);
                self.spring.set_drag(p);
                Change::Unchanged
            }
            PointerPhase::Move if matches!(self.phase, NavPhase::Dragging) => {
                let dt = now.saturating_sub(self.last_move_ms);
                if dt > 0 {
                    let step_p = to_permille(raw_dx - self.last_dx_px);
                    // Progress decreases as user drags right (`raw_dx > 0`).
                    self.vel_permille_s =
                        ((-i64::from(step_p) * 1000) / dt as i64).clamp(-6000, 6000) as i32;
                    self.last_dx_px = raw_dx;
                    self.last_move_ms = now;
                }
                let p = (self.drag_origin_permille - to_permille(raw_dx)).clamp(0, 1000);
                self.spring.set_drag(p);
                Change::Unchanged
            }
            PointerPhase::Up if matches!(self.phase, NavPhase::Dragging) => {
                let p = (self.drag_origin_permille - to_permille(raw_dx)).clamp(0, 1000);
                self.spring.set_drag(p);
                let commit_pop =
                    p <= 1000 - i32::from(self.threshold_permille) || self.vel_permille_s <= -800;
                if reduced {
                    self.phase = NavPhase::Idle;
                    self.spring.set_drag(1000);
                    self.spring.snap_to(1, now);
                    if commit_pop {
                        let _ = self.navigator.pop();
                        return Change::View;
                    }
                    return Change::Unchanged;
                }
                self.spring
                    .set_config(motion.spring_config().for_permille());
                if commit_pop {
                    self.phase = NavPhase::SettlingPop;
                    self.spring.release_to(0, self.vel_permille_s, now);
                } else {
                    self.phase = NavPhase::SettlingBack;
                    self.spring.release_to(1, self.vel_permille_s, now);
                }
                Change::Unchanged
            }
            PointerPhase::Cancel if matches!(self.phase, NavPhase::Dragging) => {
                if reduced {
                    self.phase = NavPhase::Idle;
                    self.spring.set_drag(1000);
                    self.spring.snap_to(1, now);
                } else {
                    self.spring
                        .set_config(motion.spring_config().for_permille());
                    self.phase = NavPhase::SettlingBack;
                    self.spring.release_to(1, 0, now);
                }
                Change::Unchanged
            }
            _ => Change::Unchanged,
        }
    }

    /// Attach edge-pan preemption (`LEFT` in LTR, `RIGHT` in RTL) to `stage_key` when `can_pop()`.
    #[cfg(feature = "interactive-overlays")]
    pub fn attach_swipe(
        &self,
        ui: &mut Children<'_, '_>,
        stage_key: Key,
    ) -> Result<(), BuildError> {
        if !self.can_pop() {
            return Ok(());
        }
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
        let edge = if self.is_rtl || ui.is_rtl() {
            EdgeMask::RIGHT
        } else {
            EdgeMask::LEFT
        };
        ui.set_edge_pan(stage_key, edge, bezel)
    }

    /// Advance spring physics at `now`, popping the route automatically once a pop settles.
    pub fn tick(&mut self, now: InstantMs) -> bool {
        if matches!(self.phase, NavPhase::Idle | NavPhase::Dragging) {
            return false;
        }
        let moved = self.spring.advance(now);
        if !self.spring.is_settling() {
            if matches!(self.phase, NavPhase::Popping | NavPhase::SettlingPop) {
                let _ = self.navigator.pop();
            }
            self.phase = NavPhase::Idle;
            self.spring.set_drag(1000);
            self.spring.snap_to(1, now);
            return true;
        }
        moved
    }

    #[inline]
    pub fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        if matches!(self.phase, NavPhase::Idle | NavPhase::Dragging) {
            NextWakeup::OnEvent
        } else {
            self.spring.next_wakeup(now)
        }
    }

    fn effective_style(&self) -> DualTransitionStyle {
        if !self.is_rtl {
            return self.style;
        }
        match self.style {
            DualTransitionStyle::PushLeft => DualTransitionStyle::PushRight,
            DualTransitionStyle::PushRight => DualTransitionStyle::PushLeft,
            DualTransitionStyle::CoverLeft {
                parallax_permille,
                scrim_alpha,
                shadow_px,
            } => DualTransitionStyle::CoverRight {
                parallax_permille,
                scrim_alpha,
                shadow_px,
            },
            DualTransitionStyle::CoverRight {
                parallax_permille,
                scrim_alpha,
                shadow_px,
            } => DualTransitionStyle::CoverLeft {
                parallax_permille,
                scrim_alpha,
                shadow_px,
            },
            other => other,
        }
    }

    /// Return the active [`ActiveTransition`] descriptor for [`App::transition`], or `None` when idle.
    pub fn active_transition(&self, to_token: impl Fn(R) -> PageToken) -> Option<ActiveTransition> {
        if !self.is_active() {
            return None;
        }
        Some(
            ActiveTransition::new(
                to_token(self.underlay),
                to_token(self.overlay),
                self.effective_style(),
                self.progress_permille(),
            )
            .live_underlay(self.live_underlay),
        )
    }
}

#[cfg(feature = "page-transitions")]
impl<R: Copy + Eq, const N: usize> Animation for NavigationTransition<R, N> {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.tick(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        NavigationTransition::next_wakeup(self, now)
    }

    fn cancel(&mut self, now: InstantMs) {
        if matches!(self.phase, NavPhase::Popping | NavPhase::SettlingPop) {
            let _ = self.navigator.pop();
        }
        self.phase = NavPhase::Idle;
        self.spring.cancel(now);
    }
}

/// Directional dual-page transition controller for [`crate::Tabs`] / [`crate::TabController`].
#[cfg(feature = "page-transitions")]
#[derive(Clone, Copy, Debug)]
pub struct TabTransition<Id: Copy + Eq> {
    flight: Option<(Id, Id, DualTransitionStyle)>,
    style_forward: DualTransitionStyle,
    style_backward: DualTransitionStyle,
    clock: Playback,
    curve: Curve,
    live_underlay: bool,
}

#[cfg(feature = "page-transitions")]
impl<Id: Copy + Eq> Default for TabTransition<Id> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "page-transitions")]
impl<Id: Copy + Eq> TabTransition<Id> {
    pub const fn new() -> Self {
        Self {
            flight: None,
            style_forward: DualTransitionStyle::PushLeft,
            style_backward: DualTransitionStyle::PushRight,
            clock: Playback::IDLE,
            curve: Curve::Builtin(Easing::EaseOutCubic),
            live_underlay: true,
        }
    }

    #[inline]
    pub const fn styles(
        mut self,
        forward: DualTransitionStyle,
        backward: DualTransitionStyle,
    ) -> Self {
        self.style_forward = forward;
        self.style_backward = backward;
        self
    }

    #[inline]
    pub const fn live_underlay(mut self, live: bool) -> Self {
        self.live_underlay = live;
        self
    }

    #[inline]
    pub const fn with_curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.flight.is_some()
    }

    /// Returns `true` if `id` is currently visible as either the underlay or overlay of an active transition.
    #[inline]
    pub fn is_visible(&self, id: Id) -> bool {
        self.flight
            .is_some_and(|(from, to, _)| from == id || to == id)
    }

    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        if motion.reduced {
            self.clock.finish(now);
            self.flight = None;
        }
    }

    /// Start a dual-page transition from `from` to `to` with explicit style, duration, and curve.
    pub fn switch_with_style(
        &mut self,
        from: Id,
        to: Id,
        style: DualTransitionStyle,
        duration_ms: u32,
        curve: Curve,
        now: InstantMs,
    ) {
        if from == to || duration_ms == 0 {
            self.flight = None;
            self.clock.finish(now);
            return;
        }
        self.curve = curve;
        self.flight = Some((from, to, style));
        self.clock.play(now, Timing::once(duration_ms));
    }

    /// Start a dual-page transition from `from` to `to` along `forward` direction.
    pub fn switch(
        &mut self,
        from: Id,
        to: Id,
        forward: bool,
        motion: crate::Motion,
        now: InstantMs,
    ) {
        if from == to || motion.reduced || motion.page.duration_ms == 0 {
            self.flight = None;
            self.clock.finish(now);
            return;
        }
        let style = if forward {
            self.style_forward
        } else {
            self.style_backward
        };
        self.switch_with_style(
            from,
            to,
            style,
            motion.page.duration_ms,
            motion.page.curve,
            now,
        );
    }

    /// Convenience wrapper deriving slide direction from tab indices (`to_idx >= from_idx` => forward).
    pub fn switch_indexed(
        &mut self,
        from: Id,
        from_idx: usize,
        to: Id,
        to_idx: usize,
        motion: crate::Motion,
        now: InstantMs,
    ) {
        self.switch(from, to, to_idx >= from_idx, motion, now);
    }

    pub fn tick(&mut self, now: InstantMs) -> bool {
        if self.flight.is_none() {
            return false;
        }
        let changed = self.clock.advance(now);
        if self.clock.finished_at(now) {
            self.flight = None;
            return true;
        }
        changed
    }

    pub fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        if self.flight.is_none() {
            NextWakeup::OnEvent
        } else {
            self.clock
                .next_sample_at(now)
                .map_or(NextWakeup::OnEvent, NextWakeup::At)
        }
    }

    pub fn active_transition(
        &self,
        to_token: impl Fn(Id) -> PageToken,
    ) -> Option<ActiveTransition> {
        let (from, to, style) = self.flight?;
        let p = self.curve.sample(self.clock.progress()).clamp(0, 1000) as u16;
        Some(
            ActiveTransition::new(to_token(from), to_token(to), style, p)
                .live_underlay(self.live_underlay),
        )
    }
}

#[cfg(feature = "page-transitions")]
impl<Id: Copy + Eq> Animation for TabTransition<Id> {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.tick(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        TabTransition::next_wakeup(self, now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.flight = None;
        self.clock.cancel(now);
    }
}
