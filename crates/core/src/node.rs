use crate::capacity::{MAX_NODES, MAX_TEXT_BYTES};
use crate::geometry::{Rect, Size};
use crate::view::{
    Key, MountedProps, NodeKind, NumericRange, SlotLink, SparklinePool, StoredProps, TextAlign,
    TextRef,
};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct NodeId {
    slot: u16,
    generation: u32,
}

impl NodeId {
    pub const ZERO: Self = Self::new(0, 0);

    #[inline]
    pub const fn new(slot: u16, generation: u32) -> Self {
        Self { slot, generation }
    }

    #[inline]
    pub const fn slot(self) -> u16 {
        self.slot
    }

    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

const TEXT_CACHE_VALID_BIT: u16 = 0x8000;
const TEXT_CACHE_ALIGN_SHIFT: u16 = 13;
const TEXT_CACHE_ALIGN_MASK: u16 = 0x03 << TEXT_CACHE_ALIGN_SHIFT;
const TEXT_CACHE_FONT_SHIFT: u16 = 10;
const TEXT_CACHE_FONT_MASK: u16 = 0x07 << TEXT_CACHE_FONT_SHIFT;
const TEXT_CACHE_LINES_MASK: u16 = 0x03FF;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TextCache {
    wrap_width: u16,
    flags_lines: u16,
    extended_font: [u8; (crate::capacity::FONT_SLOTS > 8) as usize],
    size: crate::geometry::CompactSize,
    rel_ink: crate::geometry::CompactRect,
}

impl TextCache {
    pub const ZERO: Self = Self {
        wrap_width: 0,
        flags_lines: 0,
        extended_font: [0; (crate::capacity::FONT_SLOTS > 8) as usize],
        size: crate::geometry::CompactSize::ZERO,
        rel_ink: crate::geometry::CompactRect::ZERO,
    };

    #[inline]
    pub const fn new(
        wrap_width: u32,
        size: Size,
        rel_ink: Rect,
        lines: u16,
        valid: bool,
        align: TextAlign,
    ) -> Self {
        Self::new_with_font(
            wrap_width,
            size,
            rel_ink,
            lines,
            valid,
            align,
            crate::view::FontId::Body16,
        )
    }

    #[inline]
    pub const fn new_with_font(
        wrap_width: u32,
        size: Size,
        rel_ink: Rect,
        lines: u16,
        valid: bool,
        align: TextAlign,
        font: crate::view::FontId,
    ) -> Self {
        let packed_lines = if lines > TEXT_CACHE_LINES_MASK {
            TEXT_CACHE_LINES_MASK
        } else {
            lines
        };
        let valid_bit = if valid { TEXT_CACHE_VALID_BIT } else { 0 };
        let align_bits = ((align as u16) & 0x03) << TEXT_CACHE_ALIGN_SHIFT;
        let font_bits = ((font.0 as u16) & 0x07) << TEXT_CACHE_FONT_SHIFT;
        Self {
            wrap_width: if wrap_width > u16::MAX as u32 {
                u16::MAX
            } else {
                wrap_width as u16
            },
            flags_lines: valid_bit | align_bits | font_bits | packed_lines,
            extended_font: [font.0; (crate::capacity::FONT_SLOTS > 8) as usize],
            size: crate::geometry::CompactSize::from_size(size),
            rel_ink: crate::geometry::CompactRect::from_rect(rel_ink),
        }
    }

    #[inline]
    pub const fn wrap_width(self) -> u32 {
        self.wrap_width as u32
    }

    #[inline]
    pub const fn size(self) -> Size {
        self.size.to_size()
    }

    #[inline]
    pub const fn rel_ink(self) -> Rect {
        self.rel_ink.to_rect()
    }

    #[inline]
    pub const fn lines(self) -> u16 {
        self.flags_lines & TEXT_CACHE_LINES_MASK
    }

    #[inline]
    pub const fn valid(self) -> bool {
        (self.flags_lines & TEXT_CACHE_VALID_BIT) != 0
    }

    #[inline]
    pub const fn align(self) -> TextAlign {
        match (self.flags_lines & TEXT_CACHE_ALIGN_MASK) >> TEXT_CACHE_ALIGN_SHIFT {
            1 => TextAlign::Center,
            2 => TextAlign::End,
            _ => TextAlign::Start,
        }
    }

