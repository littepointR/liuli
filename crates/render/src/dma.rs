use liuli_core::capacity::FrameCounters;
use liuli_core::capacity::{FrameMetrics, MAX_DAMAGE, PresentError, PresentStatus};
use liuli_core::damage::DamageSet;
use liuli_core::geometry::Rect;
use liuli_core::paint::{CommandList, SceneResources};
use liuli_core::time::InstantMs;
use liuli_text::FontSet;

use crate::band::BandTarget;
use crate::wire::{ByteOrder, encode_rgb565_in_place};

pub const CACHE_LINE_BYTES: usize = 32;

macro_rules! define_aligned_band {
    ($name:ident, $align:literal, $doc:expr) => {
        #[doc = $doc]
        #[repr(C, align($align))]
        pub struct $name<const N: usize>(pub [u16; N]);

        impl<const N: usize> $name<N> {
            pub const fn zeroed() -> Self {
                Self([0u16; N])
            }

            #[inline]
            pub fn as_slice(&self) -> &[u16] {
                &self.0
            }

            #[inline]
            pub fn as_mut_slice(&mut self) -> &mut [u16] {
                &mut self.0
            }
        }
    };
}

define_aligned_band!(
    AlignedBand,
    32,
    "Cache-line-aligned DMA pixel band storage (32-byte aligned)."
);
define_aligned_band!(
    AlignedBand4,
    4,
    "4-byte aligned DMA pixel band storage (word-aligned SPI/FSMC)."
);
define_aligned_band!(
    AlignedBand8,
    8,
    "8-byte aligned DMA pixel band storage (double-word burst DMA)."
);
define_aligned_band!(
    AlignedBand16,
    16,
    "16-byte aligned DMA pixel band storage (16-byte cache line / AXI)."
);
define_aligned_band!(
    AlignedBand64,
    64,
    "64-byte aligned DMA pixel band storage (64-byte cache line)."
);

pub trait DmaCacheOps {
    fn clean_dcache_range(&mut self, addr: usize, len_bytes: usize);
    fn data_sync_barrier(&mut self);
}

#[derive(Copy, Clone, Default, Debug)]
pub struct NoCacheOps;

impl DmaCacheOps for NoCacheOps {
    #[inline]
    fn clean_dcache_range(&mut self, _addr: usize, _len_bytes: usize) {}

