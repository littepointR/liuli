//! Deterministic, allocation-free animation sampled against the engine's monotonic clock.
use crate::time::{ANIM_SAMPLE_INTERVAL_MS, Easing, InstantMs, NextWakeup, ScrollPhysics};

/// A model-owned animation registered by stable widget key in `App::animations`.
pub trait Animation {
    fn sync_state(&mut self, _focused: bool, _hovered: bool, _now: InstantMs) -> bool {
        false
    }
    /// Freeze in-flight motion at `now` when pointer contact lands on this widget's subtree.
    /// Returns `true` if sampled visual state changed.
    fn grab(&mut self, _now: InstantMs) -> bool {
        false
    }
    /// Resume settling if a prior [`Animation::grab`] was released without an explicit drag/action.
    fn release_grab(&mut self, _now: InstantMs) -> bool {
        false
    }
    fn advance(&mut self, now: InstantMs) -> bool;
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup;
    fn cancel(&mut self, now: InstantMs);
}

impl Animation for ScrollPhysics {
    fn advance(&mut self, now: InstantMs) -> bool {
        ScrollPhysics::advance(self, now)
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        ScrollPhysics::next_wakeup(self, now)
    }
    fn cancel(&mut self, now: InstantMs) {
        self.release(now);
        self.set_offset(self.offset().clamp(self.min_offset, self.max_offset));
    }
}

