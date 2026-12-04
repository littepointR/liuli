use crate::screen::{MemoryScreen, render_reference_fullscreen_with_provider};
use crate::trace::Trace;
use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;
use std::collections::VecDeque;

pub(crate) enum CompositionRoute {
    Owner(Option<TextOwner>),
    Recorded { cancel_first: bool },
}

pub(crate) struct TextFailure {
    pub message: String,
    // The operation was not delivered; its editor is still eligible or awaits a rebuilt view.
    pub retry_for_owner: bool,
}

#[derive(Default, Copy, Clone)]
struct FontTrafficStats {
    requests: usize,
    bytes: usize,
    cross_band: usize,
    band: usize,
}

struct FontTraffic<'a, F> {
    inner: &'a F,
    stats: core::cell::RefCell<FontTrafficStats>,
    seen: core::cell::RefCell<std::collections::BTreeMap<(u8, u32), usize>>,
}

impl<'a, F: liuli::text::FontProvider> FontTraffic<'a, F> {
    fn new(inner: &'a F) -> Self {
        Self {
            inner,
            stats: core::cell::RefCell::new(FontTrafficStats::default()),
            seen: core::cell::RefCell::new(std::collections::BTreeMap::new()),
        }
    }

    fn stats(&self) -> FontTrafficStats {
        *self.stats.borrow()
    }
}

impl<F: liuli::text::FontProvider> liuli::text::FontProvider for FontTraffic<'_, F> {
    type Error = F::Error;

    #[inline]
    fn line_height(&self, slot: FontId) -> u32 {
        self.inner.line_height(slot)
    }

    #[inline]
    fn ascent(&self, slot: FontId) -> i16 {
        self.inner.ascent(slot)
    }

    #[inline]
    fn descent(&self, slot: FontId) -> u16 {
        self.inner.descent(slot)
    }

    #[inline]
    fn line_gap(&self, slot: FontId) -> u16 {
        self.inner.line_gap(slot)
    }

    fn overhang_pad(&self, slot: FontId) -> u32 {
        self.inner.overhang_pad(slot)
    }

    #[inline]
    fn has_kerning(&self, slot: FontId) -> bool {
        self.inner.has_kerning(slot)
    }

    #[inline]
    fn kerning(&self, slot: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        self.inner.kerning(slot, left, right)
    }

    #[inline]
    fn has_exact_char(&self, slot: FontId, ch: char) -> Result<bool, Self::Error> {
        self.inner.has_exact_char(slot, ch)
    }

    #[inline]
    fn resolve_char(
        &self,
        slot: FontId,
        ch: char,
    ) -> Result<liuli::text::ResolvedGlyph, Self::Error> {
        self.inner.resolve_char(slot, ch)
    }

    fn begin_frame(&self) {
        self.inner.begin_frame();
    }

    fn begin_band(&self, band: Rect) {
        self.stats.borrow_mut().band += 1;
        self.inner.begin_band(band);
    }

    fn visit_shaped_events(
        &self,
        slot: FontId,
        text: &str,
        opts: liuli::text::TextLayoutOptions,
        style: liuli::text::ProviderLayoutStyle,
        on_event: &mut dyn FnMut(liuli::text::ProviderLayoutEvent),
    ) -> Option<Result<liuli::core::layout::TextMeasureOut, Self::Error>> {
        self.inner
            .visit_shaped_events(slot, text, opts, style, on_event)
    }

    fn visit_shaped_events_with_resolved_align(
        &self,
        slot: FontId,
        text: &str,
        opts: liuli::text::TextLayoutOptions,
        style: liuli::text::ProviderLayoutStyle,
        resolved: bool,
        on_event: &mut dyn FnMut(liuli::text::ProviderLayoutEvent),
    ) -> Option<Result<liuli::core::layout::TextMeasureOut, Self::Error>> {
        self.inner
            .visit_shaped_events_with_resolved_align(slot, text, opts, style, resolved, on_event)
    }

    fn with_glyph_bytes<R>(
        &self,
        slot: FontId,
        from_fallback: bool,
        metrics: liuli::text::GlyphMetrics,
        f: impl FnOnce(&[u8], liuli::text::GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let mut recorded = false;
        self.inner
            .with_glyph_bytes(slot, from_fallback, metrics, |bytes, enc| {
                if !from_fallback && !recorded {
                    recorded = true;
                    let mut st = self.stats.borrow_mut();
                    st.requests += 1;
                    st.bytes += bytes.len();
                    if self
                        .seen
                        .borrow_mut()
                        .insert((slot.0, metrics.unicode), st.band)
                        .is_some_and(|last| last != st.band)
                    {
                        st.cross_band += 1;
                    }
                }
                f(bytes, enc)
            })
    }
}
pub const MAX_PNG_HISTORY: usize = 16;
pub const MAX_PROFILE_HISTORY: usize = 64;

