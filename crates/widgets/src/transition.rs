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
    pub const fn name(self) -> &'static str {
        match self {
            Self::SlideLeft => "Slide left",
            Self::SlideRight => "Slide right",
            Self::SlideUp => "Slide up",
            Self::SlideDown => "Slide down",
            Self::Fade => "Fade",
            Self::FloatUp => "Float up",
            Self::FloatDown => "Float down",
            Self::FloatLeft => "Float left",
            Self::FloatRight => "Float right",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::Pop => "Pop",
            Self::Pulse => "Pulse",
            Self::Shake => "Shake",
            Self::Bounce => "Bounce",
            Self::Flip => "Flip",
        }
    }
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
}