/// Normalized time is in thousandths. Interior values may overshoot for spring-like motion.
#[derive(Clone, Copy, Debug)]
pub enum Curve {
    Builtin(Easing),
    Bezier(CubicBezier),
    Custom(fn(u16) -> i16),
    Samples(&'static [i16; 17]),
}

impl Curve {
    pub fn sample(self, time: u16) -> i16 {
        match time {
            0 => 0,
            1000.. => 1000,
            t => match self {
                Self::Builtin(e) => e.apply(t.into()) as i16,
                Self::Bezier(b) => b.sample(t),
                Self::Custom(f) => f(t),
                Self::Samples(points) => StyleCurve::Samples(points).sample(t),
            },
        }
    }
}
impl From<Easing> for Curve {
    fn from(e: Easing) -> Self {
        Self::Builtin(e)
    }
}
impl PartialEq for Curve {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Builtin(a), Self::Builtin(b)) => a == b,
            (Self::Bezier(a), Self::Bezier(b)) => a == b,
            (Self::Samples(a), Self::Samples(b)) => a == b,
            (Self::Custom(a), Self::Custom(b)) => core::ptr::fn_addr_eq(a, b),
            _ => false,
        }
    }
}
impl Eq for Curve {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubicBezier {
    x1: u16,
    y1: i16,
    x2: u16,
    y2: i16,
}
impl CubicBezier {
    /// X control points must be within 0..=1000. Y may overshoot.
    pub const fn new(x1: u16, y1: i16, x2: u16, y2: i16) -> Option<Self> {
        if x1 > 1000 || x2 > 1000 {
            return None;
        }
        Some(Self { x1, y1, x2, y2 })
    }
    fn sample(self, time: u16) -> i16 {
        // Invert x(t) before evaluating y(t). Fixed-point bisection also handles flat tangents.
        fn axis(t: i64, a: i64, b: i64) -> i64 {
            let u = 4096 - t;
            (3 * u * u * t * a + 3 * u * t * t * b + t * t * t * 1000) / (4096_i64.pow(3))
        }
        let (mut lo, mut hi) = (0, 4096);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if axis(mid, self.x1.into(), self.x2.into()) < time.into() {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        axis(lo, self.y1.into(), self.y2.into()) as i16
    }
}

/// A flash-resident curve for declarative widget styles. Samples are equally spaced in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleCurve {
    Bezier(CubicBezier),
    Samples(&'static [i16; 17]),
}
impl StyleCurve {
    pub fn sample(self, time: u16) -> i16 {
        match time {
            0 => 0,
            1000.. => 1000,
            t => match self {
                Self::Bezier(curve) => curve.sample(t),
                Self::Samples(points) => {
                    let position = usize::from(t) * 16;
                    let i = position / 1000;
                    let a = if i == 0 { 0 } else { points[i] };
                    let b = if i == 15 { 1000 } else { points[i + 1] };
                    interpolate(a.into(), b.into(), (position % 1000) as i16) as i16
                }
            },
        }
    }
}
impl From<StyleCurve> for Curve {
    fn from(curve: StyleCurve) -> Self {
        match curve {
            StyleCurve::Bezier(b) => Self::Bezier(b),
            StyleCurve::Samples(s) => Self::Samples(s),
        }
    }
}

pub(crate) fn interpolate(from: i32, to: i32, progress: i16) -> i32 {
    (i64::from(from) + (i64::from(to) - i64::from(from)) * i64::from(progress) / 1000)
        .clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

/// A key's curve leads from this value to the next. Times are normalized to 0..=1000.
#[derive(Clone, Copy, Debug)]
pub struct Keyframe {
    pub at: u16,
    pub value: i32,
    pub curve: Curve,
}
impl Keyframe {
    pub const fn new(at: u16, value: i32, curve: Curve) -> Self {
        Self { at, value, curve }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Keyframes<'a>(&'a [Keyframe]);
impl<'a> Keyframes<'a> {
    pub fn new(keys: &'a [Keyframe]) -> Option<Self> {
        if keys.first()?.at != 0
            || keys.last()?.at != 1000
            || keys.windows(2).any(|w| w[0].at >= w[1].at)
        {
            return None;
        }
        Some(Self(keys))
    }
    pub fn sample(&self, time: u16) -> i32 {
        let idx = self.0.partition_point(|k| k.at <= time) - 1;
        let start = self.0[idx];
        let Some(end) = self.0.get(idx + 1) else {
            return start.value;
        };
        let t = u32::from(time - start.at) * 1000 / u32::from(end.at - start.at);
        interpolate(start.value, end.value, start.curve.sample(t as u16))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Times(core::num::NonZeroU16),
    Forever,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub duration_ms: u32,
    pub delay_ms: u32,
    pub repeat: Repeat,
    /// Start at the last keyframe, e.g. to play an entry effect as an exit.
    pub reverse: bool,
    /// Reverse direction on alternating traversals.
    pub alternate: bool,
}
impl Timing {
    pub const fn once(duration_ms: u32) -> Self {
        Self {
            duration_ms,
            delay_ms: 0,
            repeat: Repeat::Once,
            reverse: false,
            alternate: false,
        }
    }
}

/// One clock for any number of parallel properties. Sample keyframes or a custom mapping
/// with its progress. Sleeping through frames still lands on the correct traversal and endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playback {
    timing: Timing,
    begins: InstantMs,
    next: Option<InstantMs>,
    progress: u16,
}
impl Playback {
    pub const IDLE: Self = Self {
        timing: Timing::once(0),
        begins: InstantMs(0),
        next: None,
        progress: 1000,
    };
    pub fn play(&mut self, now: InstantMs, timing: Timing) {
        self.timing = timing;
        self.begins = now.saturating_add(timing.delay_ms.into());
        self.next = Some(self.begins);
        self.progress = if timing.reverse { 1000 } else { 0 };
        self.advance(now);
    }
    pub const fn progress(&self) -> u16 {
        self.progress
    }
    pub const fn running(&self) -> bool {
        self.next.is_some()
    }
    pub(crate) const fn end_once(&self) -> InstantMs {
        self.begins.saturating_add(self.timing.duration_ms as u64)
    }
    fn position(&self, now: InstantMs) -> (u16, Option<InstantMs>) {
        if now < self.begins {
            return (
                if self.timing.reverse { 1000 } else { 0 },
                Some(self.begins),
            );
        }
        let dt = now.saturating_sub(self.begins);
        let dur = u64::from(self.timing.duration_ms);
        let count = match self.timing.repeat {
            Repeat::Once => Some(1),
            Repeat::Times(n) => Some(u64::from(n.get())),
            Repeat::Forever => None,
        };
        if dur == 0 || count.is_some_and(|n| dt >= n * dur) || now.0 == u64::MAX {
            let reverse =
                self.timing.reverse ^ (self.timing.alternate && count.is_some_and(|n| n % 2 == 0));
            return (if reverse { 0 } else { 1000 }, None);
        }
        let within = dt % dur;
        let p = (within * 1000 / dur) as u16;
        let reverse = self.timing.reverse ^ (self.timing.alternate && dt / dur % 2 == 1);
        (
            if reverse { 1000 - p } else { p },
            Some(now.saturating_add(ANIM_SAMPLE_INTERVAL_MS.min(dur - within))),
        )
    }
    /// Finish a finite animation, or the current traversal of a repeating animation.
    pub fn finish(&mut self, now: InstantMs) {
        if !self.running() {
            return;
        }
        let odd = match self.timing.repeat {
            Repeat::Once => false,
            Repeat::Times(n) => n.get() % 2 == 0,
            Repeat::Forever => {
                now.saturating_sub(self.begins) / u64::from(self.timing.duration_ms.max(1)) % 2 == 1
            }
        };
        self.progress = if self.timing.reverse ^ (self.timing.alternate && odd) {
            0
        } else {
            1000
        };
        self.next = None;
    }

    pub fn progress_at(&self, now: InstantMs) -> u16 {
        if self.running() {
            self.position(now).0
        } else {
            self.progress
        }
    }
    pub fn finished_at(&self, now: InstantMs) -> bool {
        !self.running() || self.position(now).1.is_none()
    }
    /// Next absolute sampling time for callers driving an analytical clock manually.
    pub fn next_sample_at(&self, now: InstantMs) -> Option<InstantMs> {
        if self.running() {
            self.position(now).1
        } else {
            None
        }
    }
}
impl Default for Playback {
    fn default() -> Self {
        Self::IDLE
    }
}
impl Animation for Playback {
    fn advance(&mut self, now: InstantMs) -> bool {
        if self.next.is_none_or(|due| now < due) {
            return false;
        }
        let (p, next) = self.position(now);
        let changed = self.progress != p || next.is_none();
        self.progress = p;
        self.next = next;
        changed
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        match self.next {
            None => NextWakeup::OnEvent,
            Some(due) if due <= now => NextWakeup::Now,
            Some(due) => NextWakeup::At(due),
        }
    }
    fn cancel(&mut self, now: InstantMs) {
        self.progress = self.progress_at(now);
        self.next = None;
    }
}

/// Separate forward/reverse curves (standard pattern for shared-element & enter/exit asymmetry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DualCurve {
    pub forward: Curve,
    pub reverse: Curve,
}

impl DualCurve {
    pub const fn new(forward: Curve, reverse: Curve) -> Self {
        Self { forward, reverse }
    }

    pub const fn uniform(curve: Curve) -> Self {
        Self {
            forward: curve,
            reverse: curve,
        }
    }

    pub fn sample(self, time: u16, forward: bool) -> i16 {
        if forward {
            self.forward.sample(time)
        } else {
            self.reverse.sample(time)
        }
    }
}

impl Default for DualCurve {
    fn default() -> Self {
        Self::new(
            Curve::Builtin(Easing::EaseOutCubic),
            Curve::Builtin(Easing::EaseInCubic),
        )
    }
}

/// Interpolates geometry between source and destination layout bounds using `LayoutMotion`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroTransition {
    playback: Playback,
    from: crate::geometry::Rect,
    to: crate::geometry::Rect,
    curve: DualCurve,
    forward: bool,
}

impl HeroTransition {
    pub const fn new(curve: DualCurve) -> Self {
        Self {
            playback: Playback::IDLE,
            from: crate::geometry::Rect::ZERO,
            to: crate::geometry::Rect::ZERO,
            curve,
            forward: true,
        }
    }