    #[inline]
    fn data_sync_barrier(&mut self) {}
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TeMode {
    Immediate,
    WaitForTe { timeout_ms: u32 },
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TeWait {
    Ready,
    Waiting,
    TimedOut,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TeError<E> {
    TimedOut,
    Driver(E),
}

/// Tear-effect (TE) synchronization gate evaluated before starting the first band of a frame.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TeGate {
    mode: TeMode,
    armed_frame: Option<u32>,
    ready_frame: Option<u32>,
    wait_start: Option<InstantMs>,
    edge_seen: bool,
}

impl TeGate {
    pub const fn new(mode: TeMode) -> Self {
        Self {
            mode,
            armed_frame: None,
            ready_frame: None,
            wait_start: None,
            edge_seen: false,
        }
    }

    #[inline]
    pub const fn mode(&self) -> TeMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: TeMode) {
        self.mode = mode;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.armed_frame = None;
        self.ready_frame = None;
        self.wait_start = None;
        self.edge_seen = false;
    }

    /// Records a TE pulse; ignored unless currently waiting for a frame's initial TE edge.
    pub fn on_te_edge(&mut self) {
        if self.wait_start.is_some() {
            self.edge_seen = true;
        }
    }

    /// Evaluates whether `(frame, seq)` may start at `now`.
    ///
    /// Subsequent bands (`seq > 0`) pipeline immediately without re-waiting for TE.
    pub fn check_band(&mut self, frame: u32, seq: u32, now: InstantMs) -> TeWait {
        let timeout_ms = match self.mode {
            TeMode::Immediate => return TeWait::Ready,
            TeMode::WaitForTe { timeout_ms } => timeout_ms,
        };
        if seq > 0 || self.ready_frame == Some(frame) {
            return TeWait::Ready;
        }
        if self.armed_frame != Some(frame) {
            self.armed_frame = Some(frame);
            self.ready_frame = None;
            self.wait_start = Some(now);
            self.edge_seen = false;
            return TeWait::Waiting;
        }
        if self.edge_seen {
            self.wait_start = None;
            self.edge_seen = false;
            self.ready_frame = Some(frame);
            return TeWait::Ready;
        }
        if let Some(start) = self.wait_start
            && now.saturating_sub(start) >= timeout_ms as u64
        {
            self.armed_frame = None;
            self.ready_frame = None;
            self.wait_start = None;
            self.edge_seen = false;
            return TeWait::TimedOut;
        }
        TeWait::Waiting
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BandSlot {
    A = 0,
    B = 1,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct BandMeta {
    pub rect: Rect,
    pub frame: u32,
    pub seq: u32,
    pub slot: BandSlot,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SealError {
    EmptyRect,
    LengthMismatch,
}

/// Owned mutable pixel scratch slot before hand-off to DMA.
///
/// Only `FreeBand` grants `&mut [u16]`. Calling `seal` consumes `FreeBand` and returns a
/// read-only `ReadyBand`.
///
/// ```
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, FreeBand};
///
/// let mut words = [0u16; 32];
/// let mut band = FreeBand::new(&mut words, BandSlot::A);
/// band.pixels_mut()[0] = 0x1234;
/// let ready = band.seal(Rect::new(0, 0, 8, 4), 1, 0).unwrap();
/// assert_eq!(ready.pixels()[0], 0x1234);
/// ```
///
/// Using `FreeBand` after `seal` is rejected at compile time:
/// ```compile_fail
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, FreeBand};
///
/// let mut words = [0u16; 32];
/// let band = FreeBand::new(&mut words, BandSlot::A);
/// let _ready = band.seal(Rect::new(0, 0, 8, 4), 1, 0).unwrap();
/// let _ = band.slot();
/// ```
pub struct FreeBand<'a> {
    buf: &'a mut [u16],
    slot: BandSlot,
}

impl<'a> FreeBand<'a> {
    pub fn new(buf: &'a mut [u16], slot: BandSlot) -> Self {
        Self { buf, slot }
    }

    #[inline]
    pub const fn slot(&self) -> BandSlot {
        self.slot
    }

    #[inline]
    pub const fn capacity_pixels(&self) -> usize {
        self.buf.len()
    }

    #[inline]
    pub fn pixels_mut(&mut self) -> &mut [u16] {
        self.buf
    }

    pub fn seal(self, rect: Rect, frame: u32, seq: u32) -> Result<ReadyBand<'a>, SealError> {
        if rect.is_empty() {
            return Err(SealError::EmptyRect);
        }
        let valid_len = (rect.w as usize)
            .checked_mul(rect.h as usize)
            .ok_or(SealError::LengthMismatch)?;
        if valid_len > self.buf.len() {
            return Err(SealError::LengthMismatch);
        }
        Ok(ReadyBand {
            buf: self.buf,
            meta: BandMeta {
                rect,
                frame,
                seq,
                slot: self.slot,
            },
            valid_len,
        })
    }
}

/// Read-only sealed band ready for DMA submission.
///
/// Neither `Clone`, `Copy`, nor mutable pixel access is available.
///
/// Positive usage:
/// ```
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, FreeBand};
///
/// let mut words = [0xFFFFu16; 16];
/// let band = FreeBand::new(&mut words, BandSlot::A);
/// let ready = band.seal(Rect::new(0, 0, 4, 4), 1, 0).unwrap();
/// assert_eq!(ready.pixels().len(), 16);
/// ```
///
/// Mutating pixels through `ReadyBand` fails to compile:
/// ```compile_fail
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, FreeBand};
///
/// let mut words = [0u16; 16];
/// let band = FreeBand::new(&mut words, BandSlot::A);
/// let mut ready = band.seal(Rect::new(0, 0, 4, 4), 1, 0).unwrap();
/// ready.pixels_mut()[0] = 1;
/// ```
pub struct ReadyBand<'a> {
    buf: &'a mut [u16],
    meta: BandMeta,
    valid_len: usize,
}

impl<'a> ReadyBand<'a> {
    #[inline]
    pub const fn meta(&self) -> BandMeta {
        self.meta
    }

    #[inline]
    pub const fn rect(&self) -> Rect {
        self.meta.rect
    }

    #[inline]
    pub const fn frame(&self) -> u32 {
        self.meta.frame
    }

