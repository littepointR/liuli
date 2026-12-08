use embedded_graphics_core::draw_target::DrawTarget;
use embedded_graphics_core::pixelcolor::Rgb565;
use liuli_core::capacity::{
    BuildError, DEFAULT_BAND_HEIGHT, DispatchError, FrameMetrics, MAX_NODES, NodeMask,
    PresentError, PresentStatus, TimeError, TransactionError,
};
use liuli_core::damage::DamageSet;
#[cfg(all(feature = "multitouch", liuli_pointer))]
use liuli_core::focus::dispatch_input_with_profile;
use liuli_core::focus::{
    CaptureKind, FocusState, PointerState, RepeatSource, RepeatState,
    build_pointer_cancel_event_with_threshold, deliver_scroll_gesture, is_valid_repeat_target,
    route_input_with_profile, valid_custom_capture_in_scope,
};
#[cfg(liuli_repeat)]
use liuli_core::focus::{
    adjust_slider_by_steps_pub, is_interactive_leaf_or_row, pointer_hits_id_in_scope,
};
use liuli_core::geometry::Rect;
#[cfg(liuli_repeat)]
use liuli_core::input::{ActionKind, HoldKey};
use liuli_core::input::{InputProfile, PointerEvent, RawInput, UiAction};
use liuli_core::layout::{
    ScrollDeltaLog, ensure_visible_damaged, relayout_scroll_subtree_with_damage,
};
use liuli_core::node::{NodeId, RetainedTree};
#[cfg(feature = "layers")]
use liuli_core::paint::emit_commands_with_measurer;
#[cfg(not(feature = "layers"))]
use liuli_core::paint::emit_or_preflight_commands_with_measurer;
use liuli_core::paint::{CommandList, PaintFocusInfo};
use liuli_core::reconcile::reconcile_with_sources;
#[cfg(liuli_repeat)]
use liuli_core::time::MAX_REPEAT_STEPS_PER_ADVANCE;
use liuli_core::time::{AnimProp, Easing, InstantMs, NextWakeup};
use liuli_core::view::{App, Change, Key, NodeKind, ViewBuilder};
use liuli_render::DisplaySink;
#[cfg(liuli_dma)]
use liuli_render::{DmaCoordinator, DmaSink};
use liuli_text::{FontCacheStats, FontProvider, FontSet, Lf4Font};

use crate::storage::Storage;
use liuli_core::geometry::Size;
use liuli_core::layout::TextMeasurer;
use liuli_core::view::FontId;

/// A page switch can accompany a setter that reports the same value. Observe
/// the selector across the actual callback, including on pages without bindings.
/// Apps without page-scoped outputs compile this down to the callback itself.
#[inline]
pub(crate) fn observe_app_change<A: App, R: From<Change>>(
    model: &mut A::Model,
    edit: impl FnOnce(&mut A::Model) -> R,
) -> R {
    #[cfg(feature = "output-routing")]
    let scope = A::OUTPUT_VIEW
        .as_ref()
        .map_or(0, |view| view.active_scope(model));
    let change = edit(model);
    #[cfg(feature = "output-routing")]
    if A::OUTPUT_VIEW
        .as_ref()
        .is_some_and(|view| view.active_scope(model) != scope)
    {
        return Change::View.into();
    }
    change
}

#[inline]
pub(crate) fn update_app<A: App>(model: &mut A::Model, msg: A::Msg, now: InstantMs) -> Change {
    observe_app_change::<A, _>(model, |model| A::update(model, msg, now))
}

struct AppMeasure<'a, A: App, F>(&'a F, &'a A::Model);
impl<A: App, F: TextMeasurer> TextMeasurer for AppMeasure<'_, A, F> {
    fn shapes_full_runs(&self) -> bool {
        self.0.shapes_full_runs()
    }
    fn custom_size(
        &self,
        key: Key,
        font: FontId,
        available: Size,
        metrics: liuli_core::part_style::PartMetrics,
    ) -> Size {
        A::measure_custom(self.1, key, font, available, metrics)
    }
    fn layout_custom(
        &self,
        key: Key,
        child_sizes: &[Size],
        available: Size,
        out_rects: &mut [Rect],
    ) -> Size {
        A::layout_custom(self.1, key, child_sizes, available, out_rects)
    }
    fn line_height(&self, font: FontId) -> u32 {
        self.0.line_height(font)
    }
    fn ascent(&self, font: FontId) -> u16 {
        self.0.ascent(font)
    }
    fn measure(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> liuli_core::layout::TextMeasureOut {
        self.0.measure(text, spec)
    }
    fn measure_with_resolved_align(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
        resolved: bool,
    ) -> liuli_core::layout::TextMeasureOut {
        self.0.measure_with_resolved_align(text, spec, resolved)
    }
    fn caret_x(
        &self,
        text: &str,
        byte_index: usize,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> i32 {
        self.0.caret_x(text, byte_index, spec)
    }
    fn hit_byte_index(
        &self,
        text: &str,
        target_x: i32,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> usize {
        self.0.hit_byte_index(text, target_x, spec)
    }
}

struct FontsOnlyMeasure<'a, F>(&'a F);
impl<F: TextMeasurer> TextMeasurer for FontsOnlyMeasure<'_, F> {
    fn shapes_full_runs(&self) -> bool {
        self.0.shapes_full_runs()
    }
    fn line_height(&self, font: FontId) -> u32 {
        self.0.line_height(font)
    }
    fn ascent(&self, font: FontId) -> u16 {
        self.0.ascent(font)
    }
    fn measure(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> liuli_core::layout::TextMeasureOut {
        self.0.measure(text, spec)
    }
    fn measure_with_resolved_align(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
        resolved: bool,
    ) -> liuli_core::layout::TextMeasureOut {
        self.0.measure_with_resolved_align(text, spec, resolved)
    }
    fn caret_x(
        &self,
        text: &str,
        byte_index: usize,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> i32 {
        self.0.caret_x(text, byte_index, spec)
    }
    fn hit_byte_index(
        &self,
        text: &str,
        target_x: i32,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> usize {
        self.0.hit_byte_index(text, target_x, spec)
    }
}

/// Route every phase through the behavior of the node that received the contact.
#[inline]
fn pointer_message<A: App>(
    model: &A::Model,
    tree: &RetainedTree,
    (key, event): (Key, PointerEvent),
) -> Option<A::Msg> {
    if liuli_core::capacity::POINTER
        && let Some(slot) = tree.find_slot_by_key(key).map(usize::from)
        && let Some(handler) = liuli_core::part_style::effective_behavior(
            &tree.nodes[slot].props,
            &tree.part_styles.get(slot),
        )
        .and_then(|behavior| behavior.on_pointer)
        && let Some(kind) = tree.with_props(slot, |props| handler(props, event))
    {
        A::on_action(model, UiAction { key, kind })
    } else {
        A::on_pointer(model, key, event)
    }
}

#[cfg(feature = "input-trace")]
#[derive(Default)]
struct InputReceipt {
    primary: bool,
    recognizer: bool,
}

struct FastPathTx {
    notified: bool,
    focus: FocusState,
    pointer: PointerState,
    repeat: RepeatState,
    last_content_focus: Option<Key>,
    pressed_mask: NodeMask,
    scroll_log: ScrollDeltaLog,
    scroll: crate::scroll::TouchScroll,
}

#[cfg(liuli_dma)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct ActiveDma {
    session_token: u32,
    frame_id: u32,
    scene_version: u32,
}

/// Focus indication on the first frame. Subsequent inputs control visibility normally.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum InitialFocusRing {
    /// Keep a logical focus target and reveal its ring on navigation or activation.
    #[default]
    OnNavigation,
    /// Show the initial target before the first input, e.g. for a keypad-only product.
    Visible,
}

/// A focused editor in the committed scene. Compare the full value to check
/// whether an asynchronous event still belongs to the same mounted editor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextOwner {
    /// Application page containing the editor.
    pub page: u8,
    /// Root of the active modal or the scene.
    pub scope: Key,
    /// Key receiving text input.
    pub key: Key,
    scope_id: NodeId,
    editor_id: NodeId,
}

// A failed scene build can leave the application model ahead of the visible tree.
// Once focus is resolved in the candidate, a paint failure still lets the same
// editor finish an input transaction.
enum TextFocus {
    Committed,
    Unresolved,
    Candidate(u16),
}

fn active_scope_id(tree: &RetainedTree) -> Option<NodeId> {
    liuli_core::focus::active_scope_root(tree).map(|slot| tree.nodes[usize::from(slot)].id(slot))
}

/// Transient render-pass context yielded by [`Engine::present_scoped`].
pub struct PresentContext<'a> {
    screen: Rect,
    band_height: u32,
    frame: liuli_render::RenderFrame<'a, RetainedTree>,
    damage: &'a mut DamageSet,
    #[cfg(feature = "platform-blend")]
    blend: fn(&mut [u16], Rgb565, u8),
}

impl<'a> PresentContext<'a> {
    pub fn present<S: DisplaySink + ?Sized, P: liuli_text::FontProvider>(
        self,
        sink: &mut S,
        scratch: &mut [u16],
        fonts: &P,
    ) -> Result<(PresentStatus, FrameMetrics), liuli_render::sync::FrameError<S::Error, P::Error>>
    {
        liuli_render::sync::present_frame_sink_with_accel(
            sink,
            scratch,
            self.screen,
            self.band_height,
            &self.frame,
            self.damage,
            fonts,
            #[cfg(feature = "platform-blend")]
            self.blend,
            #[cfg(not(feature = "platform-blend"))]
            liuli_render::raster::blend_solid,
            &mut liuli_render::SoftAccel,
        )
    }
}

#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct TransitionSlot {
    token: liuli_core::view::PageToken,
    tree_idx: u8,
    cmd_idx: u8,
    sources_mask: u32,
    has_custom_paint: bool,
}

#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct TransitionSession {
    underlay: TransitionSlot,
    overlay: TransitionSlot,
    overlay_is_primary: bool,
    style: liuli_core::view::DualTransitionStyle,
    progress_permille: u16,
    live_underlay: bool,
}

fn build_render_frame<'a>(
    cmds: &'a [CommandList],
    trees: &'a [RetainedTree; 2],
    active_tree_idx: u8,
    active_cmd_idx: u8,
    #[cfg(feature = "page-transitions")] transition: Option<&TransitionSession>,
) -> liuli_render::RenderFrame<'a, RetainedTree> {
    #[cfg(feature = "page-transitions")]
    if let Some(tr) = transition {
        let chrome_t = active_tree_idx as usize;
        let chrome_c = active_cmd_idx as usize;
        let u_t = tr.underlay.tree_idx as usize;
        let u_c = tr.underlay.cmd_idx as usize;
        let o_t = tr.overlay.tree_idx as usize;
        let o_c = tr.overlay.cmd_idx as usize;
        return liuli_render::RenderFrame::Dual(liuli_render::DualTransitionFrame::from_active(
            &cmds[chrome_c],
            &trees[chrome_t],
            &cmds[u_c],
            &trees[u_t],
            &cmds[o_c],
            &trees[o_t],
            tr.style,
            tr.progress_permille,
        ));
    }
    liuli_render::RenderFrame::single(
        &cmds[active_cmd_idx as usize],
        &trees[active_tree_idx as usize],
    )
}

pub struct Engine<'s, 'f, A: App, F: FontProvider + TextMeasurer = FontSet<'f>> {
    storage: &'s mut Storage,
    model: A::Model,
    fonts: F,
    screen: Rect,
    band_height: u32,
    #[cfg(feature = "platform-blend")]
    blend: fn(&mut [u16], Rgb565, u8),
    view_pending: bool,
    #[cfg(feature = "replay-reference")]
    full_rebuilds: bool,
    text_focus: TextFocus,
    timer_pending_after_dma: bool,
    animation_wake: [NextWakeup;
        (liuli_core::capacity::SCROLL || liuli_core::capacity::MAX_ANIMATIONS > 0) as usize],
    scroll: crate::scroll::TouchScroll,
    pending_unbound_scroll: ScrollDeltaLog,
    #[cfg(feature = "input-trace")]
    input_receipt: InputReceipt,
    last_build_error: Option<BuildError>,
    build_key: Option<Key>,
    #[cfg(liuli_metrics)]
    last_metrics: FrameMetrics,
    #[cfg(liuli_metrics)]
    pending_measured_nodes: u32,
    scene_version: u32,
    #[cfg(liuli_dma)]
    next_dma_session: u32,
    #[cfg(liuli_dma)]
    active_dma: Option<ActiveDma>,
    #[cfg(all(feature = "multitouch", liuli_pointer))]
    pair: liuli_core::gestures::TouchPair,
    #[cfg(all(feature = "output-routing", liuli_output_routes))]
    routes: crate::properties::routed::Routes,
    #[cfg(all(feature = "output-routing", liuli_output_routes))]
    model_borrowed: bool,
    property_layout: Option<(usize, A::ViewState)>,
    has_committed_once: bool,
    invalidate_fonts_pending: bool,
    used_external_font: bool,
    input_profile: InputProfile,
    active_page: u8,
    #[cfg(feature = "page-transitions")]
    active_page_token: liuli_core::view::PageToken,
    #[cfg(feature = "page-transitions")]
    transition: Option<TransitionSession>,
    last_content_focus: Option<Key>,
    _font_lt: core::marker::PhantomData<&'f ()>,
}

impl<'s, 'f, A: App> Engine<'s, 'f, A, FontSet<'f>> {
    pub fn new_in_place(
        storage: &'s mut Storage,
        model: A::Model,
        font: Lf4Font<'f>,
        screen: Rect,
        now: InstantMs,
    ) -> Result<Self, BuildError> {
        Self::new_in_place_with_fonts(storage, model, FontSet::single(font), screen, now)
    }

    pub fn new_in_place_with_fonts(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: FontSet<'f>,
        screen: Rect,
        now: InstantMs,
    ) -> Result<Self, BuildError> {
        Self::new_in_place_with_provider(storage, model, fonts, screen, now)
    }

    #[inline]
    pub fn font(&self) -> &Lf4Font<'f> {
        self.fonts.body16()
    }

    pub fn present_sync<T: DrawTarget<Color = Rgb565>>(
        &mut self,
        target: &mut T,
        scratch: &mut [u16],
    ) -> Result<PresentStatus, PresentError<T::Error>> {
        self.present_sync_with(target, scratch, |_| Ok(()))
    }

    pub fn present_sync_with<T, Fin>(
        &mut self,
        target: &mut T,
        scratch: &mut [u16],
        finish: Fin,
    ) -> Result<PresentStatus, PresentError<T::Error>>
    where
        T: DrawTarget<Color = Rgb565>,
        Fin: FnMut(&mut T) -> Result<(), T::Error>,
    {
        self.present_sync_with_provider(target, scratch, finish)
            .map_err(liuli_render::sync::FrameError::into_display)
    }

    #[cfg(liuli_dma)]
    pub fn poll_dma<'a, S>(
        &mut self,
        dma: &mut DmaCoordinator<'a>,
        sink: &mut S,
    ) -> Result<PresentStatus, PresentError<S::Error>>
    where
        S: DmaSink<'a>,
    {
        self.poll_dma_with_provider(dma, sink)
            .map_err(|err| match err {
                liuli_render::sync::FrameError::Display(e) => e,
                liuli_render::sync::FrameError::ShortGlyph { needed, actual } => {
                    PresentError::ShortGlyph { needed, actual }
                }
                liuli_render::sync::FrameError::Font(never) => match never {},
            })
    }
}

impl<'s, 'f, A: App, F: FontProvider + TextMeasurer> Engine<'s, 'f, A, F> {
    #[inline]
    pub fn fonts(&self) -> &F {
        &self.fonts
    }

    pub fn new_in_place_with_provider(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        screen: Rect,
        now: InstantMs,
    ) -> Result<Self, BuildError> {
        Self::new_in_place_with_focus(
            storage,
            model,
            fonts,
            screen,
            now,
            InitialFocusRing::default(),
        )
    }

    /// Set the startup indication before building the initial view, for any font provider.
    pub fn new_in_place_with_focus(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        screen: Rect,
        now: InstantMs,
        initial_focus: InitialFocusRing,
    ) -> Result<Self, BuildError> {
        Self::new_in_place_with_profile(
            storage,
            model,
            fonts,
            screen,
            now,
            InputProfile::HYBRID
                .with_initial_focus_ring(initial_focus == InitialFocusRing::Visible),
        )
    }

    /// Initialize `Engine` with an explicit board/host [`InputProfile`], for any font provider.
    pub fn new_in_place_with_profile(
        storage: &'s mut Storage,
        model: A::Model,
        fonts: F,
        screen: Rect,
        now: InstantMs,
        profile: InputProfile,
    ) -> Result<Self, BuildError> {
        const {
            assert!(
                liuli_core::capacity::PLANNED || liuli_core::capacity::HOST_TESTING,
                "applications must be built with their scene plan (tools/build-ui.py or the BSP build tool)"
            );
        }
        storage.init_in_place();
        storage.focus.ring_visible = profile.focus_nav && profile.initial_focus_ring;
        let _ = storage.clock.advance_to(now);
        let active_page = A::page_id(&model);
        #[cfg(feature = "page-transitions")]
        let active_page_token = A::current_page(&model);

        let mut engine = Self {
            storage,
            model,
            fonts,
            screen,
            #[cfg(feature = "platform-blend")]
            blend: liuli_render::raster::blend_solid,
            band_height: DEFAULT_BAND_HEIGHT as u32,
            view_pending: false,
            #[cfg(feature = "replay-reference")]
            full_rebuilds: false,
            text_focus: TextFocus::Committed,
            pending_unbound_scroll: ScrollDeltaLog::new(),
            #[cfg(feature = "input-trace")]
            input_receipt: InputReceipt::default(),
            timer_pending_after_dma: false,
            last_build_error: None,
            build_key: None,
            #[cfg(liuli_metrics)]
            last_metrics: FrameMetrics::default(),
            #[cfg(liuli_metrics)]
            pending_measured_nodes: 0,
            scene_version: 0,
            #[cfg(liuli_dma)]
            next_dma_session: 1,
            #[cfg(liuli_dma)]
            active_dma: None,
            #[cfg(all(feature = "multitouch", liuli_pointer))]
            pair: liuli_core::gestures::TouchPair::default().with_slop(profile.pinch_slop_px),
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            routes: crate::properties::routed::Routes::EMPTY,
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            model_borrowed: false,
            property_layout: None,
            has_committed_once: false,
            invalidate_fonts_pending: false,
            used_external_font: false,
            animation_wake: [NextWakeup::OnEvent;
                (liuli_core::capacity::SCROLL || liuli_core::capacity::MAX_ANIMATIONS > 0) as usize],
            scroll: crate::scroll::TouchScroll::default(),
            input_profile: profile,
            active_page,
            #[cfg(feature = "page-transitions")]
            active_page_token,
            #[cfg(feature = "page-transitions")]
            transition: None,
            last_content_focus: None,
            _font_lt: core::marker::PhantomData,
        };
        engine.commit_view_inner(now)?;
        #[cfg(feature = "page-transitions")]
        if A::transition(&engine.model).is_some() {
            let _ = engine.sync_transition(now, Change::View)?;
        }
        engine.storage.damage.mark_full_screen(screen);
        Ok(engine)
    }

    /// Returns whether a dual-page transition is currently active.
    #[cfg(feature = "page-transitions")]
    #[inline]
    pub const fn is_transitioning(&self) -> bool {
        self.transition.is_some()
    }

    #[inline]
    pub const fn input_profile(&self) -> InputProfile {
        self.input_profile
    }

    /// Best-effort profile change at the current engine time.
    pub fn set_input_profile(&mut self, profile: InputProfile) {
        let _ = self.try_set_input_profile(profile, self.storage.clock.last().unwrap_or_default());
    }