    pub fn start_between(
        &mut self,
        from: crate::geometry::Rect,
        to: crate::geometry::Rect,
        now: InstantMs,
        duration_ms: u32,
        forward: bool,
    ) {
        let start_from = if self.playback.running() {
            let p = self
                .curve
                .sample(self.playback.progress_at(now), self.forward);
            let lerp = |a: i32, b: i32| a + ((b - a) * i32::from(p)) / 1000;
            crate::geometry::Rect::new(
                lerp(self.from.x, self.to.x),
                lerp(self.from.y, self.to.y),
                lerp(self.from.w as i32, self.to.w as i32).max(0) as u32,
                lerp(self.from.h as i32, self.to.h as i32).max(0) as u32,
            )
        } else {
            from
        };
        self.from = start_from;
        self.to = to;
        self.forward = forward;
        self.playback.play(now, Timing::once(duration_ms));
    }

    pub fn capture_from_layout(
        &mut self,
        key: crate::view::Key,
        layout: &crate::view::LayoutContext<'_>,
        duration_ms: u32,
        forward: bool,
    ) -> bool {
        let Some(prev) = layout.previous_rect(key) else {
            return false;
        };
        let Some(curr) = layout.current_rect(key) else {
            return false;
        };
        if prev != curr {
            self.start_between(prev, curr, layout.now, duration_ms, forward);
            return true;
        }
        false
    }

    #[inline]
    pub const fn active(&self) -> bool {
        self.playback.running()
    }

    pub fn frame_for(
        &self,
        current: crate::geometry::Rect,
        parent_content: crate::geometry::Rect,
    ) -> (crate::part_style::LayoutMotion, i16, i16) {
        if !self.playback.running() {
            return (crate::part_style::LayoutMotion::IDENTITY, 0, 0);
        }
        let p = self.curve.sample(self.playback.progress(), self.forward);
        crate::part_style::LayoutMotion::between_rects(current, self.from, parent_content, p)
    }