    #[inline]
    pub const fn seq(&self) -> u32 {
        self.meta.seq
    }

    #[inline]
    pub const fn slot(&self) -> BandSlot {
        self.meta.slot
    }

    #[inline]
    pub fn pixels(&self) -> &[u16] {
        &self.buf[..self.valid_len]
    }

    #[inline]
    pub const fn valid_bytes(&self) -> usize {
        self.valid_len * 2
    }

    /// Transfers ownership into a driver-owned `InFlightBand`.
    #[inline]
    pub fn into_in_flight(self) -> InFlightBand<'a> {
        InFlightBand {
            buf: self.buf,
            meta: self.meta,
            valid_len: self.valid_len,
        }
    }

    pub(crate) fn reclaim_unstarted(self) -> FreeBand<'a> {
        FreeBand {
            buf: self.buf,
            slot: self.meta.slot,
        }
    }
}

/// Driver-owned in-flight DMA buffer.
///
/// Exposes only read-only slice inspection until hardware stoppage is confirmed via
/// `confirm_stopped`.
pub struct InFlightBand<'a> {
    buf: &'a mut [u16],
    meta: BandMeta,
    valid_len: usize,
}

impl<'a> InFlightBand<'a> {
    #[inline]
    pub const fn meta(&self) -> BandMeta {
        self.meta
    }

    #[inline]
    pub fn pixels(&self) -> &[u16] {
        &self.buf[..self.valid_len]
    }

    #[inline]
    pub const fn valid_bytes(&self) -> usize {
        self.valid_len * 2
    }

    /// Restores mutable ownership only after hardware has definitively stopped accessing the buffer.
    #[inline]
    pub fn confirm_stopped(self) -> FreeBand<'a> {
        FreeBand {
            buf: self.buf,
            slot: self.meta.slot,
        }
    }
}

pub enum StartOutcome<'a, E> {
    Started,
    Busy(ReadyBand<'a>),
    Rejected(E, ReadyBand<'a>),
}

pub enum PollOutcome<'a, E> {
    Pending,
    Completed {
        slot: BandSlot,
        frame: u32,
        seq: u32,
        band: FreeBand<'a>,
    },
    Failed {
        slot: BandSlot,
        frame: u32,
        seq: u32,
        error: E,
        band: Option<FreeBand<'a>>,
    },
}

/// Non-blocking DMA sink accepting moved `ReadyBand` ownership.
///
/// Attempting to submit the same `ReadyBand` a second time after `try_start` moves it fails
/// to compile:
///
/// Positive usage:
/// ```
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, DmaSink, FreeBand, PollOutcome, ReadyBand, StartOutcome};
///
/// struct NoopSink;
/// impl<'a> DmaSink<'a> for NoopSink {
///     type Error = ();
///     fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, ()> {
///         StartOutcome::Busy(band)
///     }
///     fn poll_complete(&mut self) -> PollOutcome<'a, ()> {
///         PollOutcome::Pending
///     }
/// }
///
/// let mut words = [0u16; 16];
/// let ready = FreeBand::new(&mut words, BandSlot::A)
///     .seal(Rect::new(0, 0, 4, 4), 1, 0)
///     .unwrap();
/// let mut sink = NoopSink;
/// match sink.try_start(ready) {
///     StartOutcome::Busy(returned) => assert_eq!(returned.seq(), 0),
///     _ => {}
/// }
/// ```
///
/// Compile-fail verification:
/// ```compile_fail
/// use liuli_core::geometry::Rect;
/// use liuli_render::{BandSlot, DmaSink, FreeBand, InFlightBand, PollOutcome, ReadyBand, StartOutcome};
///
/// struct HoldSink<'a>(Option<InFlightBand<'a>>);
/// impl<'a> DmaSink<'a> for HoldSink<'a> {
///     type Error = ();
///     fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, ()> {
///         self.0 = Some(band.into_in_flight());
///         StartOutcome::Started
///     }
///     fn poll_complete(&mut self) -> PollOutcome<'a, ()> {
///         PollOutcome::Pending
///     }
/// }
///
/// let mut words = [0u16; 16];
/// let ready = FreeBand::new(&mut words, BandSlot::A)
///     .seal(Rect::new(0, 0, 4, 4), 1, 0)
///     .unwrap();
/// let mut sink = HoldSink(None);
/// let _ = sink.try_start(ready);
/// let _ = sink.try_start(ready);
/// ```
pub trait DmaSink<'a> {
    fn present_cost(&self) -> liuli_core::damage::PresentCost {
        Default::default()
    }
    type Error;
    fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, Self::Error>;
    fn poll_complete(&mut self) -> PollOutcome<'a, Self::Error>;
}