/// Per-frame simulator timing and workload profile snapshot.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct FrameProfile {
    #[cfg(feature = "layer-pool")]
    pub layer_memory: Option<liuli::core::layer_memory::LayerMemoryStats>,
    pub frame_id: u64,
    pub now_ms: u64,
    pub step_us: u32,
    pub raster_us: u32,
    pub sink_us: u32,
    pub copied_pixels: u32,
    pub stage_us: [u64; liuli::core::profile::RasterStage::COUNT],
    pub stage_pixel_visits: [u64; liuli::core::profile::RasterStage::COUNT],
    pub total_us: u32,
    pub dirty_rect_count: u16,
    pub dirty_pixels: u32,
    pub dirty_pct_x10: u16,
    pub command_count: u16,
    pub node_count: u16,
    pub measured_nodes: u32,
    pub fps_x10: u32,
}

impl FrameProfile {
    pub fn to_json(&self) -> String {
        #[cfg(feature="layer-pool")]
        let memory=self.layer_memory.map(|m|format!(r#","layer_memory":{{"budget_bytes":{},"payload_bytes":{},"occupied_bytes":{},"peak_bytes":{},"metadata_bytes":{}}}"#,m.budget_bytes,m.payload_bytes,m.occupied_bytes,m.peak_occupied_bytes,m.pool_metadata_bytes)).unwrap_or_default();
        #[cfg(not(feature = "layer-pool"))]
        let memory = "";
        format!(
            "{{\"frame_id\":{},\"now_ms\":{},\"step_us\":{},\"raster_us\":{},\"sink_us\":{},\"copied_pixels\":{},\"stage_names\":[\"flat\",\"text\",\"path\",\"composite\",\"gradient\",\"shadow\"],\"stage_us\":{:?},\"stage_pixel_visits\":{:?},\"total_us\":{},\"dirty_rect_count\":{},\"dirty_pixels\":{},\"dirty_pct_x10\":{},\"command_count\":{},\"node_count\":{},\"measured_nodes\":{},\"fps_x10\":{}{memory}}}",
            self.frame_id,
            self.now_ms,
            self.step_us,
            self.raster_us,
            self.sink_us,
            self.copied_pixels,
            self.stage_us,
            self.stage_pixel_visits,
            self.total_us,
            self.dirty_rect_count,
            self.dirty_pixels,
            self.dirty_pct_x10,
            self.command_count,
            self.node_count,
            self.measured_nodes,
            self.fps_x10,
        )
    }
}
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum FrameLookupError {
    Expired,
    NotFound,
}

#[derive(Clone, Debug)]
pub struct FrameSnapshot {
    pub frame_id: u64,
    pub now_ms: u64,
    pub status: PresentStatus,
    pub damage: Vec<Rect>,
    pub band_rects: Vec<Rect>,
    pub bands: u32,
    pub pixels_sent: u32,
    pub measured_nodes: u32,
    pub commands_replayed: u32,
    pub wakeup: NextWakeup,
    pub last_completed_frame_id: u64,
    pub last_completed_metrics: FrameMetrics,
}

impl FrameSnapshot {
    pub fn damage_json(&self) -> String {
        rects_to_json(&self.damage)
    }

    pub fn band_rects_json(&self) -> String {
        rects_to_json(&self.band_rects)
    }
}

/// Headless or interactive host for an application, using its own resources and display size.
pub struct AppSession<'s, 'f, A: App, F: FontProvider + TextMeasurer = FontSet<'f>> {
    engine: Engine<'s, 'f, A, F>,
    screen: MemoryScreen,
    scroll_history: Option<(ScrollHistory, PresentCost)>,
    scratch: Vec<u16>,
    completed_frame_id: u64,
    oldest_retained_frame: u64,
    last_completed_metrics: FrameMetrics,
    png_history: VecDeque<(u64, Vec<u8>, String)>,
    profile_history: VecDeque<FrameProfile>,
    last_profile: FrameProfile,
    pending_step_us: u32,
    trigger: String,
    peaks: [usize; 3],
    snapshot: FrameSnapshot,
    on_frame: Option<fn(&mut A::Model, FrameMetrics, InstantMs)>,
}
/// Parameters used when presenting a session's first frame.
pub struct SessionOptions<M> {
    pub initial_focus: InitialFocusRing,
    pub verify_ref: bool,
    pub on_frame: Option<fn(&mut M, FrameMetrics, InstantMs)>,
}
impl<M> Default for SessionOptions<M> {
    fn default() -> Self {
        Self {
            initial_focus: InitialFocusRing::default(),
            verify_ref: false,
            on_frame: None,
        }
    }
}

impl<'s, 'f, A: App, F: FontProvider + TextMeasurer> AppSession<'s, 'f, A, F> {
    pub fn new(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        size: Size,
        start_now: InstantMs,
        verify_ref: bool,
    ) -> Result<Self, String> {
        Self::with_frame_callback(storage, model, fonts, size, start_now, verify_ref, None)
    }
    pub fn with_frame_callback(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        size: Size,
        start_now: InstantMs,
        verify_ref: bool,
        on_frame: Option<fn(&mut A::Model, FrameMetrics, InstantMs)>,
    ) -> Result<Self, String> {
        Self::with_options(
            storage,
            model,
            fonts,
            size,
            start_now,
            SessionOptions {
                verify_ref,
                on_frame,
                ..Default::default()
            },
        )
    }
    pub fn with_options(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        size: Size,
        start_now: InstantMs,
        options: SessionOptions<A::Model>,
    ) -> Result<Self, String> {
        let profile = InputProfile::HYBRID
            .with_initial_focus_ring(options.initial_focus == InitialFocusRing::Visible);
        Self::with_profile_and_callback(
            storage,
            model,
            fonts,
            size,
            start_now,
            profile,
            options.verify_ref,
            options.on_frame,
        )
    }