    pub fn apply(
        &self,
        ui: &mut crate::view::Children<'_, '_>,
        key: crate::view::Key,
        current: crate::geometry::Rect,
        parent_content: crate::geometry::Rect,
    ) -> Result<(), crate::capacity::BuildError> {
        let (motion, dx, dy) = self.frame_for(current, parent_content);
        ui.set_layout_motion(key, motion)?;
        ui.set_offset(key, dx, dy)
    }
}

impl Animation for HeroTransition {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.playback.advance(now)
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }
    fn cancel(&mut self, now: InstantMs) {
        self.playback.cancel(now);
    }
}

/// Lifecycle phase for an animated mount/unmount subtree driven by [`Presence`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresencePhase {
    Hidden,
    Entering,
    Visible,
    Exiting,
}

/// Drives asymmetric enter/exit animations and delays unmount until exit finishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presence {
    phase: PresencePhase,
    origin: i16,
    playback: Playback,
    curves: DualCurve,
    enter_ms: u32,
    exit_ms: u32,
}

impl Presence {
    pub const fn new(
        initially_present: bool,
        enter_ms: u32,
        exit_ms: u32,
        curves: DualCurve,
    ) -> Self {
        Self {
            phase: if initially_present {
                PresencePhase::Visible
            } else {
                PresencePhase::Hidden
            },
            origin: if initially_present { 1000 } else { 0 },
            playback: Playback::IDLE,
            curves,
            enter_ms,
            exit_ms,
        }
    }

    pub fn set_timing(&mut self, enter_ms: u32, exit_ms: u32, curves: DualCurve, now: InstantMs) {
        let current = self.sample(self.playback.progress_at(now));
        self.enter_ms = enter_ms;
        self.exit_ms = exit_ms;
        self.curves = curves;
        match self.phase {
            PresencePhase::Entering => {
                if enter_ms == 0 {
                    self.phase = PresencePhase::Visible;
                    self.origin = 1000;
                    self.playback.cancel(now);
                } else if self.playback.running() {
                    self.origin = current;
                    let duration = Self::remaining_ms(enter_ms, 1000 - i32::from(current));
                    if duration == 0 {
                        self.phase = PresencePhase::Visible;
                        self.playback = Playback::IDLE;
                    } else {
                        self.playback.play(now, Timing::once(duration));
                    }
                }
            }
            PresencePhase::Exiting => {
                if exit_ms == 0 {
                    self.phase = PresencePhase::Hidden;
                    self.origin = 0;
                    self.playback.cancel(now);
                } else if self.playback.running() {
                    self.origin = current;
                    let duration = Self::remaining_ms(exit_ms, i32::from(current));
                    if duration == 0 {
                        self.phase = PresencePhase::Hidden;
                        self.playback = Playback::IDLE;
                    } else {
                        self.playback.play(now, Timing::once(duration));
                    }
                }
            }
            _ => {}
        }
    }

    pub fn set_present(&mut self, present: bool, now: InstantMs) {
        let current = self.sample(self.playback.progress_at(now));
        match (present, self.phase) {
            (true, PresencePhase::Hidden | PresencePhase::Exiting) => {
                self.origin = current;
                let duration = Self::remaining_ms(self.enter_ms, 1000 - i32::from(current));
                if duration == 0 {
                    self.phase = PresencePhase::Visible;
                    self.playback = Playback::IDLE;
                } else {
                    self.phase = PresencePhase::Entering;
                    self.playback.play(now, Timing::once(duration));
                }
            }
            (false, PresencePhase::Visible | PresencePhase::Entering) => {
                self.origin = current;
                let duration = Self::remaining_ms(self.exit_ms, i32::from(current));
                if duration == 0 {
                    self.phase = PresencePhase::Hidden;
                    self.playback = Playback::IDLE;
                } else {
                    self.phase = PresencePhase::Exiting;
                    self.playback.play(now, Timing::once(duration));
                }
            }
            _ => {}
        }
    }

    #[inline]
    pub const fn is_mounted(&self) -> bool {
        !matches!(self.phase, PresencePhase::Hidden)
    }

    #[inline]
    pub const fn phase(&self) -> PresencePhase {
        self.phase
    }

    /// Curve-shaped progress in thousandths (`0` = hidden, `1000` = fully visible).
    pub fn progress(&self) -> i16 {
        self.sample(self.playback.progress())
    }

    fn remaining_ms(full: u32, distance: i32) -> u32 {
        (u64::from(full) * u64::from(distance.unsigned_abs()))
            .div_ceil(1000)
            .min(u64::from(u32::MAX)) as u32
    }

    fn sample(&self, progress: u16) -> i16 {
        let origin = i32::from(self.origin);
        match self.phase {
            PresencePhase::Hidden => 0,
            PresencePhase::Visible => 1000,
            PresencePhase::Entering => {
                (origin + (1000 - origin) * i32::from(self.curves.sample(progress, true)) / 1000)
                    .clamp(i16::MIN.into(), i16::MAX.into()) as i16
            }
            PresencePhase::Exiting => {
                (origin - origin * i32::from(self.curves.sample(progress, false)) / 1000)
                    .clamp(i16::MIN.into(), i16::MAX.into()) as i16
            }
        }
    }
}