pub struct DmaCoordinator<'a> {
    slots: [Option<FreeBand<'a>>; 2],
    queued: Option<ReadyBand<'a>>,
    in_flight: Option<(u32, u32, BandSlot)>,
    faulted: bool,
    active_frame: bool,
    drained_at_start: bool,
    wire_order: Option<ByteOrder>,
    session_token: u32,
    frame_id: u32,
    next_seq: u32,
    rects: [Rect; MAX_DAMAGE],
    rect_count: usize,
    rect_idx: usize,
    cur_y: i32,
    configured_band_h: u32,
    screen: Rect,
    metrics: FrameCounters,
}

impl<'a> DmaCoordinator<'a> {
    pub fn new(buf_a: &'a mut [u16], buf_b: &'a mut [u16]) -> Self {
        Self {
            slots: [
                Some(FreeBand::new(buf_a, BandSlot::A)),
                Some(FreeBand::new(buf_b, BandSlot::B)),
            ],
            queued: None,
            in_flight: None,
            faulted: false,
            active_frame: false,
            drained_at_start: false,
            wire_order: None,
            session_token: 0,
            frame_id: 0,
            next_seq: 0,
            rects: [Rect::ZERO; MAX_DAMAGE],
            rect_count: 0,
            rect_idx: 0,
            cur_y: 0,
            configured_band_h: 8,
            screen: Rect::ZERO,
            metrics: FrameCounters::default(),
        }
    }

    /// Configures automatic wire byte-order conversion on sealed DMA bands.
    #[inline]
    pub fn with_wire_order(mut self, order: ByteOrder) -> Self {
        self.wire_order = Some(order);
        self
    }

    /// Sets or clears automatic wire byte-order conversion before `ReadyBand` sealing.
    #[inline]
    pub fn set_wire_order(&mut self, order: Option<ByteOrder>) {
        self.wire_order = order;
    }

    /// Returns the configured wire byte order, or `None` for native endianness.
    #[inline]
    pub const fn wire_order(&self) -> Option<ByteOrder> {
        self.wire_order
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.active_frame
    }

    #[inline]
    pub const fn is_faulted(&self) -> bool {
        self.faulted
    }

    #[inline]
    pub const fn has_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    #[inline]
    pub const fn has_queued(&self) -> bool {
        self.queued.is_some()
    }

    #[inline]
    pub const fn frame_id(&self) -> u32 {
        self.frame_id
    }

    #[inline]
    pub const fn session_token(&self) -> u32 {
        self.session_token
    }

    pub fn slot_capacity_ok(&self, screen: Rect) -> bool {
        let min_words = screen.w as usize;
        self.slots
            .iter()
            .filter_map(|s| s.as_ref())
            .all(|b| b.capacity_pixels() >= min_words)
    }

    pub fn begin_frame<E>(
        &mut self,
        damage: &DamageSet,
        screen: Rect,
        configured_band_h: u32,
    ) -> Result<(), PresentError<E>> {
        self.begin_frame_with_session(damage, screen, configured_band_h, 0)
    }

    pub fn begin_frame_with_session<E>(
        &mut self,
        damage: &DamageSet,
        screen: Rect,
        configured_band_h: u32,
        session_token: u32,
    ) -> Result<(), PresentError<E>> {
        self.begin_frame_with_cost(
            damage,
            screen,
            configured_band_h,
            session_token,
            Default::default(),
        )
    }