    #[inline]
    pub const fn resolved_font(
        self,
        fit_enabled: bool,
        fallback: crate::view::FontId,
    ) -> crate::view::FontId {
        if fit_enabled && self.valid() {
            if let Some(&id) = self.extended_font.first() {
                crate::view::FontId(id)
            } else {
                crate::view::FontId(
                    ((self.flags_lines & TEXT_CACHE_FONT_MASK) >> TEXT_CACHE_FONT_SHIFT) as u8,
                )
            }
        } else {
            fallback
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) struct CachedConstraints {
    min_w: u16,
    min_h: u16,
    max_w_plus1: u16,
    max_h: u16,
}

impl CachedConstraints {
    pub const NONE: Self = Self {
        min_w: 0,
        min_h: 0,
        max_w_plus1: 0,
        max_h: 0,
    };

    #[inline]
    pub const fn matches(self, c: crate::layout::Constraints) -> bool {
        self.max_w_plus1 != 0
            && (self.min_w as u32) == c.min_w
            && (self.min_h as u32) == c.min_h
            && (self.max_w_plus1 as u32) - 1 == c.max_w
            && (self.max_h as u32) == c.max_h
    }

    #[inline]
    pub const fn from_constraints(c: crate::layout::Constraints) -> Self {
        let limit = u16::MAX as u32;
        if c.min_w <= limit && c.min_h <= limit && c.max_w < limit && c.max_h <= limit {
            Self {
                min_w: c.min_w as u16,
                min_h: c.min_h as u16,
                max_w_plus1: (c.max_w + 1) as u16,
                max_h: c.max_h as u16,
            }
        } else {
            Self::NONE
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct RetainedNode {
    pub occupied: bool,
    pub generation: u32,
    pub key: Key,
    pub kind: NodeKind,
    pub props: MountedProps,
    pub parent: SlotLink,
    pub first_child: SlotLink,
    pub last_child: SlotLink,
    pub next_sibling: SlotLink,
    pub measured_size: Size,
    /// Intrinsic outer dimensions before track allocation, retained for scroll-only arrangement.
    #[cfg(feature = "grid-tracks")]
    pub(crate) grid_intrinsic: [u32; crate::grid::INTRINSIC_AXES],
    pub(crate) last_measure: CachedConstraints,
    pub layout_rect: Rect,
    pub ink_rect: Rect,
    pub clip_rect: Rect,
    pub visible_rect: Rect,
    pub dirty_measure: bool,
    pub dirty_paint: bool,
    pub scroll_y: i32,
    pub content_height: u32,
    pub pressed: bool,
    // Last successfully painted style target plus one. Zero marks a fresh binding.
    style_target: u16,
    pub(crate) motion: crate::view::MotionBinding,
    pub motion_ms: u16,
}

impl RetainedNode {
    /// Application callbacks can read the model directly. Built-in part painters
    /// receive retained props and a canvas; their inputs are diffed with the node.
    pub fn uses_model_callbacks(&self) -> bool {
        matches!(self.kind, NodeKind::Custom | NodeKind::CustomContainer)
            || self.props.paint_mode() != crate::view::PaintMode::Default
    }

    pub(crate) fn static_silhouette(
        &self,
        part: &crate::part_style::ResolvedParts,
        composition: Option<&crate::composition::SurfaceComposition>,
    ) -> crate::composition::BodySilhouette {
        use crate::composition::{BodySilhouette, Outline, body_outline};
        let outline = body_outline(self.props.geometry, composition);
        let (bounds, base_radius) = outline.bounds_and_radius(self.layout_rect, self.props.radius);
        #[cfg(feature = "surfaces")]
        let explicit = part.corner_radii();
        #[cfg(not(feature = "surfaces"))]
        let explicit = {
            let _ = part;
            None
        };
        let corners = explicit.or(match outline {
            Outline::Corners(c) => Some(c),
            _ => None,
        });
        let radius = if let Some(c) = corners {
            u32::from(c.max()).min(bounds.w.min(bounds.h) / 2)
        } else {
            base_radius
        };
        let smooth = self.props.smooth_corners()
            || matches!(outline, Outline::SmoothSurface | Outline::SmoothRounded(_));
        BodySilhouette {
            bounds,
            outline,
            radius,
            corners,
            smooth,
        }
    }

    pub(crate) fn focus_outline(
        &self,
        part: &crate::part_style::ResolvedParts,
        style: &crate::effects::SurfaceStyle,
        clip: Rect,
    ) -> crate::composition::FocusOutline {
        use crate::composition::{FocusOutline, FocusTarget, body_outline};
        let clip = if style
            .layer()
            .is_some_and(|l| l.projection.0 != 0 || l.scale_permille != 1000)
        {
            clip.intersect(self.layout_rect)
        } else {
            clip
        };
        match self.props.geometry.map(|g| g.focus) {
            Some(FocusTarget::Part(f)) => FocusOutline::resolve(
                f.outline,
                f.bounds.resolve(self.layout_rect, part),
                self.props.radius,
                self.props.focus_ring(),
                clip,
            ),
            _ => {
                #[cfg(feature = "surfaces")]
                let explicit = part.corner_radii();
                #[cfg(not(feature = "surfaces"))]
                let explicit = None;
                FocusOutline::resolve_with_radii(
                    body_outline(self.props.geometry, style.composition),
                    self.layout_rect,
                    self.props.radius,
                    explicit,
                    self.props.smooth_corners(),
                    self.props.focus_ring(),
                    clip,
                )
            }
        }
    }
    pub const EMPTY: Self = Self {
        occupied: false,
        generation: 0,
        key: Key(0),
        kind: NodeKind::Label,
        props: MountedProps::ZERO,
        parent: SlotLink::NONE,
        first_child: SlotLink::NONE,
        last_child: SlotLink::NONE,
        next_sibling: SlotLink::NONE,
        measured_size: Size::new(0, 0),
        #[cfg(feature = "grid-tracks")]
        grid_intrinsic: [0; crate::grid::INTRINSIC_AXES],
        last_measure: CachedConstraints::NONE,
        layout_rect: Rect::ZERO,
        ink_rect: Rect::ZERO,
        clip_rect: Rect::ZERO,
        visible_rect: Rect::ZERO,
        dirty_measure: false,
        dirty_paint: false,
        scroll_y: 0,
        content_height: 0,
        pressed: false,
        style_target: 0,
        motion: crate::view::MotionBinding::EMPTY,
        motion_ms: 0,
    };

    pub fn clear_fresh(&mut self, generation: u32) {
        self.occupied = true;
        self.generation = generation;
        self.key = Key(0);
        self.kind = NodeKind::Label;
        self.props = MountedProps::ZERO;
        self.parent = SlotLink::NONE;
        self.first_child = SlotLink::NONE;
        self.last_child = SlotLink::NONE;
        self.next_sibling = SlotLink::NONE;
        self.measured_size = Size::new(0, 0);
        #[cfg(feature = "grid-tracks")]
        {
            self.grid_intrinsic = [0; crate::grid::INTRINSIC_AXES];
        }
        self.last_measure = CachedConstraints::NONE;
        self.layout_rect = Rect::ZERO;
        self.ink_rect = Rect::ZERO;
        self.clip_rect = Rect::ZERO;
        self.visible_rect = Rect::ZERO;
        self.dirty_measure = true;
        self.dirty_paint = true;
        self.scroll_y = 0;
        self.content_height = 0;
        self.pressed = false;
        self.style_target = 0;
    }

    #[inline]
    pub fn has_active_scrim(&self) -> bool {
        crate::capacity::MAX_MODALS > 0
            && self.kind == NodeKind::Modal
            && self.props.visible()
            && self.props.overlay_alpha > 0
            && !self.layout_rect.is_empty()
    }

    #[doc(hidden)]
    pub fn has_style_target(&self, target: i32) -> bool {
        self.style_target == 1 + target as u16
    }

    pub fn has_value_motion(&self) -> bool {
        self.motion.state() == crate::view::MotionState::Value
            && self.props.state_motion_mask().is_empty()
    }

    pub(crate) fn transition_timing(
        &self,
        state: crate::view::MotionState,
        target: i32,
        curves: &crate::view::CurvePalette,
    ) -> crate::view::StateMotion {
        self.motion.profile(curves).timing(
            state,
            target != 0,
            (self.motion_ms, self.props.anim_easing()),
        )
    }

    fn direct_value_target(&self, bounds: impl FnOnce() -> NumericRange) -> Option<u16> {
        (crate::capacity::MAX_ANIMATIONS != 0 && self.has_value_motion())
            .then(|| 1 + self.motion_target_with_bounds(false, bounds) as u16)
    }

    #[doc(hidden)]
    #[cfg(not(liuli_page_ranges))]
    pub fn accept_direct_value(&mut self) {
        if let Some(target) = self.direct_value_target(|| self.props.numeric_range()) {
            self.style_target = target;
        }
    }

    #[cfg(not(liuli_page_ranges))]
    pub fn motion_target(&self, focused: bool) -> i32 {
        self.motion_target_with_bounds(focused, || self.props.numeric_range())
    }

    #[cfg(not(liuli_page_ranges))]
    pub fn state_channel_target(&self, focused: bool, state: crate::view::MotionState) -> i32 {
        self.state_channel_target_with_bounds(focused, state, || self.props.numeric_range())
    }

    #[doc(hidden)]
    pub fn motion_target_with_bounds(
        &self,
        focused: bool,
        bounds: impl FnOnce() -> NumericRange,
    ) -> i32 {
        self.state_channel_target_with_bounds(focused, self.motion.state(), bounds)
    }

    fn state_channel_target_with_bounds(
        &self,
        focused: bool,
        state: crate::view::MotionState,
        bounds: impl FnOnce() -> NumericRange,
    ) -> i32 {
        use crate::view::MotionState::*;
        match state {
            None => 0,
            Checked => i32::from(self.props.checked()) * 1000,
            Pressed => i32::from(self.pressed) * 1000,
            Focused => i32::from(focused) * 1000,
            Value => {
                let bounds = bounds();
                let lo = i32::from(bounds.min);
                let range = i32::from(bounds.max) - lo;
                if range <= 0 {
                    0
                } else {
                    ((i32::from(self.props.value) - lo) * 1000 / range).clamp(0, 1000)
                }
            }
        }
    }

    /// Resolve current normalized progress (`0..=1000`) for `state` across both multi-channel and single-channel bindings.
    pub(crate) fn state_progress_for(
        &self,
        state: crate::view::MotionState,
        focused: bool,
        anims: &crate::time::AnimPool,
        bounds: impl FnOnce() -> NumericRange,
    ) -> i32 {
        use crate::time::{ANIM_SCALE, AnimProp};
        #[cfg(feature = "interactions")]
        {
            use crate::view::MotionState;
            let prop = match state {
                MotionState::None => return 0,
                MotionState::Pressed => AnimProp::StatePressed,
                MotionState::Checked => AnimProp::StateChecked,
                MotionState::Focused => AnimProp::StateFocused,
                MotionState::Value => AnimProp::StateValue,
            };
            if let Some(v) = anims.cached_value(self.key, prop) {
                return v.clamp(0, ANIM_SCALE);
            }
        }
        if self.motion.state() == state
            && let Some(v) = anims.cached_value(self.key, AnimProp::Style)
        {
            return v.clamp(0, ANIM_SCALE);
        }
        self.state_channel_target_with_bounds(focused, state, bounds)
    }

    /// Resolve raw animation progress for `state` without clamping `0..=1000`
    /// (preserving underdamped spring overshoot for custom painters).
    pub(crate) fn state_progress_unclamped_for(
        &self,
        state: crate::view::MotionState,
        focused: bool,
        anims: &crate::time::AnimPool,
        bounds: impl FnOnce() -> NumericRange,
    ) -> i32 {
        use crate::time::AnimProp;
        #[cfg(feature = "interactions")]
        {
            use crate::view::MotionState;
            let prop = match state {
                MotionState::None => return 0,
                MotionState::Pressed => AnimProp::StatePressed,
                MotionState::Checked => AnimProp::StateChecked,
                MotionState::Focused => AnimProp::StateFocused,
                MotionState::Value => AnimProp::StateValue,
            };
            if let Some(v) = anims.cached_value(self.key, prop) {
                return v;
            }
        }
        if self.motion.state() == state
            && let Some(v) = anims.cached_value(self.key, AnimProp::Style)
        {
            return v;
        }
        self.state_channel_target_with_bounds(focused, state, bounds)
    }

    pub(crate) fn reset_style_target(&mut self) {
        self.style_target = 0;
    }

    pub fn copy_from(&mut self, src: &Self) {
        *self = *src;
    }

    /// The stable key of the page currently mounted in this tab panel.
    pub fn active_tab(&self) -> Option<Key> {
        if self.kind != NodeKind::TabPanel {
            return None;
        }
        Some(self.props.key_payload())
    }

    /// Maximum legal offset along the scrolling axis, including the content padding.
    pub fn scroll_limit(&self) -> Option<i32> {
        let viewport = match self.kind {
            NodeKind::ScrollX | NodeKind::TabBar => self.layout_rect.w,
            NodeKind::ScrollY => self.layout_rect.h,
            _ => return None,
        };
        let overflow = self.content_height.saturating_sub(viewport);
        Some(overflow.min(i32::MAX as u32) as i32)
    }

    /// Unclipped scrollbar thumb rectangle for `ScrollY` / `ScrollX` when overflow is present
    /// and the scrollbar is not hidden via `sb_part`.
    pub(crate) fn scroll_thumb_rect(
        &self,
        sb_part: &crate::part_style::ResolvedParts,
    ) -> Option<Rect> {
        if !crate::capacity::SCROLL
            || !matches!(self.kind, NodeKind::ScrollY | NodeKind::ScrollX)
            || sb_part.scrollbar_hidden()
        {
            return None;
        }
        let rect = self.layout_rect;
        let is_x = self.kind == NodeKind::ScrollX;
        let vp_extent = if is_x { rect.w } else { rect.h };
        let cross_extent = if is_x { rect.h } else { rect.w };
        if self.content_height <= vp_extent || vp_extent <= 8 || cross_extent <= 6 {
            return None;
        }
        let sb_thick = sb_part
            .knob_size()
            .map(|(w, _)| u32::from(w.max(1)))
            .unwrap_or(3)
            .min(cross_extent.saturating_sub(2));
        let track_len = vp_extent.saturating_sub(4);
        let min_thumb = 12.min(track_len) as u64;
        let thumb_len = ((track_len as u64 * vp_extent as u64) / self.content_height as u64)
            .clamp(min_thumb, track_len as u64) as u32;
        let max_scroll = self.content_height.saturating_sub(vp_extent).max(1);
        let thumb_travel = track_len.saturating_sub(thumb_len);
        let clamped_off = self.scroll_y.clamp(0, max_scroll as i32) as u64;
        let thumb_pos = 2 + ((thumb_travel as u64 * clamped_off) / max_scroll as u64) as i32;
        Some(if is_x {
            let x = if self.props.is_rtl() {
                rect.x + rect.w as i32 - thumb_pos - thumb_len as i32
            } else {
                rect.x + thumb_pos
            };
            Rect::new(
                x,
                rect.y + rect.h as i32 - (sb_thick as i32 + 1),
                thumb_len,
                sb_thick,
            )
        } else {
            let x = if self.props.is_rtl() {
                rect.x + 1
            } else {
                rect.x + rect.w as i32 - (sb_thick as i32 + 1)
            };
            Rect::new(x, rect.y + thumb_pos, sb_thick, thumb_len)
        })
    }

    #[inline]
    pub fn id(&self, slot: u16) -> NodeId {
        NodeId::new(slot, self.generation)
    }

    #[inline]
    pub(crate) fn matches_last_measure(&self, c: crate::layout::Constraints) -> bool {
        self.last_measure.matches(c)
    }

    #[inline]
    pub(crate) fn set_last_measure(&mut self, c: crate::layout::Constraints) {
        self.last_measure = CachedConstraints::from_constraints(c);
    }

    pub fn is_effectively_visible(&self) -> bool {
        self.occupied && self.props.visible() && !self.visible_rect.is_empty()
    }
}

use crate::capacity::MAX_TEXT_SLOTS;
const SPARSE_BINDINGS: usize = if MAX_TEXT_SLOTS != 0 && MAX_TEXT_SLOTS < MAX_NODES {
    MAX_NODES
} else {
    0
};

pub(crate) struct TextGeometry {
    entries: [TextCache; MAX_TEXT_SLOTS],
    // Zero means absent. Full-size pools address the original slot directly.
    binding: [crate::capacity::RawSlot; SPARSE_BINDINGS],
}
impl TextGeometry {
    const EMPTY: Self = Self {
        entries: [TextCache::ZERO; MAX_TEXT_SLOTS],
        binding: [0; SPARSE_BINDINGS],
    };

    pub(crate) fn get(&self, slot: usize) -> &TextCache {
        let index = if SPARSE_BINDINGS == 0 {
            Some(slot)
        } else {
            self.binding
                .get(slot)
                .and_then(|tag| tag.checked_sub(1))
                .map(usize::from)
        };
        index
            .and_then(|i| self.entries.get(i))
            .unwrap_or(&TextCache::ZERO)
    }

    pub(crate) fn bind(
        &mut self,
        slot: usize,
        ordinal: usize,
        cache: TextCache,
    ) -> Result<(), crate::capacity::BuildError> {
        if ordinal >= MAX_TEXT_SLOTS {
            return Err(crate::capacity::BuildError::TextSlots);
        }
        if let Some(tag) = self.binding.get_mut(slot) {
            *tag = (ordinal + 1) as crate::capacity::RawSlot;
        }
        self.set(slot, cache);
        Ok(())
    }

    pub(crate) fn set(&mut self, slot: usize, cache: TextCache) {
        let i = self
            .binding
            .get(slot)
            .map_or(slot, |tag| usize::from(*tag) - 1);
        self.entries[i] = cache;
    }
}

pub(crate) const OVERLAY_POOL: usize = crate::capacity::MAX_MODALS;
pub const HAS_OVERLAY_POOL: bool = OVERLAY_POOL > 0;

/// All auxiliary per-node scene pools decoupled from node slot stability.
pub struct ScenePools {
    pub(crate) curves: crate::view::CurvePalette,
    pub effects: crate::effects::Effects,
    pub part_styles: crate::part_style::PartStyles,
    pub layout_extras: crate::part_style::LayoutExtras,
    pub text_buf: [u8; MAX_TEXT_BYTES],
    pub text_len: u16,
    pub sparklines: SparklinePool,
}

impl ScenePools {
    pub const ZERO: Self = Self {
        curves: [crate::view::MotionProfile::EMPTY; crate::capacity::MAX_ANIMATIONS],
        effects: crate::effects::Effects::EMPTY,
        part_styles: crate::part_style::PartStyles::EMPTY,
        layout_extras: crate::part_style::LayoutExtras::EMPTY,
        text_buf: [0; MAX_TEXT_BYTES],
        text_len: 0,
        sparklines: SparklinePool::ZERO,
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    pub fn reset(&mut self) {
        self.text_len = 0;
        self.sparklines.reset();
        self.effects = crate::effects::Effects::EMPTY;
        self.curves = [crate::view::MotionProfile::EMPTY; crate::capacity::MAX_ANIMATIONS];
        self.part_styles = crate::part_style::PartStyles::EMPTY;
        self.layout_extras = crate::part_style::LayoutExtras::EMPTY;
    }

    pub fn text_str(&self, text: TextRef) -> &str {
        match text {
            TextRef::Static(s) => s,
            TextRef::Dynamic(r) => {
                let start = r.start as usize;
                let end = start.saturating_add(r.len as usize);
                if end <= self.text_len as usize {
                    core::str::from_utf8(&self.text_buf[start..end]).unwrap_or("")
                } else {
                    ""
                }
            }
        }
    }

    /// Borrow the retained sample slice for a mounted `Sparkline` or sample-routed `Custom` node (`props.series`).
    #[inline]
    pub fn sparkline_samples(&self, series: u8) -> &[i16] {
        self.sparklines.slice(series)
    }

    pub(crate) fn remap_bindings_in_place(&mut self, draft_to_cand: &[crate::capacity::RawSlot]) {
        self.part_styles.remap_bindings_in_place(draft_to_cand);
        self.effects.remap_bindings_in_place(draft_to_cand);
        self.layout_extras.remap_bindings_in_place(draft_to_cand);
    }
}

impl Default for ScenePools {
    fn default() -> Self {
        Self::new()
    }
}

pub struct RetainedTree {
    #[cfg(liuli_page_ranges)]
    pub(crate) fixed_page: Option<&'static dyn crate::view::FixedPageInfo>,
    pub pools: ScenePools,
    pub(crate) text_geometry: TextGeometry,
    pub nodes: [RetainedNode; MAX_NODES],
    pub root: SlotLink,
    pub modal: SlotLink,
    #[cfg(feature = "page-transitions")]
    pub page_stage: SlotLink,
    pub overlays: [SlotLink; OVERLAY_POOL],
    pub overlay_count: [u8; HAS_OVERLAY_POOL as usize],
    pub scroll_views: [crate::capacity::NodeMask; crate::capacity::SCROLL as usize],
    pub occupied_mask: crate::capacity::NodeMask,
    pub motion_nodes: crate::capacity::NodeMask,
    #[cfg(feature = "interactions")]
    pub(crate) state_bits: [u8; MAX_NODES],
    #[cfg(feature = "interactions")]
    pub(crate) state_val_targets: [u16; MAX_NODES],
    pub active_count: u16,
    pub generation_hwm: [u32; MAX_NODES],
}

impl core::ops::Deref for RetainedTree {
    type Target = ScenePools;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.pools
    }
}

impl core::ops::DerefMut for RetainedTree {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.pools
    }
}

impl RetainedTree {
    /// Numeric bounds of an occupied slot, resolved against this tree's page.
    #[inline]
    pub fn numeric_range(&self, slot: usize) -> NumericRange {
        self.candidate_range(slot, &self.nodes[slot].props)
    }

    #[doc(hidden)]
    #[inline]
    pub fn candidate_range(&self, _slot: usize, _candidate: &MountedProps) -> NumericRange {
        #[cfg(liuli_page_ranges)]
        {
            let node = &self.nodes[_slot];
            if !node.occupied {
                return NumericRange::ZERO;
            }
            if node.kind.allows_numeric_bounds()
                && let Some(page) = self.fixed_page
            {
                return page.numeric_range(node.key, _slot);
            }
            NumericRange::DEFAULT
        }
        #[cfg(not(liuli_page_ranges))]
        {
            _candidate.numeric_range()
        }
    }

    /// Keep a captured value as the baseline for the next animated transition.
    #[doc(hidden)]
    pub fn accept_direct_value(&mut self, slot: usize) {
        let node = &self.nodes[slot];
        if let Some(target) = node.direct_value_target(|| self.numeric_range(slot)) {
            self.nodes[slot].style_target = target;
        }
    }

    /// Validate a candidate against this node's actual numeric bounds.
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn apply_candidate_fields(
        &self,
        slot: usize,
        candidate: &mut MountedProps,
        fields: crate::output::LeafFields,
    ) -> Result<(), crate::capacity::BuildError> {
        let kind = self.nodes[slot].kind;
        let range = fields.bounds_for_update(kind, || self.candidate_range(slot, candidate));
        fields.apply_with_range(kind, candidate, range)
    }

    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn apply_fields(
        &mut self,
        slot: usize,
        fields: crate::output::LeafFields,
    ) -> Result<(), crate::capacity::BuildError> {
        let kind = self.nodes[slot].kind;
        let range = fields.bounds_for_update(kind, || self.numeric_range(slot));
        fields.apply_with_range(kind, &mut self.nodes[slot].props, range)
    }

    /// Supply a standalone value only at custom drawing and layout boundaries.
    #[inline]
    pub fn with_props<T>(&self, slot: usize, visit: impl FnOnce(&StoredProps) -> T) -> T {
        self.with_candidate_props(slot, &self.nodes[slot].props, visit)
    }
    #[inline]
    pub(crate) fn with_candidate_props<T>(
        &self,
        _slot: usize,
        candidate: &MountedProps,
        visit: impl FnOnce(&StoredProps) -> T,
    ) -> T {
        #[cfg(liuli_page_ranges)]
        {
            if !self.nodes[_slot].occupied {
                return visit(&StoredProps::ZERO);
            }
            visit(&candidate.snapshot(self.numeric_range(_slot)))
        }
        #[cfg(not(liuli_page_ranges))]
        {
            visit(candidate)
        }
    }

    #[inline]
    pub fn child_effective_z(&self, parent_kind: NodeKind, slot: usize) -> i16 {
        #[cfg(feature = "overlays")]
        let explicit = self.layout_extras.z_index(slot);
        #[cfg(not(feature = "overlays"))]
        let explicit = 0i8;
        #[cfg(feature = "layout-plus")]
        if explicit == 0 && parent_kind == NodeKind::ScrollY && self.layout_extras.is_sticky(slot) {
            return 1;
        }
        let _ = (parent_kind, slot);
        i16::from(explicit)
    }

    #[inline]
    pub fn overlay_len(&self) -> usize {
        if HAS_OVERLAY_POOL {
            usize::from(self.overlay_count.first().copied().unwrap_or(0)).min(OVERLAY_POOL)
        } else {
            usize::from(self.modal.is_some())
        }
    }

    #[inline]
    pub fn overlay_slots(&self) -> &[SlotLink] {
        if HAS_OVERLAY_POOL {
            &self.overlays[..self.overlay_len()]
        } else if self.modal.is_some() {
            core::slice::from_ref(&self.modal)
        } else {
            &[]
        }
    }

    pub fn modal_key(&self) -> Option<Key> {
        self.modal.get().map(|slot| self.nodes[slot].key)
    }

    pub fn is_slot_and_ancestors_visible(&self, slot: usize) -> bool {
        let mut cur = SlotLink::from_slot(slot);
        while let Some(link) = cur
            && let Some(idx) = link.get()
        {
            let n = &self.nodes[idx];
            if !n.occupied || !n.props.visible() {
                return false;
            }
            cur = Some(n.parent);
        }
        true
    }

    #[inline]
    pub fn overlay_z_index(&self, slot: usize) -> i16 {
        #[cfg(feature = "overlays")]
        {
            i16::from(self.layout_extras.z_index(slot))
        }
        #[cfg(not(feature = "overlays"))]
        {
            let _ = slot;
            0i16
        }
    }

    #[inline]
    pub fn overlay_decl_index(&self, target_slot: usize) -> Option<usize> {
        self.overlay_slots()
            .iter()
            .position(|l| l.get() == Some(target_slot))
    }

    pub(crate) fn resolve_active_modal(&self) -> SlotLink {
        let mut best: Option<(i16, usize, usize)> = None;
        for (decl_idx, link) in self.overlay_slots().iter().enumerate() {
            let Some(slot) = link.get() else {
                continue;
            };
            let n = &self.nodes[slot];
            if !n.props.overlay_policy().traps_focus() || !self.is_slot_and_ancestors_visible(slot)
            {
                continue;
            }
            let z = self.overlay_z_index(slot);
            if best.is_none_or(|(bz, bd, _)| z > bz || (z == bz && decl_idx > bd)) {
                best = Some((z, decl_idx, slot));
            }
        }
        best.and_then(|(_, _, s)| SlotLink::from_slot(s))
            .unwrap_or(SlotLink::NONE)
    }

    pub(crate) fn visible_overlay_set_eq(&self, other: &Self) -> bool {
        let mut a = [(Key(0), 0u8, 0i16); OVERLAY_POOL];
        let mut a_len = 0usize;
        for link in self.overlay_slots() {
            if let Some(slot) = link.get()
                && self.is_slot_and_ancestors_visible(slot)
            {
                a[a_len] = (
                    self.nodes[slot].key,
                    self.nodes[slot].props.overlay_policy() as u8,
                    self.overlay_z_index(slot),
                );
                a_len += 1;
            }
        }
        let mut b = [(Key(0), 0u8, 0i16); OVERLAY_POOL];
        let mut b_len = 0usize;
        for link in other.overlay_slots() {
            if let Some(slot) = link.get()
                && other.is_slot_and_ancestors_visible(slot)
            {
                b[b_len] = (
                    other.nodes[slot].key,
                    other.nodes[slot].props.overlay_policy() as u8,
                    other.overlay_z_index(slot),
                );
                b_len += 1;
            }
        }
        a[..a_len] == b[..b_len]
    }

    #[inline]
    pub fn trapping_overlay_count(&self) -> usize {
        self.overlay_slots()
            .iter()
            .filter_map(|l| l.get())
            .filter(|&s| {
                let n = &self.nodes[s];
                n.occupied
                    && self.is_slot_and_ancestors_visible(s)
                    && n.props.overlay_policy().traps_focus()
            })
            .count()
    }

    pub fn scroll_slots(&self) -> impl Iterator<Item = (usize, &RetainedNode)> {
        let mut slots = self
            .scroll_views
            .first()
            .copied()
            .unwrap_or(crate::capacity::NodeMask::ZERO);
        core::iter::from_fn(move || slots.pop_first().map(|i| (i, &self.nodes[i])))
    }

    pub fn text_cache(&self, slot: usize) -> &TextCache {
        if self.nodes.get(slot).is_some_and(|n| {
            n.occupied && matches!(n.kind, NodeKind::Label | NodeKind::Button | NodeKind::Tab)
        }) {
            self.text_geometry.get(slot)
        } else {
            &TextCache::ZERO
        }
    }

    pub fn invalidate_text_measurements(&mut self) {
        self.text_geometry.entries.fill(TextCache::ZERO);
    }

    pub fn part_style(&self, key: Key) -> &crate::part_style::ResolvedParts {
        self.find_slot_by_key(key)
            .map_or(&crate::part_style::ResolvedParts::ZERO, |i| {
                self.part_styles.get(usize::from(i))
            })
    }

    pub fn surface_style(&self, key: Key) -> crate::effects::SurfaceStyle {
        self.find_slot_by_key(key)
            .map_or(crate::effects::SurfaceStyle::FLAT, |i| {
                self.effects.get(usize::from(i))
            })
    }

    /// Focus geometry in layout coordinates before ancestor projections. Includes the resolved
    /// part, available clearance and outer bounds used for damage and painting.
    pub fn focus_outline(&self, key: Key) -> Option<crate::composition::FocusOutline> {
        let slot = usize::from(self.find_slot_by_key(key)?);
        let node = &self.nodes[slot];
        if !node.props.focusable() || !node.props.focus_ring().enabled {
            return None;
        }
        Some(node.focus_outline(
            self.part_styles.get(slot),
            &self.effects.get(slot),
            node.clip_rect,
        ))
    }
    /// Visible output of this node, including an ancestor projecting its content alpha.
    pub(crate) fn style_bounds(&self, i: usize) -> Rect {
        let n = &self.nodes[i];
        let mut output = if n.kind == NodeKind::Tab
            && self.part_styles.get(i).indicator_transition
                == crate::part_style::IndicatorMotion::Slide
        {
            n.parent
                .get()
                .map_or(n.visible_rect, |p| self.nodes[p].visible_rect)
        } else {
            n.visible_rect
        };
        if n.props.visible() {
            let style = self.effects.get(i);
            output = output.union(
                crate::effects::effect_ink_bounds(n.layout_rect, &style).intersect(n.clip_rect),
            );
        }
        let (slots, styles) = self.effects.slots_and_styles();
        for (&slot, &style) in slots.iter().zip(styles) {
            let caster_idx = usize::from(slot);
            if caster_idx == i
                || !style
                    .composition
                    .is_some_and(|c| c.shadow_source == crate::composition::ShadowSource::Content)
            {
                continue;
            }
            if !self.is_visual_descendant_of(i as u16, u16::from(slot)) {
                continue;
            }
            let caster = &self.nodes[caster_idx];
            if caster.props.visible() {
                output = output.union(
                    crate::effects::effect_ink_bounds(caster.layout_rect, &style)
                        .intersect(caster.clip_rect),
                );
            }
        }
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            #[cfg(feature = "interactions")]
            {
                let overflow = self.layout_extras.paint_overflow(i);
                if overflow > 0 {
                    output = output.union(
                        n.layout_rect
                            .expand(u32::from(overflow))
                            .intersect(n.clip_rect),
                    );
                }
            }
            if n.props.unbounded_clip() {
                output = output.union(n.clip_rect);
            }
        }
        output
    }

    #[cfg(feature = "interactions")]
    #[inline]
    fn state_bit_target(&self, slot: usize, shift: u8) -> Option<i32> {
        let raw = (self.state_bits[slot] >> shift) & 0x03;
        if raw == 0 {
            None
        } else if raw >= 2 {
            Some(crate::time::ANIM_SCALE)
        } else {
            Some(0)
        }
    }

    #[cfg(feature = "interactions")]
    #[inline]
    fn set_state_bit_target(&mut self, slot: usize, shift: u8, target: i32) {
        let code = if target != 0 { 2u8 } else { 1u8 };
        self.state_bits[slot] = (self.state_bits[slot] & !(0x03u8 << shift)) | (code << shift);
    }

    pub fn sync_style_motion(
        &self,
        anims: &mut crate::time::AnimPool,
        now: crate::time::InstantMs,
        focused: Option<u16>,
        capture: crate::focus::CaptureKind,
    ) {
        if crate::capacity::MAX_ANIMATIONS == 0 {
            return;
        }
        use crate::focus::CaptureKind;
        #[cfg(any(feature = "interactions", feature = "widget-behaviors"))]
        use crate::time::AnimProp;
        use crate::view::MotionState;
        let mut mask = self.motion_nodes;
        while let Some(i) = mask.pop_first() {
            let n = &self.nodes[i];
            if !n.occupied {
                continue;
            }
            #[cfg(feature = "widget-behaviors")]
            let has_custom_channels = if self.layout_extras.has_custom_targets(i) {
                let damage = self.projected_style_bounds(i);
                for ch in 0..3u8 {
                    anims.update_rect(n.key, AnimProp::custom(ch), damage);
                }
                true
            } else {
                false
            };
            #[cfg(not(feature = "widget-behaviors"))]
            let has_custom_channels = false;

            if n.motion.state() != MotionState::None && !has_custom_channels {
                let target = n
                    .motion_target_with_bounds(focused == Some(i as u16), || self.numeric_range(i));
                // Once a drag wins, the slider must track the finger and losing buttons must release immediately.
                let direct = match (capture, n.motion.state()) {
                    (_, MotionState::Value) => capture.direct_value_owner() == Some(n.id(i as u16)),
                    (CaptureKind::Scrolling { scroll, .. }, MotionState::Pressed) => {
                        self.is_visual_descendant_of(i as u16, scroll.slot())
                    }
                    #[cfg(feature = "interactions")]
                    (CaptureKind::CustomPointer { id, .. }, MotionState::Pressed) => {
                        i as u16 != id.slot() && self.is_visual_descendant_of(i as u16, id.slot())
                    }
                    _ => false,
                };
                self.sync_leaf_target(i, n, target, direct, now, anims);
            }
            #[cfg(feature = "interactions")]
            {
                let mask = n.props.state_motion_mask();
                if !mask.is_empty() {
                    use crate::view::StateMotionMask;
                    let focused_i = focused == Some(i as u16);
                    let damage = self.projected_style_bounds(i);
                    let slider_direct = capture.direct_value_owner() == Some(n.id(i as u16));
                    let scroll_direct = matches!(capture, CaptureKind::Scrolling { scroll, .. } if self.is_visual_descendant_of(i as u16, scroll.slot()))
                        || {
                            #[cfg(feature = "interactions")]
                            {
                                matches!(capture, CaptureKind::CustomPointer { id, .. } if i as u16 != id.slot() && self.is_visual_descendant_of(i as u16, id.slot()))
                            }
                            #[cfg(not(feature = "interactions"))]
                            {
                                false
                            }
                        };
                    for (flag, state, prop, shift) in [
                        (
                            StateMotionMask::PRESSED,
                            MotionState::Pressed,
                            AnimProp::StatePressed,
                            0u8,
                        ),
                        (
                            StateMotionMask::CHECKED,
                            MotionState::Checked,
                            AnimProp::StateChecked,
                            2u8,
                        ),
                        (
                            StateMotionMask::FOCUSED,
                            MotionState::Focused,
                            AnimProp::StateFocused,
                            4u8,
                        ),
                    ] {
                        if !mask.contains(flag) {
                            continue;
                        }
                        let target = n.state_channel_target_with_bounds(focused_i, state, || {
                            self.numeric_range(i)
                        });
                        let direct = state == MotionState::Pressed && scroll_direct;
                        let prev = self.state_bit_target(i, shift);
                        let timing = n.transition_timing(state, target, &self.curves);
                        if timing.duration_ms == 0 || prev.is_none() || direct {
                            anims.clear_property(n.key, prop);
                        } else if let Some(prev_val) = prev
                            && prev_val != target
                        {
                            anims.start_with_curve(
                                n.key,
                                prop,
                                prev_val,
                                target,
                                now,
                                timing.duration_ms.into(),
                                damage,
                                timing.easing,
                                timing.curve,
                            );
                        }
                        anims.update_rect(n.key, prop, damage);
                    }
                    if mask.contains(StateMotionMask::VALUE) {
                        let target = n.state_channel_target_with_bounds(
                            focused_i,
                            MotionState::Value,
                            || self.numeric_range(i),
                        );
                        let prev_raw = self.state_val_targets[i];
                        let timing = n.transition_timing(MotionState::Value, target, &self.curves);
                        if timing.duration_ms == 0 || prev_raw == 0 || slider_direct {
                            anims.clear_property(n.key, AnimProp::StateValue);
                        } else if i32::from(prev_raw) - 1 != target {
                            anims.start_with_curve(
                                n.key,
                                AnimProp::StateValue,
                                i32::from(prev_raw) - 1,
                                target,
                                now,
                                timing.duration_ms.into(),
                                damage,
                                timing.easing,
                                timing.curve,
                            );
                        }
                        anims.update_rect(n.key, AnimProp::StateValue, damage);
                    }
                }
            }
        }
    }

    #[doc(hidden)]
    pub fn sync_leaf_target(
        &self,
        i: usize,
        n: &RetainedNode,
        target: i32,
        direct: bool,
        now: crate::time::InstantMs,
        anims: &mut crate::time::AnimPool,
    ) {
        use crate::time::AnimProp;
        let damage = self.projected_style_bounds(i);
        let instant = n.kind == NodeKind::Tab
            && self.part_styles.get(i).indicator_transition
                == crate::part_style::IndicatorMotion::Instant;
        let timing = n.transition_timing(n.motion.state(), target, &self.curves);
        if timing.duration_ms == 0 || n.style_target == 0 || direct || instant {
            anims.clear_property(n.key, AnimProp::Style);
        } else if i32::from(n.style_target) - 1 != target {
            anims.start_with_curve(
                n.key,
                AnimProp::Style,
                i32::from(n.style_target) - 1,
                target,
                now,
                timing.duration_ms.into(),
                damage,
                timing.easing,
                timing.curve,
            );
        }
        anims.update_rect(n.key, AnimProp::Style, damage);
    }

    pub fn accept_style_targets(&mut self, focused: Option<u16>) {
        let mut mask = self.motion_nodes;
        while let Some(i) = mask.pop_first() {
            if !self.nodes[i].occupied {
                continue;
            }
            if self.nodes[i].motion.state() != crate::view::MotionState::None {
                let target = self.nodes[i]
                    .motion_target_with_bounds(focused == Some(i as u16), || self.numeric_range(i));
                self.nodes[i].style_target = 1 + target as u16;
            }
            #[cfg(feature = "interactions")]
            {
                let mask = self.nodes[i].props.state_motion_mask();
                if !mask.is_empty() {
                    use crate::view::{MotionState, StateMotionMask};
                    let focused_i = focused == Some(i as u16);
                    for (flag, state, shift) in [
                        (StateMotionMask::PRESSED, MotionState::Pressed, 0u8),
                        (StateMotionMask::CHECKED, MotionState::Checked, 2u8),
                        (StateMotionMask::FOCUSED, MotionState::Focused, 4u8),
                    ] {
                        if mask.contains(flag) {
                            let target = self.nodes[i].state_channel_target_with_bounds(
                                focused_i,
                                state,
                                || self.numeric_range(i),
                            );
                            self.set_state_bit_target(i, shift, target);
                        } else {
                            self.state_bits[i] &= !(0x03u8 << shift);
                        }
                    }
                    if mask.contains(StateMotionMask::VALUE) {
                        let target = self.nodes[i].state_channel_target_with_bounds(
                            focused_i,
                            MotionState::Value,
                            || self.numeric_range(i),
                        );
                        self.state_val_targets[i] = 1 + target as u16;
                    } else {
                        self.state_val_targets[i] = 0;
                    }
                } else {
                    self.state_bits[i] = 0;
                    self.state_val_targets[i] = 0;
                }
            }
        }
    }

    pub const ZERO: Self = Self {
        #[cfg(liuli_page_ranges)]
        fixed_page: None,
        pools: ScenePools::ZERO,
        text_geometry: TextGeometry::EMPTY,
        nodes: [RetainedNode::EMPTY; MAX_NODES],
        root: SlotLink::NONE,
        modal: SlotLink::NONE,
        #[cfg(feature = "page-transitions")]
        page_stage: SlotLink::NONE,
        overlays: [SlotLink::NONE; OVERLAY_POOL],
        overlay_count: [0; HAS_OVERLAY_POOL as usize],
        scroll_views: [crate::capacity::NodeMask::ZERO; crate::capacity::SCROLL as usize],
        occupied_mask: crate::capacity::NodeMask::ZERO,
        motion_nodes: crate::capacity::NodeMask::ZERO,
        #[cfg(feature = "interactions")]
        state_bits: [0; MAX_NODES],
        #[cfg(feature = "interactions")]
        state_val_targets: [0; MAX_NODES],
        active_count: 0,
        generation_hwm: [0; MAX_NODES],
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    pub fn reset_pools(&mut self) {
        self.pools.reset();
    }

    pub fn reset_nodes_preserving_pools(&mut self) {
        #[cfg(liuli_page_ranges)]
        {
            self.fixed_page = None;
        }
        let mut mask = self.occupied_mask;
        while let Some(idx) = mask.pop_first() {
            let slot = &mut self.nodes[idx];
            slot.occupied = false;
            slot.parent = SlotLink::NONE;
            slot.first_child = SlotLink::NONE;
            slot.last_child = SlotLink::NONE;
            slot.next_sibling = SlotLink::NONE;
            slot.visible_rect = Rect::ZERO;
            slot.dirty_measure = false;
            slot.dirty_paint = false;
            slot.pressed = false;
        }
        self.occupied_mask = crate::capacity::NodeMask::ZERO;
        self.motion_nodes = crate::capacity::NodeMask::ZERO;
        self.root = SlotLink::NONE;
        self.modal = SlotLink::NONE;
        #[cfg(feature = "page-transitions")]
        {
            self.page_stage = SlotLink::NONE;
        }
        self.overlays.fill(SlotLink::NONE);
        self.overlay_count.fill(0);
        self.text_geometry.binding.fill(0);
        self.scroll_views.fill(crate::capacity::NodeMask::ZERO);
        #[cfg(feature = "interactions")]
        {
            self.state_bits.fill(0);
            self.state_val_targets.fill(0);
        }
        self.active_count = 0;
    }

    pub fn reset(&mut self) {
        self.reset_pools();
        self.reset_nodes_preserving_pools();
    }

    /// A reconciled fixed tree normally keeps its preorder slots. Verify the
    /// hint before falling back to a key search after insertions or reordering.
    pub fn find_slot_with_hint(&self, key: Key, hint: usize) -> Option<u16> {
        if self.occupied_mask.get(hint) && self.nodes[hint].key == key {
            Some(hint as u16)
        } else {
            self.find_slot_by_key(key)
        }
    }

    pub fn find_slot_by_key(&self, key: Key) -> Option<u16> {
        let mut mask = self.occupied_mask;
        while let Some(idx) = mask.pop_first() {
            if self.nodes[idx].key == key {
                return Some(idx as u16);
            }
        }
        None
    }

    pub fn get_id(&self, key: Key) -> Option<NodeId> {
        self.find_slot_by_key(key)
            .map(|slot| self.nodes[slot as usize].id(slot))
    }

    pub fn is_id_valid(&self, id: NodeId) -> bool {
        let idx = id.slot() as usize;
        if idx >= MAX_NODES {
            return false;
        }
        let n = &self.nodes[idx];
        n.occupied && n.generation == id.generation()
    }

    pub fn node_by_id(&self, id: NodeId) -> Option<&RetainedNode> {
        if self.is_id_valid(id) {
            Some(&self.nodes[id.slot() as usize])
        } else {
            None
        }
    }

    pub fn node_by_key(&self, key: Key) -> Option<&RetainedNode> {
        self.find_slot_by_key(key).map(|s| &self.nodes[s as usize])
    }

    pub fn is_descendant_of(&self, slot: u16, ancestor: u16) -> bool {
        let mut cur = SlotLink::from_slot_u16(slot);
        while let Some(link) = cur
            && let Some(idx) = link.get_u16()
        {
            if idx == ancestor {
                return true;
            }
            cur = Some(self.nodes[idx as usize].parent);
        }
        false
    }

    /// Return `true` when `slot` is in the visual subtree of `ancestor` (stopping across portaled overlays).
    pub fn is_visual_descendant_of(&self, slot: u16, ancestor: u16) -> bool {
        let mut cur = Some(slot);
        while let Some(idx) = cur {
            if idx == ancestor {
                return true;
            }
            cur = self.visual_parent_slot(idx);
        }
        false
    }

    pub fn is_effectively_enabled_and_visible(&self, slot: u16) -> bool {
        let mut cur = SlotLink::from_slot_u16(slot);
        while let Some(link) = cur
            && let Some(idx) = link.get()
        {
            let n = &self.nodes[idx];
            if !n.occupied || !n.props.visible() || !n.props.enabled() {
                return false;
            }
            cur = Some(n.parent);
        }
        true
    }
}

impl Default for RetainedTree {
    fn default() -> Self {
        Self::new()
    }
}