impl Animation for Presence {
    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.playback.advance(now);
        if self.playback.finished_at(now) {
            match self.phase {
                PresencePhase::Entering => {
                    self.phase = PresencePhase::Visible;
                    return true;
                }
                PresencePhase::Exiting => {
                    self.phase = PresencePhase::Hidden;
                    return true;
                }
                PresencePhase::Hidden | PresencePhase::Visible => {}
            }
        }
        changed
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }
    fn cancel(&mut self, now: InstantMs) {
        self.playback.cancel(now);
        match self.phase {
            PresencePhase::Entering => {
                self.phase = PresencePhase::Visible;
                self.origin = 1000;
            }
            PresencePhase::Exiting => {
                self.phase = PresencePhase::Hidden;
                self.origin = 0;
            }
            PresencePhase::Hidden | PresencePhase::Visible => {}
        }
    }
}

/// Underdamped/critically damped spring parameters in fixed-point integer units (`per s^2`, `per s`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpringConfig {
    pub stiffness: i32,
    pub damping: i32,
    pub settle_pos_q8: i32,
    pub settle_vel_q8: i32,
}

impl SpringConfig {
    pub const DEFAULT: Self = Self {
        stiffness: 200,
        damping: 28,
        settle_pos_q8: 128,
        settle_vel_q8: 512,
    };
    pub const GENTLE: Self = Self {
        stiffness: 120,
        damping: 20,
        settle_pos_q8: 128,
        settle_vel_q8: 512,
    };
    pub const BOUNCY: Self = Self {
        stiffness: 220,
        damping: 18,
        settle_pos_q8: 128,
        settle_vel_q8: 512,
    };