    pub fn begin_frame_with_cost<E>(
        &mut self,
        damage: &DamageSet,
        screen: Rect,
        configured_band_h: u32,
        session_token: u32,
        cost: liuli_core::damage::PresentCost,
    ) -> Result<(), PresentError<E>> {
        if self.faulted {
            return Err(PresentError::DmaFaulted);
        }
        if self.active_frame {
            return Err(PresentError::DmaBusy);
        }
        if damage.is_empty() {
            return Err(PresentError::NoDamage);
        }
        let min_words = screen.w as usize;
        for slot in self.slots.iter().flatten() {
            if slot.capacity_pixels() < min_words {
                return Err(PresentError::BufferTooSmall);
            }
        }
        if self.slots[0].is_none() || self.slots[1].is_none() {
            return Err(PresentError::DmaBusy);
        }

        let capacity = self
            .slots
            .iter()
            .flatten()
            .map(|s| s.capacity_pixels())
            .min()
            .unwrap();
        let mut plan = damage.clone();
        plan.plan_for_present(screen, cost, configured_band_h, capacity);
        let slice = plan.as_slice();
        self.rect_count = slice.len().min(MAX_DAMAGE);
        self.rects[..self.rect_count].copy_from_slice(&slice[..self.rect_count]);
        self.rect_idx = 0;
        self.cur_y = if self.rect_count > 0 {
            self.rects[0].y
        } else {
            0
        };
        self.configured_band_h = configured_band_h.max(1);
        self.screen = screen;
        self.frame_id = self.frame_id.wrapping_add(1).max(1);
        self.next_seq = 0;
        self.session_token = session_token;
        self.drained_at_start = false;
        self.active_frame = true;
        self.metrics = FrameCounters::default();
        Ok(())
    }

    /// Starts a new DMA frame while immediately clearing `damage`, preserving mid-flight
    /// damage accumulated before completion.
    pub fn begin_frame_draining<E>(
        &mut self,
        damage: &mut DamageSet,
        screen: Rect,
        configured_band_h: u32,
        session_token: u32,
        cost: liuli_core::damage::PresentCost,
    ) -> Result<(), PresentError<E>> {
        self.begin_frame_with_cost(damage, screen, configured_band_h, session_token, cost)?;
        damage.clear();
        self.drained_at_start = true;
        Ok(())
    }

    /// Re-arms DMA slots only after the coordinator is faulted and idle (no active/in-flight transfer).
    pub fn recover_from_fault<E>(
        &mut self,
        buf_a: &'a mut [u16],
        buf_b: &'a mut [u16],
    ) -> Result<(), PresentError<E>> {
        if !self.faulted || self.active_frame || self.in_flight.is_some() {
            return Err(PresentError::DmaBusy);
        }
        self.slots[0] = Some(FreeBand::new(buf_a, BandSlot::A));
        self.slots[1] = Some(FreeBand::new(buf_b, BandSlot::B));
        self.queued = None;
        self.in_flight = None;
        self.active_frame = false;
        self.session_token = 0;
        self.faulted = false;
        Ok(())
    }

    pub fn step<S, R>(
        &mut self,
        sink: &mut S,
        cmds: &CommandList,
        live_damage: &mut DamageSet,
        resources: &R,
        fonts: &FontSet<'_>,
    ) -> Result<(PresentStatus, FrameMetrics), PresentError<S::Error>>
    where
        S: DmaSink<'a>,
        R: SceneResources + ?Sized,
    {
        self.step_with_provider(sink, cmds, live_damage, resources, fonts)
            .map_err(|err| match err {
                crate::sync::FrameError::Display(e) => e,
                crate::sync::FrameError::ShortGlyph { needed, actual } => {
                    PresentError::ShortGlyph { needed, actual }
                }
                crate::sync::FrameError::Font(never) => match never {},
            })
    }

    pub fn step_with_provider<S, R, F>(
        &mut self,
        sink: &mut S,
        cmds: &CommandList,
        live_damage: &mut DamageSet,
        resources: &R,
        fonts: &F,
    ) -> Result<(PresentStatus, FrameMetrics), crate::sync::FrameError<S::Error, F::Error>>
    where
        S: DmaSink<'a>,
        R: SceneResources + ?Sized,
        F: liuli_text::FontProvider,
    {
        self.step_with_accel(
            sink,
            cmds,
            live_damage,
            resources,
            fonts,
            &mut crate::SoftAccel,
        )
    }

    pub fn step_with_accel<S, R, F>(
        &mut self,
        sink: &mut S,
        cmds: &CommandList,
        live_damage: &mut DamageSet,
        resources: &R,
        fonts: &F,
        accel: &mut impl crate::DrawAccel,
    ) -> Result<(PresentStatus, FrameMetrics), crate::sync::FrameError<S::Error, F::Error>>
    where
        S: DmaSink<'a>,
        R: SceneResources + ?Sized,
        F: liuli_text::FontProvider,
    {
        let frame = crate::composite::RenderFrame::single(cmds, resources);
        self.step_frame_with_accel(sink, &frame, live_damage, fonts, accel)
    }