    /// Update the board/host input profile, cancelling interactions from detached devices.
    pub fn try_set_input_profile(
        &mut self,
        profile: InputProfile,
        now: InstantMs,
    ) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.clock.advance_to(now)?;
        if self.view_pending {
            self.commit_view_inner(now)?;
        }
        let detach_pointer = self.input_profile.pointer && !profile.pointer;
        let detach_keys = self.input_profile.focus_nav && !profile.focus_nav;
        let cancel = |this: &mut Self, input| {
            this.try_dispatch(input, now, false)
                .map_err(|err| match err {
                    TransactionError::Build(err) => TransactionError::Build(err),
                    TransactionError::Busy(_) => TransactionError::Busy(()),
                    TransactionError::WentBackwards => TransactionError::WentBackwards,
                })
        };
        if detach_pointer {
            if let Some(id) = self.storage.pointer_state().active_id() {
                cancel(self, RawInput::PointerCancel { id })?;
            }
            #[cfg(all(feature = "multitouch", liuli_pointer))]
            {
                let gesture = self.pair.cancel();
                // After detach neither the remaining releases nor their contact IDs are guaranteed.
                self.pair.reset();
                if let liuli_core::gestures::Delivery::Gesture(id, event) = gesture
                    && let Some(node) = self.active_tree().node_by_id(id)
                    && let Some(msg) = A::on_transform(&self.model, node.key, event)
                    && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
                {
                    self.commit_view_inner(now)?;
                }
            }
        }
        if detach_keys {
            cancel(
                self,
                RawInput::KeyCancel(liuli_core::input::HoldKey::Activate),
            )?;
        }
        let active_t_idx = self.storage.active_tree_idx as usize;
        let tree = &mut self.storage.trees[active_t_idx];
        let previous_focus = self.storage.focus;
        #[cfg(liuli_pointer)]
        let previous_pointer = self.storage.pointer;
        self.storage.cand_damage.clear();
        #[cfg(liuli_pointer)]
        if detach_pointer {
            self.storage
                .pointer
                .clear(tree, &mut self.storage.cand_damage, self.screen);
        }
        if !profile.focus_nav {
            self.storage.focus.ring_visible = false;
            self.storage.focus.editing = false;
            self.storage.focus.edit_segment = 0;
            self.storage.focus.prune_invalid_without_alloc(tree);
        } else {
            self.storage.focus.ensure_valid(tree);
            if profile.initial_focus_ring {
                self.storage.focus.ring_visible = true;
            }
        }
        if previous_focus != self.storage.focus {
            for slot in [
                previous_focus.focused_slot(tree),
                self.storage.focus.focused_slot(tree),
            ]
            .into_iter()
            .flatten()
            {
                self.storage
                    .cand_damage
                    .add(tree.screen_visible_rect(slot), self.screen);
            }
        }
        if !self.storage.cand_damage.is_empty()
            && let Err(err) = self.commit_commands(true, Some(now))
        {
            self.storage.focus = previous_focus;
            #[cfg(liuli_pointer)]
            {
                self.storage.pointer = previous_pointer;
            }
            return Err(TransactionError::Build(err));
        }
        self.input_profile = profile;
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        self.pair.set_slop(profile.pinch_slop_px);
        if self
            .notify_focus_loss(self.active_page, previous_focus.focused_key(), now)
            .is_some_and(|change| change != Change::Unchanged)
        {
            self.commit_view_inner(now)?;
        }
        #[cfg(liuli_repeat)]
        if self.storage.repeat.source == RepeatSource::Key
            && self.storage.repeat.hold_key != HoldKey::Activate
            && (detach_keys || !profile.auto_repeat_editable)
        {
            self.storage.repeat.clear();
        }
        Ok(())
    }

    #[inline]
    pub fn font_provider(&self) -> &F {
        &self.fonts
    }

    #[inline]
    pub fn font_cache_stats(&self) -> FontCacheStats {
        self.fonts.cache_stats()
    }

    /// Trigger a built-in `AnimPool` interpolation for a custom/overridden control.
    #[allow(clippy::too_many_arguments)]
    pub fn start_custom_anim(
        &mut self,
        key: Key,
        channel: u8,
        from: i32,
        to: i32,
        duration_ms: u32,
        easing: Easing,
        now: InstantMs,
    ) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.clock.advance_to(now)?;
        let tree = self.storage.active_tree();
        let rect = tree
            .find_slot_by_key(key)
            .map(|s| tree.screen_visible_rect(s))
            .unwrap_or(self.screen);
        self.storage.cand_anims.copy_from(&self.storage.anims);
        self.storage.cand_anims.start_with_easing(
            key,
            AnimProp::custom(channel),
            from,
            to,
            now,
            duration_ms,
            rect,
            easing,
        );
        self.storage.cand_damage.clear();
        self.storage.cand_damage.add(rect, self.screen);
        self.commit_commands(false, Some(now))
            .map_err(TransactionError::Build)?;
        Ok(())
    }

    #[inline]
    pub fn custom_anim_value(&self, key: Key, channel: u8) -> Option<i32> {
        let prop = AnimProp::custom(channel);
        if let Some(v) = self.storage.anims.active_cached_value(key, prop) {
            return Some(v);
        }
        #[cfg(feature = "widget-behaviors")]
        {
            let tree = self.storage.active_tree();
            if let Some(slot) = tree.find_slot_by_key(key)
                && let Some(target) = tree.layout_extras.custom_target(usize::from(slot), channel)
            {
                return Some(target);
            }
        }
        self.storage.anims.cached_value(key, prop)
    }

    /// Hot-swaps the active font provider, marks all text nodes for re-measurement, and redraws.
    pub fn reload_fonts(&mut self, fonts: F, now: InstantMs) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.clock.advance_to(now)?;
        let prev_pending = self.invalidate_fonts_pending;
        let prev_fonts = core::mem::replace(&mut self.fonts, fonts);
        self.invalidate_fonts_pending = true;
        if let Err(err) = self.commit_resource_change(now) {
            self.fonts = prev_fonts;
            self.invalidate_fonts_pending = prev_pending;
            return Err(TransactionError::Build(err));
        }
        Ok(())
    }

    /// Marks all text nodes for re-measurement against the current font provider and redraws.
    pub fn invalidate_fonts(&mut self, now: InstantMs) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.clock.advance_to(now)?;
        self.invalidate_fonts_pending = true;
        self.commit_view_inner(now).map_err(TransactionError::Build)
    }

    /// Updates the focused segmented control's active segment cursor (e.g. on touch tap).
    pub fn set_edit_segment(&mut self, seg: u8) {
        self.storage.focus.set_edit_segment(seg);
    }

    /// Resizes the logical viewport, invalidating layout/layers and marking the screen dirty.
    pub fn resize(&mut self, size: Size, now: InstantMs) -> Result<bool, TransactionError<()>> {
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        let next = Rect::new(0, 0, size.width, size.height);
        if self.screen == next {
            return Ok(false);
        }
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.clock.advance_to(now)?;
        let prev_screen = self.screen;
        self.screen = next;
        if let Err(err) = self.commit_resource_change(now) {
            self.screen = prev_screen;
            return Err(TransactionError::Build(err));
        }
        #[cfg(feature = "layers")]
        if let Some(layers) = self.storage.cmds[self.storage.active_cmd_idx as usize]
            .layers
            .as_mut()
        {
            for layer in layers {
                layer.group.get_mut().ready = false;
                layer.retained = Rect::ZERO;
                layer.backdrop.get_mut().clear = None;
            }
        }
        self.storage.damage.mark_full_screen(self.screen);
        Ok(true)
    }

    #[inline]
    fn record_present_metrics(&mut self, status: PresentStatus, m: &mut FrameMetrics) {
        #[cfg(not(liuli_metrics))]
        let _ = (status, m);
        #[cfg(liuli_metrics)]
        match status {
            PresentStatus::Presented => {
                m.measured_nodes = self.pending_measured_nodes;
                self.pending_measured_nodes = 0;
                self.last_metrics = *m;
            }
            PresentStatus::Idle => {
                m.measured_nodes = 0;
                self.last_metrics = *m;
            }
            PresentStatus::Pending => {
                m.measured_nodes = self.pending_measured_nodes;
                self.last_metrics = *m;
            }
        }
    }

    #[inline]
    #[cfg(feature = "inspector")]
    pub fn style_source(&self, key: Key) -> Option<&liuli_core::style_source::StyleSource> {
        self.storage.draft.inspection.as_ref()?.source(key)
    }
    pub fn model(&self) -> &A::Model {
        &self.model
    }

    #[inline]
    pub const fn is_dma_busy(&self) -> bool {
        #[cfg(liuli_dma)]
        {
            self.active_dma.is_some()
        }
        #[cfg(not(liuli_dma))]
        {
            false
        }
    }

    #[inline]
    pub const fn scene_version(&self) -> u32 {
        self.scene_version
    }

    #[inline]
    pub fn try_model_mut(&mut self) -> Result<&mut A::Model, TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        #[cfg(all(feature = "output-routing", liuli_output_routes))]
        {
            self.model_borrowed = true;
        }
        Ok(&mut self.model)
    }

    #[inline]
    pub fn try_with_model<R, Cb>(&mut self, f: Cb) -> Result<R, TransactionError<()>>
    where
        Cb: FnOnce(&mut A::Model) -> R,
    {
        Ok(f(self.try_model_mut()?))
    }

    #[inline]
    pub const fn screen(&self) -> Rect {
        self.screen
    }

    #[inline]
    pub fn active_tree(&self) -> &RetainedTree {
        self.storage.active_tree()
    }

    #[inline]
    pub fn active_commands(&self) -> &CommandList {
        self.storage.active_cmds()
    }

    /// Returns the current frame descriptor (single command list, or active dual-page transition frame).
    #[inline]
    pub fn render_frame(&self) -> liuli_render::RenderFrame<'_, RetainedTree> {
        build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        )
    }

    #[inline]
    pub fn damage(&self) -> &DamageSet {
        &self.storage.damage
    }

    #[inline]
    pub const fn focus(&self) -> &FocusState {
        &self.storage.focus
    }

    #[inline]
    pub const fn pointer(&self) -> &PointerState {
        self.storage.pointer_state()
    }

    #[inline]
    pub const fn repeat(&self) -> &RepeatState {
        self.storage.repeat_state()
    }

    #[inline]
    pub const fn last_metrics(&self) -> FrameMetrics {
        #[cfg(liuli_metrics)]
        {
            self.last_metrics
        }
        #[cfg(not(liuli_metrics))]
        {
            FrameMetrics::ZERO
        }
    }

    #[inline]
    pub const fn view_pending(&self) -> bool {
        self.view_pending
    }

    #[inline]
    pub const fn last_build_error(&self) -> Option<BuildError> {
        self.last_build_error
    }

    #[inline]
    pub const fn band_height(&self) -> u32 {
        self.band_height
    }

    /// Select a bit-exact solid overlay kernel for synchronous presentation.
    #[cfg(feature = "platform-blend")]
    pub fn set_sync_blend(&mut self, blend: fn(&mut [u16], Rgb565, u8)) {
        self.blend = blend;
    }

    /// Repaint the committed scene after the display loses its contents.
    pub fn invalidate_screen(&mut self) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.damage.mark_full_screen(self.screen);
        Ok(())
    }

    /// Apply a panel address-window constraint before starting a transfer.
    pub fn align_damage(
        &mut self,
        x: core::num::NonZeroU16,
        y: core::num::NonZeroU16,
    ) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.storage.damage.align_windows(self.screen, x, y);
        Ok(())
    }

    /// Pixel-buffer budget for each of the two transactional command lists.
    #[cfg(feature = "layers")]
    pub fn set_layer_budget(&mut self, bytes: usize) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        for list in &mut self.storage.cmds {
            list.layer_budget = Some(bytes);
        }
        Ok(())
    }

    pub fn set_band_height(&mut self, height: u32) {
        self.band_height = height.max(1);
    }

    pub fn try_set_focus_ring_visible(
        &mut self,
        visible: bool,
    ) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        let prev = self.storage.focus.ring_visible;
        if prev != visible {
            self.storage.focus.ring_visible = visible;
            self.storage.cand_damage.clear();
            if let Some(slot) = self.storage.focus.focused_slot(self.storage.active_tree()) {
                let r = self.storage.active_tree().screen_visible_rect(slot);
                self.storage.cand_damage.add(r, self.screen);
            }
            if let Err(err) =
                self.commit_commands(true, Some(self.storage.clock.last().unwrap_or_default()))
            {
                self.storage.focus.ring_visible = prev;
                return Err(TransactionError::Build(err));
            }
        }
        Ok(())
    }

    pub fn set_focus_ring_visible(&mut self, visible: bool) {
        let _ = self.try_set_focus_ring_visible(visible);
    }

    /// Update pressed state on the active keyboard-focused node without pointer capture.
    ///
    /// Useful for hardware buttons that commit actions on release (such as click/back hold timers)
    /// so monochrome and stateful widgets display live press squeeze while held.
    pub fn try_set_focused_pressed(
        &mut self,
        pressed: bool,
        now: InstantMs,
    ) -> Result<bool, TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        if self.storage.clock.advance_to(now).is_err() {
            return Err(TransactionError::WentBackwards);
        }
        if self.storage.pointer_state().active_id().is_some() {
            return Ok(false);
        }
        let active_t_idx = self.storage.active_tree_idx as usize;
        let focused_slot = self
            .storage
            .focus
            .focused_slot(&self.storage.trees[active_t_idx]);
        let mut changed_mask = NodeMask::ZERO;
        let mut dirty: Option<Rect> = None;
        {
            let tree = &mut self.storage.trees[active_t_idx];
            if pressed {
                if let Some(slot) = focused_slot
                    && liuli_core::focus::is_interactive_leaf_or_row(&tree.nodes[usize::from(slot)])
                    && tree.is_effectively_enabled_and_visible(slot)
                    && !tree.nodes[usize::from(slot)].pressed
                {
                    tree.nodes[usize::from(slot)].pressed = true;
                    changed_mask.set(usize::from(slot));
                    dirty = Some(tree.screen_visible_rect(slot));
                }
            } else {
                for idx in 0..MAX_NODES {
                    let n = &tree.nodes[idx];
                    if n.occupied && n.pressed {
                        let r = tree.screen_visible_rect(idx as u16);
                        dirty = Some(dirty.map_or(r, |acc| acc.union(r)));
                        changed_mask.set(idx);
                    }
                }
                for idx in 0..MAX_NODES {
                    if changed_mask.get(idx) {
                        tree.nodes[idx].pressed = false;
                    }
                }
            }
        }
        let Some(dirty_rect) = dirty else {
            return Ok(false);
        };
        self.storage.cand_damage.clear();
        self.storage.cand_damage.add(dirty_rect, self.screen);
        if let Err(err) = self.commit_commands(true, Some(now)) {
            let tree = &mut self.storage.trees[active_t_idx];
            for idx in 0..MAX_NODES {
                if changed_mask.get(idx) {
                    tree.nodes[idx].pressed = !pressed;
                }
            }
            return Err(TransactionError::Build(err));
        }
        Ok(true)
    }

    /// Best-effort wrapper around [`Engine::try_set_focused_pressed`].
    pub fn set_focused_pressed(&mut self, pressed: bool, now: InstantMs) -> bool {
        self.try_set_focused_pressed(pressed, now).unwrap_or(false)
    }

    /// Require full scene reconciliation for model commits made by a replay reference.
    /// Returns the previous setting so a replay can restore it even after a mismatch.
    #[cfg(feature = "replay-reference")]
    pub fn set_full_rebuilds(&mut self, enabled: bool) -> bool {
        core::mem::replace(&mut self.full_rebuilds, enabled)
    }

    pub fn commit_view(&mut self, now: InstantMs) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.commit_model_view(now, Change::View)
            .map_err(TransactionError::Build)
    }

    /// Page, attempted widget (or text container), and exhausted resource from the last transaction.
    pub fn build_failure(&self) -> Option<(u8, Option<Key>, BuildError)> {
        self.last_build_error
            .map(|error| (A::page_id(&self.model), self.build_key, error))
    }

    // Once the primary view commits, its viewport and fonts belong to that view.
    // A failed follow-up from gesture cancellation is recorded in build_failure()
    // and retried via view_pending. Callers can already present the committed view.
    fn commit_resource_change(&mut self, now: InstantMs) -> Result<(), BuildError> {
        let previous_version = self.scene_version;
        let result = self.commit_view_inner(now);
        if self.scene_version == previous_version {
            result
        } else {
            Ok(())
        }
    }

    #[inline]
    fn notify_focus_loss(
        &mut self,
        old_page: u8,
        old: Option<Key>,
        now: InstantMs,
    ) -> Option<Change> {
        let previous = old?;
        let next = self.storage.focus.focused_key();
        if old_page == self.active_page && next == Some(previous) {
            return None;
        }
        observe_app_change::<A, _>(&mut self.model, |model| {
            A::on_focus_lost(model, old_page, previous, next, now)
        })
    }

    fn commit_view_inner(&mut self, now: InstantMs) -> Result<(), BuildError> {
        self.commit_full_change(now, Change::View)
    }

    fn commit_full_change(&mut self, now: InstantMs, change: Change) -> Result<(), BuildError> {
        #[cfg(feature = "page-transitions")]
        if self.has_committed_once
            && (self.transition.is_some() || A::transition(&self.model).is_some())
        {
            self.sync_transition(now, change)?;
            self.sync_animations(now, false);
            return Ok(());
        }
        // A jump or a kinetic step may change the materialized rows. Build the
        // candidate with the new window, just as for a direct drag.
        if self.has_committed_once && A::page_id(&self.model) == self.active_page {
            self.scroll.notify_offsets::<A>(
                &self.storage.trees[self.storage.active_tree_idx as usize],
                &mut self.model,
                now,
            );
        }
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        let previous = self.pair.owner().and_then(|id| {
            let tree = self.storage.active_tree();
            tree.is_id_valid(id)
                .then(|| (id, tree.nodes[id.slot() as usize].key, self.active_page))
        });
        let old_focus = self.storage.focus.focused_key();
        let old_focus_page = self.active_page;
        let recovering = self.view_pending;
        let font_invalidated = self.invalidate_fonts_pending;
        self.commit_view_once(now, if recovering { Change::View } else { change })?;
        if self
            .notify_focus_loss(old_focus_page, old_focus, now)
            .is_some_and(|change| change != Change::Unchanged)
        {
            self.commit_view_once(now, Change::View)?;
        }
        if recovering {
            // A failed model-driven paint may have left unchanged retained props.
            self.storage.damage.add(self.screen, self.screen);
        }
        if font_invalidated {
            self.invalidate_fonts_pending = false;
            #[cfg(feature = "layers")]
            if let Some(layers) = self.storage.cmds[self.storage.active_cmd_idx as usize]
                .layers
                .as_mut()
            {
                for layer in layers {
                    layer.group.get_mut().ready = false;
                    layer.retained = Rect::ZERO;
                    layer.backdrop.get_mut().clear = None;
                }
            }
            self.storage.damage.mark_full_screen(self.screen);
        }
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        if let Some((id, key, page)) = previous {
            let tree = self.storage.active_tree();
            let still_eligible = self.active_page == page
                && tree.is_id_valid(id)
                && tree.is_effectively_enabled_and_visible(id.slot())
                && A::accepts_transform(&self.model, key)
                && liuli_core::focus::active_scope_root(tree)
                    .is_some_and(|root| tree.is_descendant_of(id.slot(), root));
            if !still_eligible
                && let liuli_core::gestures::Delivery::Gesture(_, cancel) = self.pair.cancel()
                && let Some(msg) = A::on_transform(&self.model, key, cancel)
                && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
            {
                // Cancellation already released the pair. A corrective view cannot cancel it twice.
                self.commit_view_once(now, Change::View)?;
            }
        }
        self.sync_animations(now, false);
        Ok(())
    }

    fn sync_animations(&mut self, now: InstantMs, advance: bool) -> (Change, Option<Rect>) {
        let tree = &self.storage.trees[self.storage.active_tree_idx as usize];
        let focused_slot = self.storage.focus.focused_slot(tree);
        #[cfg(feature = "interactions")]
        let hovered_slot = self.storage.pointer_state().hovered_slot(tree);
        #[cfg(not(feature = "interactions"))]
        let hovered_slot: Option<u16> = None;
        let (scroll_changed, mut wake) =
            self.scroll.sample::<A>(tree, &mut self.model, now, advance);
        let mut changed = if scroll_changed {
            Change::View
        } else {
            Change::Unchanged
        };
        let mut repaint: Option<Rect> = None;
        if liuli_core::capacity::MAX_ANIMATIONS != 0 {
            A::animations(&mut self.model, &mut |key, animation| {
                let slot = tree.find_slot_by_key(key);
                if let Some(s) = slot {
                    let is_focused = focused_slot == Some(s);
                    let is_hovered = hovered_slot == Some(s);
                    if animation.sync_state(is_focused, is_hovered, now) {
                        if A::animation_paints_only(key) {
                            let vr = tree.screen_visible_rect(s as u16);
                            repaint = Some(repaint.map_or(vr, |old| old.union(vr)));
                        } else {
                            changed = changed.merge(A::animation_change(key));
                        }
                    }
                }
                let due = animation.next_wakeup(now);
                if due == NextWakeup::OnEvent {
                    return;
                }
                if let Some(s) = slot {
                    let ready =
                        due == NextWakeup::Now || matches!(due, NextWakeup::At(t) if t <= now);
                    let next = if advance && ready {
                        if animation.advance(now) {
                            if A::animation_paints_only(key) {
                                let vr = tree.screen_visible_rect(s as u16);
                                repaint = Some(repaint.map_or(vr, |old| old.union(vr)));
                            } else {
                                changed = changed.merge(A::animation_change(key));
                            }
                        }
                        animation.next_wakeup(now)
                    } else {
                        due
                    };
                    wake = wake.earlier(next);
                } else if !advance {
                    animation.cancel(now);
                }
            });
        }
        self.animation_wake.fill(wake);
        (changed, repaint)
    }

    // Keep the application's view-builder temporaries off the reconciliation stack.
    #[inline(never)]
    fn build_draft(&mut self) -> Result<Option<(usize, A::ViewState)>, BuildError> {
        self.property_layout = None;
        self.text_focus = TextFocus::Unresolved;
        let cand_t_idx = 1 - usize::from(self.storage.active_tree_idx);
        let line_height = |font| TextMeasurer::line_height(&self.fonts, font);
        let mut vb = ViewBuilder::new(
            &mut self.storage.draft,
            &mut self.storage.trees[cand_t_idx].pools,
        )
        .with_viewport(self.screen.size())
        .with_font_line_height(&line_height);
        use liuli_core::scene::Scene;
        let scene = A::view(&self.model);
        let state = scene.layout_state().map(|s| (scene.template(), s.clone()));
        #[cfg(feature = "output-routing")]
        let state = state.filter(|_| match A::OUTPUT_VIEW {
            Some(_) => liuli_core::scene::owns_output::<A>(&scene),
            None => scene.output_owner().is_none(),
        });
        if let Err(err) = scene.build(&mut vb) {
            self.build_key = vb.operation_key();
            self.view_pending = true;
            self.last_build_error = Some(err);
            return Err(err);
        }
        #[cfg(all(feature = "output-routing", liuli_output_routes))]
        let state = state.map(|(template, state)| {
            let mounted = if A::OUTPUT_VIEW.is_some() {
                vb.mounted_structure_sources() as usize
            } else {
                template
            };
            (mounted, state)
        });
        let operation_key = vb.operation_key();
        if let Err(err) = vb.finish() {
            self.build_key = operation_key;
            self.view_pending = true;
            self.last_build_error = Some(err);
            return Err(err);
        }
        self.storage.draft.invalidate_text_measure = self.invalidate_fonts_pending;
        Ok(state)
    }

    fn prepare_properties(&mut self, template: &mut usize) -> bool {
        let tree = &self.storage.trees[self.storage.active_tree_idx as usize];
        let draft = &mut self.storage.draft;
        #[cfg(all(feature = "output-routing", liuli_output_routes))]
        let routed = A::OUTPUT_VIEW.is_some();
        #[cfg(not(all(feature = "output-routing", liuli_output_routes)))]
        let routed = false;
        if draft.property_count > draft.property_slots.len()
            || (!routed && draft.property_count == 0)
        {
            return false;
        }
        let custom = |slot: usize, n: &liuli_core::node::RetainedNode| {
            n.uses_model_callbacks() || tree.part_styles.get(slot).has_painter()
        };
        if !routed && (A::ADAPTIVE_LAYOUT || !tree.effects.is_empty() || tree.motion_nodes.any()) {
            return false;
        }
        #[allow(unused_mut)]
        let mut dependencies = if routed { *template as u32 } else { 0 };
        for (slot, n) in tree.nodes.iter().enumerate() {
            if n.occupied && custom(slot, n) {
                if !routed {
                    return false;
                }
                if !n.uses_model_callbacks() {
                    continue;
                }
                #[cfg(all(feature = "output-routing", liuli_output_routes))]
                {
                    #[allow(unused_mut)]
                    let mut mask = A::custom_view_sources(&self.model, n.key);
                    #[cfg(liuli_output_widget)]
                    if !n.first_child.is_some()
                        && (n.kind != NodeKind::Custom
                            || (n.props.width_len() != liuli_core::view::Length::Content
                                && n.props.height_len() != liuli_core::view::Length::Content))
                    {
                        for index in 0..draft.property_count {
                            if let Some(decl) = draft.output_program(index)
                                && decl.uses_widget()
                                && draft.property_slots[index]
                                    .get()
                                    .is_some_and(|s| draft.nodes[s].key == n.key)
                            {
                                mask &= !decl.sources();
                            }
                        }
                    }
                    dependencies |= mask;
                }
            }
        }
        // Cold path: turn draft locations into retained slots and collect all reasons
        // a field must go through full reconciliation. Steady frames test one mask.
        for index in 0..draft.property_count {
            let Some(slot) = draft.property_slots[index].get() else {
                return false;
            };
            let Some(active) = tree.find_slot_with_hint(draft.nodes[slot].key, slot) else {
                return false;
            };
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            let slot = usize::from(active);
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            if routed {
                let Some(program) = draft.output_program(index) else {
                    return false;
                };
                let n = &tree.nodes[slot];
                let visible = tree.screen_visible_rect(active);
                let (effect_slots, styles) = tree.effects.slots_and_styles();
                let composited = effect_slots.iter().zip(styles).any(|(&owner, style)| {
                    let owner = u16::from(owner);
                    tree.is_visual_descendant_of(active, owner)
                        || style.layer().is_some_and(|layer| {
                            layer.has_backdrop_filter()
                                && !tree
                                    .screen_visible_rect(owner)
                                    .expand(u32::from(layer.backdrop_radius))
                                    .intersect(visible)
                                    .is_empty()
                        })
                });
                if (custom(slot, n)
                    && !program.uses_behavior()
                    && !(program.repaint_uses_no_span()
                        && matches!(n.kind, NodeKind::Sparkline | NodeKind::Custom)))
                    || (liuli_core::capacity::MAX_ANIMATIONS != 0
                        && tree.motion_nodes.get(slot)
                        && !n.has_value_motion())
                    || composited
                {
                    dependencies |= program.sources();
                }
            }
            let link = liuli_core::view::SlotLink::from_slot_u16(active).unwrap();
            if !routed && draft.property_slots[..index].contains(&link) {
                return false;
            }
            draft.property_slots[index] = link;
        }
        if routed {
            // Routed and legacy declarations are mutually exclusive. Reuse the
            // legacy template identity word for the mounted model dependencies.
            *template = dependencies as usize;
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            {
                self.model_borrowed = false;
            }
        }
        true
    }

    fn try_property_view(
        &mut self,
        now: InstantMs,
        _change: Change,
        #[cfg(all(feature = "output-routing", liuli_output_widget))] pressed: NodeMask,
    ) -> bool {
        use liuli_core::scene::Scene;
        #[cfg(feature = "replay-reference")]
        if self.full_rebuilds {
            return false;
        }
        if let Some((template, state)) = self.property_layout.as_ref()
            && !self.view_pending
            && !self.invalidate_fonts_pending
            && (!self.storage.anims.has_active() || {
                #[cfg(all(
                    feature = "output-routing",
                    any(liuli_output_widget, liuli_output_toggle_motion)
                ))]
                {
                    matches!(_change, Change::Sources(_)) && A::OUTPUT_VIEW.is_some()
                }
                #[cfg(not(all(
                    feature = "output-routing",
                    any(liuli_output_widget, liuli_output_toggle_motion)
                )))]
                {
                    false
                }
            })
            && self.active_page == A::page_id(&self.model)
            && self.scroll.active_key().is_none()
            && !(cfg!(liuli_scroll)
                && self.storage.active_tree().scroll_slots().any(|(_, n)| {
                    A::scroll_controller(&mut self.model, n.key)
                        .is_some_and(|s| s.is_active() || s.offset() != n.scroll_y)
                }))
        {
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            if let Some(plan) = A::OUTPUT_VIEW {
                let change = if self.model_borrowed {
                    Change::View
                } else {
                    _change
                };
                let Change::Sources(sources) = change else {
                    return false;
                };
                if sources & (*template as u32) != 0 {
                    return false;
                }
                if !plan.preserves_layout(state, &self.model, change) {
                    return false;
                }
                #[cfg(all(
                    feature = "output-routing",
                    any(
                        liuli_output_behavior,
                        liuli_output_palette,
                        liuli_output_toggle_motion
                    )
                ))]
                let focus = Self::paint_focus_info_for(
                    self.storage.active_tree(),
                    &self.storage.focus,
                    self.storage.pointer_state(),
                );
                let direct_value = self
                    .storage
                    .pointer_state()
                    .capture
                    .direct_value_owner()
                    .filter(|id| {
                        let tree = self.storage.active_tree();
                        tree.is_id_valid(*id)
                            && self
                                .storage
                                .anims
                                .cached_value(
                                    tree.nodes[usize::from(id.slot())].key,
                                    liuli_core::time::AnimProp::Style,
                                )
                                .is_none()
                    });
                #[cfg(any(liuli_output_widget, liuli_output_toggle_motion))]
                let mut motion_changed = false;
                #[cfg(liuli_output_widget)]
                let direct_owner = self.storage.pointer_state().capture.direct_value_owner();
                let (left, right) = self.storage.trees.split_at_mut(1);
                let (tree, scratch) = if self.storage.active_tree_idx == 0 {
                    (&mut left[0], &mut right[0])
                } else {
                    (&mut right[0], &mut left[0])
                };
                if !self.routes.apply(
                    plan.active_scope(&self.model),
                    change,
                    direct_value,
                    #[cfg(liuli_output_widget)]
                    (pressed, *template as u32),
                    #[cfg(any(liuli_output_widget, liuli_output_toggle_motion))]
                    crate::properties::MotionStage {
                        candidate: &mut self.storage.cand_anims,
                        changed: &mut motion_changed,
                        now,
                        #[cfg(liuli_output_widget)]
                        direct: direct_owner,
                    },
                    #[cfg(liuli_output_widget)]
                    &|key, kind, props, state, canvas| {
                        if kind == NodeKind::Custom {
                            A::paint_model(&self.model, key, props, canvas)?;
                            Ok(liuli_core::paint::PaintOverride::Handled)
                        } else {
                            A::paint_override(&self.model, key, kind, props, state, canvas)
                        }
                    },
                    |s| (plan.read)(&self.model, s),
                    &self.storage.draft,
                    tree,
                    &mut self.storage.cmds[self.storage.active_cmd_idx as usize],
                    &self.fonts,
                    &mut scratch.pools,
                    &mut self.storage.damage,
                    self.screen,
                    #[cfg(all(
                        feature = "output-routing",
                        any(
                            liuli_output_behavior,
                            liuli_output_palette,
                            liuli_output_toggle_motion
                        )
                    ))]
                    (&self.storage.anims, focus),
                ) {
                    return false;
                }
                #[cfg(any(liuli_output_widget, liuli_output_toggle_motion))]
                if motion_changed {
                    self.storage.anims.copy_from(&self.storage.cand_anims);
                }
                self.model_borrowed = false;
                self.scene_version = self.scene_version.wrapping_add(1);
                A::layout_committed(&mut self.model);
                self.sync_animations(now, false);
                return true;
            }
            #[cfg(all(feature = "output-routing", liuli_output_widget))]
            if pressed.any() {
                return false;
            }
            let scene = A::view(&self.model);
            if *template == scene.template() && Some(state) == scene.layout_state() {
                let (left, right) = self.storage.trees.split_at_mut(1);
                let (tree, scratch) = if self.storage.active_tree_idx == 0 {
                    (&mut left[0], &mut right[0])
                } else {
                    (&mut right[0], &mut left[0])
                };
                if crate::properties::apply(
                    &scene,
                    &self.storage.draft.property_slots[..self.storage.draft.property_count],
                    tree,
                    &mut self.storage.cmds[self.storage.active_cmd_idx as usize],
                    &self.fonts,
                    &mut scratch.pools,
                    &mut self.storage.damage,
                    self.screen,
                ) {
                    drop(scene);
                    self.scene_version = self.scene_version.wrapping_add(1);
                    A::layout_committed(&mut self.model);
                    self.sync_animations(now, false);
                    return true;
                }
            }
        }
        false
    }

    fn commit_model_view(&mut self, now: InstantMs, change: Change) -> Result<(), BuildError> {
        #[cfg(feature = "page-transitions")]
        if self.has_committed_once
            && (self.transition.is_some() || A::transition(&self.model).is_some())
        {
            self.sync_transition(now, change)?;
            self.sync_animations(now, false);
            return Ok(());
        }
        if self.try_property_view(
            now,
            change,
            #[cfg(all(feature = "output-routing", liuli_output_widget))]
            NodeMask::ZERO,
        ) {
            Ok(())
        } else {
            self.commit_full_change(now, change)
        }
    }

    fn commit_view_once(&mut self, now: InstantMs, change: Change) -> Result<(), BuildError> {
        self.build_key = None;
        for _ in 0..if A::ADAPTIVE_LAYOUT { 4 } else { 1 } {
            let state = self.build_draft()?;
            // Commit callbacks can edit the model. Snapshot the values which actually
            // produced this candidate, including on each adaptive layout attempt.
            #[cfg(all(feature = "output-routing", liuli_output_routes))]
            let state = state.filter(|_| {
                A::OUTPUT_VIEW.is_none_or(|plan| {
                    let draft = &self.storage.draft;
                    draft.property_count <= draft.property_slots.len()
                        && self.routes.mount(draft, |s| (plan.read)(&self.model, s))
                })
            });
            if self.commit_draft(now, change)? {
                self.property_layout = state.and_then(|(mut template, state)| {
                    self.prepare_properties(&mut template)
                        .then_some((template, state))
                });
                return Ok(());
            }
        }
        let error = BuildError::Layout(liuli_core::capacity::LayoutError::UnstableViewport);
        self.view_pending = true;
        self.last_build_error = Some(error);
        Err(error)
    }

    // The application view and reconciliation both need stack scratch. Run them
    // in separate frames so their peaks do not add up on small MCU targets.
    #[inline(never)]
    fn commit_draft(&mut self, now: InstantMs, _change: Change) -> Result<bool, BuildError> {
        let old_page = self.active_page;
        let new_page = A::page_id(&self.model);
        let page_switched = self.has_committed_once && old_page != new_page;

        let active_t_idx = self.storage.active_tree_idx as usize;
        let cand_t_idx = 1 - active_t_idx;
        #[cfg(feature = "layers")]
        let active_c_idx = self.storage.active_cmd_idx as usize;
        #[cfg(feature = "layers")]
        let cand_c_idx = 1 - active_c_idx;
        #[cfg(not(feature = "layers"))]
        let cand_c_idx = 0usize;

        let (saved_focus, saved_scroll_key, saved_scroll_y) = if page_switched {
            let old_tree = &self.storage.trees[active_t_idx];
            let f_key = self
                .storage
                .focus
                .focused_key()
                .filter(|&k| old_tree.modal.is_none() && !A::is_tab_key(k))
                .or(self.last_content_focus);
            let scroll = A::page_restore(&self.model, old_page)
                .scroll_key
                .and_then(|key| old_tree.node_by_key(key))
                .filter(|n| n.scroll_limit().is_some())
                .or_else(|| {
                    old_tree
                        .nodes
                        .iter()
                        .find(|n| n.occupied && n.scroll_limit().is_some())
                });
            (
                f_key,
                scroll.map(|n| n.key),
                scroll.map_or(0, |n| n.scroll_y),
            )
        } else {
            (None, None, 0)
        };

        self.storage.cand_anims.copy_from(&self.storage.anims);
        let mut cand_focus = self.storage.focus;
        cand_focus.remember_panel_focus(&self.storage.trees[active_t_idx]);
        let mut cand_pointer = *self.storage.pointer_state();
        let mut cand_repeat = *self.storage.repeat_state();
        self.storage.cand_damage.clear();

        let focused_slot = cand_focus.focused_slot(&self.storage.trees[active_t_idx]);
        let captured_slot = cand_pointer
            .captured_id()
            .filter(|&id| self.storage.trees[active_t_idx].is_id_valid(id))
            .map(NodeId::slot);

        let (active_tree, cand_tree) =
            Storage::tree_pair_mut(&mut self.storage.trees, self.storage.active_tree_idx);

        let res = reconcile_with_sources(
            &self.storage.draft,
            active_tree,
            cand_tree,
            self.screen,
            &AppMeasure::<A, F>(&self.fonts, &self.model),
            &mut self.storage.cand_anims,
            focused_slot,
            captured_slot,
            now,
            &mut self.storage.cand_damage,
            |_key| {
                #[cfg(feature = "output-routing")]
                if A::OUTPUT_VIEW.is_some() {
                    #[cfg(liuli_output_routes)]
                    if self.model_borrowed {
                        return A::custom_view_sources(&self.model, _key) != 0;
                    }
                    let mask = match _change {
                        Change::Sources(bits) => bits,
                        Change::Unchanged => 0,
                        _ => u32::MAX,
                    };
                    return A::custom_view_sources(&self.model, _key) & mask != 0;
                }
                false
            },
        );

        let outcome = match res {
            Ok(v) => v,
            Err(err) => {
                self.view_pending = true;
                self.last_build_error = Some(err);
                return Err(err);
            }
        };

        let screen = self.screen;
        let same_modal = !page_switched && active_tree.modal_key() == cand_tree.modal_key();

        // Unbound viewports have no controller to carry a delivered wheel or focus
        // reveal across a failed frame. Reapply it only to the same retained identity.
        if same_modal {
            let (slots, offsets) = self.pending_unbound_scroll.entries();
            for (&slot, &offset) in slots.iter().zip(offsets) {
                let idx = usize::from(slot);
                if cand_tree.is_id_valid(active_tree.nodes[idx].id(idx as u16))
                    && !outcome.revealed_tab_bars.get(idx)
                    && let Some(limit) = cand_tree.nodes[idx].scroll_limit()
                {
                    cand_tree.nodes[idx].scroll_y = offset.clamp(0, limit);
                    relayout_scroll_subtree_with_damage(
                        cand_tree,
                        idx as u16,
                        screen,
                        &mut self.storage.cand_damage,
                    );
                }
            }
        }

        let mut requested_focus = None;
        if A::ADAPTIVE_LAYOUT {
            sync_cand_scroll_offsets::<A>(
                &mut self.model,
                &mut self.scroll,
                cand_tree,
                same_modal,
                outcome.revealed_tab_bars,
                screen,
                &mut self.storage.cand_damage,
            );
            let measurer = FontsOnlyMeasure(&self.fonts);
            let mut layout = liuli_core::view::LayoutContext {
                now,
                previous_tree: active_tree,
                tree: cand_tree,
                fonts: &measurer,
                focus: cand_focus.focused_key(),
                requested_focus: None,
            };
            if A::resolve_layout(&mut self.model, &mut layout) {
                return Ok(false);
            }
            requested_focus = layout.requested_focus;
        }
        let prev_recipient = cand_pointer.pointer_recipient(active_tree);
        let prev_custom_cancel = prev_recipient.and_then(|(id, start)| {
            build_pointer_cancel_event_with_threshold(
                active_tree,
                id,
                start,
                self.input_profile.drag_threshold_px,
            )
        });
        if outcome.capture_target_invalidated {
            cand_pointer.set_active_id(None);
            cand_pointer.capture = CaptureKind::None;
        }

        // Apply animated offsets to the candidate viewport so paint, hit testing and the
        // next drag all see the same origin. Publish its bounds only after a successful commit.
        sync_cand_scroll_offsets::<A>(
            &mut self.model,
            &mut self.scroll,
            cand_tree,
            same_modal,
            outcome.revealed_tab_bars,
            screen,
            &mut self.storage.cand_damage,
        );

        let was_modal = active_tree.modal.is_some();
        let is_modal = cand_tree.modal.is_some();
        let was_traps = active_tree.trapping_overlay_count();
        let is_traps = cand_tree.trapping_overlay_count();
        let preserve_custom_pointer = matches!(
            cand_pointer.capture,
            CaptureKind::CustomPointer { id, .. }
                if valid_custom_capture_in_scope(cand_tree, id).is_some()
        );
        let mut entered_scope = false;
        if !self.input_profile.focus_nav {
            cand_focus.ring_visible = false;
            if page_switched {
                cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
                cand_repeat.clear();
                cand_focus.editing = false;
                cand_focus.edit_segment = 0;
                cand_focus.set_focused_key(None);
                cand_focus.clear_modal_trigger();

                let restore = A::page_restore(&self.model, new_page);
                if let Some(sk) = restore.scroll_key
                    && let Some(scroll_slot) = cand_tree.find_slot_by_key(sk)
                    && matches!(
                        cand_tree.nodes[scroll_slot as usize].kind,
                        NodeKind::ScrollY | NodeKind::ScrollX
                    )
                {
                    let limit = cand_tree.nodes[scroll_slot as usize]
                        .scroll_limit()
                        .unwrap_or(0);
                    cand_tree.nodes[scroll_slot as usize].scroll_y =
                        restore.scroll_y.clamp(0, limit);
                    relayout_scroll_subtree_with_damage(
                        cand_tree,
                        scroll_slot,
                        self.screen,
                        &mut self.storage.cand_damage,
                    );
                }
                self.storage.cand_damage.mark_full_screen(self.screen);
            } else {
                if matches!(cand_pointer.capture, CaptureKind::CustomPointer { .. })
                    && !preserve_custom_pointer
                {
                    cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
                    cand_repeat.clear();
                }
                if ((!was_modal && is_modal)
                    || (is_modal && active_tree.modal_key() != cand_tree.modal_key()))
                    && !preserve_custom_pointer
                {
                    cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
                    cand_repeat.clear();
                } else if was_modal && !is_modal {
                    cand_repeat.clear();
                }
                cand_focus.prune_invalid_without_alloc(cand_tree);
                if cand_repeat.is_active()
                    && !is_valid_repeat_target(cand_tree, &cand_focus, &cand_pointer, &cand_repeat)
                {
                    cand_repeat.clear();
                }
            }
        } else if page_switched {
            entered_scope = true;
            cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
            cand_repeat.clear();
            cand_focus.editing = false;
            cand_focus.edit_segment = 0;
            if !is_modal {
                cand_focus.clear_modal_trigger();
            }

            let restore = A::page_restore(&self.model, new_page);
            if let Some(sk) = restore.scroll_key
                && let Some(scroll_slot) = cand_tree.find_slot_by_key(sk)
                && matches!(
                    cand_tree.nodes[scroll_slot as usize].kind,
                    NodeKind::ScrollY | NodeKind::ScrollX
                )
            {
                let limit = cand_tree.nodes[scroll_slot as usize]
                    .scroll_limit()
                    .unwrap_or(0);
                cand_tree.nodes[scroll_slot as usize].scroll_y = restore.scroll_y.clamp(0, limit);
                relayout_scroll_subtree_with_damage(
                    cand_tree,
                    scroll_slot,
                    self.screen,
                    &mut self.storage.cand_damage,
                );
            }

            if is_modal {
                cand_focus.on_modal_opened(cand_tree);
            } else {
                let target_slot = restore
                    .focus_key
                    .filter(|&k| !A::is_tab_key(k))
                    .and_then(|k| cand_tree.find_slot_by_key(k))
                    .filter(|&s| cand_focus.is_slot_eligible_in_scope(cand_tree, s))
                    .or_else(|| cand_focus.first_content_focusable(cand_tree, A::is_tab_key));
                cand_focus.set_focused_key(target_slot.map(|s| cand_tree.nodes[s as usize].key));
                if let Some(slot) = target_slot
                    && let Some(scroll_slot) = ensure_visible_damaged(
                        cand_tree,
                        slot,
                        self.screen,
                        &mut self.storage.cand_damage,
                    )
                {
                    self.storage
                        .cand_damage
                        .add(cand_tree.screen_visible_rect(scroll_slot), self.screen);
                }
            }
            self.storage.cand_damage.mark_full_screen(self.screen);
        } else if !was_modal && is_modal {
            entered_scope = true;
            if !preserve_custom_pointer {
                cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
            }
            cand_repeat.clear();
            cand_focus.on_modal_opened(cand_tree);
        } else if was_modal && !is_modal {
            if matches!(cand_pointer.capture, CaptureKind::CustomPointer { .. })
                && !preserve_custom_pointer
            {
                cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
            }
            cand_focus.on_modal_closed(
                cand_tree,
                &mut self.storage.cand_damage,
                self.screen,
                A::is_tab_key,
            );
            cand_repeat.clear();
        } else if is_modal && active_tree.modal_key() != cand_tree.modal_key() {
            if !preserve_custom_pointer {
                cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
            }
            cand_repeat.clear();
            if is_traps > was_traps {
                entered_scope = true;
                cand_focus.on_modal_pushed(cand_tree);
            } else if is_traps < was_traps {
                cand_focus.on_modal_popped_to_top(
                    cand_tree,
                    &mut self.storage.cand_damage,
                    self.screen,
                );
            } else {
                entered_scope = true;
                cand_focus.focus_top_modal(cand_tree);
            }
        } else {
            if matches!(cand_pointer.capture, CaptureKind::CustomPointer { .. })
                && !preserve_custom_pointer
            {
                cand_pointer.clear(cand_tree, &mut self.storage.cand_damage, self.screen);
            }
            if !self.has_committed_once && !is_modal && cand_focus.focused_key().is_none() {
                entered_scope = true;
                let first = cand_focus
                    .first_content_focusable(cand_tree, A::is_tab_key)
                    .map(|s| cand_tree.nodes[s as usize].key);
                cand_focus.set_focused_key(first);
            } else {
                if !self.has_committed_once {
                    entered_scope = true;
                }
                cand_focus.ensure_valid(cand_tree);
            }
            if cand_repeat.is_active()
                && !is_valid_repeat_target(cand_tree, &cand_focus, &cand_pointer, &cand_repeat)
            {
                cand_repeat.clear();
            }
        }

        if entered_scope
            && self.input_profile.focus_nav
            && self.input_profile.direct_adjust_single_editable
            && requested_focus.is_none()
            && let Some(slot) = cand_focus.maybe_auto_edit_single_in_scope(cand_tree)
        {
            if let Some(scroll_slot) =
                ensure_visible_damaged(cand_tree, slot, self.screen, &mut self.storage.cand_damage)
            {
                self.storage
                    .cand_damage
                    .add(cand_tree.screen_visible_rect(scroll_slot), self.screen);
            }
            self.storage
                .cand_damage
                .add(cand_tree.screen_visible_rect(slot), self.screen);
        }

        if let Some(key) = requested_focus
            && Some(key) != cand_focus.focused_key()
            && let Some(slot) = cand_tree.find_slot_by_key(key)
            && cand_focus.is_slot_eligible_in_scope(cand_tree, slot)
        {
            if let Some(old) = self.storage.focus.focused_slot(active_tree) {
                self.storage
                    .cand_damage
                    .add(active_tree.screen_visible_rect(old), self.screen);
            }
            self.storage
                .cand_damage
                .add(cand_tree.screen_visible_rect(slot), self.screen);
            cand_focus.editing = false;
            cand_focus.set_focused_key(Some(key));
        }
        // A keyboard or another panel can reduce the viewport while the editor retains
        // focus. Reveal it once on that transition, so subsequent manual scrolling is free.
        if outcome.relayout_needed
            && let Some(old) = focused_slot
            && let Some(slot) = cand_focus.focused_slot(cand_tree)
        {
            let previous = &active_tree.nodes[usize::from(old)];
            let editor = &cand_tree.nodes[usize::from(slot)];
            if previous.key == editor.key
                && A::accepts_text(&self.model, editor.key)
                && (editor.clip_rect.w < previous.clip_rect.w
                    || editor.clip_rect.h < previous.clip_rect.h)
                && !previous
                    .layout_rect
                    .intersect(previous.clip_rect)
                    .is_empty()
                && editor.layout_rect.intersect(editor.clip_rect) != editor.layout_rect
                && let Some(viewport) = ensure_visible_damaged(
                    cand_tree,
                    slot,
                    self.screen,
                    &mut self.storage.cand_damage,
                )
            {
                self.storage
                    .cand_damage
                    .add(cand_tree.screen_visible_rect(viewport), self.screen);
            }
        }
        if cand_focus.editing
            && let Some(slot) = cand_focus.focused_slot(cand_tree)
            && let Some(seg) = cand_tree.nodes[slot as usize].props.active_segment()
        {
            cand_focus.edit_segment = seg.min(cand_tree.nodes[slot as usize].props.segments() - 1);
        }
        let focus_info = Self::paint_focus_info_for(cand_tree, &cand_focus, &cand_pointer);

        cand_tree.sync_style_motion(
            &mut self.storage.cand_anims,
            now,
            focus_info.focused_slot.filter(|_| focus_info.ring_visible),
            cand_pointer.capture,
        );
        cand_tree.sync_press_depth(&mut self.storage.cand_anims, now);
        let draft = &self.storage.draft;
        self.storage.cmds[cand_c_idx].track_controls(
            draft
                .property_slots
                .get(..draft.property_count)
                .unwrap_or_default()
                .iter()
                .filter_map(|s| {
                    let slot = s.get()?;
                    cand_tree.find_slot_with_hint(draft.nodes[slot].key, slot)
                }),
        );
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        self.storage.cmds[cand_c_idx].track_animation_slots(
            self.storage
                .cand_anims
                .active_keys()
                .filter_map(|key| cand_tree.find_slot_by_key(key)),
            |index| {
                draft
                    .output_program(index)
                    .is_some_and(|p| p.repaint_uses_no_span())
            },
        );
        #[cfg(feature = "layers")]
        let paint = Self::emit_scene_commands(
            &self.fonts,
            &self.model,
            self.screen,
            cand_tree,
            &self.storage.cand_anims,
            focus_info,
            &mut self.storage.cmds[cand_c_idx],
        )
        .map_err(|err| (self.storage.cmds[cand_c_idx].effect_error_key, err));
        #[cfg(not(feature = "layers"))]
        let paint = Self::preflight_and_emit(
            &self.fonts,
            &self.model,
            self.screen,
            cand_tree,
            &self.storage.cand_anims,
            focus_info,
            &mut self.storage.cmds[cand_c_idx],
            self.has_committed_once,
        );
        if let Err((err_key, err)) = paint {
            self.text_focus = focus_info
                .focused_slot
                .map_or(TextFocus::Unresolved, TextFocus::Candidate);
            self.build_key = err_key;
            self.view_pending = true;
            self.last_build_error = Some(err);
            return Err(err);
        }

        #[cfg(feature = "inspector")]
        if let Some(i) = self.storage.draft.inspection.as_mut() {
            i.commit();
        }
        cand_tree.accept_style_targets(focus_info.focused_slot.filter(|_| focus_info.ring_visible));
        active_tree.expand_effect_damage(&mut self.storage.cand_damage, self.screen);
        cand_tree.expand_effect_damage(&mut self.storage.cand_damage, self.screen);
        #[cfg(feature = "layers")]
        if !self.invalidate_fonts_pending {
            liuli_core::layers::reuse_groups(
                &mut self.storage.cmds,
                active_c_idx,
                active_tree,
                cand_tree,
            );
        }
        // Atomic commit: swap tree & command indices and apply state + damage
        self.storage.active_tree_idx = cand_t_idx as u8;
        self.storage.active_cmd_idx = cand_c_idx as u8;
        self.storage.anims.copy_from(&self.storage.cand_anims);
        self.storage.focus = cand_focus;
        self.scroll.did_commit::<A>(
            &mut self.model,
            active_tree,
            cand_tree,
            page_switched,
            outcome.revealed_tab_bars,
        );
        self.storage.set_pointer(cand_pointer);
        self.storage.set_repeat(cand_repeat);
        for &r in self.storage.cand_damage.as_slice() {
            self.storage.damage.add(r, self.screen);
        }
        self.storage.cand_damage.clear();
        self.pending_unbound_scroll = ScrollDeltaLog::new();
        self.view_pending = false;
        self.text_focus = TextFocus::Committed;
        self.last_build_error = None;
        #[cfg(liuli_metrics)]
        {
            self.pending_measured_nodes = self
                .pending_measured_nodes
                .saturating_add(outcome.measured_nodes);
            self.last_metrics.measured_nodes = self.pending_measured_nodes;
        }
        self.scene_version = self.scene_version.wrapping_add(1);
        self.has_committed_once = true;
        self.active_page = new_page;
        #[cfg(feature = "page-transitions")]
        {
            self.active_page_token = A::current_page(&self.model);
        }

        if page_switched {
            self.last_content_focus = self
                .storage
                .focus
                .focused_key()
                .filter(|&k| !is_modal && !A::is_tab_key(k));
            A::on_page_committed(
                &mut self.model,
                old_page,
                saved_focus,
                saved_scroll_key,
                saved_scroll_y,
            );
        } else if !is_modal
            && let Some(k) = self.storage.focus.focused_key()
            && !A::is_tab_key(k)
        {
            self.last_content_focus = Some(k);
        }

        if let Some(event) = prev_custom_cancel
            && cand_pointer.pointer_recipient(self.active_tree()) != prev_recipient
            && let Some(msg) =
                pointer_message::<A>(&self.model, &self.storage.trees[active_t_idx], event)
            && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
        {
            self.view_pending = true;
            self.text_focus = TextFocus::Unresolved;
        }
        A::layout_committed(&mut self.model);
        Ok(true)
    }

    pub fn reemit_commands(&mut self) -> Result<(), TransactionError<()>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(()));
        }
        self.reemit_commands_inner()
            .map_err(TransactionError::Build)
    }

    fn paint_focus_info_for(
        tree: &RetainedTree,
        focus: &FocusState,
        pointer: &PointerState,
    ) -> PaintFocusInfo {
        #[cfg(feature = "interactions")]
        {
            let (press_origin_slot, press_origin_local) = match pointer.press_origin(tree) {
                Some((slot, x, y)) => (
                    Some(slot),
                    liuli_core::geometry::Point::new(i32::from(x), i32::from(y)),
                ),
                None => (None, liuli_core::geometry::Point::new(0, 0)),
            };
            PaintFocusInfo {
                focused_slot: focus.focused_slot(tree),
                ring_visible: focus.ring_visible,
                editing: focus.editing,
                edit_segment: focus.edit_segment,
                hovered_slot: pointer.hovered_slot(tree),
                hover_pos: pointer.hover_pos(),
                press_origin_slot,
                press_origin_local,
            }
        }
        #[cfg(not(feature = "interactions"))]
        {
            let _ = pointer;
            PaintFocusInfo {
                focused_slot: focus.focused_slot(tree),
                ring_visible: focus.ring_visible,
                editing: focus.editing,
                edit_segment: focus.edit_segment,
            }
        }
    }

    #[cfg(feature = "layers")]
    #[inline(never)]
    fn emit_scene_commands(
        fonts: &F,
        model: &A::Model,
        screen: Rect,
        tree: &RetainedTree,
        anims: &liuli_core::time::AnimPool,
        focus_info: PaintFocusInfo,
        out: &mut CommandList,
    ) -> Result<(), BuildError> {
        let measurer = AppMeasure::<A, F>(fonts, model);
        let result = emit_commands_with_measurer(
            tree,
            anims,
            focus_info,
            screen,
            Some(&measurer),
            out,
            |key, props, canvas| A::paint_model(model, key, props, canvas),
            |key, kind, props, state, canvas| {
                A::paint_override(model, key, kind, props, state, canvas)
            },
        );
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let result = result.and_then(|()| match liuli_core::scene::command_limit() {
            Some(limit) => liuli_core::scene::check_commands::<A>(model, out.count, limit),
            None => Ok(()),
        });
        #[cfg(feature = "layer-pool")]
        if result.is_err() {
            out.rollback_layer_memory();
        }
        result
    }

    #[cfg(not(feature = "layers"))]
    #[inline(never)]
    fn run_scene_commands(
        fonts: &F,
        model: &A::Model,
        screen: Rect,
        tree: &RetainedTree,
        anims: &liuli_core::time::AnimPool,
        focus_info: PaintFocusInfo,
        out: Option<&mut CommandList>,
    ) -> Result<usize, (Option<Key>, BuildError)> {
        let measurer = AppMeasure::<A, F>(fonts, model);
        emit_or_preflight_commands_with_measurer(
            tree,
            anims,
            focus_info,
            screen,
            Some(&measurer),
            out,
            |key, props, canvas| A::paint_model(model, key, props, canvas),
            |key, kind, props, state, canvas| {
                A::paint_override(model, key, kind, props, state, canvas)
            },
        )
    }

    #[cfg(not(feature = "layers"))]
    fn preflight_and_emit(
        fonts: &F,
        model: &A::Model,
        screen: Rect,
        tree: &RetainedTree,
        anims: &liuli_core::time::AnimPool,
        focus_info: PaintFocusInfo,
        out: &mut CommandList,
        needs_preflight: bool,
    ) -> Result<(), (Option<Key>, BuildError)> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let command_limit = liuli_core::scene::command_limit();
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let needs_preflight = needs_preflight || command_limit.is_some();
        if needs_preflight {
            let _count = Self::run_scene_commands(fonts, model, screen, tree, anims, focus_info, None)?;
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            if let Some(limit) = command_limit {
                liuli_core::scene::check_commands::<A>(model, _count, limit).map_err(|e| (None, e))?;
            }
        }
        Self::run_scene_commands(fonts, model, screen, tree, anims, focus_info, Some(out))?;
        Ok(())
    }

    fn reemit_commands_inner(&mut self) -> Result<(), BuildError> {
        let now = self.storage.clock.last().unwrap_or_default();
        self.commit_commands(true, Some(now))
    }

    fn commit_commands(
        &mut self,
        copy_anims: bool,
        sync_styles: Option<InstantMs>,
    ) -> Result<(), BuildError> {
        let active_t_idx = self.storage.active_tree_idx as usize;
        #[cfg(feature = "page-transitions")]
        let in_transition = self.transition.is_some();
        #[cfg(not(feature = "page-transitions"))]
        let in_transition = false;
        let active_c_idx = self.storage.active_cmd_idx as usize;
        #[cfg(feature = "layers")]
        let cand_c_idx = if in_transition {
            active_c_idx
        } else {
            1 - active_c_idx
        };
        #[cfg(not(feature = "layers"))]
        let cand_c_idx = if in_transition { active_c_idx } else { 0usize };
        let tree = &self.storage.trees[active_t_idx];
        let focus_info =
            Self::paint_focus_info_for(tree, &self.storage.focus, self.storage.pointer_state());
        if copy_anims {
            self.storage.cand_anims.copy_from(&self.storage.anims);
        }
        if let Some(now) = sync_styles {
            let capture = self.storage.pointer_state().capture;
            tree.sync_style_motion(
                &mut self.storage.cand_anims,
                now,
                focus_info.focused_slot.filter(|_| focus_info.ring_visible),
                capture,
            );
            tree.sync_press_depth(&mut self.storage.cand_anims, now);
        }
        let draft = &self.storage.draft;
        let bound = if self.property_layout.is_some() {
            &draft.property_slots[..draft.property_count]
        } else {
            &[]
        };
        self.storage.cmds[cand_c_idx].track_controls(bound.iter().filter_map(|s| s.get_u16()));
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        self.storage.cmds[cand_c_idx].track_animation_slots(
            self.storage
                .cand_anims
                .active_keys()
                .filter_map(|key| tree.find_slot_by_key(key)),
            |index| {
                draft
                    .output_program(index)
                    .is_some_and(|p| p.repaint_uses_no_span())
            },
        );
        #[cfg(feature = "layers")]
        if let Err(err) = Self::emit_scene_commands(
            &self.fonts,
            &self.model,
            self.screen,
            tree,
            &self.storage.cand_anims,
            focus_info,
            &mut self.storage.cmds[cand_c_idx],
        ) {
            self.build_key = self.storage.cmds[cand_c_idx].effect_error_key;
            self.storage.cand_damage.clear();
            self.last_build_error = Some(err);
            return Err(err);
        }
        #[cfg(not(feature = "layers"))]
        if let Err((err_key, err)) = Self::preflight_and_emit(
            &self.fonts,
            &self.model,
            self.screen,
            tree,
            &self.storage.cand_anims,
            focus_info,
            &mut self.storage.cmds[cand_c_idx],
            self.has_committed_once,
        ) {
            self.build_key = err_key;
            self.storage.cand_damage.clear();
            self.last_build_error = Some(err);
            return Err(err);
        }
        #[cfg(feature = "layers")]
        if !in_transition {
            liuli_core::layers::reuse_groups(&mut self.storage.cmds, active_c_idx, tree, tree);
        }
        self.storage.anims.copy_from(&self.storage.cand_anims);
        if sync_styles.is_some() {
            self.storage.trees[active_t_idx]
                .accept_style_targets(focus_info.focused_slot.filter(|_| focus_info.ring_visible));
        }
        self.storage.active_cmd_idx = cand_c_idx as u8;
        self.scene_version = self.scene_version.wrapping_add(1);
        self.flush_cand_damage();
        if !self.view_pending {
            self.last_build_error = None;
        }
        Ok(())
    }

    fn sync_toggle_anim_rects(&mut self, active_t_idx: usize) {
        if !self.storage.anims.has_active() { return; }
        let tree = &self.storage.trees[active_t_idx];
        for (idx, n) in tree.nodes.iter().enumerate() {
            if n.occupied && n.kind == NodeKind::Toggle {
                self.storage.anims.update_rect(
                    n.key,
                    AnimProp::ToggleKnob,
                    tree.screen_visible_rect(idx as u16),
                );
            }
        }
    }

    fn flush_cand_damage(&mut self) {
        self.storage.trees[self.storage.active_tree_idx as usize]
            .expand_effect_damage(&mut self.storage.cand_damage, self.screen);
        for &r in self.storage.cand_damage.as_slice() {
            self.storage.damage.add(r, self.screen);
        }
        self.storage.cand_damage.clear();
    }

    fn pressed_mask(tree: &RetainedTree) -> NodeMask {
        let mut pressed = NodeMask::ZERO;
        let mut occupied = tree.occupied_mask;
        while let Some(slot) = occupied.pop_first() {
            if tree.nodes[slot].pressed {
                pressed.set(slot);
            }
        }
        pressed
    }

    fn capture_fast_path_tx(&self) -> FastPathTx {
        let active_t_idx = self.storage.active_tree_idx as usize;
        let pressed_mask = Self::pressed_mask(&self.storage.trees[active_t_idx]);
        FastPathTx {
            notified: false,
            focus: self.storage.focus,
            pointer: *self.storage.pointer_state(),
            repeat: *self.storage.repeat_state(),
            last_content_focus: self.last_content_focus,
            pressed_mask,
            scroll_log: ScrollDeltaLog::new(),
            scroll: self.scroll,
        }
    }

    fn recover_input_frame(&mut self, tx: &FastPathTx) {
        #[cfg(feature = "input-trace")]
        {
            self.input_receipt.primary = tx.notified;
        }
        if tx.notified {
            // The application owns the delivered input, even if neither paint succeeded.
            self.view_pending = true;
        } else {
            self.storage.focus = tx.focus;
            self.storage.set_pointer(tx.pointer);
            self.storage.set_repeat(tx.repeat);
            self.last_content_focus = tx.last_content_focus;
            self.scroll = tx.scroll;
            let tree = &mut self.storage.trees[self.storage.active_tree_idx as usize];
            let mut occupied = tree.occupied_mask;
            while let Some(idx) = occupied.pop_first() {
                tree.nodes[idx].pressed = tx.pressed_mask.get(idx);
            }
        }

        let tree = &mut self.storage.trees[self.storage.active_tree_idx as usize];
        let (slots, prevs) = tx.scroll_log.entries();
        for (&slot, &previous) in slots.iter().zip(prevs) {
            let idx = usize::from(slot);
            let node = &mut tree.nodes[idx];
            if node.occupied && node.scroll_y != previous {
                if tx.notified {
                    if let Some((controller, _)) =
                        self.scroll
                            .controller::<A>(&mut self.model, node.id(idx as u16), node.key)
                    {
                        // A callback can already have published a newer programmatic offset.
                        if controller.observed_view_offset().is_none() {
                            controller.observe_view_offset(previous, node.scroll_y);
                        }
                    } else {
                        self.pending_unbound_scroll
                            .record(idx as u16, node.scroll_y);
                    }
                } else if let Some(controller) = A::scroll_controller(&mut self.model, node.key) {
                    controller.set_offset(previous);
                }
                node.scroll_y = previous;
                relayout_scroll_subtree_with_damage(
                    tree,
                    idx as u16,
                    self.screen,
                    &mut self.storage.cand_damage,
                );
            }
        }
        self.storage.cand_damage.clear();
    }

    fn recover_input_view(&mut self, input: RawInput, now: InstantMs) -> Result<(), BuildError> {
        let Err(error) = self.commit_view_inner(now) else {
            return Ok(());
        };
        // The routed releases belong to their existing owners. Back may dismiss a
        // failed page. Fresh input must wait until the hit geometry can be committed.
        match input {
            RawInput::PointerUp { .. }
            | RawInput::PointerCancel { .. }
            | RawInput::KeyUp(_)
            | RawInput::KeyCancel(_)
            | RawInput::CancelAll
            | RawInput::Back => Ok(()),
            _ => Err(error),
        }
    }

    fn text_slot(&self) -> Option<u16> {
        let tree = self.active_tree();
        let slot = self.storage.focus.focused_slot(tree)?;
        let node = &tree.nodes[usize::from(slot)];
        if A::page_id(&self.model) != self.active_page
            || !self.storage.focus.is_slot_eligible_in_scope(tree, slot)
        {
            return None;
        }
        let editor_key = A::text_target_for_focus(&self.model, node.key);
        let editor_slot = if editor_key == node.key {
            slot
        } else {
            let editor = tree.find_slot_by_key(editor_key)?;
            self.storage
                .focus
                .is_slot_eligible_in_scope(tree, editor)
                .then_some(editor)?
        };
        match self.text_focus {
            TextFocus::Committed => {}
            TextFocus::Unresolved => return None,
            TextFocus::Candidate(candidate_slot) => {
                let candidate = &self.storage.trees[1 - usize::from(self.storage.active_tree_idx)];
                if candidate.nodes[usize::from(candidate_slot)].id(candidate_slot) != node.id(slot)
                    || !self
                        .storage
                        .focus
                        .is_slot_eligible_in_scope(candidate, candidate_slot)
                    || active_scope_id(candidate) != active_scope_id(tree)
                {
                    return None;
                }
                if editor_slot != slot
                    && !(candidate
                        .is_id_valid(tree.nodes[usize::from(editor_slot)].id(editor_slot))
                        && self
                            .storage
                            .focus
                            .is_slot_eligible_in_scope(candidate, editor_slot))
                {
                    return None;
                }
            }
        }
        A::accepts_text(&self.model, editor_key).then_some(editor_slot)
    }

    /// The mounted editor receiving text from the current focus context.
    pub fn text_target(&self) -> Option<Key> {
        self.text_slot()
            .map(|slot| self.active_tree().nodes[usize::from(slot)].key)
    }

    /// Identifies the editor that owns a host text event across asynchronous callbacks.
    /// If a page change fails to build, ownership resumes once its scene commits.
    pub fn text_owner(&self) -> Option<TextOwner> {
        let slot = self.text_slot()?;
        let tree = self.active_tree();
        let node = &tree.nodes[usize::from(slot)];
        let scope_id = active_scope_id(tree)?;
        Some(TextOwner {
            page: self.active_page,
            scope: tree.nodes[usize::from(scope_id.slot())].key,
            key: node.key,
            scope_id,
            editor_id: node.id(slot),
        })
    }

    pub fn try_text<'i>(
        &mut self,
        input: liuli_core::input::TextInput<'i>,
        now: InstantMs,
    ) -> Result<bool, TransactionError<liuli_core::input::TextInput<'i>>> {
        if self.is_dma_busy() {
            return Err(TransactionError::Busy(input));
        }
        self.storage.clock.advance_to(now)?;
        let Some(key) = self.text_target() else {
            return Ok(false);
        };
        if let Some(change) = observe_app_change::<A, _>(&mut self.model, |model| {
            A::update_text(model, key, input, now)
        }) {
            if change != Change::Unchanged || self.view_pending {
                self.commit_model_view(now, change)?;
            } else {
                self.sync_animations(now, false);
            }
        }
        Ok(true)
    }
    fn commit_view_preserving_cand_damage(&mut self, now: InstantMs) -> Result<(), BuildError> {
        self.commit_preserving_damage(now, Change::View)
    }

    fn commit_preserving_damage(
        &mut self,
        now: InstantMs,
        change: Change,
    ) -> Result<(), BuildError> {
        let prev = self.storage.cand_damage.clone();
        match self.commit_full_change(now, change) {
            Ok(()) => {
                for &r in prev.as_slice() {
                    self.storage.damage.add(r, self.screen);
                }
                Ok(())
            }
            Err(err) => {
                self.storage.cand_damage = prev;
                Err(err)
            }
        }
    }

    fn commit_input_view(
        &mut self,
        tx: &FastPathTx,
        now: InstantMs,
        dirty: bool,
        change: Change,
    ) -> Result<(), BuildError> {
        let version = self.scene_version;
        let pending = self.view_pending;
        let tree = self.storage.active_tree();
        let previous_focus = Self::paint_focus_info_for(tree, &tx.focus, &tx.pointer);
        let current_focus =
            Self::paint_focus_info_for(tree, &self.storage.focus, self.storage.pointer_state());
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        let pressed = if dirty {
            tx.pressed_mask.changed(Self::pressed_mask(tree))
        } else {
            NodeMask::ZERO
        };
        #[cfg(all(
            feature = "interactions",
            feature = "output-routing",
            liuli_output_widget
        ))]
        let (previous_focus, pressed) = {
            let mut affected = pressed;
            // Only the old and new owner can paint a press origin. Require both
            // to pass the same routed repaint checks as a changed pressed bit.
            if previous_focus.press_origin_slot != current_focus.press_origin_slot
                || previous_focus.press_origin_local != current_focus.press_origin_local
            {
                for slot in [
                    previous_focus.press_origin_slot,
                    current_focus.press_origin_slot,
                ]
                .into_iter()
                .flatten()
                {
                    affected.set(usize::from(slot));
                }
            }
            (
                PaintFocusInfo {
                    press_origin_slot: current_focus.press_origin_slot,
                    press_origin_local: current_focus.press_origin_local,
                    ..previous_focus
                },
                affected,
            )
        };
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        let press_eligible = !pressed.any() || tree.effects.is_empty();
        #[cfg(not(all(feature = "output-routing", liuli_output_widget)))]
        let press_eligible = !dirty || tx.pressed_mask == Self::pressed_mask(tree);
        #[cfg(feature = "page-transitions")]
        let transition_active = self.has_committed_once
            && (self.transition.is_some() || A::transition(&self.model).is_some());
        #[cfg(not(feature = "page-transitions"))]
        let transition_active = false;
        let commit = if !transition_active
            && self.property_layout.is_some()
            && tx.scroll_log.entries().0.is_empty()
            && previous_focus == current_focus
            && press_eligible
            && self.try_property_view(
                now,
                change,
                #[cfg(all(feature = "output-routing", liuli_output_widget))]
                pressed,
            ) {
            self.flush_cand_damage();
            Ok(())
        } else {
            self.commit_preserving_damage(now, change)
        };
        let Err(error) = commit else {
            return Ok(());
        };
        // A primary commit can succeed before a follow-up view fails. Its new
        // tree and frame already own their geometry; the journal belongs to the old one.
        if version == self.scene_version {
            if dirty && !pending {
                if self.commit_commands(true, Some(now)).is_err() {
                    self.recover_input_frame(tx);
                }
            } else if !tx.scroll_log.entries().0.is_empty() {
                self.recover_input_frame(tx);
            }
            self.last_build_error = Some(error);
        }
        Err(error)
    }

    #[inline(never)]
    fn dispatch_wheel(
        &mut self,
        pos: liuli_core::geometry::Point,
        delta: liuli_core::geometry::Point,
        now: InstantMs,
    ) -> Result<bool, TransactionError<RawInput>> {
        if !self.input_profile.pointer {
            return Ok(false);
        }
        let active_t_idx = self.storage.active_tree_idx as usize;
        if !self.input_profile.focus_nav {
            self.storage
                .focus
                .prune_invalid_without_alloc(&self.storage.trees[active_t_idx]);
        }
        let Some((scroll_slot, step_delta)) = liuli_core::focus::find_wheel_scroll_target(
            &self.storage.trees[active_t_idx],
            pos,
            delta,
        ) else {
            return Ok(false);
        };
        let mut tx = self.capture_fast_path_tx();
        self.storage.cand_damage.clear();
        let _ = self.scroll.take_pending_view();
        let (prev_off, key, new_off) = {
            let snode = &self.storage.trees[active_t_idx].nodes[usize::from(scroll_slot)];
            let sid = snode.id(scroll_slot);
            let new_off = self.scroll.wheel::<A>(
                &mut self.model,
                sid,
                snode,
                step_delta,
                now,
                &mut tx.notified,
            );
            (snode.scroll_y, snode.key, new_off)
        };
        let mut rebuild = self.scroll.take_pending_view();
        if new_off != prev_off {
            tx.scroll_log.record(scroll_slot, prev_off);
            self.storage.trees[active_t_idx].nodes[usize::from(scroll_slot)].scroll_y = new_off;
            relayout_scroll_subtree_with_damage(
                &mut self.storage.trees[active_t_idx],
                scroll_slot,
                self.screen,
                &mut self.storage.cand_damage,
            );
            let vis = self.storage.trees[active_t_idx].screen_visible_rect(scroll_slot);
            self.storage.cand_damage.add(vis, self.screen);
            if let Some(msg) = A::on_scroll(&self.model, key, new_off) {
                tx.notified = true;
                rebuild |= update_app::<A>(&mut self.model, msg, now) != Change::Unchanged;
            }
        }
        #[cfg(feature = "input-trace")]
        {
            self.input_receipt.primary = tx.notified || new_off != prev_off;
        }
        if rebuild || self.view_pending {
            self.commit_input_view(&tx, now, new_off != prev_off, Change::View)?;
        } else if new_off != prev_off {
            if let Err(err) = self.commit_commands(true, Some(now)) {
                self.recover_input_frame(&tx);
                return Err(TransactionError::Build(err));
            }
        }
        Ok(true)
    }

    #[cfg(all(feature = "multitouch", liuli_pointer))]
    fn take_over_for_pair(
        &mut self,
        now: InstantMs,
        gesture: Option<(Key, liuli_core::input::TransformGesture)>,
    ) -> Result<bool, TransactionError<RawInput>> {
        let mut scroll_log = ScrollDeltaLog::new();
        let mut notified = true;
        let active = self.storage.active_tree_idx as usize;
        self.storage.cand_damage.clear();
        let mut cancel_event = None;
        if let Some(id) = self.storage.pointer.active_id() {
            let (_, _, event) = dispatch_input_with_profile(
                &mut self.storage.trees[active],
                &mut self.storage.focus,
                &mut self.storage.pointer,
                &self.input_profile,
                RawInput::PointerCancel { id },
                self.screen,
                &mut self.storage.cand_damage,
                &mut scroll_log,
                |id, node, g| {
                    self.scroll
                        .input::<A>(&mut self.model, id, node, g, now, &mut notified)
                },
            );
            cancel_event = event;
        }
        self.scroll.stop::<A>(&mut self.model);
        self.storage.pointer.clear(
            &mut self.storage.trees[active],
            &mut self.storage.cand_damage,
            self.screen,
        );
        self.storage.set_repeat(RepeatState::ZERO);

        // Both sides of a transfer see their phase before a fallible paint can interrupt it.
        let mut rebuild = self.scroll.take_pending_view();
        if let Some(msg) = cancel_event
            .and_then(|ev| pointer_message::<A>(&self.model, &self.storage.trees[active], ev))
        {
            rebuild |= update_app::<A>(&mut self.model, msg, now) != Change::Unchanged;
        }
        if let Some((key, event)) = gesture
            && let Some(msg) = A::on_transform(&self.model, key, event)
        {
            rebuild |= update_app::<A>(&mut self.model, msg, now) != Change::Unchanged;
        }
        // The recognizer has consumed the contact even when neither handler requests a rebuild.
        let result = if rebuild || self.view_pending {
            self.commit_view_preserving_cand_damage(now)
        } else {
            self.commit_commands(true, Some(now))
        };
        if let Err(err) = result {
            self.view_pending = true;
            return Err(TransactionError::Build(err));
        }
        self.sync_animations(now, false);
        Ok(true)
    }

    /// Dispatch a raw input and report whether a trace should retain the event.
    /// Successful calls retain even an unhandled input. On an error the flag is true
    /// when the application observed the input or the engine retained its interaction.
    #[cfg(feature = "input-trace")]
    pub fn try_dispatch_with_receipt(
        &mut self,
        input: RawInput,
        now: InstantMs,
        dma_busy: bool,
    ) -> (Result<bool, TransactionError<RawInput>>, bool) {
        self.input_receipt = InputReceipt::default();
        let result = self.try_dispatch(input, now, dma_busy);
        let record = result.is_ok() || self.input_receipt.primary || self.input_receipt.recognizer;
        (result, record)
    }

    // Let fixed-input firmware callers discard unused device routes at link time.
    #[cfg_attr(target_os = "none", inline(always))]
    #[cfg_attr(not(target_os = "none"), inline)]
    pub fn try_dispatch(
        &mut self,
        input: RawInput,
        now: InstantMs,
        dma_busy: bool,
    ) -> Result<bool, TransactionError<RawInput>> {
        if dma_busy || self.is_dma_busy() {
            return Err(TransactionError::Busy(input));
        }
        if self.storage.clock.advance_to(now).is_err() {
            return Err(TransactionError::WentBackwards);
        }

        let enabled = match input {
            RawInput::PointerDown { .. }
            | RawInput::PointerMove { .. }
            | RawInput::PointerHover { .. }
            | RawInput::PointerUp { .. }
            | RawInput::PointerCancel { .. }
            | RawInput::PointerWheel { .. } => {
                liuli_core::capacity::POINTER && self.input_profile.pointer
            }
            RawInput::Nav(_)
            | RawInput::Activate
            | RawInput::Adjust(_)
            | RawInput::KeyDown(_)
            | RawInput::KeyUp(_)
            | RawInput::KeyCancel(_) => self.input_profile.focus_nav,
            RawInput::Back | RawInput::CancelAll => true,
        };
        if !enabled {
            return Ok(false);
        }
        if self.view_pending {
            self.recover_input_view(input, now)?;
        }
        let active_t_idx = self.storage.active_tree_idx as usize;
        if let RawInput::PointerWheel { pos, delta } = input {
            return self.dispatch_wheel(pos, delta, now);
        }
        #[cfg(all(feature = "input-trace", feature = "multitouch", liuli_pointer))]
        let previous_pair = self.pair.clone();
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        let cancelled_gesture = if input == RawInput::CancelAll {
            let event = self.pair.cancel();
            self.pair.reset();
            Some(event)
        } else {
            None
        };
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        {
            use liuli_core::gestures::Delivery;
            let tree = self.storage.active_tree();
            let owner = match input {
                RawInput::PointerDown { pos, .. } => {
                    liuli_core::focus::hit_test_pointer_with_scope(tree, pos).and_then(
                        |(scope, mut slot)| loop {
                            let n = &tree.nodes[slot as usize];
                            if A::accepts_transform(&self.model, n.key) {
                                return Some(n.id(slot));
                            }
                            if slot == scope {
                                return None;
                            }
                            slot = tree.visual_parent_slot(slot)?;
                        },
                    )
                }
                _ => None,
            };
            match self.pair.feed(input, owner) {
                Delivery::Pass => {}
                Delivery::Consume => {
                    #[cfg(feature = "input-trace")]
                    {
                        self.input_receipt.recognizer = true;
                    }
                    if self.pair.has_second_contact() && self.storage.pointer.active_id().is_some()
                    {
                        self.take_over_for_pair(now, None)?;
                    }
                    return Ok(true);
                }
                Delivery::Gesture(id, gesture) => {
                    #[cfg(feature = "input-trace")]
                    {
                        self.input_receipt.recognizer = true;
                    }
                    let key = self.storage.trees[active_t_idx].nodes[id.slot() as usize].key;
                    if gesture.phase == liuli_core::input::GesturePhase::Begin {
                        return self.take_over_for_pair(now, Some((key, gesture)));
                    }
                    if let Some(msg) = A::on_transform(&self.model, key, gesture) {
                        if update_app::<A>(&mut self.model, msg, now) != Change::Unchanged {
                            self.commit_view_inner(now)?;
                        } else {
                            self.sync_animations(now, false);
                        }
                    }
                    return Ok(true);
                }
            }
        }
        // A single contact can still be tracked by the transform recognizer when
        // it passes the event on to primary routing and that transaction rolls back.
        #[cfg(all(feature = "input-trace", feature = "multitouch", liuli_pointer))]
        {
            self.input_receipt.recognizer = self.pair != previous_pair;
        }
        let mut tx = self.capture_fast_path_tx();
        let saved_pointer = tx.pointer;
        let saved_repeat = tx.repeat;
        let suppress_pointer_up_action = matches!(
            (input, saved_repeat.source),
            (RawInput::PointerUp { id, .. }, RepeatSource::Pointer)
                if id == saved_repeat.pointer_id && saved_repeat.fired_any
        );
        self.storage.cand_damage.clear();

        let _ = self.scroll.take_pending_view();
        if matches!(input, RawInput::PointerDown { .. }) && saved_pointer.active_id().is_none() {
            self.scroll.set_pressed_at(now);
        } else if matches!(input, RawInput::Nav(_)) && saved_pointer.active_id().is_none() {
            self.scroll.stop::<A>(&mut self.model);
        }
        #[cfg(not(liuli_pointer))]
        let mut no_pointer = PointerState::ZERO;
        let mut scroll_gesture = None;
        let (consumed, action, mut pointer_ev) = route_input_with_profile(
            &mut self.storage.trees[active_t_idx],
            &mut self.storage.focus,
            #[cfg(liuli_pointer)]
            &mut self.storage.pointer,
            #[cfg(not(liuli_pointer))]
            &mut no_pointer,
            &self.input_profile,
            input,
            self.screen,
            &mut self.storage.cand_damage,
            &mut tx.scroll_log,
            &mut scroll_gesture,
        );
        let tree = &self.storage.trees[active_t_idx];
        let interrupted_tap = if pointer_ev
            .is_some_and(|(_, ev)| ev.phase == liuli_core::input::PointerPhase::Cancel)
        {
            pointer_ev.take()
        } else if matches!(input, RawInput::PointerMove { .. })
            && pointer_ev.is_some_and(|(_, ev)| ev.phase == liuli_core::input::PointerPhase::Down)
        {
            saved_pointer
                .pointer_recipient(tree)
                .and_then(|(id, start)| {
                    build_pointer_cancel_event_with_threshold(
                        tree,
                        id,
                        start,
                        self.input_profile.drag_threshold_px,
                    )
                })
        } else {
            None
        };
        // Finish the old contact before its winner reads the model to handle Down or Begin.
        tx.notified = interrupted_tap.is_some();
        let cancel_rebuild = interrupted_tap
            .and_then(|event| pointer_message::<A>(&self.model, tree, event))
            .is_some_and(|msg| update_app::<A>(&mut self.model, msg, now) != Change::Unchanged);
        let pending_frame = self.view_pending;
        deliver_scroll_gesture(
            scroll_gesture,
            &mut self.storage.trees[active_t_idx],
            self.screen,
            &mut self.storage.cand_damage,
            &mut tx.scroll_log,
            |id, node, gesture| {
                let offset = self.scroll.input::<A>(
                    &mut self.model,
                    id,
                    node,
                    gesture,
                    now,
                    &mut tx.notified,
                );
                if !pending_frame {
                    return offset;
                }
                // End the existing drag at the logical offset. Only a successful
                // view commit can install that offset as hit-test geometry.
                if let Some((motion, _)) =
                    self.scroll.controller::<A>(&mut self.model, id, node.key)
                    && motion.observe_view_offset(node.scroll_y, offset).is_some()
                    && let Some(msg) = A::on_scroll(&self.model, node.key, offset)
                {
                    tx.notified = true;
                    update_app::<A>(&mut self.model, msg, now);
                }
                node.scroll_y
            },
        );
        let interrupt_at = match input {
            RawInput::PointerDown { id, .. }
                if self.storage.pointer_state().active_id() == Some(id) =>
            {
                self.storage.pointer_state().captured_slot()
            }
            RawInput::Nav(_) => self
                .storage
                .focus
                .focused_slot(&self.storage.trees[active_t_idx]),
            _ => None,
        };
        #[cfg(liuli_repeat)]
        let mut braked_moving_scroll = false;
        let cur_tree = &self.storage.trees[active_t_idx];
        if let Some(mut smask) = cur_tree.scroll_views.first().copied() {
            while let Some(idx) = smask.pop_first() {
                let node = &cur_tree.nodes[idx];
                if !node.occupied {
                    continue;
                }
                let interrupt = interrupt_at
                    .is_some_and(|slot| cur_tree.is_visual_descendant_of(slot, idx as u16));
                if (tx
                    .scroll_log
                    .prev_of(idx)
                    .is_some_and(|prev| prev != node.scroll_y)
                    || interrupt)
                    && let Some((controller, origin)) =
                        self.scroll
                            .controller::<A>(&mut self.model, node.id(idx as u16), node.key)
                {
                    #[cfg(liuli_repeat)]
                    if interrupt && controller.is_active() {
                        braked_moving_scroll = true;
                    }
                    if interrupt || controller.offset().saturating_add(origin) != node.scroll_y {
                        controller.set_offset(node.scroll_y - origin);
                    }
                }
            }
        }
        #[cfg(liuli_repeat)]
        let repeat_delay = u64::from(self.input_profile.repeat_delay_ms.max(1));
        #[cfg(liuli_repeat)]
        match input {
            RawInput::PointerDown { id, .. } => {
                if self.storage.pointer_state().active_id() == Some(id) {
                    let target_id = match self.storage.pointer_state().capture {
                        CaptureKind::Button(id)
                        | CaptureKind::ScrollCandidate { candidate: id, .. }
                        | CaptureKind::CustomPointer { id, .. } => Some(id),
                        #[cfg(feature = "interactions")]
                        CaptureKind::EdgePanCandidate {
                            candidate: Some(id),
                            ..
                        } => Some(id),
                        _ => None,
                    };
                    if let Some(tid) = target_id
                        && cur_tree.is_id_valid(tid)
                        && is_interactive_leaf_or_row(&cur_tree.nodes[tid.slot() as usize])
                        && (cur_tree.nodes[tid.slot() as usize].props.repeatable()
                            || cur_tree.nodes[tid.slot() as usize].props.long_press())
                        && !(braked_moving_scroll
                            && cur_tree.nodes[tid.slot() as usize].props.long_press()
                            && !cur_tree.nodes[tid.slot() as usize].props.repeatable())
                    {
                        self.storage.repeat = RepeatState {
                            source: RepeatSource::Pointer,
                            pointer_id: id,
                            hold_key: HoldKey::Activate,
                            fired_any: false,
                            target_id: tid,
                            key: cur_tree.nodes[tid.slot() as usize].key,
                            adjust_delta: 0,
                            next_fire_ms: now.saturating_add(repeat_delay),
                        };
                    } else {
                        self.storage.repeat.clear();
                    }
                }
            }
            RawInput::PointerHover { .. } => {}
            RawInput::PointerMove { id, pos } => {
                if self.storage.repeat.source == RepeatSource::Pointer
                    && self.storage.repeat.pointer_id == id
                {
                    let valid =
                        is_valid_repeat_target(
                            cur_tree,
                            &self.storage.focus,
                            self.storage.pointer_state(),
                            &self.storage.repeat,
                        ) && pointer_hits_id_in_scope(cur_tree, self.storage.repeat.target_id, pos);
                    if !valid {
                        self.storage.repeat.clear();
                    }
                }
            }
            RawInput::PointerUp { id, .. } | RawInput::PointerCancel { id } => {
                if self.storage.repeat.source == RepeatSource::Pointer
                    && self.storage.repeat.pointer_id == id
                {
                    self.storage.repeat.clear();
                }
            }
            RawInput::KeyDown(hold_key) if consumed => {
                self.storage.repeat.clear();
                if let Some(slot) = self.storage.focus.focused_slot(cur_tree) {
                    let n = &cur_tree.nodes[slot as usize];
                    match hold_key {
                        HoldKey::AdjustPrev | HoldKey::AdjustNext
                            if self.input_profile.auto_repeat_editable
                                && self.storage.focus.editing
                                && (n.props.is_linear_x() || n.props.editable()) =>
                        {
                            self.storage.repeat = RepeatState {
                                source: RepeatSource::Key,
                                pointer_id: liuli_core::input::PointerId(0),
                                hold_key,
                                fired_any: false,
                                target_id: n.id(slot),
                                key: n.key,
                                adjust_delta: if hold_key == HoldKey::AdjustNext {
                                    1
                                } else {
                                    -1
                                },
                                next_fire_ms: now.saturating_add(repeat_delay),
                            };
                        }
                        HoldKey::Activate
                            if is_interactive_leaf_or_row(n)
                                && (n.props.repeatable() || n.props.long_press()) =>
                        {
                            self.storage.repeat = RepeatState {
                                source: RepeatSource::Key,
                                pointer_id: liuli_core::input::PointerId(0),
                                hold_key,
                                fired_any: false,
                                target_id: n.id(slot),
                                key: n.key,
                                adjust_delta: 0,
                                next_fire_ms: now.saturating_add(repeat_delay),
                            };
                        }
                        _ => {}
                    }
                }
            }
            RawInput::KeyUp(hold_key) | RawInput::KeyCancel(hold_key) => {
                if self.storage.repeat.source == RepeatSource::Key
                    && self.storage.repeat.hold_key == hold_key
                {
                    self.storage.repeat.clear();
                }
            }
            RawInput::Nav(_) | RawInput::Back | RawInput::CancelAll => {
                self.storage.repeat.clear();
            }
            RawInput::KeyDown(_)
            | RawInput::Activate
            | RawInput::Adjust(_)
            | RawInput::PointerWheel { .. } => {}
        }

        if cur_tree.modal.is_none()
            && let Some(k) = self.storage.focus.focused_key()
            && !A::is_tab_key(k)
        {
            self.last_content_focus = Some(k);
        }
        let mut grab_rebuild = false;
        if liuli_core::capacity::MAX_ANIMATIONS != 0
            && let RawInput::PointerDown { id, .. } = input
            && self.storage.pointer_state().active_id() == Some(id)
            && !matches!(
                self.storage.pointer_state().capture,
                CaptureKind::ScrimDismiss(_)
            )
            && let Some(hit_s) = self.storage.pointer_state().captured_slot()
        {
            let tree_ref = &self.storage.trees[active_t_idx];
            let cand_damage = &mut self.storage.cand_damage;
            let screen = self.screen;
            A::animations(&mut self.model, &mut |anim_key, animation| {
                if let Some(anim_s) = tree_ref.find_slot_by_key(anim_key)
                    && tree_ref.is_visual_descendant_of(hit_s, anim_s)
                    && animation.grab(now)
                {
                    tx.notified = true;
                    if A::animation_paints_only(anim_key) {
                        cand_damage.add(tree_ref.screen_visible_rect(anim_s), screen);
                    } else {
                        grab_rebuild = true;
                    }
                }
            });
        }

        let effective_action = if suppress_pointer_up_action {
            None
        } else {
            action
        };
        let local_back = effective_action
            .filter(|act| {
                input == RawInput::Back
                    && !consumed
                    && act.kind == liuli_core::input::ActionKind::Dismiss
                    && cur_tree.modal.is_none()
            })
            .and_then(|_| {
                let mut cur = self.storage.focus.focused_slot(cur_tree);
                while let Some(s) = cur {
                    let node = &cur_tree.nodes[s as usize];
                    if let Some(msg) = A::local_back(&self.model, Some(node.key)) {
                        return Some(msg);
                    }
                    cur = node.parent.get_u16();
                }
                A::local_back(&self.model, None)
            });
        let mut had_local_damage = !self.storage.cand_damage.is_empty();
        let consumed = consumed || local_back.is_some();
        let message = local_back
            .or_else(|| effective_action.and_then(|act| A::on_action(&self.model, act)))
            .or_else(|| {
                pointer_ev.and_then(|event| pointer_message::<A>(&self.model, cur_tree, event))
            });
        tx.notified |= pointer_ev.is_some() || effective_action.is_some() || message.is_some();
        // Focus may reveal more than one nested viewport in a single input transaction.
        let mut rebuild = self.scroll.take_pending_view() || grab_rebuild || cancel_rebuild;
        #[cfg(all(feature = "multitouch", liuli_pointer))]
        if let Some(liuli_core::gestures::Delivery::Gesture(id, event)) = cancelled_gesture
            && let Some(node) = cur_tree.node_by_id(id)
        {
            tx.notified = true;
            if let Some(msg) = A::on_transform(&self.model, node.key, event) {
                rebuild |= update_app::<A>(&mut self.model, msg, now) != Change::Unchanged;
            }
        }
        let (scroll_slots, scroll_prevs) = tx.scroll_log.entries();
        for (&raw_slot, &prev_y) in scroll_slots.iter().zip(scroll_prevs) {
            let node = &self.storage.trees[active_t_idx].nodes[usize::from(raw_slot)];
            if node.occupied
                && prev_y != node.scroll_y
                && let Some(limit) = node.scroll_limit()
            {
                let (key, scroll_y, kind, rect, content_height) = (
                    node.key,
                    node.scroll_y,
                    node.kind,
                    node.layout_rect,
                    node.content_height,
                );
                if let Some(msg) = A::on_scroll(&self.model, key, scroll_y) {
                    tx.notified = true;
                    rebuild |= update_app::<A>(&mut self.model, msg, now) != Change::Unchanged;
                }
                if A::NESTED_SCROLL && self.scroll.active_key() != Some(key) {
                    tx.notified = true;
                    let (axis, viewport_extent) = match kind {
                        NodeKind::ScrollX | NodeKind::TabBar => {
                            (liuli_core::view::ScrollAxis::Horizontal, rect.w)
                        }
                        _ => (liuli_core::view::ScrollAxis::Vertical, rect.h),
                    };
                    rebuild |= observe_app_change::<A, _>(&mut self.model, |model| {
                        A::on_scroll_update(
                            model,
                            liuli_core::view::ScrollUpdate {
                                key,
                                axis,
                                offset: scroll_y,
                                max_offset: limit,
                                viewport_extent,
                                content_extent: content_height,
                                delta: scroll_y.saturating_sub(prev_y),
                                phase: liuli_core::focus::ScrollPhase::Move,
                            },
                            now,
                        )
                    }) != Change::Unchanged;
                }
            }
        }
        if let Some(change) = self.notify_focus_loss(self.active_page, tx.focus.focused_key(), now)
        {
            tx.notified = true;
            rebuild |= change != Change::Unchanged;
        }
        let mut change = Change::View;
        if let Some(msg) = message {
            let updated = update_app::<A>(&mut self.model, msg, now);
            if !rebuild {
                change = updated;
            }
            rebuild |= updated != Change::Unchanged;
        }
        if saved_pointer.active_id().is_some() && self.storage.pointer_state().active_id().is_none()
        {
            if liuli_core::capacity::MAX_ANIMATIONS != 0 {
                let tree_ref = &self.storage.trees[active_t_idx];
                let cand_damage = &mut self.storage.cand_damage;
                let screen = self.screen;
                A::animations(&mut self.model, &mut |anim_key, animation| {
                    if animation.release_grab(now) {
                        tx.notified = true;
                        if A::animation_paints_only(anim_key) {
                            if let Some(anim_s) = tree_ref.find_slot_by_key(anim_key) {
                                cand_damage.add(tree_ref.screen_visible_rect(anim_s), screen);
                                had_local_damage = true;
                            }
                        } else {
                            rebuild = true;
                            change = Change::View;
                        }
                    }
                });
            }
            if let CaptureKind::ScrollCandidate {
                scroll: Some(scroll_id),
                ..
            } = saved_pointer.capture
            {
                let tree_ref = &self.storage.trees[active_t_idx];
                if tree_ref.is_id_valid(scroll_id) {
                    let snode = &tree_ref.nodes[scroll_id.slot() as usize];
                    let snap = snode.props.scroll_policy().map_or(0, |p| p.snap_step);
                    if snap > 1
                        && let Some((controller, _)) =
                            self.scroll
                                .controller::<A>(&mut self.model, scroll_id, snode.key)
                        && !controller.is_active()
                    {
                        controller.release(now);
                    }
                }
            }
        }
        #[cfg(liuli_repeat)]
        if saved_repeat.source == RepeatSource::Key
            && saved_repeat.hold_key == HoldKey::Activate
            && !matches!(input, RawInput::KeyUp(HoldKey::Activate))
            && (self.storage.repeat.source != RepeatSource::Key
                || self.storage.repeat.target_id != saved_repeat.target_id)
            && self.storage.pointer_state().captured_id() != Some(saved_repeat.target_id)
            && self.storage.trees[active_t_idx].is_id_valid(saved_repeat.target_id)
        {
            let slot = saved_repeat.target_id.slot();
            if self.storage.trees[active_t_idx].nodes[slot as usize].pressed {
                self.storage.trees[active_t_idx].nodes[slot as usize].pressed = false;
                self.storage.cand_damage.add(
                    self.storage.trees[active_t_idx].screen_visible_rect(slot),
                    self.screen,
                );
                had_local_damage = true;
            }
        }
        // A failed view may still retain input even when it only changed focus,
        // a key hold or pointer capture. An actual rollback overrides this receipt.
        #[cfg(feature = "input-trace")]
        {
            self.input_receipt.primary = tx.notified
                || had_local_damage
                || tx.focus != self.storage.focus
                || tx.pointer != *self.storage.pointer_state()
                || tx.repeat != *self.storage.repeat_state();
        }
        if rebuild || self.view_pending {
            self.sync_toggle_anim_rects(active_t_idx);
            self.commit_input_view(&tx, now, had_local_damage, change)?;
            return Ok(consumed);
        }

        if had_local_damage {
            self.sync_toggle_anim_rects(active_t_idx);
            if let Err(err) = self.commit_commands(true, Some(now)) {
                self.recover_input_frame(&tx);
                return Err(TransactionError::Build(err));
            }
        }

        let (_anim_changed, anim_repaint) = self.sync_animations(now, false);
        if let Some(dirty) = anim_repaint {
            self.storage.cand_damage.add(dirty, self.screen);
            if let Err(err) = self.commit_commands(true, Some(now)) {
                self.view_pending = true;
                return Err(TransactionError::Build(err));
            }
        }
        #[cfg(feature = "page-transitions")]
        if self.has_committed_once
            && (self.transition.is_some() || A::transition(&self.model).is_some())
            && let Err(err) = self.sync_transition(now, Change::Unchanged)
        {
            self.view_pending = true;
            return Err(TransactionError::Build(err));
        }
        Ok(consumed)
    }

    #[inline]
    pub fn dispatch(
        &mut self,
        input: RawInput,
        now: InstantMs,
        dma_busy: bool,
    ) -> Result<bool, DispatchError<RawInput>> {
        match self.try_dispatch(input, now, dma_busy) {
            Ok(consumed) => Ok(consumed),
            Err(TransactionError::Busy(input)) => Err(DispatchError::Busy(input)),
            Err(TransactionError::WentBackwards) => Err(DispatchError::WentBackwards),
            Err(TransactionError::Build(_)) => Ok(false),
        }
    }

    pub fn try_message(
        &mut self,
        msg: A::Msg,
        now: InstantMs,
        dma_busy: bool,
    ) -> Result<(), TransactionError<A::Msg>> {
        if dma_busy || self.is_dma_busy() {
            return Err(TransactionError::Busy(msg));
        }
        if self.storage.clock.advance_to(now).is_err() {
            return Err(TransactionError::WentBackwards);
        }
        let change = update_app::<A>(&mut self.model, msg, now);
        if change != Change::Unchanged || self.view_pending {
            self.commit_model_view(now, change)?;
        } else {
            #[cfg(feature = "page-transitions")]
            if self.has_committed_once
                && (self.transition.is_some() || A::transition(&self.model).is_some())
            {
                self.sync_transition(now, Change::Unchanged)?;
            }
            self.sync_animations(now, false);
        }
        Ok(())
    }

    pub fn message(
        &mut self,
        msg: A::Msg,
        now: InstantMs,
        dma_busy: bool,
    ) -> Result<(), DispatchError<A::Msg>> {
        match self.try_message(msg, now, dma_busy) {
            Ok(()) => Ok(()),
            Err(TransactionError::Busy(msg)) => Err(DispatchError::Busy(msg)),
            Err(TransactionError::WentBackwards) => Err(DispatchError::WentBackwards),
            Err(TransactionError::Build(_)) => Ok(()),
        }
    }

    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    fn repaint_sampled_leaves(&mut self, keys: &[Key]) -> bool {
        #[cfg(feature = "replay-reference")]
        if self.full_rebuilds {
            return false;
        }
        if self.view_pending || self.property_layout.is_none() || A::OUTPUT_VIEW.is_none() {
            return false;
        }
        let tree = &self.storage.trees[usize::from(self.storage.active_tree_idx)];
        // Group caches and backdrop dependencies are updated by the complete emitter.
        if !tree.effects.is_empty() {
            return false;
        }
        let list = &self.storage.cmds[usize::from(self.storage.active_cmd_idx)];
        let focus =
            Self::paint_focus_info_for(tree, &self.storage.focus, self.storage.pointer_state());
        let paint = |key,
                     kind,
                     props: &liuli_core::view::StoredProps,
                     state,
                     canvas: &mut liuli_core::paint::WidgetCanvas<'_>| {
            if kind == NodeKind::Custom {
                A::paint_model(&self.model, key, props, canvas)?;
                Ok(liuli_core::paint::PaintOverride::Handled)
            } else {
                A::paint_override(&self.model, key, kind, props, state, canvas)
            }
        };
        let edits = liuli_core::paint::BehaviorEdits::new();
        #[cfg(liuli_output_animation_tail)]
        let tail = liuli_core::paint::AnimationTail::default();
        for &key in keys {
            let Some((index, slot)) = list.animation_binding(tree, key) else {
                return false;
            };
            let node = &tree.nodes[usize::from(slot)];
            if node.first_child.is_some() || !node.kind.supports_incremental_paint() {
                return false;
            }
            if list
                .stage_behavior(
                    &edits,
                    index,
                    slot,
                    tree,
                    node.props,
                    &self.storage.cand_anims,
                    focus,
                    &self.fonts,
                    Some((&paint, None)),
                    #[cfg(liuli_output_animation_tail)]
                    Some(&tail),
                )
                .is_err()
            {
                return false;
            }
        }
        let list = &mut self.storage.cmds[usize::from(self.storage.active_cmd_idx)];
        #[cfg(liuli_output_animation_tail)]
        tail.publish(edits, list);
        #[cfg(not(liuli_output_animation_tail))]
        edits.publish(list);
        self.storage.anims.copy_from(&self.storage.cand_anims);
        self.scene_version = self.scene_version.wrapping_add(1);
        self.flush_cand_damage();
        self.last_build_error = None;
        true
    }
    pub fn try_advance(
        &mut self,
        now: InstantMs,
        dma_busy: bool,
    ) -> Result<bool, TransactionError<()>> {
        self.storage.clock.advance_to(now)?;
        if dma_busy || self.is_dma_busy() {
            self.timer_pending_after_dma = true;
            return Ok(false);
        }
        self.timer_pending_after_dma = false;

        let mut any_change = false;
        let mut build_err: Option<BuildError> = None;
        let change = observe_app_change::<A, _>(&mut self.model, |model| A::on_timer(model, now));
        let (animation_change, repaint) = self.sync_animations(now, true);
        let change = change.merge(animation_change);
        if change != Change::Unchanged || repaint.is_some() {
            if change != Change::Unchanged || self.view_pending {
                let commit = if repaint.is_some() {
                    self.commit_view_inner(now)
                } else {
                    self.commit_model_view(now, change)
                };
                match commit {
                    Ok(()) => {
                        any_change = true;
                        if let Some(dirty) = repaint {
                            self.storage.damage.add(dirty, self.screen);
                            self.storage.trees[self.storage.active_tree_idx as usize]
                                .expand_effect_damage(&mut self.storage.damage, self.screen);
                        }
                    }
                    Err(err) => {
                        self.view_pending = true;
                        build_err = Some(err);
                    }
                }
            } else {
                self.storage.cand_damage.clear();
                if let Some(dirty) = repaint {
                    self.storage.cand_damage.add(dirty, self.screen);
                    self.storage.trees[self.storage.active_tree_idx as usize]
                        .expand_effect_damage(&mut self.storage.cand_damage, self.screen);
                }
                match self.commit_commands(true, Some(now)) {
                    Ok(()) => any_change = true,
                    Err(err) => {
                        self.view_pending = true;
                        build_err = Some(err);
                    }
                }
            }
        } else {
            #[cfg(feature = "page-transitions")]
            if self.has_committed_once
                && (self.transition.is_some() || A::transition(&self.model).is_some())
            {
                match self.sync_transition(now, Change::Unchanged) {
                    Ok(changed) => {
                        if changed {
                            any_change = true;
                        }
                    }
                    Err(err) => {
                        self.view_pending = true;
                        build_err = Some(err);
                    }
                }
            }
        }

        #[cfg(liuli_repeat)]
        if self.storage.repeat.is_active() && now >= self.storage.repeat.next_fire_ms {
            let active_t_idx = self.storage.active_tree_idx as usize;
            if !is_valid_repeat_target(
                &self.storage.trees[active_t_idx],
                &self.storage.focus,
                self.storage.pointer_state(),
                &self.storage.repeat,
            ) {
                self.storage.repeat.clear();
            } else {
                let prev_repeat = self.storage.repeat;
                let repeat_period = u64::from(self.input_profile.repeat_period_ms.max(1));
                let overdue =
                    1 + now.saturating_sub(self.storage.repeat.next_fire_ms) / repeat_period;
                let steps = overdue.min(MAX_REPEAT_STEPS_PER_ADVANCE as u64) as u16;
                self.storage.repeat.next_fire_ms = self
                    .storage
                    .repeat
                    .next_fire_ms
                    .saturating_add(overdue.saturating_mul(repeat_period));
                self.storage.repeat.fired_any = true;

                if self.storage.repeat.adjust_delta != 0 {
                    if let Some(slot) = self
                        .storage
                        .focus
                        .focused_slot(&self.storage.trees[active_t_idx])
                    {
                        let delta = self
                            .storage
                            .repeat
                            .adjust_delta
                            .saturating_mul(steps as i16);
                        let prev_val = self.storage.trees[active_t_idx].nodes[slot as usize]
                            .props
                            .value;
                        self.storage.cand_damage.clear();
                        let node = &self.storage.trees[active_t_idx].nodes[slot as usize];
                        let is_ranged = node.props.is_linear_x()
                            || (node.props.editable() && node.props.ranged_value());
                        let act_opt = if is_ranged {
                            let (_, act) = adjust_slider_by_steps_pub(
                                &mut self.storage.trees[active_t_idx],
                                slot,
                                delta,
                                self.input_profile.wrap_ranged_at_bounds,
                                &mut self.storage.cand_damage,
                                self.screen,
                            );
                            act
                        } else {
                            let node = &self.storage.trees[active_t_idx].nodes[slot as usize];
                            let act_key = node.key;
                            self.storage.cand_damage.add(
                                self.storage.trees[active_t_idx].screen_visible_rect(slot),
                                self.screen,
                            );
                            Some(UiAction {
                                key: act_key,
                                kind: ActionKind::Adjust(delta),
                            })
                        };
                        if let Some(act) = act_opt
                            && let Some(msg) = A::on_action(&self.model, act)
                            && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
                        {
                            let was_empty = self.storage.cand_damage.is_empty();
                            match self.commit_view_preserving_cand_damage(now) {
                                Ok(()) => any_change = true,
                                Err(err) => {
                                    if !was_empty && self.commit_commands(true, Some(now)).is_err()
                                    {
                                        self.storage.trees[active_t_idx].nodes[slot as usize]
                                            .props
                                            .value = prev_val;
                                        self.storage.repeat = prev_repeat;
                                    }
                                    if build_err.is_none() {
                                        build_err = Some(err);
                                    }
                                }
                            }
                        } else if !self.storage.cand_damage.is_empty() {
                            if let Err(err) = self.commit_commands(true, Some(now)) {
                                self.storage.trees[active_t_idx].nodes[slot as usize]
                                    .props
                                    .value = prev_val;
                                self.storage.repeat = prev_repeat;
                                if build_err.is_none() {
                                    build_err = Some(err);
                                }
                            } else {
                                any_change = true;
                            }
                        }
                    }
                } else {
                    let target_slot = self.storage.repeat.target_id.slot() as usize;
                    let target_props = &self.storage.trees[active_t_idx].nodes[target_slot].props;
                    let is_hold = target_props.long_press() && !target_props.repeatable();
                    let act = UiAction {
                        key: self.storage.repeat.key,
                        kind: if is_hold {
                            ActionKind::LongPress
                        } else {
                            ActionKind::Activate
                        },
                    };
                    let mut view_dirty = false;
                    let mut hold_cancel: Option<(Key, liuli_core::input::PointerEvent)> = None;
                    if is_hold {
                        let is_ptr = self.storage.repeat.source == RepeatSource::Pointer;
                        let prev_pointer = *self.storage.pointer_state();
                        if is_ptr {
                            let tree = &self.storage.trees[active_t_idx];
                            hold_cancel =
                                prev_pointer
                                    .pointer_recipient(tree)
                                    .and_then(|(id, start)| {
                                        build_pointer_cancel_event_with_threshold(
                                            tree,
                                            id,
                                            start,
                                            self.input_profile.drag_threshold_px,
                                        )
                                    });
                        }
                        self.storage.cand_damage.clear();
                        let vis = self.storage.trees[active_t_idx]
                            .screen_visible_rect(target_slot as u16);
                        let was_pressed =
                            self.storage.trees[active_t_idx].nodes[target_slot].pressed;
                        self.storage.trees[active_t_idx].nodes[target_slot].pressed = false;
                        if is_ptr || was_pressed {
                            self.storage.cand_damage.add(vis, self.screen);
                        }
                        #[cfg(liuli_pointer)]
                        if is_ptr {
                            self.storage.pointer.capture = CaptureKind::None;
                        }
                        self.storage.repeat.clear();
                        if is_ptr || was_pressed {
                            if let Err(err) = self.commit_commands(true, Some(now)) {
                                self.storage.trees[active_t_idx].nodes[target_slot].pressed =
                                    was_pressed;
                                if is_ptr {
                                    self.storage.set_pointer(prev_pointer);
                                }
                                self.storage.set_repeat(prev_repeat);
                                return Err(TransactionError::Build(err));
                            }
                            any_change = true;
                        }
                    }
                    if let Some(event) = hold_cancel
                        && let Some(msg) = pointer_message::<A>(
                            &self.model,
                            &self.storage.trees[active_t_idx],
                            event,
                        )
                        && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
                    {
                        view_dirty = true;
                    }
                    for _ in 0..if is_hold { 1 } else { steps } {
                        if let Some(msg) = A::on_action(&self.model, act)
                            && update_app::<A>(&mut self.model, msg, now) != Change::Unchanged
                        {
                            view_dirty = true;
                        }
                    }
                    if view_dirty {
                        match self.commit_view_inner(now) {
                            Ok(()) => any_change = true,
                            Err(err) => {
                                if build_err.is_none() {
                                    build_err = Some(err);
                                }
                            }
                        }
                    }
                }
            }
            if !self.view_pending {
                self.sync_animations(now, false);
            }
        }

        if !self.storage.anims.has_active() {
            return build_err.map_or(Ok(any_change), |err| Err(TransactionError::Build(err)));
        }
        self.storage.cand_anims.copy_from(&self.storage.anims);
        self.storage.cand_damage.clear();
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        let mut owners = [Key(0); liuli_core::capacity::MAX_ANIMATIONS];
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        let mut owner_count = 0;
        let anim_changed = self
            .storage
            .cand_anims
            .advance_tracks(now, |_key, _prop, dirty| {
                self.storage.cand_damage.add(dirty, self.screen);
                #[cfg(all(feature = "output-routing", liuli_output_widget))]
                if !owners[..owner_count].contains(&_key) {
                    owners[owner_count] = _key;
                    owner_count += 1;
                }
            });
        if anim_changed {
            #[cfg(all(feature = "output-routing", liuli_output_widget))]
            let local = self.repaint_sampled_leaves(&owners[..owner_count]);
            #[cfg(not(all(feature = "output-routing", liuli_output_widget)))]
            let local = false;
            if !local {
                self.commit_commands(false, None)
                    .map_err(TransactionError::Build)?;
            }
            any_change = true;
        } else {
            // Quantized and stepped curves may sample the same value for many frames.
            self.storage.anims.copy_from(&self.storage.cand_anims);
        }

        if let Some(err) = build_err {
            return Err(TransactionError::Build(err));
        }

        Ok(any_change)
    }

    pub fn advance(&mut self, now: InstantMs, dma_busy: bool) -> Result<bool, TimeError> {
        match self.try_advance(now, dma_busy) {
            Ok(changed) => Ok(changed),
            Err(TransactionError::WentBackwards) => Err(TimeError::WentBackwards),
            Err(TransactionError::Build(_)) => Ok(!self.storage.damage.is_empty()),
            Err(TransactionError::Busy(())) => Ok(false),
        }
    }

    pub fn next_wakeup(&self, now: InstantMs, dma_busy: bool) -> NextWakeup {
        if dma_busy || self.is_dma_busy() {
            return NextWakeup::OnEvent;
        }
        if self.timer_pending_after_dma || !self.storage.damage.is_empty() {
            return NextWakeup::Now;
        }
        let anim_wake = self.storage.anims.next_wakeup(now);
        let repeat_wake = self.storage.repeat_state().next_wakeup(now);
        let app_wake = match A::next_deadline(&self.model, now) {
            Some(t) if t <= now => NextWakeup::Now,
            Some(t) => NextWakeup::At(t),
            None => NextWakeup::OnEvent,
        };
        let managed = match self
            .animation_wake
            .first()
            .copied()
            .unwrap_or(NextWakeup::OnEvent)
        {
            NextWakeup::At(due) if due <= now => NextWakeup::Now,
            wake => wake,
        };
        anim_wake
            .earlier(repeat_wake)
            .earlier(app_wake)
            .earlier(managed)
    }

    /// Advances timers, key/pointer repeats, and built-in animations for the current frame.
    #[inline]
    pub fn tick(&mut self, now: InstantMs) -> Result<bool, TransactionError<()>> {
        self.try_advance(now, false)
    }

    /// Dispatches a raw hardware input event under the active monotonic clock.
    #[inline(always)]
    pub fn handle_input(
        &mut self,
        input: RawInput,
        now: InstantMs,
    ) -> Result<bool, TransactionError<RawInput>> {
        self.try_dispatch(input, now, false)
    }

    /// Delivers a typed application message to `App::update`.
    #[inline]
    pub fn send(&mut self, msg: A::Msg, now: InstantMs) -> Result<(), TransactionError<A::Msg>> {
        self.try_message(msg, now, false)
    }

    /// Computes when the platform event loop next needs to wake up.
    #[inline]
    pub fn wakeup(&self, now: InstantMs) -> NextWakeup {
        self.next_wakeup(now, false)
    }

    /// Presents damaged bands into any bus-agnostic [`DisplaySink`].
    ///
    /// Works identically for XIP [`FontSet`], [`StreamingFont`], and [`HybridFontSet`].
    pub fn present<S: DisplaySink + ?Sized>(
        &mut self,
        sink: &mut S,
        scratch: &mut [u16],
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, F::Error>> {
        self.present_with_accel(sink, scratch, &mut liuli_render::SoftAccel)
    }

    /// Presents damaged bands into any bus-agnostic [`DisplaySink`] using an injected [`FontProvider`].
    pub fn present_with_font<S: DisplaySink + ?Sized, P: liuli_text::FontProvider>(
        &mut self,
        sink: &mut S,
        scratch: &mut [u16],
        fonts: &P,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, P::Error>> {
        self.present_with_font_accel(sink, scratch, fonts, &mut liuli_render::SoftAccel)
    }

    /// Presents damaged bands with an injected [`FontProvider`] and [`DrawAccel`].
    fn sync_font_layer_cache(&mut self, external: bool) {
        if self.used_external_font != external || external {
            self.used_external_font = external;
            #[cfg(feature = "layers")]
            {
                for cmd in &mut self.storage.cmds {
                    if let Some(layers) = cmd.layers.as_mut() {
                        for layer in layers {
                            layer.group.get_mut().ready = false;
                            layer.retained = Rect::ZERO;
                            layer.backdrop.get_mut().clear = None;
                        }
                    }
                }
            }
        }
    }

    pub fn present_with_font_accel<S: DisplaySink + ?Sized, P: liuli_text::FontProvider>(
        &mut self,
        sink: &mut S,
        scratch: &mut [u16],
        fonts: &P,
        accel: &mut impl liuli_render::DrawAccel,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, P::Error>> {
        if self.is_dma_busy() {
            return Err(PresentError::DmaBusy.into());
        }
        self.sync_font_layer_cache(true);
        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );

        let (status, mut m) = liuli_render::sync::present_frame_sink_with_accel(
            sink,
            scratch,
            self.screen,
            self.band_height,
            &frame,
            &mut self.storage.damage,
            fonts,
            #[cfg(feature = "platform-blend")]
            self.blend,
            #[cfg(not(feature = "platform-blend"))]
            liuli_render::raster::blend_solid,
            accel,
        )?;
        self.record_present_metrics(status, &mut m);
        Ok(status)
    }

    pub fn present_with_accel<S: DisplaySink + ?Sized>(
        &mut self,
        sink: &mut S,
        scratch: &mut [u16],
        accel: &mut impl liuli_render::DrawAccel,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, F::Error>> {
        if self.is_dma_busy() {
            return Err(PresentError::DmaBusy.into());
        }
        self.sync_font_layer_cache(false);
        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );

        let (status, mut m) = liuli_render::sync::present_frame_sink_with_accel(
            sink,
            scratch,
            self.screen,
            self.band_height,
            &frame,
            &mut self.storage.damage,
            &self.fonts,
            #[cfg(feature = "platform-blend")]
            self.blend,
            #[cfg(not(feature = "platform-blend"))]
            liuli_render::raster::blend_solid,
            accel,
        )?;
        self.record_present_metrics(status, &mut m);
        Ok(status)
    }

    /// Borrows `&self.fonts` alongside a single-use [`PresentContext`] so callers
    /// can wrap `&F` in a transient `FontProvider` adapter without requiring `F: Copy`.
    pub fn present_scoped<E, R>(
        &mut self,
        f: impl FnOnce(&F, PresentContext<'_>) -> Result<(PresentStatus, FrameMetrics, R), E>,
    ) -> Result<Result<(PresentStatus, R), E>, PresentError<core::convert::Infallible>> {
        if self.is_dma_busy() {
            return Err(PresentError::DmaBusy);
        }
        self.sync_font_layer_cache(false);
        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );
        let ctx = PresentContext {
            screen: self.screen,
            band_height: self.band_height,
            frame,
            damage: &mut self.storage.damage,
            #[cfg(feature = "platform-blend")]
            blend: self.blend,
        };
        match f(&self.fonts, ctx) {
            Ok((status, mut metrics, out)) => {
                self.record_present_metrics(status, &mut metrics);
                Ok(Ok((status, out)))
            }
            Err(err) => Ok(Err(err)),
        }
    }

    pub fn present_sync_with_font<T, Fin, P: liuli_text::FontProvider>(
        &mut self,
        target: &mut T,
        scratch: &mut [u16],
        finish: Fin,
        fonts: &P,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<T::Error, P::Error>>
    where
        T: DrawTarget<Color = Rgb565>,
        Fin: FnMut(&mut T) -> Result<(), T::Error>,
    {
        if self.is_dma_busy() {
            return Err(PresentError::DmaBusy.into());
        }
        self.sync_font_layer_cache(true);
        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );

        let (status, mut m) = liuli_render::sync::present_frame_sync_with_provider(
            target,
            scratch,
            self.screen,
            self.band_height,
            &frame,
            &mut self.storage.damage,
            fonts,
            finish,
            #[cfg(feature = "platform-blend")]
            self.blend,
            #[cfg(not(feature = "platform-blend"))]
            liuli_render::raster::blend_solid,
        )?;
        self.record_present_metrics(status, &mut m);
        Ok(status)
    }

    /// Presents damaged bands synchronously to any [`DrawTarget`] using the engine's generic [`FontProvider`].
    pub fn present_sync_provider<T: DrawTarget<Color = Rgb565>>(
        &mut self,
        target: &mut T,
        scratch: &mut [u16],
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<T::Error, F::Error>> {
        self.present_sync_with_provider(target, scratch, |_| Ok(()))
    }

    pub fn present_sync_with_provider<T, Fin>(
        &mut self,
        target: &mut T,
        scratch: &mut [u16],
        finish: Fin,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<T::Error, F::Error>>
    where
        T: DrawTarget<Color = Rgb565>,
        Fin: FnMut(&mut T) -> Result<(), T::Error>,
    {
        if self.is_dma_busy() {
            return Err(PresentError::DmaBusy.into());
        }
        self.sync_font_layer_cache(false);
        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );

        let (status, mut m) = liuli_render::sync::present_frame_sync_with_provider(
            target,
            scratch,
            self.screen,
            self.band_height,
            &frame,
            &mut self.storage.damage,
            &self.fonts,
            finish,
            #[cfg(feature = "platform-blend")]
            self.blend,
            #[cfg(not(feature = "platform-blend"))]
            liuli_render::raster::blend_solid,
        )?;
        self.record_present_metrics(status, &mut m);
        Ok(status)
    }

    #[cfg(liuli_dma)]
    pub fn poll_dma_with_provider<'a, S>(
        &mut self,
        dma: &mut DmaCoordinator<'a>,
        sink: &mut S,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, F::Error>>
    where
        S: DmaSink<'a>,
    {
        self.poll_dma_with_accel(dma, sink, &mut liuli_render::SoftAccel)
    }
    #[cfg(liuli_dma)]
    pub fn poll_dma_with_accel<'a, S>(
        &mut self,
        dma: &mut DmaCoordinator<'a>,
        sink: &mut S,
        accel: &mut impl liuli_render::DrawAccel,
    ) -> Result<PresentStatus, liuli_render::sync::FrameError<S::Error, F::Error>>
    where
        S: DmaSink<'a>,
    {
        if let Some(lock) = self.active_dma {
            if !dma.is_active()
                || dma.session_token() != lock.session_token
                || dma.frame_id() != lock.frame_id
                || self.scene_version != lock.scene_version
            {
                return Err(PresentError::DmaBusy.into());
            }
        } else {
            if dma.is_active() {
                return Err(PresentError::DmaBusy.into());
            }
            if dma.is_faulted() {
                return Err(PresentError::DmaFaulted.into());
            }
            if !self.storage.damage.is_empty() {
                self.sync_font_layer_cache(false);
                let token = self.next_dma_session;
                self.next_dma_session = self.next_dma_session.wrapping_add(1).max(1);
                dma.begin_frame_draining(
                    &mut self.storage.damage,
                    self.screen,
                    self.band_height,
                    token,
                    sink.present_cost(),
                )?;
                self.active_dma = Some(ActiveDma {
                    session_token: token,
                    frame_id: dma.frame_id(),
                    scene_version: self.scene_version,
                });
            }
        }

        let frame = build_render_frame(
            &self.storage.cmds,
            &self.storage.trees,
            self.storage.active_tree_idx,
            self.storage.active_cmd_idx,
            #[cfg(feature = "page-transitions")]
            self.transition.as_ref(),
        );

        let step_res =
            dma.step_frame_with_accel(sink, &frame, &mut self.storage.damage, &self.fonts, accel);
        if !dma.is_active() {
            self.active_dma = None;
        }
        let (status, mut m) = step_res?;
        self.record_present_metrics(status, &mut m);
        Ok(status)
    }

    #[cfg(feature = "page-transitions")]
    fn transition_stage_rect(&self) -> Rect {
        let sr = self.storage.cmds[self.storage.active_cmd_idx as usize].stage_rect;
        if sr.is_empty() { self.screen } else { sr }
    }

    #[cfg(feature = "page-transitions")]
    fn tree_has_custom_paint(tree: &RetainedTree) -> bool {
        let mut mask = tree.occupied_mask;
        while let Some(idx) = mask.pop_first() {
            let n = &tree.nodes[idx];
            if n.uses_model_callbacks() || tree.part_styles.get(idx).has_painter() {
                return true;
            }
        }
        false
    }

    #[cfg(feature = "page-transitions")]
    fn draft_sources_mask(&self, tree: &RetainedTree) -> u32 {
        #[cfg(feature = "output-routing")]
        if A::OUTPUT_VIEW.is_some() {
            let draft = &self.storage.draft;
            if draft.property_count > 0 {
                let mut mask = 0u32;
                for i in 0..draft.property_count {
                    if let Some(program) = draft.output_program(i) {
                        mask |= program.sources();
                    }
                }
                let mut occ = tree.occupied_mask;
                while let Some(idx) = occ.pop_first() {
                    let n = &tree.nodes[idx];
                    if n.uses_model_callbacks() {
                        mask |= A::custom_view_sources(&self.model, n.key);
                    }
                }
                return mask;
            }
        }
        let _ = tree;
        u32::MAX
    }

    #[cfg(feature = "page-transitions")]
    fn scan_existing_slot(
        &self,
        token: liuli_core::view::PageToken,
        tree_idx: u8,
        cmd_idx: u8,
    ) -> TransitionSlot {
        let tree = &self.storage.trees[tree_idx as usize];
        let has_custom_paint = Self::tree_has_custom_paint(tree);
        let sources_mask = if self.property_layout.is_some() {
            self.draft_sources_mask(tree)
        } else {
            u32::MAX
        };
        TransitionSlot {
            token,
            tree_idx,
            cmd_idx,
            sources_mask,
            has_custom_paint,
        }
    }

    #[cfg(feature = "page-transitions")]
    #[inline(never)]
    fn build_and_emit_transition_slot(
        &mut self,
        token: liuli_core::view::PageToken,
        tree_idx: usize,
        cmd_idx: usize,
        is_primary: bool,
        now: InstantMs,
    ) -> Result<TransitionSlot, BuildError> {
        let line_height = |font| TextMeasurer::line_height(&self.fonts, font);
        let mut vb = ViewBuilder::new(
            &mut self.storage.draft,
            &mut self.storage.trees[tree_idx].pools,
        )
        .with_viewport(self.screen.size())
        .with_font_line_height(&line_height);
        let build_res = if let Some(res) = A::build_page(&self.model, token, &mut vb) {
            res
        } else {
            use liuli_core::scene::Scene;
            A::view(&self.model).build(&mut vb)
        };
        if let Err(err) = build_res {
            self.build_key = vb.operation_key();
            return Err(err);
        }
        let op_key = vb.operation_key();
        if let Err(err) = vb.finish() {
            self.build_key = op_key;
            return Err(err);
        }
        self.storage.draft.invalidate_text_measure = self.invalidate_fonts_pending;

        // A spare tree can still contain the previous frame of a different page.
        // Preserve interaction and scroll state only when rebuilding its live owner.
        let same_page = if let Some(session) = self.transition {
            [session.underlay, session.overlay]
                .iter()
                .any(|slot| usize::from(slot.tree_idx) == tree_idx && slot.token == token)
        } else {
            usize::from(self.storage.active_tree_idx) == tree_idx && self.active_page_token == token
        };
        if !same_page {
            self.storage.trees[tree_idx].reset_nodes_preserving_pools();
        }
        let measured = liuli_core::reconcile::reconcile_in_place(
            &self.storage.draft,
            &mut self.storage.trees[tree_idx],
            self.screen,
            &AppMeasure::<A, F>(&self.fonts, &self.model),
        )?;
        #[cfg(liuli_metrics)]
        {
            self.pending_measured_nodes = self.pending_measured_nodes.saturating_add(measured);
            self.last_metrics.measured_nodes = self.pending_measured_nodes;
        }
        #[cfg(not(liuli_metrics))]
        let _ = measured;

        let has_custom_paint = Self::tree_has_custom_paint(&self.storage.trees[tree_idx]);
        let sources_mask = self.draft_sources_mask(&self.storage.trees[tree_idx]);

        let focus_info = if is_primary {
            let tree = &self.storage.trees[tree_idx];
            let fi =
                Self::paint_focus_info_for(tree, &self.storage.focus, self.storage.pointer_state());
            let capture = self.storage.pointer_state().capture;
            tree.sync_style_motion(
                &mut self.storage.anims,
                now,
                fi.focused_slot.filter(|_| fi.ring_visible),
                capture,
            );
            tree.sync_press_depth(&mut self.storage.anims, now);
            fi
        } else {
            PaintFocusInfo::default()
        };

        let tree = &self.storage.trees[tree_idx];
        #[cfg(feature = "layers")]
        let emit_res = Self::emit_scene_commands(
            &self.fonts,
            &self.model,
            self.screen,
            tree,
            &self.storage.anims,
            focus_info,
            &mut self.storage.cmds[cmd_idx],
        )
        .map_err(|err| (self.storage.cmds[cmd_idx].effect_error_key, err));
        #[cfg(not(feature = "layers"))]
        let emit_res = Self::preflight_and_emit(
            &self.fonts,
            &self.model,
            self.screen,
            tree,
            &self.storage.anims,
            focus_info,
            &mut self.storage.cmds[cmd_idx],
            true,
        );
        if let Err((err_key, err)) = emit_res {
            self.build_key = err_key;
            return Err(err);
        }
        if is_primary {
            self.storage.trees[tree_idx]
                .accept_style_targets(focus_info.focused_slot.filter(|_| focus_info.ring_visible));
            #[cfg(feature = "inspector")]
            if let Some(i) = self.storage.draft.inspection.as_mut() {
                i.commit();
            }
        }
        Ok(TransitionSlot {
            token,
            tree_idx: tree_idx as u8,
            cmd_idx: cmd_idx as u8,
            sources_mask,
            has_custom_paint,
        })
    }

    #[cfg(feature = "page-transitions")]
    fn switch_primary_slot_state(
        &mut self,
        new_tree_idx: u8,
        new_cmd_idx: u8,
        new_token: liuli_core::view::PageToken,
        notify_page_commit: bool,
    ) {
        let old_tree_idx = self.storage.active_tree_idx;
        let old_page = self.active_page;
        let new_page = A::page_id(&self.model);
        let page_switched = old_page != new_page;
        let (saved_focus, saved_scroll_key, saved_scroll_y) = if notify_page_commit && page_switched
        {
            let old_tree = &self.storage.trees[old_tree_idx as usize];
            let f_key = self
                .storage
                .focus
                .focused_key()
                .filter(|&k| old_tree.modal.is_none() && !A::is_tab_key(k))
                .or(self.last_content_focus);
            let scroll = A::page_restore(&self.model, old_page)
                .scroll_key
                .and_then(|key| old_tree.node_by_key(key))
                .filter(|n| n.scroll_limit().is_some())
                .or_else(|| {
                    old_tree
                        .nodes
                        .iter()
                        .find(|n| n.occupied && n.scroll_limit().is_some())
                });
            (
                f_key,
                scroll.map(|n| n.key),
                scroll.map_or(0, |n| n.scroll_y),
            )
        } else {
            (None, None, 0)
        };

        if old_tree_idx != new_tree_idx {
            let mut tmp_dmg = DamageSet::new();
            #[cfg(liuli_pointer)]
            self.storage.pointer.clear(
                &mut self.storage.trees[old_tree_idx as usize],
                &mut tmp_dmg,
                self.screen,
            );
            #[cfg(liuli_repeat)]
            self.storage.repeat.clear();
            self.storage.focus.editing = false;
            self.storage.focus.edit_segment = 0;
            if page_switched {
                self.storage.focus.set_focused_key(None);
                self.storage.focus.clear_modal_trigger();
            }
        }

        self.storage.active_tree_idx = new_tree_idx;
        self.storage.active_cmd_idx = new_cmd_idx;
        self.active_page_token = new_token;
        self.active_page = new_page;

        if page_switched {
            let new_tree = &mut self.storage.trees[new_tree_idx as usize];
            let restore = A::page_restore(&self.model, new_page);
            if let Some(sk) = restore.scroll_key
                && let Some(scroll_slot) = new_tree.find_slot_by_key(sk)
                && matches!(
                    new_tree.nodes[scroll_slot as usize].kind,
                    NodeKind::ScrollY | NodeKind::ScrollX
                )
            {
                let limit = new_tree.nodes[scroll_slot as usize]
                    .scroll_limit()
                    .unwrap_or(0);
                new_tree.nodes[scroll_slot as usize].scroll_y = restore.scroll_y.clamp(0, limit);
                let mut tmp_dmg = DamageSet::new();
                relayout_scroll_subtree_with_damage(
                    new_tree,
                    scroll_slot,
                    self.screen,
                    &mut tmp_dmg,
                );
            }
            if self.input_profile.focus_nav {
                self.storage.focus.ensure_valid(new_tree);
            } else {
                self.storage.focus.prune_invalid_without_alloc(new_tree);
            }
            if notify_page_commit {
                A::on_page_committed(
                    &mut self.model,
                    old_page,
                    saved_focus,
                    saved_scroll_key,
                    saved_scroll_y,
                );
            }
        }
    }

    #[cfg(feature = "page-transitions")]
    fn sync_transition(&mut self, now: InstantMs, change: Change) -> Result<bool, BuildError> {
        let desired = A::transition(&self.model);
        let cur_page = A::current_page(&self.model);

        match (self.transition, desired) {
            (None, None) => Ok(false),
            (None, Some(tr)) if tr.underlay == tr.overlay => {
                if change != Change::Unchanged || self.view_pending {
                    self.commit_view_once(now, change)?;
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            (None, Some(tr)) => {
                let active_t = self.storage.active_tree_idx;
                let active_c = self.storage.active_cmd_idx;
                let other_t = 1 - active_t;
                let other_c = 1 - active_c;
                let overlay_is_primary = cur_page != tr.underlay;

                let (underlay, overlay) = if self.active_page_token == tr.underlay
                    && !self.invalidate_fonts_pending
                    && !self.view_pending
                {
                    let u = self.scan_existing_slot(tr.underlay, active_t, active_c);
                    let o = self.build_and_emit_transition_slot(
                        tr.overlay,
                        other_t as usize,
                        other_c as usize,
                        overlay_is_primary,
                        now,
                    )?;
                    (u, o)
                } else if self.active_page_token == tr.overlay
                    && !self.invalidate_fonts_pending
                    && !self.view_pending
                {
                    let o = self.scan_existing_slot(tr.overlay, active_t, active_c);
                    let u = self.build_and_emit_transition_slot(
                        tr.underlay,
                        other_t as usize,
                        other_c as usize,
                        !overlay_is_primary,
                        now,
                    )?;
                    (u, o)
                } else {
                    let u = self.build_and_emit_transition_slot(
                        tr.underlay,
                        0,
                        0,
                        !overlay_is_primary,
                        now,
                    )?;
                    let o = self.build_and_emit_transition_slot(
                        tr.overlay,
                        1,
                        1,
                        overlay_is_primary,
                        now,
                    )?;
                    (u, o)
                };

                let primary = if overlay_is_primary {
                    overlay
                } else {
                    underlay
                };
                let primary_switched = self.storage.active_tree_idx != primary.tree_idx;
                self.switch_primary_slot_state(
                    primary.tree_idx,
                    primary.cmd_idx,
                    primary.token,
                    false,
                );
                self.property_layout = None;
                self.invalidate_fonts_pending = false;
                self.view_pending = false;
                self.last_build_error = None;
                self.transition = Some(TransitionSession {
                    underlay,
                    overlay,
                    overlay_is_primary,
                    style: tr.style,
                    progress_permille: tr.progress_permille,
                    live_underlay: tr.live_underlay,
                });
                if primary_switched {
                    self.storage.damage.mark_full_screen(self.screen);
                } else {
                    let stage = self.transition_stage_rect();
                    self.storage.damage.add(stage, self.screen);
                }
                self.scene_version = self.scene_version.wrapping_add(1);
                Ok(true)
            }
            (Some(mut session), Some(tr))
                if tr.underlay == session.underlay.token && tr.overlay == session.overlay.token =>
            {
                let new_overlay_primary = cur_page != tr.underlay;
                let mut primary_switched = false;
                if new_overlay_primary != session.overlay_is_primary {
                    session.overlay_is_primary = new_overlay_primary;
                    let p = if new_overlay_primary {
                        session.overlay
                    } else {
                        session.underlay
                    };
                    self.switch_primary_slot_state(p.tree_idx, p.cmd_idx, p.token, false);
                    primary_switched = true;
                }

                let mut rebuilt_any = false;
                let mut visual_changed = primary_switched
                    || tr.style != session.style
                    || tr.progress_permille != session.progress_permille
                    || tr.live_underlay != session.live_underlay;

                let force_all = self.view_pending || self.invalidate_fonts_pending;
                let dirty_mask = if force_all {
                    u32::MAX
                } else {
                    match change {
                        Change::Unchanged => 0,
                        #[cfg(feature = "output-routing")]
                        Change::Sources(bits) => bits,
                        _ => u32::MAX,
                    }
                };

                if dirty_mask != 0 {
                    let refresh_overlay = force_all
                        || dirty_mask == u32::MAX
                        || (dirty_mask & session.overlay.sources_mask) != 0
                        || session.overlay.has_custom_paint;
                    let refresh_underlay = tr.live_underlay
                        && (force_all
                            || dirty_mask == u32::MAX
                            || (dirty_mask & session.underlay.sources_mask) != 0
                            || session.underlay.has_custom_paint);

                    if refresh_overlay {
                        match self.build_and_emit_transition_slot(
                            session.overlay.token,
                            session.overlay.tree_idx as usize,
                            session.overlay.cmd_idx as usize,
                            session.overlay_is_primary,
                            now,
                        ) {
                            Ok(updated) => {
                                session.overlay = updated;
                                rebuilt_any = true;
                                visual_changed = true;
                            }
                            Err(err) => {
                                self.transition = None;
                                self.view_pending = true;
                                self.last_build_error = Some(err);
                                self.storage.damage.mark_full_screen(self.screen);
                                return Err(err);
                            }
                        }
                    }

                    if refresh_underlay {
                        match self.build_and_emit_transition_slot(
                            session.underlay.token,
                            session.underlay.tree_idx as usize,
                            session.underlay.cmd_idx as usize,
                            !session.overlay_is_primary,
                            now,
                        ) {
                            Ok(updated) => {
                                session.underlay = updated;
                                rebuilt_any = true;
                                visual_changed = true;
                            }
                            Err(err) => {
                                self.transition = None;
                                self.last_build_error = Some(err);
                                self.storage.damage.mark_full_screen(self.screen);
                                self.scene_version = self.scene_version.wrapping_add(1);
                                return Err(err);
                            }
                        }
                    }
                }

                session.style = tr.style;
                session.progress_permille = tr.progress_permille;
                session.live_underlay = tr.live_underlay;
                self.transition = Some(session);

                if self.invalidate_fonts_pending {
                    self.invalidate_fonts_pending = false;
                }
                if rebuilt_any || primary_switched {
                    self.storage.damage.mark_full_screen(self.screen);
                    self.scene_version = self.scene_version.wrapping_add(1);
                    self.view_pending = false;
                    self.last_build_error = None;
                } else if visual_changed {
                    let stage = self.transition_stage_rect();
                    self.storage.damage.add(stage, self.screen);
                    self.scene_version = self.scene_version.wrapping_add(1);
                }
                Ok(visual_changed)
            }
            (Some(session), Some(tr)) if tr.underlay != tr.overlay => {
                // Interrupted / retargeted mid-flight to a different page pair.
                let overlay_is_primary = cur_page != tr.underlay;
                let can_reuse = !self.invalidate_fonts_pending && !self.view_pending;
                let existing = [session.underlay, session.overlay];
                let reuse_u = can_reuse
                    .then(|| existing.iter().copied().find(|s| s.token == tr.underlay))
                    .flatten();
                let reuse_o = can_reuse
                    .then(|| existing.iter().copied().find(|s| s.token == tr.overlay))
                    .flatten();

                let (underlay, overlay) = match (reuse_u, reuse_o) {
                    (Some(u), Some(o)) => (u, o),
                    (Some(u), None) => {
                        let o = self.build_and_emit_transition_slot(
                            tr.overlay,
                            1 - u.tree_idx as usize,
                            1 - u.cmd_idx as usize,
                            overlay_is_primary,
                            now,
                        )?;
                        (u, o)
                    }
                    (None, Some(o)) => {
                        let u = self.build_and_emit_transition_slot(
                            tr.underlay,
                            1 - o.tree_idx as usize,
                            1 - o.cmd_idx as usize,
                            !overlay_is_primary,
                            now,
                        )?;
                        (u, o)
                    }
                    (None, None) => {
                        let u = self.build_and_emit_transition_slot(
                            tr.underlay,
                            0,
                            0,
                            !overlay_is_primary,
                            now,
                        )?;
                        let o = self.build_and_emit_transition_slot(
                            tr.overlay,
                            1,
                            1,
                            overlay_is_primary,
                            now,
                        )?;
                        (u, o)
                    }
                };

                let primary = if overlay_is_primary {
                    overlay
                } else {
                    underlay
                };
                self.switch_primary_slot_state(
                    primary.tree_idx,
                    primary.cmd_idx,
                    primary.token,
                    false,
                );
                self.property_layout = None;
                self.invalidate_fonts_pending = false;
                self.view_pending = false;
                self.last_build_error = None;
                self.transition = Some(TransitionSession {
                    underlay,
                    overlay,
                    overlay_is_primary,
                    style: tr.style,
                    progress_permille: tr.progress_permille,
                    live_underlay: tr.live_underlay,
                });
                self.storage.damage.mark_full_screen(self.screen);
                self.scene_version = self.scene_version.wrapping_add(1);
                Ok(true)
            }
            (Some(session), _) => {
                // Exiting transition (either `desired` is `None` or degenerate `underlay == overlay`).
                self.transition = None;
                self.property_layout = None;

                let surviving = if cur_page == session.underlay.token {
                    Some(session.underlay)
                } else if cur_page == session.overlay.token {
                    Some(session.overlay)
                } else {
                    None
                };

                if let Some(final_slot) = surviving {
                    self.switch_primary_slot_state(
                        final_slot.tree_idx,
                        final_slot.cmd_idx,
                        cur_page,
                        true,
                    );
                    #[cfg(feature = "output-routing")]
                    let needs_route_resync = A::OUTPUT_VIEW.is_some();
                    #[cfg(not(feature = "output-routing"))]
                    let needs_route_resync = false;

                    if change != Change::Unchanged
                        || self.view_pending
                        || self.invalidate_fonts_pending
                        || needs_route_resync
                    {
                        self.commit_view_once(now, Change::View)?;
                        self.invalidate_fonts_pending = false;
                    }
                    self.storage.damage.mark_full_screen(self.screen);
                    self.scene_version = self.scene_version.wrapping_add(1);
                    Ok(true)
                } else {
                    self.commit_view_once(now, Change::View)?;
                    self.invalidate_fonts_pending = false;
                    self.storage.damage.mark_full_screen(self.screen);
                    Ok(true)
                }
            }
        }
    }
}

fn sync_cand_scroll_offsets<A: App>(
    model: &mut A::Model,
    scroll: &mut crate::scroll::TouchScroll,
    cand_tree: &mut RetainedTree,
    same_modal: bool,
    revealed_tab_bars: liuli_core::capacity::NodeMask,
    screen: Rect,
    cand_dmg: &mut DamageSet,
) {
    if !same_modal {
        return;
    }
    let mut occ_mask = cand_tree.occupied_mask;
    while let Some(idx) = occ_mask.pop_first() {
        let node = &cand_tree.nodes[idx];
        if let Some(limit) = node.scroll_limit()
            && !revealed_tab_bars.get(idx)
            && let Some((controller, origin)) =
                scroll.controller::<A>(model, node.id(idx as u16), node.key)
        {
            let b = i32::from(controller.bounce_px);
            let offset = controller
                .offset()
                .saturating_add(origin)
                .clamp(-b, limit.saturating_add(b));
            if offset != node.scroll_y {
                cand_dmg.add(cand_tree.screen_visible_rect(idx as u16), screen);
                cand_tree.nodes[idx].scroll_y = offset;
                relayout_scroll_subtree_with_damage(cand_tree, idx as u16, screen, cand_dmg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use liuli_core::capacity::{BuildError, TransactionError};
    use liuli_core::geometry::{Point, Rect};
    use liuli_core::input::{PointerId, RawInput, UiAction};
    use liuli_core::props::Props;
    use liuli_core::scene::{Scene, layout};
    use liuli_core::time::{AnimPool, AnimProp, InstantMs, NextWakeup};
    use liuli_core::view::{App, Change, Key, Length, NodeProps, StoredProps};
    use liuli_text::Lf4Font;

    use super::Engine;
    use crate::storage::Storage;

    const SETTINGS_LF4: &[u8] = include_bytes!("../tests/assets/body16.lf4");

    #[derive(Clone, Copy)]
    struct RollModel {
        checked: bool,
        fail_paint: bool,
    }

    struct RollApp;

    impl App for RollApp {
        type Model = RollModel;
        type ViewState = ();
        type Msg = bool;

        fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
            model.checked = msg;
            Change::View
        }

        fn view(model: &Self::Model) -> impl Scene {
            let root_p = Props::new().size(Length::Fill(1), Length::Fill(1));

            layout(Key(1), root_p, move |ui| {
                let mut scroll_p = NodeProps::new();
                scroll_p.width = Length::Fill(1);
                scroll_p.height = Length::Px(60);
                ui.scroll_y(Key(2), scroll_p, |ui| {
                    let col_p = liuli_core::props::Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Content);
                    ui.column(Key(3), col_p, |ui| {
                        let b1 = liuli_core::props::Props::new()
                            .width(Length::Px(100))
                            .height(Length::Px(40))
                            .focusable(true)
                            .clickable(true);
                        ui.button(Key(10), b1)?;

                        let mut t = NodeProps::new();
                        t.width = Length::Px(48);
                        t.height = Length::Px(26);
                        t.checked = model.checked;
                        t.focusable = true;
                        ui.toggle(Key(11), t)?;

                        let b2 = liuli_core::props::Props::new()
                            .width(Length::Px(100))
                            .height(Length::Px(40))
                            .focusable(true)
                            .clickable(true);
                        ui.button(Key(12), b2)?;
                        Ok(())
                    })
                })?;
                let mut custom_p = NodeProps::new();
                custom_p.width = Length::Px(2);
                custom_p.height = Length::Px(2);
                ui.custom(Key(20), custom_p)
            })
        }

        fn paint_model(
            model: &Self::Model,
            key: Key,
            _props: &StoredProps,
            canvas: &mut liuli_core::paint::WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if model.fail_paint && key == Key(20) {
                let color = liuli_core::geometry::Rgb565::new(31, 0, 0);
                let rect = Rect::new(0, 0, 1, 1);
                for _ in 0..=liuli_core::capacity::MAX_COMMANDS {
                    canvas.fill(rect, color)?;
                }
            }
            Ok(())
        }

        fn on_action(_model: &Self::Model, _event: UiAction) -> Option<Self::Msg> {
            None
        }
    }

    #[test]
    fn try_dispatch_fast_path_rolls_back_state_on_reemit_failure() {
        let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let screen = Rect::new(0, 0, 120, 60);
        let mut storage = Storage::new();
        let mut engine = Engine::<RollApp>::new_in_place(
            &mut storage,
            RollModel {
                checked: false,
                fail_paint: false,
            },
            font,
            screen,
            InstantMs(0),
        )
        .unwrap();

        engine
            .try_dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(20, 15),
                },
                InstantMs(10),
                false,
            )
            .unwrap();
        engine.storage.damage.clear();

        let btn_slot = engine.active_tree().find_slot_by_key(Key(10)).unwrap() as usize;
        let scroll_slot = engine.active_tree().find_slot_by_key(Key(2)).unwrap() as usize;

        assert!(engine.active_tree().nodes[btn_slot].pressed);
        let saved_focus = *engine.focus();
        let saved_pointer = *engine.pointer();
        let saved_btn_rect = engine.active_tree().nodes[btn_slot].layout_rect;
        let saved_scroll_y = engine.active_tree().nodes[scroll_slot].scroll_y;

        engine.try_with_model(|m| m.fail_paint = true).unwrap();

        // Vertical drag past DRAG_THRESHOLD_PX mutates scroll_y, child layout_rect, pressed, and capture
        // before commit_commands fails with BuildError::Commands.
        let err = engine
            .try_dispatch(
                RawInput::PointerMove {
                    id: PointerId(1),
                    pos: Point::new(20, -10),
                },
                InstantMs(20),
                false,
            )
            .unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        assert_eq!(engine.last_build_error(), Some(BuildError::Commands));
        assert_eq!(*engine.focus(), saved_focus);
        assert_eq!(*engine.pointer(), saved_pointer);
        assert!(engine.damage().is_empty());
        assert_eq!(
            engine.next_wakeup(InstantMs(20), false),
            NextWakeup::OnEvent
        );
        let tree_after = engine.active_tree();
        assert!(tree_after.nodes[btn_slot].pressed);
        assert_eq!(tree_after.nodes[scroll_slot].scroll_y, saved_scroll_y);
        assert_eq!(tree_after.nodes[btn_slot].layout_rect, saved_btn_rect);
    }

    #[test]
    fn failed_profile_repaint_preserves_the_current_profile_and_can_retry() {
        use liuli_core::input::InputProfile;
        let mut storage = Storage::new();
        let mut engine = Engine::<RollApp>::new_in_place(
            &mut storage,
            RollModel {
                checked: false,
                fail_paint: false,
            },
            Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
            Rect::new(0, 0, 120, 60),
            InstantMs(0),
        )
        .unwrap();
        let previous = (
            engine.input_profile(),
            *engine.focus(),
            engine.scene_version(),
        );
        engine.try_with_model(|m| m.fail_paint = true).unwrap();
        assert_eq!(
            engine.try_set_input_profile(InputProfile::ENCODER, InstantMs(1)),
            Err(TransactionError::Build(BuildError::Commands))
        );
        assert_eq!(
            (
                engine.input_profile(),
                *engine.focus(),
                engine.scene_version()
            ),
            previous
        );
        engine.try_with_model(|m| m.fail_paint = false).unwrap();
        engine
            .try_set_input_profile(InputProfile::ENCODER, InstantMs(2))
            .unwrap();
        assert_eq!(engine.input_profile(), InputProfile::ENCODER);
        assert!(engine.focus().ring_visible);
    }

    #[test]
    fn try_advance_rolls_back_anim_and_damage_on_reemit_failure() {
        let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let screen = Rect::new(0, 0, 120, 60);
        let mut storage = Storage::new();
        let mut engine = Engine::<RollApp>::new_in_place(
            &mut storage,
            RollModel {
                checked: false,
                fail_paint: false,
            },
            font,
            screen,
            InstantMs(0),
        )
        .unwrap();

        engine.try_message(true, InstantMs(10), false).unwrap();
        engine.storage.damage.clear();
        let mut saved_anims = AnimPool::new();
        saved_anims.copy_from(&engine.storage.anims);

        engine.try_with_model(|m| m.fail_paint = true).unwrap();

        let err = engine.try_advance(InstantMs(60), false).unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        assert_eq!(engine.last_build_error(), Some(BuildError::Commands));
        assert!(engine.damage().is_empty());
        assert_eq!(
            engine
                .storage
                .anims
                .cached_value(Key(11), AnimProp::ToggleKnob),
            saved_anims.cached_value(Key(11), AnimProp::ToggleKnob)
        );
        assert_eq!(
            engine.storage.anims.next_wakeup(InstantMs(10)),
            saved_anims.next_wakeup(InstantMs(10))
        );
    }

    #[test]
    fn start_custom_anim_rolls_back_anim_and_damage_on_command_failure() {
        let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let screen = Rect::new(0, 0, 120, 60);
        let mut storage = Storage::new();
        let mut engine = Engine::<RollApp>::new_in_place(
            &mut storage,
            RollModel {
                checked: false,
                fail_paint: false,
            },
            font,
            screen,
            InstantMs(0),
        )
        .unwrap();
        engine.storage.damage.clear();
        engine.try_with_model(|m| m.fail_paint = true).unwrap();

        let err = engine
            .start_custom_anim(
                Key(20),
                0,
                0,
                1000,
                120,
                liuli_core::time::Easing::Linear,
                InstantMs(10),
            )
            .unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        assert_eq!(engine.custom_anim_value(Key(20), 0), None);
        assert!(engine.damage().is_empty());
    }

    #[test]
    fn resize_restores_previous_screen_and_allows_retry_on_build_error() {
        let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let initial = Rect::new(0, 0, 120, 60);
        let target = liuli_core::geometry::Size::new(240, 120);
        let mut storage = Storage::new();
        let mut engine = Engine::<RollApp>::new_in_place(
            &mut storage,
            RollModel {
                checked: false,
                fail_paint: false,
            },
            font,
            initial,
            InstantMs(0),
        )
        .unwrap();

        engine.try_with_model(|m| m.fail_paint = true).unwrap();
        let err = engine.resize(target, InstantMs(10)).unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        assert_eq!(engine.screen(), initial);

        engine.try_with_model(|m| m.fail_paint = false).unwrap();
        assert_eq!(engine.resize(target, InstantMs(20)), Ok(true));
        assert_eq!(
            engine.screen(),
            Rect::new(0, 0, target.width, target.height)
        );
    }

    #[test]
    fn reload_fonts_remeasures_content_label_and_rolls_back_on_error() {
        const SMALL12_LF4: &[u8] = include_bytes!("../tests/assets/small12.lf4");

        struct ReloadApp;
        impl App for ReloadApp {
            type Model = bool;
            type ViewState = ();
            type Msg = ();
            fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
                Change::Unchanged
            }
            fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
                None
            }
            fn view(fail_paint: &Self::Model) -> impl Scene {
                let fail = *fail_paint;
                layout(
                    Key(1),
                    Props::new().width(Length::Px(200)).height(Length::Px(80)),
                    move |ui| {
                        ui.label(
                            Key(10),
                            liuli_core::props::Props::new()
                                .text(liuli_core::view::TextRef::Static("Hello 123")),
                        )?;
                        if fail {
                            ui.custom(
                                Key(20),
                                NodeProps::new()
                                    .width(Length::Px(10))
                                    .height(Length::Px(10))
                                    .checked(true),
                            )?;
                        }
                        Ok(())
                    },
                )
            }
            fn paint_custom(
                key: Key,
                props: &StoredProps,
                canvas: &mut liuli_core::paint::WidgetCanvas<'_>,
            ) -> Result<(), BuildError> {
                if props.checked() && key == Key(20) {
                    let c = liuli_core::geometry::Rgb565::new(31, 0, 0);
                    for _ in 0..=liuli_core::capacity::MAX_COMMANDS {
                        canvas.fill(Rect::new(0, 0, 1, 1), c)?;
                    }
                }
                Ok(())
            }
        }

        let body16 = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let small12 = Lf4Font::from_bytes(SMALL12_LF4).unwrap();
        let mut storage = Storage::new();
        let mut engine = Engine::<ReloadApp>::new_in_place_with_fonts(
            &mut storage,
            false,
            liuli_text::font::FontSet::single(body16),
            Rect::new(0, 0, 200, 80),
            InstantMs(0),
        )
        .unwrap();

        let w16 = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .layout_rect
            .w;
        assert!(w16 > 0);

        engine
            .reload_fonts(liuli_text::font::FontSet::single(small12), InstantMs(10))
            .unwrap();
        let w12 = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .layout_rect
            .w;
        assert!(
            w12 < w16,
            "reload_fonts must re-measure/re-layout Content label ({w12} < {w16})"
        );

        engine.try_with_model(|m| *m = true).unwrap();
        let err = engine
            .reload_fonts(liuli_text::font::FontSet::single(body16), InstantMs(20))
            .unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        // Previous FontSet (small12) and layout width must stay intact on BuildError.
        assert_eq!(
            engine
                .active_tree()
                .node_by_key(Key(10))
                .unwrap()
                .layout_rect
                .w,
            w12
        );
        engine.try_with_model(|m| *m = false).unwrap();
        engine.invalidate_fonts(InstantMs(30)).unwrap();
        assert_eq!(
            engine
                .active_tree()
                .node_by_key(Key(10))
                .unwrap()
                .layout_rect
                .w,
            w12
        );
    }

    #[test]
    fn invalidate_fonts_persists_across_build_error_and_reload_rollback() {
        const SMALL12_LF4: &[u8] = include_bytes!("../tests/assets/small12.lf4");

        struct SwitchableFonts<'f> {
            sets: [liuli_text::font::FontSet<'f>; 2],
            active: &'f core::cell::Cell<usize>,
        }

        impl<'f> SwitchableFonts<'f> {
            fn current(&self) -> &liuli_text::font::FontSet<'f> {
                &self.sets[self.active.get().min(1)]
            }
        }

        impl liuli_text::FontProvider for SwitchableFonts<'_> {
            type Error = core::convert::Infallible;
            fn line_height(&self, slot: liuli_core::view::FontId) -> u32 {
                self.current().line_height(slot)
            }
            fn ascent(&self, slot: liuli_core::view::FontId) -> i16 {
                self.current().ascent(slot)
            }
            fn descent(&self, slot: liuli_core::view::FontId) -> u16 {
                self.current().descent(slot)
            }
            fn line_gap(&self, slot: liuli_core::view::FontId) -> u16 {
                self.current().line_gap(slot)
            }
            fn overhang_pad(&self, slot: liuli_core::view::FontId) -> u32 {
                self.current().overhang_pad(slot)
            }
            fn has_kerning(&self, slot: liuli_core::view::FontId) -> bool {
                self.current().has_kerning(slot)
            }
            fn kerning(
                &self,
                slot: liuli_core::view::FontId,
                l: char,
                r: char,
            ) -> Result<i16, Self::Error> {
                self.current().kerning(slot, l, r)
            }
            fn resolve_char(
                &self,
                slot: liuli_core::view::FontId,
                ch: char,
            ) -> Result<liuli_text::ResolvedGlyph, Self::Error> {
                self.current().resolve_char(slot, ch)
            }
            fn with_glyph_bytes<R>(
                &self,
                slot: liuli_core::view::FontId,
                fb: bool,
                metrics: liuli_text::GlyphMetrics,
                f: impl FnOnce(&[u8], liuli_text::GlyphEncoding) -> R,
            ) -> Result<R, Self::Error> {
                self.current().with_glyph_bytes(slot, fb, metrics, f)
            }
        }

        impl liuli_core::layout::TextMeasurer for SwitchableFonts<'_> {
            fn line_height(&self, font: liuli_core::view::FontId) -> u32 {
                liuli_core::layout::TextMeasurer::line_height(self.current(), font)
            }
            fn ascent(&self, font: liuli_core::view::FontId) -> u16 {
                liuli_core::layout::TextMeasurer::ascent(self.current(), font)
            }
            fn measure(
                &self,
                text: &str,
                spec: liuli_core::layout::TextMeasureSpec,
            ) -> liuli_core::layout::TextMeasureOut {
                self.current().measure(text, spec)
            }
            fn caret_x(
                &self,
                text: &str,
                byte_index: usize,
                spec: liuli_core::layout::TextMeasureSpec,
            ) -> i32 {
                self.current().caret_x(text, byte_index, spec)
            }
            fn hit_byte_index(
                &self,
                text: &str,
                target_x: i32,
                spec: liuli_core::layout::TextMeasureSpec,
            ) -> usize {
                self.current().hit_byte_index(text, target_x, spec)
            }
        }

        struct InvalidateApp;
        impl App for InvalidateApp {
            type Model = bool;
            type ViewState = ();
            type Msg = bool;
            fn update(fail: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
                *fail = msg;
                Change::View
            }
            fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
                None
            }
            fn view(fail_paint: &Self::Model) -> impl Scene {
                let fail = *fail_paint;
                layout(
                    Key(1),
                    Props::new().width(Length::Px(200)).height(Length::Px(80)),
                    move |ui| {
                        ui.label(
                            Key(10),
                            liuli_core::props::Props::new()
                                .text(liuli_core::view::TextRef::Static("Hello 123")),
                        )?;
                        if fail {
                            ui.custom(
                                Key(20),
                                NodeProps::new()
                                    .width(Length::Px(10))
                                    .height(Length::Px(10))
                                    .checked(true),
                            )?;
                        }
                        Ok(())
                    },
                )
            }
            fn paint_custom(
                key: Key,
                props: &StoredProps,
                canvas: &mut liuli_core::paint::WidgetCanvas<'_>,
            ) -> Result<(), BuildError> {
                if props.checked() && key == Key(20) {
                    let c = liuli_core::geometry::Rgb565::new(31, 0, 0);
                    for _ in 0..=liuli_core::capacity::MAX_COMMANDS {
                        canvas.fill(Rect::new(0, 0, 1, 1), c)?;
                    }
                }
                Ok(())
            }
        }

        let body16 = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
        let small12 = Lf4Font::from_bytes(SMALL12_LF4).unwrap();
        let active_small = core::cell::Cell::new(0usize);
        let provider_small = SwitchableFonts {
            sets: [
                liuli_text::font::FontSet::single(small12),
                liuli_text::font::FontSet::single(body16),
            ],
            active: &active_small,
        };
        let active_unused = core::cell::Cell::new(1usize);
        let provider_other = SwitchableFonts {
            sets: [
                liuli_text::font::FontSet::single(small12),
                liuli_text::font::FontSet::single(body16),
            ],
            active: &active_unused,
        };

        let mut storage = Storage::new();
        let mut engine = Engine::<InvalidateApp, _>::new_in_place_with_provider(
            &mut storage,
            false,
            provider_small,
            Rect::new(0, 0, 200, 80),
            InstantMs(0),
        )
        .unwrap();
        let w12 = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .layout_rect
            .w;

        // Swap provider in-place from small12 to body16 while a command overflow blocks commit.
        engine.try_with_model(|m| *m = true).unwrap();
        active_small.set(1);
        let err = engine.invalidate_fonts(InstantMs(10)).unwrap_err();
        assert_eq!(err, TransactionError::Build(BuildError::Commands));
        assert!(engine.invalidate_fonts_pending);

        // A failing reload_fonts must preserve the prior invalidate_fonts_pending flag on rollback.
        let err2 = engine
            .reload_fonts(provider_other, InstantMs(15))
            .unwrap_err();
        assert_eq!(err2, TransactionError::Build(BuildError::Commands));
        assert!(engine.invalidate_fonts_pending);

        // Clearing the overflow commits via try_message and re-measures the retained label!
        engine.storage.damage.clear();
        engine.try_message(false, InstantMs(20), false).unwrap();
        assert!(!engine.invalidate_fonts_pending);
        let w16 = engine
            .active_tree()
            .node_by_key(Key(10))
            .unwrap()
            .layout_rect
            .w;
        assert!(
            w16 > w12,
            "recovery commit must honor preserved invalidate_fonts_pending ({w16} > {w12})"
        );
        assert_eq!(engine.damage().as_slice(), &[Rect::new(0, 0, 200, 80)]);
    }
}