    pub fn with_profile(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        size: Size,
        start_now: InstantMs,
        profile: InputProfile,
        verify_ref: bool,
    ) -> Result<Self, String> {
        Self::with_profile_and_callback(
            storage, model, fonts, size, start_now, profile, verify_ref, None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_profile_and_callback(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        size: Size,
        start_now: InstantMs,
        profile: InputProfile,
        verify_ref: bool,
        on_frame: Option<fn(&mut A::Model, FrameMetrics, InstantMs)>,
    ) -> Result<Self, String> {
        if size.width == 0 || size.height == 0 {
            return Err("display dimensions must be positive".into());
        }
        storage.enable_inspection();
        let engine = Engine::new_in_place_with_profile(
            storage,
            model,
            fonts,
            Rect::new(0, 0, size.width, size.height),
            start_now,
            profile,
        )
        .map_err(|e| format!("initial view: {e:?}"))?;
        let placeholder_snap = FrameSnapshot {
            frame_id: 0,
            now_ms: start_now.0,
            status: PresentStatus::Idle,
            damage: Vec::new(),
            band_rects: Vec::new(),
            bands: 0,
            pixels_sent: 0,
            measured_nodes: 0,
            commands_replayed: 0,
            wakeup: NextWakeup::OnEvent,
            last_completed_frame_id: 0,
            last_completed_metrics: FrameMetrics::default(),
        };

        let mut session = Self {
            engine,
            scroll_history: None,
            screen: MemoryScreen::new(size.width, size.height),
            scratch: vec![0; size.width as usize * DEFAULT_BAND_HEIGHT],
            completed_frame_id: 0,
            oldest_retained_frame: 1,
            last_completed_metrics: FrameMetrics::default(),
            png_history: VecDeque::with_capacity(MAX_PNG_HISTORY),
            profile_history: VecDeque::with_capacity(MAX_PROFILE_HISTORY),
            last_profile: FrameProfile::default(),
            pending_step_us: 0,
            trigger: "initial".into(),
            peaks: [0; 3],
            snapshot: placeholder_snap,
            on_frame,
        };
        session.present_and_record(start_now, verify_ref)?;
        Ok(session)
    }
    pub fn last_profile(&self) -> FrameProfile {
        self.last_profile
    }
    pub fn profile_history(&self) -> &VecDeque<FrameProfile> {
        &self.profile_history
    }
    pub fn profile_json(&self) -> String {
        let mut hist = String::from("[");
        for (i, p) in self.profile_history.iter().enumerate() {
            if i > 0 {
                hist.push(',');
            }
            hist.push_str(&p.to_json());
        }
        hist.push(']');
        format!(
            "{{\"latest\":{},\"history\":{hist}}}",
            self.last_profile.to_json()
        )
    }
    pub fn engine(&self) -> &Engine<'s, 'f, A, F> {
        &self.engine
    }
    /// Configure the underlying engine (for example the target's layer budget).
    /// Pass inputs through `step` to keep frame recordings in sync.
    pub fn engine_mut(&mut self) -> &mut Engine<'s, 'f, A, F> {
        &mut self.engine
    }
    /// Emulate a display that can copy its committed framebuffer into the next frame.
    pub fn enable_framebuffer_copy(&mut self) {
        // Model an inexpensive in-memory blit for copy-path pixel regression.
        self.enable_framebuffer_copy_with_cost(
            PresentCost::default(),
            ScrollCopyCost {
                redraw_pixel: 8,
                blend_pixel: 0,
                copy_pixel: 1,
                copy_row: 0,
                copy_setup: 0,
            },
        );
    }
    /// Replay using a particular display backend's relative cost profile.
    pub fn enable_framebuffer_copy_with_cost(
        &mut self,
        present: PresentCost,
        cost: ScrollCopyCost,
    ) {
        self.scroll_history = Some((ScrollHistory::new(cost), present));
    }
    pub fn screen(&self) -> &MemoryScreen {
        &self.screen
    }
    pub fn snapshot(&self) -> &FrameSnapshot {
        &self.snapshot
    }
    pub fn step(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify_ref: bool,
    ) -> Result<&FrameSnapshot, String> {
        self.step_recorded(now, input, verify_ref, None)
    }

    fn advance_recorded(
        &mut self,
        now: InstantMs,
        trace: Option<&mut Trace>,
    ) -> Result<bool, String> {
        let result = self.engine.try_advance(now, false);
        // Timer callbacks have run by the time advance reports a build failure.
        if matches!(result, Err(TransactionError::Build(_)))
            && let Some(trace) = trace
        {
            trace.record_tick(now);
        }
        result.map_err(|e| format!("advance: {e:?}, view={:?}", self.engine.build_failure()))
    }

    fn dispatch_recorded(
        &mut self,
        now: InstantMs,
        input: RawInput,
        advanced: bool,
        trace: Option<&mut Trace>,
    ) -> Result<(), String> {
        let (result, record) = self.engine.try_dispatch_with_receipt(input, now, false);
        if let Some(trace) = trace {
            if record {
                trace.record_raw(now, input);
            } else if advanced {
                trace.record_tick(now);
            }
        }
        result
            .map(|_| ())
            .map_err(|e| format!("dispatch: {e:?}, view={:?}", self.engine.build_failure()))
    }

    pub(crate) fn step_recorded(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify_ref: bool,
        mut trace: Option<&mut Trace>,
    ) -> Result<&FrameSnapshot, String> {
        let frame = self.snapshot.frame_id;
        self.trigger = match input {
            None => "timer".into(),
            Some(event) => {
                let tree = self.engine.active_tree();
                let slot = match event {
                    RawInput::PointerDown { pos, .. }
                    | RawInput::PointerMove { pos, .. }
                    | RawInput::PointerHover { pos, .. }
                    | RawInput::PointerUp { pos, .. }
                    | RawInput::PointerWheel { pos, .. } => {
                        liuli::core::focus::hit_test_interactive(tree, pos)
                    }
                    _ => self.engine.focus().focused_slot(tree),
                };
                let mut keys = Vec::new();
                let mut next = slot;
                while let Some(slot) = next {
                    let n = &tree.nodes[slot as usize];
                    keys.push(n.key.0);
                    next = n.parent.get_u16();
                }
                format!(
                    "{event:?} hit_path={keys:?} capture_before={:?}",
                    self.engine.pointer().captured_id()
                )
            }
        };
        let step_t0 = std::time::Instant::now();
        let mut timer_changed = false;
        match input {
            Some(cancel) if cancel.is_cancel() => {
                self.dispatch_recorded(now, cancel, false, trace.as_deref_mut())?;
                // Replaying a cancellation advances the timer after dispatch.
                self.advance_recorded(now, None)?;
            }
            Some(event) => {
                let advanced = self.advance_recorded(now, trace.as_deref_mut())?;
                self.dispatch_recorded(now, event, advanced, trace.as_deref_mut())?;
            }
            None => {
                timer_changed = self.advance_recorded(now, trace.as_deref_mut())?;
                if self.engine.view_pending() && !self.engine.is_dma_busy() {
                    let result = self.engine.commit_view(now);
                    if result.is_err()
                        && let Some(log) = trace.as_deref_mut()
                    {
                        log.record_tick(now);
                    }
                    result.map_err(|e| format!("recover view: {e:?}"))?;
                }
            }
        }
        self.pending_step_us = step_t0.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        let presentation = self.present_and_record(now, verify_ref);
        if input.is_none()
            && (timer_changed || self.snapshot.frame_id != frame)
            && let Some(trace) = trace
        {
            trace.record_tick(now);
        }
        presentation?;
        Ok(&self.snapshot)
    }
    pub fn text(
        &mut self,
        now: InstantMs,
        input: TextInput<'_>,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        self.text_for(now, None, input, verify, None)?;
        Ok(&self.snapshot)
    }
    pub(crate) fn text_for(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'_>,
        verify: bool,
        trace: Option<&mut Trace>,
    ) -> Result<(), String> {
        self.text_for_with_receipt(now, owner, input, verify, trace)
            .map_err(|error| error.message)
    }

    fn may_still_own_text(&self, editor: TextOwner) -> bool {
        match self.engine.text_owner() {
            Some(current) => current == editor,
            None => self.engine.view_pending(),
        }
    }

    // A failed view build can stop before the next focus scope even exists.
    // Rebuild at the same clock before deciding where an outstanding cancel belongs.
    fn resolve_pending_cancel(&mut self, now: InstantMs) -> Result<(), String> {
        if self.engine.view_pending() && self.engine.text_owner().is_none() {
            self.engine
                .commit_view(now)
                .map_err(|e| format!("recover composition: {e:?}"))?;
        }
        Ok(())
    }

    fn deliver_text<'i>(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'i>,
    ) -> (Result<bool, TransactionError<TextInput<'i>>>, bool) {
        let result = if owner.is_none() || self.engine.text_owner() == owner {
            self.engine.try_text(input, now)
        } else {
            Ok(false)
        };
        // Only Build can fail after update_text has received the operation.
        let delivered = matches!(result, Ok(true) | Err(TransactionError::Build(_)));
        (result, delivered)
    }

    pub(crate) fn text_for_with_receipt(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'_>,
        verify: bool,
        mut trace: Option<&mut Trace>,
    ) -> Result<(), TextFailure> {
        let frame = self.snapshot.frame_id;
        let target = self.engine.text_owner();
        let guarded_cancel = owner.is_some() && matches!(input, TextInput::Cancel);
        let unresolved = guarded_cancel && target.is_none() && self.engine.view_pending();
        if owner.is_some() && owner != target && !unresolved {
            return Ok(());
        }
        self.trigger = format!("text {input:?} focus={target:?}");
        let step_t0 = std::time::Instant::now();
        let advanced = self
            .advance_recorded(now, trace.as_deref_mut())
            .map_err(|message| TextFailure {
                message,
                retry_for_owner: owner.is_none_or(|editor| self.may_still_own_text(editor)),
            })?;
        if guarded_cancel && let Err(message) = self.resolve_pending_cancel(now) {
            if advanced && let Some(log) = trace {
                log.record_tick(now);
            }
            return Err(TextFailure {
                message,
                retry_for_owner: true,
            });
        }
        // A timer may revoke an editor even if the visible view stayed the same.
        let current = self.engine.text_owner();
        let timer_changed = advanced || target != current;
        let (result, delivered) = self.deliver_text(now, owner, input);
        if let Some(log) = trace.as_deref_mut() {
            if delivered {
                log.record_text(now, input);
            } else if timer_changed {
                log.record_tick(now);
            }
        }
        let accepted = result.map_err(|e| TextFailure {
            message: format!("text: {e:?}, view={:?}", self.engine.build_failure()),
            retry_for_owner: !delivered
                && owner.is_none_or(|editor| self.may_still_own_text(editor)),
        })?;
        self.pending_step_us = step_t0.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        self.present_and_record(now, verify)
            .map_err(|message| TextFailure {
                message,
                retry_for_owner: false,
            })?;
        if !accepted
            && !timer_changed
            && self.snapshot.frame_id != frame
            && let Some(log) = trace
        {
            log.record_tick(now);
        }
        if !accepted && owner.is_none() {
            return Err(TextFailure {
                message: "no focused text field".into(),
                retry_for_owner: true,
            });
        }
        Ok(())
    }
    pub(crate) fn composition_press(
        &mut self,
        now: InstantMs,
        id: PointerId,
        pos: Point,
        route: CompositionRoute,
        verify: bool,
        mut trace: Option<&mut Trace>,
    ) -> Result<&FrameSnapshot, TextFailure> {
        let original = self.engine.text_owner();
        let owner = match route {
            CompositionRoute::Owner(requested) => {
                requested.filter(|&editor| self.may_still_own_text(editor))
            }
            CompositionRoute::Recorded { .. } => original,
        };
        self.trigger = format!("composition press {id:?} {pos:?} owner={owner:?}");
        let start = std::time::Instant::now();
        self.advance_recorded(now, trace.as_deref_mut())
            .map_err(|message| TextFailure {
                message,
                retry_for_owner: owner.is_some_and(|editor| self.may_still_own_text(editor)),
            })?;
        // A fresh pointer down uses the committed view, including a recovered virtual window.
        if self.engine.view_pending()
            && let Err(error) = self.engine.commit_view(now)
        {
            if let Some(trace) = trace {
                trace.record_tick(now);
            }
            return Err(TextFailure {
                message: format!("recover view: {error:?}"),
                retry_for_owner: owner.is_some_and(|editor| self.may_still_own_text(editor)),
            });
        }
        let owner = owner.filter(|_| owner == self.engine.text_owner());
        let cancel_first = match route {
            CompositionRoute::Owner(_) => {
                let tree = self.engine.active_tree();
                let hit = liuli::core::focus::hit_test_interactive(tree, pos)
                    .map(|slot| tree.nodes[usize::from(slot)].key);
                owner.is_none_or(|editor| Some(editor.key) != hit)
            }
            CompositionRoute::Recorded { cancel_first } => cancel_first,
        };
        let press = RawInput::PointerDown { id, pos };
        let mut pressed = false;
        let mut cancelled = false;
        let mut retry_for_owner = false;
        let mut error = None;
        for cancel in [cancel_first, !cancel_first] {
            if cancel {
                let Some(editor) = owner else { continue };
                if let Err(message) = self.resolve_pending_cancel(now) {
                    error.get_or_insert(message);
                    retry_for_owner = true;
                    break;
                }
                let (result, delivered) = self.deliver_text(now, Some(editor), TextInput::Cancel);
                cancelled = delivered;
                if let Err(e) = result {
                    error.get_or_insert_with(|| {
                        format!("text: {e:?}, view={:?}", self.engine.build_failure())
                    });
                    retry_for_owner =
                        !delivered && owner.is_some() && owner == self.engine.text_owner();
                    if retry_for_owner {
                        break;
                    }
                }
            } else {
                let (result, delivered) = self.engine.try_dispatch_with_receipt(press, now, false);
                pressed = delivered;
                if let Err(e) = result {
                    error.get_or_insert_with(|| {
                        format!("dispatch: {e:?}, view={:?}", self.engine.build_failure())
                    });
                }
            }
        }
        if matches!(route, CompositionRoute::Recorded { .. }) && !(pressed && cancelled) {
            error
                .get_or_insert_with(|| "recorded composition did not reach both recipients".into());
        }
        if let Some(trace) = trace {
            match (pressed, cancelled) {
                (true, true) => trace.record_composition_press(now, id, pos, cancel_first),
                (true, false) => trace.record_raw(now, press),
                (false, true) => trace.record_text(now, TextInput::Cancel),
                (false, false) => trace.record_tick(now),
            }
        }
        self.pending_step_us = start.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        if error.is_none() || !self.engine.view_pending() {
            if let Err(e) = self.present_and_record(now, verify) {
                error.get_or_insert(e);
            }
        }
        if let Some(message) = error {
            return Err(TextFailure {
                message,
                retry_for_owner,
            });
        }
        Ok(&self.snapshot)
    }

    pub fn resize(
        &mut self,
        now: InstantMs,
        width: u32,
        height: u32,
        verify_ref: bool,
    ) -> Result<&FrameSnapshot, String> {
        if width == 0 || height == 0 {
            return Err("display dimensions must be positive".into());
        }
        let changed = self
            .engine
            .resize(Size::new(width, height), now)
            .map_err(|e| format!("resize: {e:?}"))?;
        if changed || self.screen.width() != width || self.screen.height() != height {
            self.screen = MemoryScreen::new(width, height);
            let words = width as usize * self.engine.band_height().min(height) as usize;
            if self.scratch.len() < words {
                self.scratch.resize(words, 0);
            }
            self.trigger = format!("resize {width}x{height}");
            self.present_and_record(now, verify_ref)?;
        }
        Ok(&self.snapshot)
    }
    pub fn set_focused_pressed(
        &mut self,
        now: InstantMs,
        pressed: bool,
        verify_ref: bool,
    ) -> Result<&FrameSnapshot, String> {
        self.trigger = format!("focused_pressed={pressed}");
        let step_t0 = std::time::Instant::now();
        self.engine
            .try_advance(now, false)
            .map_err(|e| format!("advance: {e:?}, view={:?}", self.engine.build_failure()))?;
        let _ = self
            .engine
            .try_set_focused_pressed(pressed, now)
            .map_err(|e| {
                format!(
                    "focused_pressed: {e:?}, view={:?}",
                    self.engine.build_failure()
                )
            })?;
        self.pending_step_us = step_t0.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        self.present_and_record(now, verify_ref)?;
        Ok(&self.snapshot)
    }

    pub fn visible_center(&self, key: Key) -> Option<Point> {
        let node = self.engine.active_tree().node_by_key(key)?;
        let r = node.visible_rect;
        (r.w > 0 && r.h > 0).then(|| Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32))
    }