    /// Advances async DMA band rendering for a single or dual-page [`crate::composite::RenderFrame`].
    pub fn step_frame_with_accel<S, R, F>(
        &mut self,
        sink: &mut S,
        frame: &crate::composite::RenderFrame<'_, R>,
        live_damage: &mut DamageSet,
        fonts: &F,
        accel: &mut impl crate::DrawAccel,
    ) -> Result<(PresentStatus, FrameMetrics), crate::sync::FrameError<S::Error, F::Error>>
    where
        S: DmaSink<'a>,
        R: SceneResources + ?Sized,
        F: liuli_text::FontProvider,
    {
        if self.faulted {
            return Err(PresentError::DmaFaulted.into());
        }

        // 1. Poll in-flight completion if any.
        if let Some((exp_frame, exp_seq, exp_slot)) = self.in_flight {
            match sink.poll_complete() {
                PollOutcome::Pending => {}
                PollOutcome::Completed {
                    slot,
                    frame,
                    seq,
                    band,
                } => {
                    if frame == exp_frame && seq == exp_seq && slot == exp_slot {
                        if band.slot() != exp_slot {
                            self.in_flight = None;
                            self.abort_keep_damage(live_damage);
                            self.faulted = true;
                            return Err(PresentError::DmaFaulted.into());
                        }
                        self.in_flight = None;
                        self.slots[exp_slot as usize] = Some(band);
                    } else {
                        // Stale or mismatched completion: ignore and keep waiting for expected slot
                    }
                }
                PollOutcome::Failed {
                    slot,
                    frame,
                    seq,
                    error,
                    band,
                } => {
                    if frame == exp_frame && seq == exp_seq && slot == exp_slot {
                        self.in_flight = None;
                        self.abort_keep_damage(live_damage);

                        if let Some(free) = band {
                            if free.slot() != exp_slot {
                                self.faulted = true;
                                return Err(PresentError::DmaFaulted.into());
                            }
                            self.slots[exp_slot as usize] = Some(free);
                            return Err(PresentError::Target(error).into());
                        } else {
                            self.faulted = true;
                            return Err(PresentError::DmaFaulted.into());
                        }
                    }
                }
            }
        }

        if !self.active_frame {
            let status = if self.in_flight.is_some() {
                PresentStatus::Pending
            } else {
                PresentStatus::Idle
            };
            return Ok((status, self.metrics.snapshot()));
        }

        // 2. If DMA is idle and we have a queued ReadyBand, try to start it.
        if self.in_flight.is_none()
            && let Some(ready) = self.queued.take()
        {
            let meta = ready.meta();
            match sink.try_start(ready) {
                StartOutcome::Started => {
                    self.in_flight = Some((meta.frame, meta.seq, meta.slot));
                    self.metrics.sent(meta.rect.w.saturating_mul(meta.rect.h));
                }
                StartOutcome::Busy(returned) => {
                    self.queued = Some(returned);
                }
                StartOutcome::Rejected(err, returned) => {
                    let free = returned.reclaim_unstarted();
                    let s = free.slot() as usize;
                    self.slots[s] = Some(free);
                    self.abort_keep_damage(live_damage);
                    return Err(PresentError::Target(err).into());
                }
            }
        }

        // 3. Render next band into a free slot while at most one is in flight and one is queued.
        for _ in 0..2 {
            if self.queued.is_some() {
                break;
            }
            let Some(free_idx) = self.take_free_slot_idx() else {
                break;
            };
            let free_cap = self.slots[free_idx].as_ref().unwrap().capacity_pixels();
            let Some(band_rect) = self.next_band_rect(free_cap) else {
                break;
            };

            let mut free = self.slots[free_idx].take().unwrap();
            {
                let mut target = match BandTarget::new(free.pixels_mut(), band_rect) {
                    Ok(t) => t,
                    Err(e) => {
                        self.slots[free_idx] = Some(free);
                        self.abort_keep_damage(live_damage);
                        return Err(e.into());
                    }
                };
                if self.next_seq == 0 {
                    fonts.begin_frame();
                }
                match crate::composite::render_frame_band_with_provider_accel(
                    &mut target,
                    frame,
                    fonts,
                    crate::raster::blend_solid,
                    accel,
                ) {
                    Ok(replayed) => {
                        self.metrics.replayed(replayed);
                    }
                    Err(err) => {
                        self.slots[free_idx] = Some(free);
                        self.abort_keep_damage(live_damage);
                        return Err(match err {
                            crate::raster::GlyphReadError::Source(e) => {
                                crate::sync::FrameError::Font(e)
                            }
                            crate::raster::GlyphReadError::Short { needed, actual } => {
                                crate::sync::FrameError::ShortGlyph { needed, actual }
                            }
                        });
                    }
                }
                if let Some(order) = self.wire_order {
                    encode_rgb565_in_place(target.words_mut(), order);
                }
            }
            let seq = self.next_seq;
            self.next_seq += 1;
            let ready = match free.seal(band_rect, self.frame_id, seq) {
                Ok(r) => r,
                Err(_) => {
                    self.abort_keep_damage(live_damage);
                    return Err(PresentError::BufferTooSmall.into());
                }
            };

            if self.in_flight.is_none() {
                let meta = ready.meta();
                match sink.try_start(ready) {
                    StartOutcome::Started => {
                        self.in_flight = Some((meta.frame, meta.seq, meta.slot));
                        self.metrics.sent(meta.rect.w.saturating_mul(meta.rect.h));
                    }
                    StartOutcome::Busy(returned) => {
                        self.queued = Some(returned);
                        break;
                    }
                    StartOutcome::Rejected(err, returned) => {
                        let free = returned.reclaim_unstarted();
                        let s = free.slot() as usize;
                        self.slots[s] = Some(free);
                        self.abort_keep_damage(live_damage);
                        return Err(PresentError::Target(err).into());
                    }
                }
            } else {
                self.queued = Some(ready);
                break;
            }
        }

        // 4. Check if frame is completely finished.
        if self.in_flight.is_none() && self.queued.is_none() && !self.has_more_bands() {
            if !self.drained_at_start {
                live_damage.clear();
            }
            self.drained_at_start = false;
            self.active_frame = false;
            self.session_token = 0;
            return Ok((PresentStatus::Presented, self.metrics.snapshot()));
        }

        Ok((PresentStatus::Pending, self.metrics.snapshot()))
    }