    /// Scale pixel-calibrated settle tolerances (`0.5px`, `2px/s`) into `0..=1000` permille space
    /// (`2.5‰`, `10‰/s`) so normalized springs settle cleanly without sub-pixel tail wakeups.
    #[inline]
    pub const fn for_permille(self) -> Self {
        Self {
            stiffness: self.stiffness,
            damping: self.damping,
            settle_pos_q8: self.settle_pos_q8.saturating_mul(5),
            settle_vel_q8: self.settle_vel_q8.saturating_mul(5),
        }
    }
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Fixed-point multi-detent spring controller (zero floats, 4 ms deterministic sub-stepping).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpringDetents<const N: usize> {
    detents: [i32; N],
    target_idx: u8,
    pos_q8: i32,
    vel_q8: i32,
    config: SpringConfig,
    running: bool,
    last_ms: InstantMs,
}

#[inline]
const fn q8_to_px(pos_q8: i32) -> i32 {
    let round = if pos_q8 >= 0 { 128 } else { -128 };
    (pos_q8.saturating_add(round)) / 256
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn aim_detent_slice(
    detents: &[i32],
    target_idx: &mut u8,
    pos_q8: i32,
    vel_q8: i32,
    running: &mut bool,
    last_ms: &mut InstantMs,
    idx: usize,
    now: InstantMs,
) {
    if detents.is_empty() {
        return;
    }
    let clamped = idx.min(detents.len() - 1).min(u8::MAX as usize);
    *target_idx = clamped as u8;
    let target_q8 = i64::from(detents[clamped]) * 256;
    if i64::from(pos_q8) == target_q8 && vel_q8 == 0 {
        *running = false;
        return;
    }
    *running = true;
    *last_ms = now;
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn release_detent_slice(
    detents: &[i32],
    target_idx: &mut u8,
    pos_q8: i32,
    vel_q8: &mut i32,
    running: &mut bool,
    last_ms: &mut InstantMs,
    velocity_px_per_s: i32,
    now: InstantMs,
) -> usize {
    if detents.is_empty() {
        return 0;
    }
    let projected = q8_to_px(pos_q8).saturating_add(velocity_px_per_s * 150 / 1000);
    let mut best_i = 0usize;
    let mut best_d = (projected - detents[0]).saturating_abs();
    for (i, &d) in detents.iter().enumerate().skip(1) {
        let dist = (projected - d).saturating_abs();
        if dist < best_d {
            best_d = dist;
            best_i = i;
        }
    }
    *target_idx = best_i.min(u8::MAX as usize) as u8;
    *vel_q8 = velocity_px_per_s.saturating_mul(256);
    let target_q8 = i64::from(detents[best_i]) * 256;
    if i64::from(pos_q8) == target_q8 && *vel_q8 == 0 {
        *running = false;
    } else {
        *running = true;
        *last_ms = now;
    }
    best_i
}

// One spring integration step converts milliseconds to seconds. Divide the
// signed Q8 product exactly with 32-bit operations on small targets.
#[inline]
fn per_second(product: i64) -> i64 {
    #[cfg(any(target_pointer_width = "32", test))]
    {
        let value = product.unsigned_abs();
        let high = (value >> 32) as u32;
        let low = value as u32;
        let middle = ((high % 1000) << 16) | (low >> 16);
        let last = ((middle % 1000) << 16) | (low & 0xffff);
        let quotient = ((u64::from(high / 1000) << 32)
            | (u64::from(middle / 1000) << 16) | u64::from(last / 1000)) as i64;
        if product < 0 { -quotient } else { quotient }
    }
    #[cfg(not(any(target_pointer_width = "32", test)))]
    { product / 1000 }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn advance_detent_slice(
    detents: &[i32],
    target_idx: u8,
    pos_q8: &mut i32,
    vel_q8: &mut i32,
    config: SpringConfig,
    running: &mut bool,
    last_ms: &mut InstantMs,
    now: InstantMs,
) -> bool {
    if !*running || detents.is_empty() {
        return false;
    }
    let mut rem = now.saturating_sub(*last_ms).min(250);
    if rem == 0 {
        return false;
    }
    let prev_val = q8_to_px(*pos_q8);
    let target_q8 = i64::from(detents[usize::from(target_idx)]) * 256;
    let mut p = i64::from(*pos_q8);
    let mut v = i64::from(*vel_q8);
    let stiffness = i64::from(config.stiffness.max(1));
    let damping = i64::from(config.damping.max(0));

    while rem > 0 {
        let step = rem.min(4) as i64;
        rem -= step as u64;
        let disp = p - target_q8;
        let accel = -stiffness * disp - damping * v;
        v += per_second(accel * step);
        p += per_second(v * step);
    }

    if (p - target_q8).abs() <= i64::from(config.settle_pos_q8)
        && v.abs() <= i64::from(config.settle_vel_q8)
    {
        *pos_q8 = target_q8.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        *vel_q8 = 0;
        *running = false;
    } else {
        *pos_q8 = p.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        *vel_q8 = v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    }
    *last_ms = now;
    q8_to_px(*pos_q8) != prev_val || !*running
}

impl<const N: usize> SpringDetents<N> {
    pub const fn new(detents: [i32; N], initial_idx: usize) -> Self {
        let idx = if N == 0 {
            0
        } else if initial_idx >= N {
            N - 1
        } else {
            initial_idx
        };
        let pos_q8 = if N == 0 {
            0
        } else {
            detents[idx].saturating_mul(256)
        };
        Self {
            detents,
            target_idx: if idx > u8::MAX as usize {
                u8::MAX
            } else {
                idx as u8
            },
            pos_q8,
            vel_q8: 0,
            config: SpringConfig::DEFAULT,
            running: false,
            last_ms: InstantMs(0),
        }
    }

    pub const fn with_config(mut self, config: SpringConfig) -> Self {
        self.config = config;
        self
    }

    pub fn set_config(&mut self, config: SpringConfig) {
        self.config = config;
    }

    pub fn set_detents(&mut self, detents: [i32; N]) {
        self.detents = detents;
        if N > 0 {
            if usize::from(self.target_idx) >= N {
                self.target_idx = (N - 1).min(u8::MAX as usize) as u8;
            }
            if !self.running {
                self.pos_q8 = self.detents[usize::from(self.target_idx)].saturating_mul(256);
            }
        }
    }

    pub fn set_drag(&mut self, pos: i32) {
        self.pos_q8 = pos.saturating_mul(256);
        self.vel_q8 = 0;
        self.running = false;
    }

    /// Advance to `now` and freeze velocity in-place for immediate pointer catch.
    pub fn grab_at(&mut self, now: InstantMs) -> bool {
        let mut changed = self.advance(now);
        if self.running || self.vel_q8 != 0 {
            self.vel_q8 = 0;
            self.running = false;
            changed = true;
        }
        changed
    }

    pub fn snap_to(&mut self, idx: usize, now: InstantMs) {
        self.advance(now);
        self.aim(idx, now);
    }

    /// Aim at an explicit detent `idx` while preserving release `velocity_px_per_s`.
    pub fn release_to(&mut self, idx: usize, velocity_px_per_s: i32, now: InstantMs) {
        if N == 0 {
            return;
        }
        self.advance(now);
        let clamped = idx.min(N - 1);
        self.vel_q8 = velocity_px_per_s.saturating_mul(256);
        self.aim(clamped, now);
    }

    fn aim(&mut self, idx: usize, now: InstantMs) {
        aim_detent_slice(
            &self.detents,
            &mut self.target_idx,
            self.pos_q8,
            self.vel_q8,
            &mut self.running,
            &mut self.last_ms,
            idx,
            now,
        );
    }

    pub fn release(&mut self, velocity_px_per_s: i32, now: InstantMs) -> usize {
        self.advance(now);
        release_detent_slice(
            &self.detents,
            &mut self.target_idx,
            self.pos_q8,
            &mut self.vel_q8,
            &mut self.running,
            &mut self.last_ms,
            velocity_px_per_s,
            now,
        )
    }

    #[inline]
    pub const fn value(&self) -> i32 {
        q8_to_px(self.pos_q8)
    }

    #[inline]
    pub const fn active_detent(&self) -> usize {
        self.target_idx as usize
    }

    #[inline]
    pub const fn is_settling(&self) -> bool {
        self.running
    }

    #[inline]
    pub const fn detents(&self) -> &[i32; N] {
        &self.detents
    }
}

impl SpringDetents<1> {
    /// Follow a continuously changing target, integrating the old target up to the event.
    /// Both the position and the incoming velocity survive direction changes.
    pub fn follow(&mut self, target: i32, now: InstantMs) {
        self.advance(now);
        self.detents[0] = target;
        self.aim(0, now);
    }
}

impl<const N: usize> Animation for SpringDetents<N> {
    fn advance(&mut self, now: InstantMs) -> bool {
        advance_detent_slice(
            &self.detents,
            self.target_idx,
            &mut self.pos_q8,
            &mut self.vel_q8,
            self.config,
            &mut self.running,
            &mut self.last_ms,
            now,
        )
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        if self.running {
            let due = self.last_ms.saturating_add(ANIM_SAMPLE_INTERVAL_MS);
            if due <= now {
                NextWakeup::Now
            } else {
                NextWakeup::At(due)
            }
        } else {
            NextWakeup::OnEvent
        }
    }

    fn cancel(&mut self, _now: InstantMs) {
        if N > 0 {
            self.pos_q8 = self.detents[usize::from(self.target_idx)].saturating_mul(256);
        }
        self.vel_q8 = 0;
        self.running = false;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn millisecond_scaling_preserves_wide_signed_products() {
        for value in [i64::MIN, i64::MAX, i64::from(i32::MIN), 999, 1000, -1001,
            0x3e8_ffff_0042, -0x3e8_ffff_0042] {
            assert_eq!(super::per_second(value), value / 1000);
        }
    }

    use super::*;
    use crate::{
        effects::PressDepth,
        view::{NodeProps, StoredProps},
    };

    #[test]
    fn reversing_presence_at_an_unsampled_time_preserves_position() {
        let mut p = Presence::new(
            false,
            200,
            200,
            DualCurve::uniform(Curve::Builtin(Easing::Linear)),
        );
        p.set_present(true, InstantMs(0));
        p.advance(InstantMs(32));
        p.set_present(false, InstantMs(64));
        assert_eq!(p.progress(), 320);
        p.advance(InstantMs(80));
        assert_eq!(p.progress(), 240);
        p.set_present(true, InstantMs(96));
        assert_eq!(p.progress(), 160);
        p.advance(InstantMs(264));
        assert_eq!(p.phase(), PresencePhase::Visible);
    }

    #[test]
    fn presence_cancel_and_zero_timing_settle_phase() {
        let linear = DualCurve::uniform(Curve::Builtin(Easing::Linear));
        let mut p = Presence::new(false, 180, 150, linear);
        p.set_present(true, InstantMs(0));
        assert_eq!(p.phase(), PresencePhase::Entering);
        p.advance(InstantMs(90));
        assert_eq!(p.progress(), 500);
        p.cancel(InstantMs(90));
        assert_eq!(p.phase(), PresencePhase::Visible);
        assert_eq!(p.progress(), 1000);
        assert!(p.is_mounted());
        assert_eq!(p.next_wakeup(InstantMs(90)), NextWakeup::OnEvent);

        p.set_present(false, InstantMs(100));
        assert_eq!(p.phase(), PresencePhase::Exiting);
        p.advance(InstantMs(175));
        assert_eq!(p.progress(), 500);
        assert!(p.is_mounted());
        p.cancel(InstantMs(175));
        assert_eq!(p.phase(), PresencePhase::Hidden);
        assert_eq!(p.progress(), 0);
        assert!(!p.is_mounted());
        assert_eq!(p.next_wakeup(InstantMs(175)), NextWakeup::OnEvent);

        p.set_present(true, InstantMs(200));
        p.advance(InstantMs(400));
        assert_eq!(p.phase(), PresencePhase::Visible);
        p.set_present(false, InstantMs(400));
        assert_eq!(p.phase(), PresencePhase::Exiting);
        p.set_timing(0, 0, linear, InstantMs(416));
        assert_eq!(p.phase(), PresencePhase::Hidden);
        assert!(!p.is_mounted());
        assert_eq!(p.next_wakeup(InstantMs(416)), NextWakeup::OnEvent);
    }

    #[test]
    fn moving_spring_target_integrates_before_each_retarget() {
        let mut s = SpringDetents::new([0], 0);
        for n in 1..=12 {
            s.follow(n * 5, InstantMs(n as u64 * 16));
        }
        assert!((1..60).contains(&s.value()));
        let mut sampled = s;
        sampled.advance(InstantMs(200));
        sampled.follow(-40, InstantMs(200));
        s.follow(-40, InstantMs(200));
        assert_eq!(s, sampled);
        for t in (216..2200).step_by(16) {
            s.advance(InstantMs(t));
        }
        assert_eq!(s.value(), -40);
        assert!(!s.is_settling());
    }

    #[test]
    fn curves_retain_their_id_and_custom_beziers_invert_time() {
        for e in Easing::ALL {
            assert_eq!((e.apply(-1), e.apply(1001)), (0, 1000));
            let p = NodeProps {
                anim_easing: e,
                ..NodeProps::new()
            };
            assert_eq!(StoredProps::from_props(p).anim_easing(), e);
            assert_eq!(PressDepth::custom(120, 4, e).easing(), e);
        }
        assert!(Easing::EaseOutBack.apply(600) > 1000);
        assert!(CubicBezier::new(1001, 0, 30, 500).is_none());
        // x(t)=t^3, y(t)=1-(1-t)^3. x=1/8 corresponds to t=1/2.
        assert_eq!(
            Curve::Bezier(CubicBezier::new(0, 1000, 0, 1000).unwrap()).sample(125),
            875
        );
        let custom = Curve::Custom(|_| 1300);
        assert_eq!(
            (custom.sample(0), custom.sample(50), custom.sample(1000)),
            (0, 1300, 1000)
        );
        assert_eq!(interpolate(i32::MIN, i32::MAX, 1300), i32::MAX);
    }

    #[test]
    fn delayed_reversed_pairs_skip_cycles_and_deliver_the_last_frame_once() {
        let mut clock = Playback::IDLE;
        clock.play(
            InstantMs(4),
            Timing {
                duration_ms: 50,
                delay_ms: 20,
                reverse: true,
                alternate: true,
                repeat: Repeat::Times(core::num::NonZeroU16::new(4).unwrap()),
            },
        );
        assert_eq!(clock.progress(), 1000);
        assert_eq!(
            clock.next_wakeup(InstantMs(4)),
            NextWakeup::At(InstantMs(24))
        );
        assert!(!clock.advance(InstantMs(23)));
        assert_eq!(clock.progress_at(InstantMs(74)), 0);
        assert!(clock.advance(InstantMs(149)));
        assert_eq!(clock.progress(), 500);
        assert!(clock.advance(InstantMs(223)));
        assert_eq!(
            clock.next_wakeup(InstantMs(223)),
            NextWakeup::At(InstantMs(224))
        );
        assert!(clock.advance(InstantMs(300)));
        assert_eq!(clock.progress(), 1000);
        assert!(!clock.advance(InstantMs(301)));
        assert_eq!(clock.next_wakeup(InstantMs(301)), NextWakeup::OnEvent);
        clock.play(
            InstantMs(400),
            Timing {
                repeat: Repeat::Forever,
                ..Timing::once(100)
            },
        );
        clock.cancel(InstantMs(725));
        assert_eq!(clock.progress_at(InstantMs(900)), 250);
        clock.play(
            InstantMs(910),
            Timing {
                repeat: Repeat::Forever,
                ..Timing::once(0)
            },
        );
        assert!(!clock.running());
    }

    #[test]
    fn parallel_tracks_share_time_and_invalid_key_order_is_rejected() {
        let linear = Curve::Builtin(Easing::Linear);
        let x = [
            Keyframe::new(0, 0, linear),
            Keyframe::new(500, 100, linear),
            Keyframe::new(1000, 100, linear),
        ];
        let alpha = [
            Keyframe::new(0, 0, linear),
            Keyframe::new(500, 0, linear),
            Keyframe::new(1000, 14, linear),
        ];
        let x = Keyframes::new(&x).unwrap();
        let a = Keyframes::new(&alpha).unwrap();
        for (t, xy) in [
            (250, (50, 0)),
            (500, (100, 0)),
            (750, (100, 7)),
            (1001, (100, 14)),
        ] {
            assert_eq!((x.sample(t), a.sample(t)), xy);
        }
        assert!(Keyframes::new(&[alpha[0], alpha[0], alpha[2]]).is_none());
        assert!(Keyframes::new(&alpha[1..]).is_none());
        assert!(Keyframes::new(&[]).is_none());
    }
}