    pub fn tap_key(
        &mut self,
        now: &mut InstantMs,
        key: Key,
        verify_ref: bool,
    ) -> Result<Point, String> {
        let pos = self
            .visible_center(key)
            .ok_or_else(|| format!("key {key:?} missing or clipped"))?;
        *now = InstantMs(now.0 + 16);
        self.step(
            *now,
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos,
            }),
            verify_ref,
        )?;
        *now = InstantMs(now.0 + 16);
        self.step(
            *now,
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos,
            }),
            verify_ref,
        )?;
        Ok(pos)
    }

    pub fn node_text(&self, key: Key) -> Option<&str> {
        let tree = self.engine.active_tree();
        tree.node_by_key(key).map(|n| tree.text_str(n.props.text()))
    }

    pub fn settle(
        &mut self,
        now: &mut InstantMs,
        step_ms: u64,
        max_steps: usize,
        verify_ref: bool,
    ) -> Result<usize, String> {
        let step_ms = step_ms.max(1);
        for steps in 1..=max_steps {
            *now = InstantMs(now.0 + step_ms);
            self.step(*now, None, verify_ref)?;
            if self.engine.wakeup(*now) == NextWakeup::OnEvent {
                return Ok(steps);
            }
        }
        Err(format!(
            "animation failed to settle to OnEvent within {max_steps} steps"
        ))
    }

    pub fn message(
        &mut self,
        now: InstantMs,
        msg: A::Msg,
        verify_ref: bool,
    ) -> Result<&FrameSnapshot, String>
    where
        A::Msg: std::fmt::Debug,
    {
        self.trigger = format!("message {msg:?}");
        let step_t0 = std::time::Instant::now();
        self.engine
            .try_advance(now, false)
            .map_err(|e| format!("advance: {e:?}, view={:?}", self.engine.build_failure()))?;
        self.engine
            .try_message(msg, now, false)
            .map_err(|e| format!("message: {e:?}, view={:?}", self.engine.build_failure()))?;
        self.pending_step_us = step_t0.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        self.present_and_record(now, verify_ref)?;
        Ok(&self.snapshot)
    }
    /// Recover a rejected view by repairing the model once and retrying its commit.
    pub fn recover(
        &mut self,
        now: InstantMs,
        repair: impl FnOnce(&mut A::Model),
    ) -> Result<&FrameSnapshot, String> {
        self.engine
            .try_with_model(repair)
            .map_err(|e| format!("repair: {e:?}"))?;
        self.engine
            .commit_view(now)
            .map_err(|e| format!("retry: {e:?}, view={:?}", self.engine.build_failure()))?;
        self.present_and_record(now, true)?;
        Ok(&self.snapshot)
    }
    pub(crate) fn present_and_record(
        &mut self,
        now: InstantMs,
        verify_ref: bool,
    ) -> Result<(), String> {
        let invalidated = self.engine.damage().as_slice().to_vec();
        let cost = liuli::prelude::PresentCost::default();
        let mut band_rects = Vec::new();
        let before = (!invalidated.is_empty()).then(|| self.screen.words().to_owned());
        let raster_t0 = std::time::Instant::now();
        self.engine.active_commands().profile.begin(profile_clock);
        let mut sink = SessionSink {
            screen: &mut self.screen,
            previous: before.as_deref().unwrap_or_default(),
            history: self.scroll_history.as_mut(),
            bands: &mut band_rects,
            sink_us: 0,
        };
        let (status, font_stats) = self
            .engine
            .present_scoped(|base_fonts, ctx| {
                let fonts = FontTraffic::new(base_fonts);
                let (st, m) = ctx
                    .present(&mut sink, &mut self.scratch, &fonts)
                    .map_err(|err| match err {
                        liuli::render::sync::FrameError::Display(e) => {
                            format!("present failed: display {e:?}")
                        }
                        liuli::render::sync::FrameError::Font(_) => {
                            String::from("present failed: font provider error")
                        }
                        liuli::render::sync::FrameError::ShortGlyph { needed, actual } => {
                            format!(
                                "present failed: short glyph (needed {needed}, actual {actual})"
                            )
                        }
                    })?;
                Ok::<_, String>((st, m, fonts.stats()))
            })
            .map_err(|err| format!("present failed: {err:?}"))??;
        let sink_us = sink.sink_us.min(u64::from(u32::MAX)) as u32;
        let raster = self.engine.active_commands().profile.finish();
        let raster_us = raster_t0.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
        let mut pre_damage: Vec<Rect> = Vec::new();
        for &band in &band_rects {
            if let Some(last) = pre_damage.last_mut()
                && last.x == band.x
                && last.w == band.w
                && last.bottom64() == band.top64()
            {
                *last = last.union(band);
            } else {
                pre_damage.push(band);
            }
        }
        let metrics = self.engine.last_metrics();
        if status == PresentStatus::Presented {
            if verify_ref {
                let ref_scr = render_reference_fullscreen_with_provider(
                    self.engine.active_commands(),
                    self.engine.active_tree(),
                    self.engine.fonts(),
                )
                .map_err(|_| String::from("reference font read failed"))?;
                if let Some((x, y, got, exp)) = self.screen.diff_first_mismatch(&ref_scr) {
                    return Err(format!(
                        "band/incremental render diverged from full-screen reference at ({x},{y}): got 0x{got:04X}, expected 0x{exp:04X}; trigger={} time={} windows={pre_damage:?}",
                        self.trigger, now.0
                    ));
                }
            }

            self.completed_frame_id += 1;
            self.last_completed_metrics = metrics;
            let png = self.screen.to_png();
            if self.png_history.len() == MAX_PNG_HISTORY {
                self.png_history.pop_front();
            }
            let changed = before
                .iter()
                .flat_map(|v| v.iter())
                .zip(self.screen.words())
                .filter(|(a, b)| a != b)
                .count();
            let tree = self.engine.active_tree();
            let current = [
                tree.active_count as usize,
                self.engine.active_commands().count,
                tree.text_len as usize,
            ];
            for (peak, used) in self.peaks.iter_mut().zip(current) {
                *peak = (*peak).max(used);
            }
            let mut report = format!(
                "frame={} time_ms={} trigger={}\nchanged_pixels={} transferred_pixels={} bytes={} bands={} measured_nodes={}\nnodes={} commands={} text_bytes={} peak_nodes={} peak_commands={} peak_text_bytes={}\nfocus={:?} capture={:?} damage={:?}",
                self.completed_frame_id,
                now.0,
                self.trigger,
                changed,
                metrics.pixels_sent,
                u64::from(metrics.pixels_sent) * 2,
                metrics.bands,
                metrics.measured_nodes,
                current[0],
                current[1],
                current[2],
                self.peaks[0],
                self.peaks[1],
                self.peaks[2],
                self.engine.focus().focused_key(),
                self.engine.pointer().captured_id(),
                pre_damage
            );
            report.push_str(&format!(
                "\ninvalidated={:?} planned_windows={:?} estimated_pixel_cost={}",
                invalidated,
                pre_damage,
                cost.estimate(&pre_damage, self.engine.band_height(), self.scratch.len())
            ));
            report.push_str(&format!(
                "\nlayer_cache_cold_size_unready_no_overlap_changed_partial_full={:?}",
                self.engine.active_commands().cache_reuse_counts()
            ));
            report.push_str(&format!("\nraster_output_pixels={} copied_pixels={} raster_visits_flat_text_path_composite_gradient_shadow={:?} raster_us_flat_text_path_composite_gradient_shadow={:?} submitted_bands={:?}",
                metrics.pixels_sent,metrics.pixels_copied,raster.pixel_visits,raster.microseconds,band_rects));
            #[cfg(feature = "layer-pool")]
            if let Some(m) = self.engine.active_commands().configured_memory_stats() {
                report.push_str(&format!("\nlayer_budget={} layer_occupied={} layer_payload={} layer_peak={} pool_metadata={} last_shortage={:?}",m.budget_bytes,m.occupied_bytes,m.payload_bytes,m.peak_occupied_bytes,m.pool_metadata_bytes,m.last_shortage));
            }
            report.push_str(&format!(
                "\nlayer_pixel_bytes={} reused_groups={} retained_layer_pixels={}",
                self.engine.active_commands().cached_layer_bytes(),
                self.engine.active_commands().reused_groups(),
                self.engine.active_commands().retained_layer_pixels()
            ));
            report.push_str(&format!("\ninline_font_requests={} requested_bitmap_bytes={} cross_band={} external_read_bytes=0",font_stats.requests,font_stats.bytes,font_stats.cross_band));
            self.png_history
                .push_back((self.completed_frame_id, png, report));
            self.oldest_retained_frame = self
                .png_history
                .front()
                .map(|(id, _, _)| *id)
                .unwrap_or(self.completed_frame_id + 1);

            if let Some(callback) = self.on_frame {
                self.engine
                    .try_with_model(|model| callback(model, metrics, now))
                    .map_err(|err| format!("frame callback failed: {err:?}"))?;
            }
        }

        let wakeup = self.engine.next_wakeup(now, false);
        let screen_area = (u64::from(self.screen.width()) * u64::from(self.screen.height())).max(1);
        let dirty_pixels = metrics.pixels_sent;
        let dirty_pct_x10 = ((u64::from(dirty_pixels) * 1000) / screen_area).min(1000) as u16;
        let step_us = self.pending_step_us;
        self.pending_step_us = 0;
        let total_us = step_us.saturating_add(raster_us).max(1);
        let fps_x10 = (10_000_000u64 / u64::from(total_us)).min(u64::from(u32::MAX)) as u32;
        let tree = self.engine.active_tree();
        let prof = FrameProfile {
            #[cfg(feature = "layer-pool")]
            layer_memory: self.engine.active_commands().configured_memory_stats(),
            frame_id: self.completed_frame_id,
            now_ms: now.0,
            step_us,
            raster_us,
            sink_us,
            copied_pixels: metrics.pixels_copied,
            stage_us: raster.microseconds,
            stage_pixel_visits: raster.pixel_visits,
            total_us,
            dirty_rect_count: pre_damage.len().min(usize::from(u16::MAX)) as u16,
            dirty_pixels,
            dirty_pct_x10,
            command_count: self
                .engine
                .active_commands()
                .count
                .min(usize::from(u16::MAX)) as u16,
            node_count: tree.active_count,
            measured_nodes: metrics.measured_nodes,
            fps_x10,
        };
        if status == PresentStatus::Presented || self.profile_history.is_empty() {
            if self.profile_history.len() == MAX_PROFILE_HISTORY {
                self.profile_history.pop_front();
            }
            self.profile_history.push_back(prof);
        }
        self.last_profile = prof;

        self.snapshot = FrameSnapshot {
            frame_id: self.completed_frame_id,
            now_ms: now.0,
            status,
            damage: pre_damage,
            band_rects,
            bands: metrics.bands,
            pixels_sent: metrics.pixels_sent,
            measured_nodes: metrics.measured_nodes,
            commands_replayed: metrics.commands_replayed,
            wakeup,
            last_completed_frame_id: self.completed_frame_id,
            last_completed_metrics: self.last_completed_metrics,
        };
        Ok(())
    }

    pub fn frame_report(&self, id: u64) -> Option<&str> {
        self.png_history
            .iter()
            .find(|(frame, _, _)| *frame == id)
            .map(|(_, _, text)| text.as_str())
    }
    pub fn png_for_frame(&self, frame_id: Option<u64>) -> Result<(u64, &[u8]), FrameLookupError> {
        match frame_id {
            None => self
                .png_history
                .back()
                .map(|(id, bytes, _)| (*id, bytes.as_slice()))
                .ok_or(FrameLookupError::NotFound),
            Some(id) => {
                if let Some((_, bytes, _)) = self.png_history.iter().find(|(fid, _, _)| *fid == id)
                {
                    Ok((id, bytes.as_slice()))
                } else if id > 0 && id < self.oldest_retained_frame {
                    Err(FrameLookupError::Expired)
                } else {
                    Err(FrameLookupError::NotFound)
                }
            }
        }
    }
}
fn rects_to_json(rects: &[Rect]) -> String {
    let mut out = String::from("[");
    for (i, r) in rects.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
            r.x, r.y, r.w, r.h
        ));
    }
    out.push(']');
    out
}