    fn take_free_slot_idx(&self) -> Option<usize> {
        if self.slots[0].is_some() {
            Some(0)
        } else if self.slots[1].is_some() {
            Some(1)
        } else {
            None
        }
    }

    fn has_more_bands(&self) -> bool {
        let mut idx = self.rect_idx;
        let mut y = self.cur_y;
        while idx < self.rect_count {
            let r = self.rects[idx];
            if !r.is_empty() && (y as i64) < r.bottom64() {
                return true;
            }
            idx += 1;
            if idx < self.rect_count {
                y = self.rects[idx].y;
            }
        }
        false
    }

    fn next_band_rect(&mut self, buf_cap: usize) -> Option<Rect> {
        while self.rect_idx < self.rect_count {
            let r = self.rects[self.rect_idx];
            if r.is_empty() || (self.cur_y as i64) >= r.bottom64() {
                self.rect_idx += 1;
                if self.rect_idx < self.rect_count {
                    self.cur_y = self.rects[self.rect_idx].y;
                }
                continue;
            }
            let remaining_h = (r.bottom64() - self.cur_y as i64) as u32;
            let max_rows = (buf_cap / (r.w as usize)).max(1) as u32;
            let bh = self.configured_band_h.min(remaining_h).min(max_rows);
            let band = Rect::new(r.x, self.cur_y, r.w, bh);
            self.cur_y = (self.cur_y as i64 + bh as i64) as i32;
            return Some(band);
        }
        None
    }

    fn abort_keep_damage(&mut self, live_damage: &mut DamageSet) {
        if let Some(q) = self.queued.take() {
            let free = q.reclaim_unstarted();
            let s = free.slot() as usize;
            self.slots[s] = Some(free);
        }
        self.active_frame = false;
        self.drained_at_start = false;
        self.session_token = 0;
        live_damage.mark_full_screen(self.screen);
    }
}