fn profile_clock() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_micros() as u64
}
struct SessionSink<'a> {
    screen: &'a mut MemoryScreen,
    previous: &'a [u16],
    sink_us: u64,
    history: Option<&'a mut (ScrollHistory, PresentCost)>,
    bands: &'a mut Vec<Rect>,
}
impl liuli::prelude::DisplaySink for SessionSink<'_> {
    type Error = core::convert::Infallible;
    fn present_cost(&self) -> PresentCost {
        self.history
            .as_ref()
            .map_or_else(PresentCost::default, |h| h.1)
    }
    fn scroll_history(&mut self) -> Option<&mut ScrollHistory> {
        self.history.as_deref_mut().map(|h| &mut h.0)
    }
    fn copy_from_committed(&mut self, from: Rect, to: Rect) -> Result<bool, Self::Error> {
        let start = profile_clock();
        let stride = self.screen.width() as usize;
        for y in 0..to.h as usize {
            let src = (from.y as usize + y) * stride + from.x as usize;
            let dst = (to.y as usize + y) * stride + to.x as usize;
            self.screen.words_mut()[dst..dst + to.w as usize]
                .copy_from_slice(&self.previous[src..src + from.w as usize]);
        }
        self.sink_us += profile_clock() - start;
        Ok(true)
    }
    fn flush_rect(&mut self, r: Rect, words: &[u16]) -> Result<(), Self::Error> {
        self.bands.push(r);
        let start = profile_clock();
        let stride = self.screen.width() as usize;
        for (y, row) in words
            .chunks_exact(r.w as usize)
            .take(r.h as usize)
            .enumerate()
        {
            let dst = (r.y as usize + y) * stride + r.x as usize;
            self.screen.words_mut()[dst..dst + row.len()].copy_from_slice(row);
        }
        self.sink_us += profile_clock() - start;
        Ok(())
    }
}
