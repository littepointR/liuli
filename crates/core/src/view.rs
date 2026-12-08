use core::fmt::{self, Write};

#[cfg(feature = "output-routing")]
mod fixed;
#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub mod fixed_page;
#[cfg(feature = "output-routing")]
use fixed::{FixedNode, FixedTree};
#[cfg(feature = "output-routing")]
pub use fixed_page::FixedPage;
#[cfg(feature = "output-routing")]
pub(crate) use fixed_page::MountFixedPage;
#[cfg(feature = "output-routing")]
use fixed_page::PageDefinition;

use crate::capacity::{BuildError, MAX_DEPTH, MAX_NODES, MAX_SPARKLINE_SAMPLES, MAX_SPARKLINES};

pub const BUTTON_ICON_SIZE: u32 = 14;
pub const BUTTON_ICON_GAP: u32 = 4;
pub const BUTTON_ICON_SPAN: u32 = BUTTON_ICON_SIZE + BUTTON_ICON_GAP;
use crate::geometry::{Rect, Rgb565, Size};
use crate::input::{InputSpec, PointerCaptureMode, PointerEvent, UiAction};
use crate::paint::{PaintOverride, PaintState};
use crate::props::{Button, Column, Label, LeafProps, Props, Root, Slider};
use crate::time::{Easing, InstantMs};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Change {
    Unchanged,
    View,
    #[cfg(feature = "output-routing")]
    Sources(u32),
}
impl Change {
    /// Combine ordered changes within one input batch. Structural invalidation dominates.
    pub fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unchanged, x) | (x, Self::Unchanged) => x,
            #[cfg(feature = "output-routing")]
            (Self::Sources(a), Self::Sources(b)) => Self::Sources(a | b),
            _ => Self::View,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Default)]
pub struct Key(pub u32);

impl Key {
    /// Derive a stable child or part key at `self.0 + offset`.
    #[inline]
    pub const fn sub(self, offset: u32) -> Self {
        Self(self.0.wrapping_add(offset))
    }
}

/// Literal leaf content carried entirely in the declared page.
#[derive(Clone, Copy)]
pub enum PageContent {
    Text(&'static str),
    Progress(i16),
}

/// One immutable location in a page, including every source driving its outputs.
#[derive(Clone, Copy)]
pub struct PageSite {
    pub label_variant: crate::props::LabelVariant,
    pub key: Key,
    pub kind: NodeKind,
    pub(super) parent: u16,
    pub(super) previous: u16,
    pub(crate) subtree_end: u16,
    literal: u16,
    pub sources: u32,
    /// Index within this kind's optional state pool.
    pub state_index: u16,
}

impl PageSite {
    pub const fn is_content_root(self) -> bool { self.parent == 0 }

    /// Parent in the content subtree, excluding the outer page root.
    pub const fn content_parent(self) -> usize { self.parent.saturating_sub(1) as usize }
}

/// Borrowed preorder of an embedded page. Its nodes belong to the fixed page in Flash.
#[derive(Clone, Copy)]
pub struct PageBody {
    sites: &'static [PageSite],
    literals: &'static [PageContent],
}

impl PageBody {
    pub fn order(&self) -> DeclaredOrder<'_> { DeclaredOrder { sites: self.sites, base: 1 } }

    pub const fn sites(self) -> &'static [PageSite] { self.sites }
    pub fn literal(self, site: &PageSite) -> Option<PageContent> { self.literals.get(usize::from(site.literal)).copied() }

    pub const fn node_count(self) -> usize { self.sites.len() }

    pub const fn count(self, kind: NodeKind) -> usize {
        let mut i = 0;
        let mut count = 0;
        while i < self.sites.len() {
            count += (self.sites[i].kind as u8 == kind as u8) as usize;
            i += 1;
        }
        count
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct PageRestore {
    pub scroll_key: Option<Key>,
    pub scroll_y: i32,
    pub focus_key: Option<Key>,
}

/// Geometry from a candidate layout, before any pixels or focus changes are published.
/// Adaptive components read their externally sized host and may select a different subtree.
pub struct LayoutContext<'a> {
    pub now: InstantMs,
    pub previous_tree: &'a crate::node::RetainedTree,
    pub tree: &'a crate::node::RetainedTree,
    pub fonts: &'a dyn crate::layout::TextMeasurer,
    pub focus: Option<Key>,
    pub requested_focus: Option<Key>,
}

impl LayoutContext<'_> {
    /// Layout bounds of `key` in the previous committed frame, if still mounted there.
    pub fn previous_rect(&self, key: Key) -> Option<Rect> {
        let slot = self.previous_tree.find_slot_by_key(key)?;
        Some(self.previous_tree.nodes[slot as usize].layout_rect)
    }

    /// Candidate layout bounds of `key` in the frame being prepared.
    pub fn current_rect(&self, key: Key) -> Option<Rect> {
        let slot = self.tree.find_slot_by_key(key)?;
        Some(self.tree.nodes[slot as usize].layout_rect)
    }
}

/// Scroll axis reported in [`ScrollUpdate`].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum ScrollAxis {
    Vertical = 0,
    Horizontal = 1,
}

/// Snapshot emitted to [`App::on_scroll_update`] when `App::NESTED_SCROLL` is enabled.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ScrollUpdate {
    pub key: Key,
    pub axis: ScrollAxis,
    pub offset: i32,
    pub max_offset: i32,
    pub viewport_extent: u32,
    pub content_extent: u32,
    pub delta: i32,
    pub phase: crate::focus::ScrollPhase,
}

pub trait App {
    type Model;
    /// The complete inputs to a cached layout. Use `()` with an ordinary scene.
    type ViewState: PartialEq + Clone;
    type Msg;

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change;
    #[cfg(not(feature = "output-routing"))]
    fn view(model: &Self::Model) -> impl crate::scene::Scene<Self::ViewState>;
    #[cfg(feature = "output-routing")]
    const OUTPUT_VIEW: Option<crate::output::OutputView<Self::Model, Self::ViewState>> = None;
    #[cfg(feature = "output-routing")]
    fn view(model: &Self::Model) -> impl crate::scene::Scene<Self::ViewState> {
        crate::output::declared_view::<Self>(model)
    }
    fn on_action(model: &Self::Model, event: UiAction) -> Option<Self::Msg>;

    /// Fields read directly by this custom node's model-dependent measurement, layout or
    /// paint callbacks. Unspecified custom nodes conservatively depend on every field.
    /// Return zero for a node whose model resources are fixed between structural commits.
    #[cfg(feature = "output-routing")]
    fn custom_view_sources(_model: &Self::Model, _key: Key) -> u32 {
        u32::MAX
    }

    /// Opt in when mounting components that depend on their allocated viewport.
    const ADAPTIVE_LAYOUT: bool = false;
    /// Return true only when another build is needed. Observed hosts must have
    /// a size independent of their adaptive content.
    fn resolve_layout(_model: &mut Self::Model, _layout: &mut LayoutContext<'_>) -> bool {
        false
    }
    fn layout_committed(_model: &mut Self::Model) {}

    /// Give the focused component first refusal of Back after editing and modal handling.
    fn local_back(_model: &Self::Model, _focus: Option<Key>) -> Option<Self::Msg> {
        None
    }

    /// Visit model-owned animations, including inactive ones. The engine advances them,
    /// coalesces wakeups and cancels a binding when its node leaves the committed tree.
    fn animations(
        _model: &mut Self::Model,
        _bind: &mut dyn FnMut(Key, &mut dyn crate::animation::Animation),
    ) {
    }

    /// Opt in when a binding changes only the output of paint_model/paint_override
    /// inside its mounted node. Geometry, hit testing and retained properties stay fixed.
    fn animation_paints_only(_key: Key) -> bool {
        false
    }

    /// State affected by advancing this model animation. Routed controls can declare their sources.
    fn animation_change(_key: Key) -> Change {
        Change::View
    }

    /// End a control's edit session when its logical focus leaves. Called before an input
    /// action on the next control, or after a model-driven change of page or focus. A
    /// composite editor may keep its draft while focus moves to its own soft keyboard.
    fn on_focus_lost(
        _model: &mut Self::Model,
        _page: u8,
        _key: Key,
        _next: Option<Key>,
        _now: InstantMs,
    ) -> Option<Change> {
        None
    }

    /// Bind host text input to a mounted editor while an auxiliary control such
    /// as its soft keyboard has navigation focus. The engine validates both
    /// controls in the active scope and retains the editor's lifetime identity.
    fn text_target_for_focus(_model: &Self::Model, focused: Key) -> Key {
        focused
    }

    fn accepts_text(_model: &Self::Model, _key: Key) -> bool {
        false
    }
    fn on_text(
        _model: &Self::Model,
        _key: Key,
        _input: crate::input::TextInput<'_>,
    ) -> Option<Self::Msg> {
        None
    }
    /// Apply borrowed text directly to model storage or dispatch the application's text message.
    fn update_text(
        model: &mut Self::Model,
        key: Key,
        input: crate::input::TextInput<'_>,
        now: InstantMs,
    ) -> Option<Change> {
        Self::on_text(model, key, input).map(|msg| Self::update(model, msg, now))
    }

    /// Intrinsic content size of a custom leaf, excluding padding.
    fn measure_custom(
        _model: &Self::Model,
        _key: Key,
        _font: FontId,
        _available: crate::geometry::Size,
        _metrics: crate::part_style::PartMetrics,
    ) -> crate::geometry::Size {
        crate::geometry::Size::zero()
    }

    /// Emit bounded paint commands for a custom leaf. All paint dependencies
    /// must be represented by its retained properties so damage stays correct.
    fn paint_custom(
        _key: Key,
        _props: &StoredProps,
        _canvas: &mut crate::paint::WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        Ok(())
    }

    /// Paint resources held by the model. With an output view, declare their dependencies
    /// in `custom_view_sources`. Ordinary scenes track resource changes via retained
    /// properties such as the custom revision.
    fn paint_model(
        _model: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut crate::paint::WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        Self::paint_custom(key, props, canvas)
    }

    /// Override or augment rendering of a built-in widget when `paint_mode == PaintMode::Override`.
    fn paint_override(
        _model: &Self::Model,
        _key: Key,
        _kind: NodeKind,
        _props: &StoredProps,
        _state: PaintState,
        _canvas: &mut crate::paint::WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        Ok(PaintOverride::Default)
    }

    /// Receive widget-local pointer down/move/up/cancel coordinates for nodes with `pointer_capture`.
    fn on_pointer(_model: &Self::Model, _key: Key, _event: PointerEvent) -> Option<Self::Msg> {
        None
    }

    /// Compute custom child rectangles and container size for `NodeKind::CustomContainer`.
    fn layout_custom(
        _model: &Self::Model,
        _key: Key,
        _child_sizes: &[Size],
        _available: Size,
        _out_rects: &mut [Rect],
    ) -> Size {
        Size::zero()
    }
    /// Opt this node into two-contact gesture arbitration.
    fn accepts_transform(_model: &Self::Model, _key: Key) -> bool {
        false
    }
    fn on_transform(
        _model: &Self::Model,
        _key: Key,
        _gesture: crate::input::TransformGesture,
    ) -> Option<Self::Msg> {
        None
    }

    /// Update virtual content when dragging, focus navigation or scroll animation changes its offset.
    fn on_scroll(_model: &Self::Model, _key: Key, _offset: i32) -> Option<Self::Msg> {
        None
    }

    /// Optionally bind a controller for programmatic commands. The engine supplies measured
    /// bounds, drag samples, release, animation ticks and wakeups automatically.
    fn scroll_controller(
        _model: &mut Self::Model,
        _key: Key,
    ) -> Option<&mut crate::time::ScrollPhysics> {
        None
    }

    /// Opt in to `on_pre_scroll`, `on_overscroll`, and `on_scroll_update` coordination callbacks.
    const NESTED_SCROLL: bool = false;

    /// Consume part or all of a scroll offset delta (e.g. collapsible header) before the viewport scrolls.
    /// Positive `delta` increases scroll offset (scrolls toward content end); negative `delta` decreases offset.
    /// Returns `(consumed_delta, change)` where `consumed_delta` is clamped between `0` and `delta`.
    fn on_pre_scroll(
        _model: &mut Self::Model,
        _scroll_key: Key,
        _delta: i32,
        _phase: crate::focus::ScrollPhase,
        _now: InstantMs,
    ) -> (i32, Change) {
        (0, Change::Unchanged)
    }

    /// Receive residual delta after the viewport clamps at `0` or `max_offset` (e.g. pull-to-refresh or glow).
    fn on_overscroll(
        _model: &mut Self::Model,
        _scroll_key: Key,
        _unconsumed_delta: i32,
        _at_end: bool,
        _phase: crate::focus::ScrollPhase,
        _now: InstantMs,
    ) -> Change {
        Change::Unchanged
    }

    /// Receive full scroll viewport metrics whenever scroll offset or phase updates.
    fn on_scroll_update(
        _model: &mut Self::Model,
        _update: ScrollUpdate,
        _now: InstantMs,
    ) -> Change {
        Change::Unchanged
    }

    fn next_deadline(_model: &Self::Model, _now: InstantMs) -> Option<InstantMs> {
        None
    }

    fn on_timer(_model: &mut Self::Model, _now: InstantMs) -> Change {
        Change::Unchanged
    }

    fn page_id(_model: &Self::Model) -> u8 {
        0
    }

    fn is_tab_key(_key: Key) -> bool {
        false
    }

    fn page_restore(_model: &Self::Model, _page: u8) -> PageRestore {
        PageRestore::default()
    }

    fn on_page_committed(
        _model: &mut Self::Model,
        _old_page: u8,
        _saved_focus: Option<Key>,
        _saved_scroll_key: Option<Key>,
        _saved_scroll_y: i32,
    ) {
    }

    /// Token identifying the model's currently active page for dual-page transitions.
    #[cfg(feature = "page-transitions")]
    fn current_page(model: &Self::Model) -> PageToken {
        PageToken::from_page_id(Self::page_id(model))
    }

    /// Active dual-page transition state, or `None` when idle.
    #[cfg(feature = "page-transitions")]
    fn transition(_model: &Self::Model) -> Option<ActiveTransition> {
        None
    }

    /// Build a specific page identified by `page` during a dual-page transition.
    ///
    /// Return `None` to fall back to the default `view(model, out)` (for example,
    /// when `page` matches [`App::current_page`]).
    #[cfg(feature = "page-transitions")]
    fn build_page(
        _model: &Self::Model,
        _page: PageToken,
        _out: &mut ViewBuilder<'_>,
    ) -> Option<Result<(), BuildError>> {
        None
    }
}

/// Compact identifier for a logical page during dual-page transitions.
#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct PageToken(pub u64);

#[cfg(feature = "page-transitions")]
impl PageToken {
    pub const ZERO: Self = Self(0);

    #[inline]
    pub const fn from_page_id(id: u8) -> Self {
        Self(id as u64)
    }

    #[inline]
    pub const fn new(tag: u16, data: u32) -> Self {
        Self(((tag as u64) << 32) | (data as u64))
    }

    #[inline]
    pub const fn tag(self) -> u16 {
        (self.0 >> 32) as u16
    }

    #[inline]
    pub const fn data(self) -> u32 {
        self.0 as u32
    }

    #[inline]
    pub const fn as_page_id(self) -> u8 {
        self.0 as u8
    }
}

/// Visual motion style for a dual-page transition.
#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum DualTransitionStyle {
    /// Both pages slide horizontally: underlay `0 -> -W`, overlay `+W -> 0`.
    PushLeft,
    /// Both pages slide horizontally: underlay `0 -> +W`, overlay `-W -> 0`.
    PushRight,
    /// Both pages slide vertically: underlay `0 -> -H`, overlay `+H -> 0`.
    PushUp,
    /// Both pages slide vertically: underlay `0 -> +H`, overlay `-H -> 0`.
    PushDown,
    /// Overlay slides in from the right over a parallaxing, dimmed underlay with a leading edge shadow.
    CoverLeft {
        /// Underlay parallax ratio in permille (`0..=1000`, e.g. `300` = `-0.30 * W`).
        parallax_permille: u16,
        /// Maximum underlay black scrim alpha (`0..=255`, e.g. `96`).
        scrim_alpha: u8,
        /// Drop-shadow width on overlay's leading edge in pixels (`0` = off).
        shadow_px: u8,
    },
    /// Reverse cover transition where overlay enters from the left.
    CoverRight {
        parallax_permille: u16,
        scrim_alpha: u8,
        shadow_px: u8,
    },
    /// Cross-fade between underlay and overlay (`layers` blends per-band; falls back to [`Self::COVER_LEFT`] without `layers`).
    CrossFade,
}

#[cfg(feature = "page-transitions")]
impl DualTransitionStyle {
    /// Standard iOS/Android-style push/swipe-back cover motion from the right.
    pub const COVER_LEFT: Self = Self::CoverLeft {
        parallax_permille: 300,
        scrim_alpha: 96,
        shadow_px: 12,
    };

    /// Reverse cover motion from the left.
    pub const COVER_RIGHT: Self = Self::CoverRight {
        parallax_permille: 300,
        scrim_alpha: 96,
        shadow_px: 12,
    };
}

/// Active dual-page transition state returned by [`App::transition`].
#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ActiveTransition {
    /// Bottom page (previous page on push, or destination page on pop/swipe-back).
    pub underlay: PageToken,
    /// Top page (entering page on push, or departing page on pop/swipe-back).
    pub overlay: PageToken,
    /// Visual transition style.
    pub style: DualTransitionStyle,
    /// Normalized progress in `0..=1000` (`0` = underlay fully visible, `1000` = overlay fully visible).
    pub progress_permille: u16,
    /// Keep refreshing `underlay` during the transition when data/timers change.
    pub live_underlay: bool,
}

#[cfg(feature = "page-transitions")]
impl ActiveTransition {
    #[inline]
    pub const fn new(
        underlay: PageToken,
        overlay: PageToken,
        style: DualTransitionStyle,
        progress_permille: u16,
    ) -> Self {
        let clamped = if progress_permille > 1000 {
            1000
        } else {
            progress_permille
        };
        Self {
            underlay,
            overlay,
            style,
            progress_permille: clamped,
            live_underlay: true,
        }
    }

    #[inline]
    pub const fn live_underlay(mut self, live: bool) -> Self {
        self.live_underlay = live;
        self
    }
}

/// 1-based slot link so `0` represents an empty link and types using it remain all-zero in `.bss`.
#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct SlotLink(crate::capacity::RawSlot);
const _: () = assert!(MAX_NODES < crate::capacity::RawSlot::MAX as usize);

impl SlotLink {
    pub const NONE: Self = Self(0);

    #[inline]
    pub const fn from_slot(slot: usize) -> Option<Self> {
        if slot < MAX_NODES {
            Some(Self((slot + 1) as crate::capacity::RawSlot))
        } else {
            None
        }
    }

    #[inline]
    pub const fn from_slot_u16(slot: u16) -> Option<Self> {
        if (slot as usize) < MAX_NODES {
            Some(Self((slot + 1) as crate::capacity::RawSlot))
        } else {
            None
        }
    }

    #[inline]
    pub const fn get(self) -> Option<usize> {
        if self.0 == 0 {
            None
        } else {
            let idx = (self.0 - 1) as usize;
            if idx < MAX_NODES { Some(idx) } else { None }
        }
    }

    #[inline]
    pub const fn get_u16(self) -> Option<u16> {
        if self.0 == 0 {
            None
        } else {
            let idx = (self.0 - 1) as usize;
            if idx < MAX_NODES {
                Some(idx as u16)
            } else {
                None
            }
        }
    }

    #[inline]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn is_some(self) -> bool {
        self.0 != 0
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct TextRange {
    pub start: u16,
    pub len: u16,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TextRef {
    Dynamic(TextRange),
    Static(&'static str),
}

impl Default for TextRef {
    fn default() -> Self {
        Self::Static("")
    }
}

impl From<&'static str> for TextRef {
    #[inline]
    fn from(s: &'static str) -> Self {
        Self::Static(s)
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum Length {
    #[default]
    Content = 0,
    Px(u32) = 1,
    Fill(u16) = 2,
}

/// Compact 4-byte `Length` stored in fixed `.bss` node pools (`0` = `Content`).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(transparent)]
pub struct PackedLength(u32);

impl PackedLength {
    pub const ZERO: Self = Self(0);
    const PX_MAX: u32 = 0x03FF_FFFF;
    const AUX4_SHIFT: u32 = 26;
    const AUX4_MASK: u32 = 0x0F << Self::AUX4_SHIFT;

    #[inline]
    pub const fn pack(len: Length) -> Self {
        match len {
            Length::Content => Self(0),
            Length::Px(px) => {
                let clamped = if px > Self::PX_MAX { Self::PX_MAX } else { px };
                Self(0x4000_0000 | clamped)
            }
            Length::Fill(w) => Self(0x8000_0000 | (w as u32)),
        }
    }

    #[inline]
    pub const fn unpack(self) -> Length {
        match self.0 >> 30 {
            1 => Length::Px(self.0 & Self::PX_MAX),
            2 => Length::Fill((self.0 & 0xFFFF) as u16),
            _ => Length::Content,
        }
    }

    #[inline]
    pub(crate) const fn with_aux4(self, aux: u8) -> Self {
        Self((self.0 & !Self::AUX4_MASK) | (((aux as u32) & 0x0F) << Self::AUX4_SHIFT))
    }

    #[inline]
    pub(crate) const fn aux4(self) -> u8 {
        ((self.0 & Self::AUX4_MASK) >> Self::AUX4_SHIFT) as u8
    }

    #[inline]
    pub const fn is_content(self) -> bool {
        (self.0 >> 30) == 0
    }

    #[inline]
    pub const fn is_fill(self) -> bool {
        (self.0 >> 30) == 2
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum Align {
    #[default]
    Start = 0,
    Center = 1,
    End = 2,
    Stretch = 3,
    Baseline = 4,
}

impl Align {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0x07 {
            1 => Self::Center,
            2 => Self::End,
            3 => Self::Stretch,
            4 => Self::Baseline,
            _ => Self::Start,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum LayoutDir {
    #[default]
    Ltr = 0,
    Rtl = 1,
}

impl LayoutDir {
    #[inline]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct EdgeInsets {
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    pub left: u16,
}

impl EdgeInsets {
    pub const ZERO: Self = Self {
        top: 0,
        right: 0,
        bottom: 0,
        left: 0,
    };

    #[inline]
    pub const fn all(v: u16) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    #[inline]
    pub const fn symmetric(horizontal: u16, vertical: u16) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    #[inline]
    pub const fn inline(start: u16, top: u16, end: u16, bottom: u16, dir: LayoutDir) -> Self {
        match dir {
            LayoutDir::Ltr => Self {
                top,
                right: end,
                bottom,
                left: start,
            },
            LayoutDir::Rtl => Self {
                top,
                right: start,
                bottom,
                left: end,
            },
        }
    }

    #[inline]
    pub const fn horizontal(self) -> u32 {
        self.left as u32 + self.right as u32
    }

    #[inline]
    pub const fn vertical(self) -> u32 {
        self.top as u32 + self.bottom as u32
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct FontId(pub u8);

#[allow(non_upper_case_globals)]
impl FontId {
    pub const Body16: Self = Self(0);
    pub const Small12: Self = Self(1);
    pub const Title20: Self = Self(2);
    pub const Display28: Self = Self(3);
    pub const fn from_raw(raw: u8) -> Self {
        Self(raw)
    }
}

/// Line-wrapping strategy for `PaintCmd::Text` and `TextMeasurer`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum WrapMode {
    /// Greedy per-character wrapping (default; matches baseline behavior).
    #[default]
    Char = 0,
    /// Word-boundary wrapping for ASCII and CJK kinsoku punctuation rules.
    Word = 1,
    /// Do not soft-wrap; break only at explicit `\n` / `\r\n` newlines.
    None = 2,
}

/// Truncation indicator placement when text exceeds its last allowed line.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum EllipsisMode {
    /// Clip without inserting an ellipsis indicator.
    None = 0,
    /// Truncate the end of the overflowing line and append `…` (default).
    #[default]
    End = 1,
    /// Truncate the start of the overflowing line and prepend `…`.
    Start = 2,
    /// Keep start and end of the overflowing line with `…` in the middle.
    Middle = 3,
}

impl EllipsisMode {
    #[inline]
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::None)
    }

    #[inline]
    pub const fn from_bool(enabled: bool) -> Self {
        if enabled { Self::End } else { Self::None }
    }

    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0b11 {
            0 => Self::None,
            2 => Self::Start,
            3 => Self::Middle,
            _ => Self::End,
        }
    }
}

/// Perceptual sRGB gamma compensation for alpha-blended glyph coverage.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum TextGamma {
    /// Linear coverage alpha (default; preserves baseline goldens).
    #[default]
    Linear = 0,
    /// Contrast-aware gamma compensation for crisp light/dark glyph weight.
    Perceptual = 1,
}

/// Physical RGB LCD subpixel stripe order for horizontal subpixel AA.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum SubpixelOrder {
    /// Grayscale coverage AA (best for rotated/AMOLED Pentile panels; default).
    #[default]
    None = 0,
    /// Horizontal Red-Green-Blue stripe order (e.g. standard RGB LCDs).
    Rgb = 1,
    /// Horizontal Blue-Green-Red stripe order.
    Bgr = 2,
}

/// Packed text flags. Bits `0..=5` fit in `StoredProps`, bit 6 selects no wrap,
/// and bit 7 marks alignment resolved to physical edges by the painter.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct TextStyleFlags(pub u8);

impl TextStyleFlags {
    pub const DEFAULT: Self = Self(0);

    /// The containing layout has already mapped Start and End to physical edges.
    pub const fn with_resolved_align(mut self, resolved: bool) -> Self {
        self.0 = (self.0 & 0x7f) | ((resolved as u8) << 7);
        self
    }

    pub const fn resolved_align(self) -> bool {
        self.0 & 0x80 != 0
    }

    #[inline]
    pub const fn wrap(self) -> WrapMode {
        if (self.0 & 0x40) != 0 {
            WrapMode::None
        } else if (self.0 & 0x01) != 0 {
            WrapMode::Word
        } else {
            WrapMode::Char
        }
    }

    #[inline]
    pub const fn underline(self) -> bool {
        (self.0 & 0x02) != 0
    }

    #[inline]
    pub const fn strikethrough(self) -> bool {
        (self.0 & 0x04) != 0
    }

    #[inline]
    pub const fn gamma(self) -> TextGamma {
        if (self.0 & 0x08) != 0 {
            TextGamma::Perceptual
        } else {
            TextGamma::Linear
        }
    }

    #[inline]
    pub const fn subpixel(self) -> SubpixelOrder {
        match (self.0 >> 4) & 0x03 {
            1 => SubpixelOrder::Rgb,
            2 => SubpixelOrder::Bgr,
            _ => SubpixelOrder::None,
        }
    }

    #[inline]
    pub const fn with_wrap(mut self, wrap: WrapMode) -> Self {
        self.0 &= !0x41;
        match wrap {
            WrapMode::Char => {}
            WrapMode::Word => self.0 |= 0x01,
            WrapMode::None => self.0 |= 0x40,
        }
        self
    }

    #[inline]
    pub const fn with_underline(mut self, enabled: bool) -> Self {
        self.0 = (self.0 & !0x02) | ((enabled as u8) << 1);
        self
    }

    #[inline]
    pub const fn with_strikethrough(mut self, enabled: bool) -> Self {
        self.0 = (self.0 & !0x04) | ((enabled as u8) << 2);
        self
    }

    #[inline]
    pub const fn with_gamma(mut self, gamma: TextGamma) -> Self {
        self.0 = (self.0 & !0x08) | (((gamma as u8) & 0x01) << 3);
        self
    }

    #[inline]
    pub const fn with_subpixel(mut self, order: SubpixelOrder) -> Self {
        self.0 = (self.0 & !0x30) | (((order as u8) & 0x03) << 4);
        self
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum TextAlign {
    #[default]
    Start = 0,
    Center = 1,
    End = 2,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum IconKind {
    #[default]
    None = 0,
    ChevronRight = 1,
    Check = 2,
    Warning = 3,
    Sliders = 4,
    Bell = 5,
    Moon = 6,
    Thermometer = 7,
    Reset = 8,
    Gauge = 9,
    Waveform = 10,
    Diagnostics = 11,
    /// Reserves the standard icon slot for a part painter.
    Custom = 12,
    Plus = 13,
    Minus = 14,
    ChevronLeft = 15,
    ChevronUp = 16,
    ChevronDown = 17,
    Calendar = 18,
    Clock = 19,
    Edit = 20,
    Search = 21,
    Lock = 22,
    Wifi = 23,
    Battery = 24,
    Info = 25,
    Error = 26,
    Play = 27,
    Pause = 28,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum StackAlign {
    #[default]
    TopStart = 0,
    TopCenter = 1,
    TopEnd = 2,
    CenterStart = 3,
    Center = 4,
    CenterEnd = 5,
    BottomStart = 6,
    BottomCenter = 7,
    BottomEnd = 8,
}

impl StackAlign {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0x0F {
            1 => Self::TopCenter,
            2 => Self::TopEnd,
            3 => Self::CenterStart,
            4 => Self::Center,
            5 => Self::CenterEnd,
            6 => Self::BottomStart,
            7 => Self::BottomCenter,
            8 => Self::BottomEnd,
            _ => Self::TopStart,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum PaintMode {
    #[default]
    Default = 0,
    Override = 1,
}

impl PaintMode {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0b11 {
            1 => Self::Override,
            _ => Self::Default,
        }
    }
}

/// Main-axis child distribution inside `Row` / `Column` containers when no `Length::Fill` children consume remaining space.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum Justify {
    #[default]
    Start = 0,
    Center = 1,
    End = 2,
    SpaceBetween = 3,
    SpaceAround = 4,
    SpaceEvenly = 5,
}

impl Justify {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0b111 {
            1 => Self::Center,
            2 => Self::End,
            3 => Self::SpaceBetween,
            4 => Self::SpaceAround,
            5 => Self::SpaceEvenly,
            _ => Self::Start,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum NodeKind {
    #[default]
    Label = 0,
    Root = 1,
    Row = 2,
    Column = 3,
    Stack = 4,
    ScrollY = 5,
    Button = 6,
    Toggle = 7,
    Slider = 8,
    Modal = 9,
    ProgressBar = 10,
    Sparkline = 11,
    Custom = 12,
    Wrap = 13,
    CustomContainer = 14,
    ScrollX = 15,
    Grid = 16,
    TabBar = 17,
    Tab = 18,
    TabPanel = 19,
}

#[cfg(any(
    liuli_page_ranges,
    all(
        feature = "output-routing",
        any(
            liuli_fixed_ranges,
            all(feature = "scene-planner", not(target_os = "none"))
        )
    )
))]
impl NodeKind {
    // Tabs and viewports carry keys, layout values or scroll offsets in these fields.
    pub(crate) const fn allows_numeric_bounds(self) -> bool {
        !matches!(
            self,
            Self::Tab | Self::TabBar | Self::TabPanel | Self::ScrollX | Self::ScrollY
        )
    }

    pub(crate) const fn uses_numeric_bounds(self, explicitly_ranged: bool) -> bool {
        matches!(
            self,
            Self::Slider
                | Self::ProgressBar
                | Self::Sparkline
                | Self::Custom
                | Self::CustomContainer
        ) || (explicitly_ranged && self.allows_numeric_bounds())
    }
}

impl NodeKind {
    pub(crate) const fn uses_text_slot(self) -> bool {
        matches!(self, Self::Label | Self::Button | Self::Tab)
    }

    pub const fn scrolls_x(self) -> bool {
        matches!(self, Self::ScrollX | Self::TabBar)
    }

    pub const fn is_scroll_view(self) -> bool {
        self.scrolls_x() || matches!(self, Self::ScrollY)
    }

    pub(crate) const fn layout_kind(self) -> Self {
        match self {
            Self::TabPanel => Self::Column,
            other => other,
        }
    }

    pub const fn is_container(self) -> bool {
        matches!(
            self,
            Self::Root
                | Self::Row
                | Self::Column
                | Self::Stack
                | Self::ScrollY
                | Self::ScrollX
                | Self::Modal
                | Self::Wrap
                | Self::CustomContainer
                | Self::Grid
                | Self::TabBar
                | Self::TabPanel
        )
    }

    /// True for standalone leaf node kinds that can repaint incrementally without
    /// rebuilding children or bypassing parent-owned bar indicators.
    pub const fn supports_incremental_paint(self) -> bool {
        !self.is_container() && !matches!(self, Self::Tab | Self::Sparkline)
    }
}

/// How an overlay interacts with focus trapping and scrim taps.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum OverlayPolicy {
    /// Traps navigation focus and consumes background touches without dismissing (default).
    #[default]
    Modal = 0,
    /// Traps navigation focus and emits `ActionKind::Dismiss` when tapping the backdrop outside content.
    LightDismiss = 1,
    /// Floats above content without trapping focus or consuming misses.
    Modeless = 2,
}

impl OverlayPolicy {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0b11 {
            1 => Self::LightDismiss,
            2 => Self::Modeless,
            _ => Self::Modal,
        }
    }

    #[inline]
    pub const fn traps_focus(self) -> bool {
        !matches!(self, Self::Modeless)
    }
}

/// Container-level focus boundary & single-entry group mechanism (`0..=7`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum FocusScope {
    /// Ordinary pass-through container: linear and 2D directional focus move freely across boundaries.
    #[default]
    None = 0,
    /// Closed focus loop inside container for both `Next/Prev` and 2D directional arrows; `Back` exits to parent entry.
    ScopeCycle = 1,
    /// `Next/Prev` cycles inside container; 2D directional arrows exit across container boundary when no forward candidate exists inside; `Back` exits to parent entry.
    ScopeDirectionalExit = 2,
    /// Pass-through boundary that remembers the last focused descendant when re-entered forward.
    ScopeRemember = 3,
    /// Roving single-entry group across ALL navigation directions; wraps at ends and immediately emits `Activate`.
    GroupImmediateWrap = 4,
    /// Roving single-entry group across ALL navigation directions; clamps at ends and immediately emits `Activate`.
    GroupImmediateClamp = 5,
    /// Roving single-entry group across ALL navigation directions; wraps at ends and defers `Activate` until explicit `Activate`.
    GroupDeferredWrap = 6,
    /// Roving single-entry group across ALL navigation directions; clamps at ends and defers `Activate` until explicit `Activate`.
    GroupDeferredClamp = 7,
}

impl FocusScope {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0b111 {
            1 => Self::ScopeCycle,
            2 => Self::ScopeDirectionalExit,
            3 => Self::ScopeRemember,
            4 => Self::GroupImmediateWrap,
            5 => Self::GroupImmediateClamp,
            6 => Self::GroupDeferredWrap,
            7 => Self::GroupDeferredClamp,
            _ => Self::None,
        }
    }

    #[inline]
    pub const fn is_boundary(self) -> bool {
        matches!(self, Self::ScopeCycle | Self::ScopeDirectionalExit)
    }

    #[inline]
    pub const fn remembers_entry(self) -> bool {
        matches!(
            self,
            Self::ScopeCycle | Self::ScopeDirectionalExit | Self::ScopeRemember
        )
    }

    #[inline]
    pub const fn group_params(self) -> Option<(bool, bool)> {
        match self {
            Self::GroupImmediateWrap => Some((true, true)),
            Self::GroupImmediateClamp => Some((false, true)),
            Self::GroupDeferredWrap => Some((true, false)),
            Self::GroupDeferredClamp => Some((false, false)),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_group(self) -> bool {
        self.group_params().is_some()
    }
}

/// Bitmask enabling simultaneous independent state transition channels on one widget.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct StateMotionMask(pub u8);

impl StateMotionMask {
    pub const NONE: Self = Self(0);
    pub const PRESSED: Self = Self(1 << 0);
    pub const CHECKED: Self = Self(1 << 1);
    pub const FOCUSED: Self = Self(1 << 2);
    pub const VALUE: Self = Self(1 << 3);

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self((self.0 | other.0) & 0x0F)
    }

    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        (self.0 & 0x0F) == 0
    }
}

/// Overflow policy for one semantic tab bar. Track widths are measured using the active font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabLayout {
    #[default]
    Scroll,
    Wrap {
        max_rows: u8,
    },
    Columns(u8),
}

const SCROLL_OFFSET_PRESENT: i16 = i16::MIN;
#[cfg(feature = "controlled-scroll")]
const SCROLL_OFFSET_CONTROLLED: i16 = i16::MIN + 1;

const fn pack_payload(bits: u32) -> (i16, i16) {
    let [a, b, c, d] = bits.to_le_bytes();
    (i16::from_le_bytes([a, b]), i16::from_le_bytes([c, d]))
}
fn unpack_payload(lo: i16, hi: i16) -> u32 {
    let [a, b] = lo.to_le_bytes();
    let [c, d] = hi.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// Visual press feedback applied to a button or container background when `pressed`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum PressFeedback {
    /// Legacy 3-step RGB565 darken (preserved for baseline goldens).
    #[default]
    Default,
    /// Disable pressed fill color change.
    None,
    /// Blend towards black by `amount` out of 15.
    Darken(u8),
    /// Blend towards white by `amount` out of 15.
    Lighten(u8),
    /// Blend towards `accent` by `amount` out of 15.
    AccentTint(u8),
}

impl PressFeedback {
    #[inline]
    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Default => 0,
            Self::None => 1,
            Self::Darken(a) => (1 << 4) | (if a > 15 { 15 } else { a }),
            Self::Lighten(a) => (2 << 4) | (if a > 15 { 15 } else { a }),
            Self::AccentTint(a) => (3 << 4) | (if a > 15 { 15 } else { a }),
        }
    }

    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        let raw = raw & 0x3F;
        let mode = raw >> 4;
        let amount = raw & 0x0F;
        match mode {
            0 => {
                if raw == 1 {
                    Self::None
                } else {
                    Self::Default
                }
            }
            1 => Self::Darken(amount),
            2 => Self::Lighten(amount),
            3 => Self::AccentTint(amount),
            _ => Self::Default,
        }
    }
}

/// A focus outline. By default a 2 px stroke follows the widget's corners.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct FocusRingStyle {
    pub enabled: bool,
    pub width: u8,
    pub offset: u8,
    /// Follow the widget's radius. Set to false to force square corners.
    pub rounded: bool,
}

impl FocusRingStyle {
    pub const DEFAULT: Self = Self {
        enabled: true,
        width: 2,
        offset: 2,
        rounded: true,
    };
    pub const OFF: Self = Self {
        enabled: false,
        width: 2,
        offset: 2,
        rounded: false,
    };

    #[inline]
    /// Set the clear distance between the body and the inner edge of the focus stroke.
    /// The combined stroke and gap can extend up to seven logical pixels.
    pub const fn with_gap(mut self, gap: u8) -> Self {
        let width = if self.width < 1 {
            1
        } else if self.width > 3 {
            3
        } else {
            self.width
        };
        let outer = width.saturating_add(gap);
        self.offset = if outer > 7 { 7 } else { outer };
        self
    }
    pub const fn to_raw(self) -> u8 {
        let w = if self.width < 1 {
            1
        } else if self.width > 3 {
            3
        } else {
            self.width
        };
        let o = if self.offset > 7 { 7 } else { self.offset };
        let packed = (self.enabled as u8) | (w << 1) | (o << 3) | ((self.rounded as u8) << 6);
        packed ^ 0x55
    }

    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        let r = (raw & 0x7F) ^ 0x55;
        let w = (r >> 1) & 0x03;
        Self {
            enabled: (r & 0x01) != 0,
            width: if w == 0 { 1 } else { w },
            offset: (r >> 3) & 0x07,
            rounded: (r & 0x40) != 0,
        }
    }

    /// Outer stroke bounds and radius before clipping to the viewport.
    pub fn outline_geometry(self, rect: Rect, clip: Rect, radius: u8) -> (Rect, u8) {
        let shape = crate::composition::FocusOutline::resolve(
            crate::composition::Outline::Surface,
            rect,
            radius,
            self,
            clip,
        );
        (shape.bounds, shape.radius.min(255) as u8)
    }
}

impl Default for FocusRingStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// State that supplies a normalized 0..=1000 target to a widget painter.
#[derive(Copy, Clone, Default, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum MotionState {
    #[default]
    None,
    Pressed,
    Checked,
    Focused,
    Value,
}

/// A paint-only transition. A zero duration still publishes the exact target.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct StateMotion {
    pub state: MotionState,
    pub duration_ms: u16,
    pub easing: Easing,
    pub curve: Option<&'static crate::animation::StyleCurve>,
}

/// Duration in milliseconds and built-in easing.
pub type TransitionTiming = (u16, Easing);

/// Each direction either names a local timing or requests the theme's.
/// The DSL folds a control-level override into omitted directions.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StateTransition {
    pub state: MotionState,
    pub enter: Option<TransitionTiming>,
    pub exit: Option<TransitionTiming>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Transitions {
    pub default: Option<TransitionTiming>,
    pub states: &'static [StateTransition],
}

#[derive(Copy, Clone)]
pub struct TransitionDefaults {
    pub normal: TransitionTiming,
    pub pressed: TransitionTiming,
    pub curve: Option<&'static crate::animation::StyleCurve>,
    pub reduced: bool,
}

impl MotionState {
    const CHANNELS: [Self; 4] = [Self::Pressed, Self::Checked, Self::Focused, Self::Value];

    fn mask(self) -> StateMotionMask {
        match self {
            Self::None => StateMotionMask::NONE,
            Self::Pressed => StateMotionMask::PRESSED,
            Self::Checked => StateMotionMask::CHECKED,
            Self::Focused => StateMotionMask::FOCUSED,
            Self::Value => StateMotionMask::VALUE,
        }
    }
}

impl Transitions {
    /// Resolve at mount, after theme inheritance, for both ROM and dynamic pages.
    pub fn apply(
        &'static self,
        kind: NodeKind,
        props: &mut NodeProps,
        defaults: Option<TransitionDefaults>,
    ) {
        let fallback = (props.motion_ms, props.anim_easing);
        let defaults = defaults.unwrap_or(TransitionDefaults {
            normal: fallback,
            pressed: fallback,
            curve: props.motion_curve,
            reduced: false,
        });
        let mut mask = props.state_motion_mask.union(props.motion_state.mask());
        for rule in self.states {
            mask = mask.union(rule.state.mask());
        }
        let primary = match kind {
            NodeKind::Slider | NodeKind::ProgressBar => MotionState::Value,
            NodeKind::Toggle | NodeKind::Tab => MotionState::Checked,
            // On single-channel builds an explicit page state gets the channel
            // before incidental theme feedback (e.g. the default pressed button).
            _ if !cfg!(feature = "interactions") && !self.states.is_empty() => self.states[0].state,
            _ if props.motion_state != MotionState::None => props.motion_state,
            _ if mask.is_empty() && kind == NodeKind::Button => MotionState::Pressed,
            _ => MotionState::CHANNELS
                .into_iter()
                .find(|s| mask.contains(s.mask()))
                .unwrap_or(MotionState::None),
        };
        props.motion_state = primary;
        mask = mask.union(primary.mask());
        if !cfg!(feature = "interactions") {
            mask = primary.mask();
        }
        props.state_motion_mask = StateMotionMask(mask.0 & !primary.mask().0);
        let profile = MotionProfile {
            rules: Some(self),
            pressed: defaults.pressed,
            curve: defaults.curve,
        };
        // Uniform controls use the existing inline duration and easing; no palette slot.
        let first = profile.timing(primary, true, defaults.normal);
        let uniform = MotionState::CHANNELS
            .into_iter()
            .filter(|s| mask.contains(s.mask()))
            .all(|s| {
                [true, false]
                    .into_iter()
                    .all(|enter| profile.timing(s, enter, defaults.normal).same_timing(first))
            });
        if defaults.reduced || props.reduced_motion || uniform {
            props.transitions = None;
            props.pressed_timing = (0, Easing::Linear);
            props.motion_ms = if defaults.reduced || props.reduced_motion {
                0
            } else {
                first.duration_ms
            };
            props.anim_easing = first.easing;
            props.motion_curve = first.curve;
        } else {
            props.transitions = Some(self);
            props.pressed_timing = defaults.pressed;
            (props.motion_ms, props.anim_easing) = defaults.normal;
            props.motion_curve = defaults.curve;
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct MotionProfile {
    rules: Option<&'static Transitions>,
    pressed: TransitionTiming,
    curve: Option<&'static crate::animation::StyleCurve>,
}

impl MotionProfile {
    // A zero-filled palette keeps statically allocated scene storage in .bss.
    pub(crate) const EMPTY: Self = Self {
        rules: None,
        curve: None,
        pressed: (0, Easing::Linear),
    };

    pub(crate) fn timing(
        self,
        state: MotionState,
        entering: bool,
        normal: TransitionTiming,
    ) -> StateMotion {
        let local =
            self.rules.and_then(
                |sheet| match sheet.states.iter().find(|r| r.state == state) {
                    Some(rule) if entering => rule.enter,
                    Some(rule) => rule.exit,
                    None => sheet.default,
                },
            );
        let fallback = if self.rules.is_some() && state == MotionState::Pressed {
            self.pressed
        } else {
            normal
        };
        let (duration_ms, easing) = local.unwrap_or(fallback);
        StateMotion {
            state,
            duration_ms,
            easing,
            curve: if local.is_none() { self.curve } else { None },
        }
    }
}

impl StateMotion {
    fn same_timing(self, other: Self) -> bool {
        self.duration_ms == other.duration_ms
            && self.easing == other.easing
            && self.curve == other.curve
    }
    pub const fn new(state: MotionState, duration_ms: u16, easing: Easing) -> Self {
        Self {
            state,
            duration_ms,
            easing,
            curve: None,
        }
    }
    pub const fn with_curve(mut self, curve: &'static crate::animation::StyleCurve) -> Self {
        self.curve = Some(curve);
        self
    }
}

/// Three low bits select the state. The remaining bits index a tree-local palette of custom curves.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct MotionBinding(u8);
impl MotionBinding {
    pub(crate) const EMPTY: Self = Self(0);
    fn new(state: MotionState, slot: u8) -> Self {
        Self(state as u8 | (slot << 3))
    }
    pub(crate) fn state(self) -> MotionState {
        match self.0 & 7 {
            1 => MotionState::Pressed,
            2 => MotionState::Checked,
            3 => MotionState::Focused,
            4 => MotionState::Value,
            _ => MotionState::None,
        }
    }
    #[cfg(feature = "widget-behaviors")]
    pub(crate) fn curve(
        self,
        curves: &CurvePalette,
    ) -> Option<&'static crate::animation::StyleCurve> {
        self.profile(curves).curve
    }
    pub(crate) fn profile(self, curves: &CurvePalette) -> MotionProfile {
        (self.0 >> 3)
            .checked_sub(1)
            .map_or(MotionProfile::EMPTY, |i| curves[i as usize])
    }
}
pub(crate) type CurvePalette = [MotionProfile; crate::capacity::MAX_ANIMATIONS];
const _: () = assert!(crate::capacity::MAX_ANIMATIONS < 32);

/// Interaction policy for a horizontal or vertical viewport, including a scrolling tab bar.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ScrollPolicy {
    pub inertia: bool,
    pub snap_step: u16,
    pub bounce_px: u16,
}
impl ScrollPolicy {
    pub const FREE: Self = Self {
        inertia: true,
        snap_step: 0,
        bounce_px: 0,
    };
    pub const DIRECT: Self = Self {
        inertia: false,
        snap_step: 0,
        bounce_px: 0,
    };
    pub const fn snap(step: u16) -> Self {
        Self {
            snap_step: step,
            ..Self::FREE
        }
    }
    pub const fn with_bounce(mut self, bounce_px: u16) -> Self {
        self.bounce_px = bounce_px;
        self
    }
}

// The field declaration also drives fixed-page literal projection. Each field gets a
// constant column; the compiler folds uniform values instead of linking N full records.
#[cfg(feature = "output-routing")]
macro_rules! literal_column {
    (min, $range:ident, $slot:ident) => {
        $range.min
    };
    (max, $range:ident, $slot:ident) => {
        $range.max
    };
    (step, $range:ident, $slot:ident) => {
        $range.step
    };
    ($field:ident, $range:ident, $slot:ident) => {
        const {
            let mut column = [D::NODES[0].base().$field; N];
            let mut i = 1;
            while i < N {
                column[i] = D::NODES[i].base().$field;
                i += 1;
            }
            column
        }
        [$slot]
    };
}

macro_rules! node_props {
    ($( $(#[$attr:meta])* pub $field:ident : $ty:ty, )*) => {
        #[derive(Copy, Clone, Eq, PartialEq, Debug)]
        pub struct NodeProps {
            $( $(#[$attr])* pub $field: $ty, )*
        }

        #[cfg(feature = "output-routing")]
        impl NodeProps {
            fn page_literal<const N: usize, D: PageDefinition<N>>(slot: usize, range: NumericRange) -> Self {
                Self { $($field: literal_column!($field, range, slot),)* }
            }
        }
    };
}

node_props! {
    pub geometry: Option<&'static crate::composition::WidgetGeometry>,
    pub scroll: Option<ScrollPolicy>,
    pub style_source: crate::style_source::StyleSource,
    /// Declarative part defaults and local overrides, interned by the scene builder.
    pub parts: crate::part_style::ResolvedParts,
    pub width: Length,
    pub height: Length,
    pub padding: EdgeInsets,
    pub gap: u16,
    pub align_cross: Align,
    pub bg: Option<Rgb565>,
    pub border_color: Option<Rgb565>,
    pub border_width: u8,
    pub radius: u8,
    pub fg: Rgb565,
    pub accent: Rgb565,
    pub focus_color: Rgb565,
    pub focus_ring: FocusRingStyle,
    pub press_feedback: PressFeedback,
    pub overlay_color: Rgb565,
    pub overlay_alpha: u8,
    pub text: TextRef,
    pub font: FontId,
    pub text_align: TextAlign,
    pub max_lines: u8,
    pub ellipsis: EllipsisMode,
    pub wrap: WrapMode,
    pub fit_font: bool,
    pub text_gamma: TextGamma,
    pub subpixel: SubpixelOrder,
    pub underline: bool,
    pub strikethrough: bool,
    pub letter_spacing: i8,
    pub line_spacing: i8,
    pub value: i16,
    pub min: i16,
    pub max: i16,
    pub step: i16,
    pub checked: bool,
    pub focusable: bool,
    pub enabled: bool,
    pub visible: bool,
    pub clickable: bool,
    pub icon: IconKind,
    pub theme_id: u16,
    pub series: u8,
    pub anim_easing: Easing,
    pub motion_state: MotionState,
    pub motion_ms: u16,
    pub motion_curve: Option<&'static crate::animation::StyleCurve>,
    pub transitions: Option<&'static Transitions>,
    #[doc(hidden)]
    pub pressed_timing: TransitionTiming,
    pub repeatable: bool,
    pub swipeable: bool,
    pub long_press: bool,
    pub toggle: bool,
    pub pointer_capture: PointerCaptureMode,
    pub editable: bool,
    pub segments: u8,
    pub nav_2d: bool,
    pub stay_editing_on_activate: bool,
    pub active_segment: Option<u8>,
    pub reduced_motion: bool,
    pub mirror_rtl_actions: bool,
    pub paint_mode: PaintMode,
    pub stack_align: StackAlign,
    pub justify: Justify,
    pub grid_cols: u8,
    pub overlay_policy: OverlayPolicy,
    pub focus_scope: FocusScope,
    pub ranged_value: bool,
    pub layout_dir: Option<LayoutDir>,
    pub clip_children: bool,
    pub state_motion_mask: StateMotionMask,
    pub smooth_corners: bool,
    pub unbounded_clip: bool,
    pub monochrome: Option<bool>,
}

impl Default for NodeProps {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeProps {
    #[cfg_attr(feature = "inspector", track_caller)]
    pub const fn new() -> Self {
        Self {
            geometry: None,
            scroll: None,
            style_source: crate::style_source::StyleSource::named("NodeProps").declared(),
            parts: crate::part_style::ResolvedParts::ZERO,
            width: Length::Content,
            height: Length::Content,
            padding: EdgeInsets::ZERO,
            gap: 0,
            align_cross: Align::Start,
            bg: None,
            border_color: None,
            border_width: 0,
            radius: 0,
            fg: Rgb565::new(31, 63, 31),
            accent: Rgb565::new(4, 34, 29),
            focus_color: Rgb565::new(31, 48, 0),
            focus_ring: FocusRingStyle::DEFAULT,
            press_feedback: PressFeedback::Default,
            overlay_color: Rgb565::new(0, 0, 0),
            overlay_alpha: 0,
            text: TextRef::Static(""),
            font: FontId::Body16,
            text_align: TextAlign::Start,
            max_lines: 0,
            ellipsis: EllipsisMode::End,
            wrap: WrapMode::Char,
            fit_font: false,
            text_gamma: TextGamma::Linear,
            subpixel: SubpixelOrder::None,
            underline: false,
            strikethrough: false,
            letter_spacing: 0,
            line_spacing: 0,
            value: 0,
            min: NumericRange::DEFAULT.min,
            max: NumericRange::DEFAULT.max,
            step: NumericRange::DEFAULT.step,
            checked: false,
            focusable: false,
            enabled: true,
            visible: true,
            clickable: false,
            icon: IconKind::None,
            theme_id: 0,
            series: 0,
            anim_easing: Easing::Linear,
            motion_state: MotionState::None,
            motion_ms: 0,
            motion_curve: None,
            transitions: None,
            pressed_timing: (0, Easing::Linear),
            repeatable: false,
            swipeable: false,
            long_press: false,
            toggle: false,
            pointer_capture: PointerCaptureMode::None,
            editable: false,
            segments: 1,
            nav_2d: false,
            stay_editing_on_activate: false,
            active_segment: None,
            reduced_motion: false,
            mirror_rtl_actions: false,
            paint_mode: PaintMode::Default,
            stack_align: StackAlign::TopStart,
            justify: Justify::Start,
            grid_cols: 0,
            overlay_policy: OverlayPolicy::Modal,
            focus_scope: FocusScope::None,
            ranged_value: false,
            layout_dir: None,
            clip_children: false,
            state_motion_mask: StateMotionMask::NONE,
            smooth_corners: false,
            unbounded_clip: false,
            monochrome: None,
        }
    }

    /// Merge a local override over the declaration's theme defaults.
    pub const fn with_parts(mut self, style: crate::part_style::ResolvedParts) -> Self {
        self.parts = self.parts.merge(style);
        self
    }

    #[inline]
    /// Initial offset for a scroll viewport when its keyed node is mounted.
    /// Subsequent commits preserve live input unless a scroll controller is bound.
    pub fn initial_scroll_offset(mut self, offset: i32) -> Self {
        self.step = SCROLL_OFFSET_PRESENT;
        (self.min, self.max) = pack_payload(offset.max(0) as u32);
        self
    }
    /// A model-owned offset. Pair this with App::on_scroll so gestures and
    /// virtual content are reconciled at the same position.
    #[cfg(feature = "controlled-scroll")]
    pub fn scroll_offset(self, offset: i32) -> Self {
        Self {
            step: SCROLL_OFFSET_CONTROLLED,
            ..self.initial_scroll_offset(offset)
        }
    }

    pub const fn geometry(mut self, geometry: &'static crate::composition::WidgetGeometry) -> Self {
        self.geometry = Some(geometry);
        self
    }

    pub const fn scroll_policy(mut self, policy: ScrollPolicy) -> Self {
        self.scroll = Some(policy);
        self
    }

    pub const fn state_motion(mut self, motion: StateMotion) -> Self {
        self.motion_state = motion.state;
        self.motion_ms = motion.duration_ms;
        self.motion_curve = motion.curve;
        self.anim_easing = motion.easing;
        self
    }

    pub const fn width(mut self, width: Length) -> Self {
        self.width = width;
        self
    }

    #[inline]
    pub const fn height(mut self, height: Length) -> Self {
        self.height = height;
        self
    }

    #[inline]
    pub const fn size(mut self, width: Length, height: Length) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    #[inline]
    pub const fn padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    #[inline]
    pub const fn gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    #[inline]
    pub const fn align_cross(mut self, align: Align) -> Self {
        self.align_cross = align;
        self
    }

    /// Explicit 1-bit monochrome hint (`None` inherits from parent node).
    #[inline]
    pub const fn monochrome(mut self, monochrome: bool) -> Self {
        self.monochrome = Some(monochrome);
        self
    }

    #[inline]
    pub const fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }

    #[inline]
    pub const fn grid_cols(mut self, cols: u8) -> Self {
        self.grid_cols = cols;
        self
    }
    pub const fn tab_layout(mut self, layout: TabLayout) -> Self {
        (self.max, self.grid_cols) = match layout {
            TabLayout::Scroll => (1, 0),
            TabLayout::Wrap { max_rows } => (if max_rows == 0 { 1 } else { max_rows as i16 }, 0),
            TabLayout::Columns(n) => (1, if n == 0 { 1 } else { n }),
        };
        self
    }
    pub const fn active_tab(mut self, key: Key) -> Self {
        (self.min, self.max) = pack_payload(key.0);
        self
    }

    #[inline]
    pub const fn bg(mut self, bg: Rgb565) -> Self {
        self.bg = Some(bg);
        self
    }

    #[inline]
    pub const fn fg(mut self, fg: Rgb565) -> Self {
        self.fg = fg;
        self
    }

    #[inline]
    pub const fn accent(mut self, accent: Rgb565) -> Self {
        self.accent = accent;
        self
    }

    #[inline]
    pub const fn border(mut self, color: Rgb565, width: u8) -> Self {
        self.border_color = Some(color);
        self.border_width = width;
        self
    }

    #[inline]
    pub const fn radius(mut self, radius: u8) -> Self {
        self.radius = radius;
        self
    }

    #[inline]
    pub const fn text(mut self, text: TextRef) -> Self {
        self.text = text;
        self
    }

    #[inline]
    pub const fn font(mut self, font: FontId) -> Self {
        self.font = font;
        self
    }

    #[inline]
    pub const fn text_align(mut self, align: TextAlign) -> Self {
        self.text_align = align;
        self
    }

    #[inline]
    pub const fn max_lines(mut self, max_lines: u8) -> Self {
        self.max_lines = max_lines;
        self
    }

    #[inline]
    pub const fn ellipsis(mut self, mode: EllipsisMode) -> Self {
        self.ellipsis = mode;
        self
    }

    #[inline]
    pub const fn wrap(mut self, wrap: WrapMode) -> Self {
        self.wrap = wrap;
        self
    }

    #[inline]
    pub const fn fit_font(mut self, enabled: bool) -> Self {
        self.fit_font = enabled;
        self
    }

    #[inline]
    pub const fn letter_spacing(mut self, spacing: i8) -> Self {
        self.letter_spacing = spacing;
        self
    }

    #[inline]
    pub const fn line_spacing(mut self, spacing: i8) -> Self {
        self.line_spacing = spacing;
        self
    }

    #[inline]
    pub const fn underline(mut self, enabled: bool) -> Self {
        self.underline = enabled;
        self
    }

    #[inline]
    pub const fn strikethrough(mut self, enabled: bool) -> Self {
        self.strikethrough = enabled;
        self
    }

    #[inline]
    pub const fn text_gamma(mut self, gamma: TextGamma) -> Self {
        self.text_gamma = gamma;
        self
    }

    #[inline]
    pub const fn subpixel(mut self, order: SubpixelOrder) -> Self {
        self.subpixel = order;
        self
    }

    #[inline]
    pub const fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    #[inline]
    pub const fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    #[inline]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[inline]
    pub const fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    #[inline]
    pub const fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// The raw numeric payload, including the bounds and step of a slider.
    #[inline]
    pub const fn numeric_range(&self) -> NumericRange {
        NumericRange {
            min: self.min,
            max: self.max,
            step: self.step,
        }
    }

    #[inline]
    pub const fn range(mut self, min: i16, max: i16, step: i16) -> Self {
        self.min = min;
        self.max = max;
        self.step = step;
        self
    }

    #[inline]
    pub const fn value(mut self, value: i16) -> Self {
        self.value = value;
        self
    }

    #[inline]
    pub const fn icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }

    #[inline]
    pub const fn stack_align(mut self, align: StackAlign) -> Self {
        self.stack_align = align;
        self
    }

    #[inline]
    pub const fn paint_mode(mut self, mode: PaintMode) -> Self {
        self.paint_mode = mode;
        self
    }

    #[inline]
    pub const fn pointer_capture(mut self, mode: PointerCaptureMode) -> Self {
        self.pointer_capture = mode;
        self
    }

    #[inline]
    pub const fn toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        if toggle {
            self.pointer_capture = PointerCaptureMode::None;
        }
        self
    }

    #[inline]
    pub const fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Set the number of internal editable segments (`1..=16`) for keyboard/encoder cycling.
    #[inline]
    pub const fn segments(mut self, segments: u8) -> Self {
        self.segments = if segments < 1 {
            1
        } else if segments > 16 {
            16
        } else {
            segments
        };
        self
    }

    /// Route directional `Nav` events into `UiAction` as `ActionKind::Nav` while editing.
    #[inline]
    pub const fn nav_2d(mut self, enabled: bool) -> Self {
        self.nav_2d = enabled;
        self
    }

    /// Keep `editing == true` when `Activate` fires while editing (e.g. keyboard/multiline commit).
    #[inline]
    pub const fn stay_editing_on_activate(mut self, enabled: bool) -> Self {
        self.stay_editing_on_activate = enabled;
        self
    }

    /// Mark reduced motion preference for animated custom widgets (`Marquee`).
    #[inline]
    pub const fn reduced_motion(mut self, enabled: bool) -> Self {
        self.reduced_motion = enabled;
        self
    }

    /// Synchronize the initial or active multi-segment index (`0..=15`) when editing.
    #[inline]
    pub const fn active_segment(mut self, segment: Option<u8>) -> Self {
        self.active_segment = match segment {
            Some(s) if s > 15 => Some(15),
            other => other,
        };
        self
    }

    /// Mirror directional `Left`/`Right` and multi-segment step actions in `focus` when inherited RTL is active.
    #[inline]
    pub const fn mirror_rtl_actions(mut self, enabled: bool) -> Self {
        self.mirror_rtl_actions = enabled;
        self
    }

    /// Apply an open [`InputSpec`] role preset (`focusable`, `clickable`, `editable`, `repeatable`,
    /// `long_press`, `swipeable`, `toggle`, `pointer_capture`, `segments`, and `nav_2d`) in one declaration.
    #[inline]
    pub const fn input(mut self, spec: InputSpec) -> Self {
        self.focusable = spec.focusable;
        self.clickable = spec.clickable;
        self.editable = spec.editable;
        self.repeatable = spec.repeatable;
        self.long_press = spec.long_press;
        self.swipeable = spec.swipeable;
        self.toggle = spec.toggle;
        self.pointer_capture = spec.pointer_capture;
        self.segments = spec.normalized_segments();
        self.nav_2d = spec.nav_2d;
        self
    }

    #[inline]
    pub const fn overlay_policy(mut self, policy: OverlayPolicy) -> Self {
        self.overlay_policy = policy;
        self
    }

    #[inline]
    pub const fn focus_scope(mut self, scope: FocusScope) -> Self {
        self.focus_scope = scope;
        self
    }

    #[inline]
    pub const fn ranged_value(mut self, enabled: bool) -> Self {
        self.ranged_value = enabled;
        self
    }

    #[inline]
    pub const fn dir(mut self, dir: LayoutDir) -> Self {
        self.layout_dir = Some(dir);
        self
    }

    #[inline]
    pub const fn clip_children(mut self, clip: bool) -> Self {
        self.clip_children = clip;
        self
    }

    #[inline]
    pub const fn smooth_corners(mut self, enabled: bool) -> Self {
        self.smooth_corners = enabled;
        self
    }

    #[inline]
    pub const fn unbounded_clip(mut self, enabled: bool) -> Self {
        self.unbounded_clip = enabled;
        self
    }

    #[inline]
    pub const fn state_motion_channels(
        mut self,
        mask: StateMotionMask,
        duration_ms: u16,
        easing: Easing,
    ) -> Self {
        self.state_motion_mask = StateMotionMask(mask.0 & 0x0F);
        self.motion_ms = duration_ms;
        self.anim_easing = easing;
        self
    }
}

#[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
const MODE_STATE_MOTION_SHIFT: u8 = 2;
#[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
const MODE_STATE_MOTION_MASK: u8 = 0x0F << MODE_STATE_MOTION_SHIFT;
#[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
const MODE_SMOOTH_CORNERS: u8 = 1 << 6;
#[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
const MODE_UNBOUNDED_CLIP: u8 = 1 << 7;

const SCOPE_MASK: u8 = 0b111;
const POLICY_SHIFT: u8 = 3;
const POLICY_MASK: u8 = 0b11 << POLICY_SHIFT;
const FLAG_RANGED_VALUE: u8 = 1 << 5;
const SCOPE_FLAG_RTL: u8 = 1 << 6;
const SCOPE_FLAG_CLIP_CHILDREN: u8 = 1 << 7;

const EXT_POINTER_CAPTURE_MASK: u16 = 0b111;
const EXT_CAPTURE_TOGGLE: u16 = 7;
const EXT_FLAG_EDITABLE: u16 = 1 << 11;
const EXT_PAINT_MODE_SHIFT: u16 = 3;
const EXT_PAINT_MODE_MASK: u16 = 0b01 << EXT_PAINT_MODE_SHIFT;
const EXT_WRAP_NONE: u16 = 1 << 4;
// Nine stack positions and six main-axis alignments fit in six bits together.
const STACK_POSITIONS: u16 = StackAlign::BottomEnd as u16 + 1;
const EXT_ALIGNMENT_SHIFT: u16 = 5;
const EXT_ALIGNMENT_MASK: u16 = 0x3f << EXT_ALIGNMENT_SHIFT;
const EXT_FIT_FONT: u16 = 1 << 15;

const FLAG_TEXT_DYN: u16 = 1 << 8;
const FLAG_HAS_BG: u16 = 1 << 0;
const FLAG_HAS_BORDER: u16 = 1 << 1;
const FLAG_NAV_2D: u16 = 1 << 2;
const FLAG_CHECKED: u16 = 1 << 3;
const FLAG_FOCUSABLE: u16 = 1 << 4;
const FLAG_ENABLED: u16 = 1 << 5;
const FLAG_VISIBLE: u16 = 1 << 6;
const FLAG_CLICKABLE: u16 = 1 << 7;
const FLAG_STATE_MOTION: u16 = 1 << 9;
const TEXT_ALIGN_SHIFT: u16 = 10;
const TEXT_ALIGN_MASK: u16 = 0b11 << TEXT_ALIGN_SHIFT;
const FLAG_EASE_OUT_CUBIC: u16 = 1 << 12;
const FLAG_SWIPE: u16 = 1 << 14;
const FLAG_LONG_PRESS: u16 = 1 << 15;
const FLAG_REPEATABLE: u16 = 1 << 13;

/// Zero-initializable node property representation stored in static pools (`Storage`).
const ALIGN_CROSS_MASK: u8 = 0x07;
const ALIGN_MONOCHROME_BIT: u8 = 0x08;
const ALIGN_SEGMENTS_SHIFT: u8 = 4;

// Only standalone fixed-page props carry an independent range representation.
#[cfg(all(liuli_fixed_ranges, not(liuli_direct_ranges)))]
type StandaloneRange = u8;
#[cfg(liuli_direct_ranges)]
type StandaloneRange = NumericRange;

/// An independently owned property value for drawing or application callbacks.
pub type StoredProps = PackedProps<{ cfg!(liuli_page_ranges) as usize }>;
/// Attached nodes read immutable numeric bounds from their page declaration.
pub type MountedProps = PackedProps<0>;

macro_rules! packed_props {
    ($( $(#[$meta:meta])* $vis:vis $field:ident: $ty:ty, )*) => {
        #[derive(Copy, Clone, Eq, PartialEq, Debug)]
        pub struct PackedProps<const N: usize> {
            $( $(#[$meta])* $vis $field: $ty, )*
            #[cfg(liuli_fixed_ranges)]
            standalone_range: [StandaloneRange; N],
        }
        #[cfg(liuli_page_ranges)]
        impl<const N: usize> PackedProps<N> {
            #[inline]
            fn with_standalone_range<const M: usize>(&self, range: [StandaloneRange; M]) -> PackedProps<M> {
                PackedProps { $( $(#[$meta])* $field: self.$field, )* standalone_range: range }
            }
        }
    };
}
packed_props! {
    pub width: PackedLength,
    pub height: PackedLength,
    pub padding: EdgeInsets,
    pub gap: u16,
    align_raw: u8,
    pub border_width: u8,
    pub radius: u8,
    pub focus_ring_raw: u8,
    pub press_feedback_raw: u8,
    #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
    pub mode_flags: u8,
    pub bg_raw: Rgb565,
    pub border_raw: Rgb565,
    pub fg: Rgb565,
    pub accent: Rgb565,
    pub focus_color: Rgb565,
    pub overlay_color: Rgb565,
    pub overlay_alpha: u8,
    pub text_style_raw: u8,
    extended_font: [FontId; (crate::capacity::FONT_SLOTS > 4) as usize],
    pub letter_spacing: i8,
    pub line_spacing: i8,
    pub geometry: Option<&'static crate::composition::WidgetGeometry>,
    text: TextRef,
    pub max_lines: u8,
    pub value: i16,
    #[cfg(not(liuli_fixed_ranges))]
    pub min: i16,
    #[cfg(not(liuli_fixed_ranges))]
    pub max: i16,
    #[cfg(not(liuli_fixed_ranges))]
    pub step: i16,
    pub icon: IconKind,
    pub series: u8,
    pub theme_id: u16,
    pub flags: u16,
    pub ext_flags: u16,
}

/// Numeric bounds and quantization step used by a range-bearing control.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NumericRange {
    pub min: i16,
    pub max: i16,
    pub step: i16,
}

impl NumericRange {
    pub const ZERO: Self = Self {
        min: 0,
        max: 0,
        step: 0,
    };
    pub const DEFAULT: Self = Self {
        min: 0,
        max: 100,
        step: 1,
    };

    pub const fn same(self, other: Self) -> bool {
        self.min == other.min && self.max == other.max && self.step == other.step
    }

    #[cfg(all(liuli_fixed_ranges, not(liuli_direct_ranges)))]
    pub(super) const fn table_index(self) -> Option<u8> {
        if self.same(Self::DEFAULT) {
            return Some(0);
        }
        let ranges = &crate::capacity::FIXED_NUMERIC_RANGES;
        let mut low = 0;
        let mut high = ranges.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let r = ranges[mid];
            if r.same(self) {
                return Some((mid + 1) as u8);
            }
            if r.min < self.min
                || (r.min == self.min
                    && (r.max < self.max || (r.max == self.max && r.step < self.step)))
            {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        None
    }
}

#[cfg(liuli_fixed_ranges)]
impl<const N: usize> PackedProps<N> {
    #[inline]
    fn own_range(&self) -> &NumericRange {
        if self.align_raw == 0 {
            return &NumericRange::ZERO;
        }
        #[cfg(liuli_direct_ranges)]
        {
            self.standalone_range
                .first()
                .unwrap_or(&NumericRange::DEFAULT)
        }
        #[cfg(not(liuli_direct_ranges))]
        match self.standalone_range.first().copied() {
            Some(tag @ 1..) => &crate::capacity::FIXED_NUMERIC_RANGES[tag as usize - 1],
            _ => &NumericRange::DEFAULT,
        }
    }
}

#[cfg(liuli_fixed_ranges)]
impl core::ops::Deref for StoredProps {
    type Target = NumericRange;
    fn deref(&self) -> &NumericRange {
        self.own_range()
    }
}

impl StoredProps {
    pub fn clamped_value(&self, value: i16) -> i16 {
        value.clamp(self.min, self.max)
    }

    /// Numeric payload of an independently owned property value.
    pub fn numeric_range(&self) -> NumericRange {
        NumericRange {
            min: self.min,
            max: self.max,
            step: self.step,
        }
    }
}

impl<const N: usize> PackedProps<N> {
    /// Viewports reuse the value and line-count payloads, which only leaves consume.
    pub fn scroll_policy(&self) -> Option<ScrollPolicy> {
        (self.max_lines != 0).then_some(ScrollPolicy {
            inertia: self.max_lines == 2,
            snap_step: self.value as u16,
            bounce_px: u16::from_le_bytes([self.letter_spacing as u8, self.line_spacing as u8]),
        })
    }

    pub const ZERO: Self = Self {
        width: PackedLength::ZERO,
        height: PackedLength::ZERO,
        padding: EdgeInsets::ZERO,
        gap: 0,
        align_raw: 0,
        border_width: 0,
        radius: 0,
        focus_ring_raw: 0,
        press_feedback_raw: 0,
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        mode_flags: 0,
        bg_raw: Rgb565::new(0, 0, 0),
        border_raw: Rgb565::new(0, 0, 0),
        fg: Rgb565::new(0, 0, 0),
        accent: Rgb565::new(0, 0, 0),
        focus_color: Rgb565::new(0, 0, 0),
        overlay_color: Rgb565::new(0, 0, 0),
        overlay_alpha: 0,
        text_style_raw: 0,
        extended_font: [FontId::Body16; (crate::capacity::FONT_SLOTS > 4) as usize],
        letter_spacing: 0,
        line_spacing: 0,
        geometry: None,
        text: TextRef::Dynamic(TextRange { start: 0, len: 0 }),
        max_lines: 0,
        value: 0,
        #[cfg(all(liuli_fixed_ranges, not(liuli_direct_ranges)))]
        standalone_range: [0; N],
        #[cfg(liuli_direct_ranges)]
        standalone_range: [NumericRange::ZERO; N],
        #[cfg(not(liuli_fixed_ranges))]
        min: 0,
        #[cfg(not(liuli_fixed_ranges))]
        max: 0,
        #[cfg(not(liuli_fixed_ranges))]
        step: 0,
        icon: IconKind::None,
        series: 0,
        theme_id: 0,
        flags: 0,
        ext_flags: 0,
    };
}

impl StoredProps {
    /// Pack standalone drawing properties. In a fixed-range firmware use
    /// `try_from_props` when the range is determined at run time.
    pub fn from_props(p: NodeProps) -> Self {
        Self::try_from_props(p).expect("numeric payload exceeds the fixed range plan")
    }

    pub fn try_from_props(p: NodeProps) -> Result<Self, BuildError> {
        if p.pointer_capture == PointerCaptureMode::LinearX && (p.min > p.max || p.step <= 0) {
            return Err(BuildError::InvalidRange);
        }
        #[cfg(all(liuli_fixed_ranges, not(liuli_direct_ranges)))]
        let range = p
            .numeric_range()
            .table_index()
            .ok_or(BuildError::InvalidRange)?;
        #[cfg(liuli_direct_ranges)]
        let range = p.numeric_range();
        let kind = if p.grid_cols > 0 {
            NodeKind::Grid
        } else if p.series > 0 && !p.editable {
            NodeKind::Sparkline
        } else {
            NodeKind::Custom
        };
        Ok(Self::pack(
            &p,
            kind,
            false,
            false,
            #[cfg(liuli_fixed_ranges)]
            [range; cfg!(liuli_page_ranges) as usize],
        ))
    }
}

impl<const N: usize> PackedProps<N> {
    fn pack(
        p: &NodeProps,
        kind: NodeKind,
        inherited_mono: bool,
        inherited_rtl: bool,
        #[cfg(liuli_fixed_ranges)] standalone_range: [StandaloneRange; N],
    ) -> Self {
        let scroll_view = kind.is_scroll_view();
        let mut flags = if p.motion_state == MotionState::None {
            0
        } else {
            FLAG_STATE_MOTION
        };
        let bg_raw = match p.bg {
            Some(c) => {
                flags |= FLAG_HAS_BG;
                c
            }
            None => Rgb565::new(0, 0, 0),
        };
        let border_raw = match p.border_color {
            Some(c) => {
                flags |= FLAG_HAS_BORDER;
                c
            }
            None => Rgb565::new(0, 0, 0),
        };
        let eff_ellipsis = p.ellipsis;
        if p.nav_2d {
            flags |= FLAG_NAV_2D;
        }
        if p.checked {
            flags |= FLAG_CHECKED;
        }
        if p.focusable {
            flags |= FLAG_FOCUSABLE;
        }
        if p.enabled {
            flags |= FLAG_ENABLED;
        }
        if p.visible {
            flags |= FLAG_VISIBLE;
        }
        if p.clickable {
            flags |= FLAG_CLICKABLE;
        }
        let text_style_flags = TextStyleFlags::DEFAULT
            .with_wrap(p.wrap)
            .with_underline(p.underline)
            .with_strikethrough(p.strikethrough)
            .with_gamma(p.text_gamma)
            .with_subpixel(p.subpixel);
        let text_style_raw = (text_style_flags.0 & 63) | ((p.font.0 & 3) << 6);
        flags |= ((p.text_align as u16) << TEXT_ALIGN_SHIFT) & TEXT_ALIGN_MASK;
        if p.anim_easing as u8 & 1 != 0 {
            flags |= FLAG_EASE_OUT_CUBIC;
        }
        if p.swipeable {
            flags |= FLAG_SWIPE;
        }
        if p.long_press {
            flags |= FLAG_LONG_PRESS;
        }
        if p.repeatable {
            flags |= FLAG_REPEATABLE;
        }
        if matches!(p.text, TextRef::Dynamic(_)) {
            flags |= FLAG_TEXT_DYN;
        }
        let is_slider = kind == NodeKind::Slider;
        let eff_editable = p.editable || is_slider;
        let eff_capture = if is_slider && p.pointer_capture == PointerCaptureMode::None {
            PointerCaptureMode::LinearX
        } else {
            p.pointer_capture
        };
        let eff_ranged =
            p.ranged_value || is_slider || matches!(eff_capture, PointerCaptureMode::LinearX);
        let eff_toggle = p.toggle
            || (kind == NodeKind::Toggle
                && eff_capture == PointerCaptureMode::None
                && !eff_editable);
        let mut ext_flags = if eff_toggle && eff_capture == PointerCaptureMode::None {
            EXT_CAPTURE_TOGGLE
        } else {
            eff_capture as u16
        };
        ext_flags |= ((p.anim_easing as u16) >> 1) << 12;
        if eff_editable {
            ext_flags |= EXT_FLAG_EDITABLE;
        }
        if matches!(p.wrap, WrapMode::None) {
            ext_flags |= EXT_WRAP_NONE;
        }
        if p.fit_font {
            ext_flags |= EXT_FIT_FONT;
        }
        ext_flags |= ((p.paint_mode as u16) << EXT_PAINT_MODE_SHIFT) & EXT_PAINT_MODE_MASK;
        let alignment = p.justify as u16 * STACK_POSITIONS + p.stack_align as u16;
        ext_flags |= alignment << EXT_ALIGNMENT_SHIFT;
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        let mode_flags = ((p.state_motion_mask.0 << MODE_STATE_MOTION_SHIFT)
            & MODE_STATE_MOTION_MASK)
            | (u8::from(p.smooth_corners) * MODE_SMOOTH_CORNERS)
            | (u8::from(p.unbounded_clip) * MODE_UNBOUNDED_CLIP);
        let rtl = match p.layout_dir {
            Some(d) => d.is_rtl(),
            None => inherited_rtl,
        };
        let eff_scope = if kind == NodeKind::TabBar && p.focus_scope == FocusScope::None {
            FocusScope::GroupImmediateWrap
        } else {
            p.focus_scope
        };
        let scope_policy_raw = ((eff_scope as u8) & SCOPE_MASK)
            | (((p.overlay_policy as u8) << POLICY_SHIFT) & POLICY_MASK)
            | (u8::from(eff_ranged) * FLAG_RANGED_VALUE)
            | (u8::from(rtl) * SCOPE_FLAG_RTL)
            | (u8::from(p.clip_children) * SCOPE_FLAG_CLIP_CHILDREN);
        let press_feedback_raw =
            (p.press_feedback.to_raw() & 0x3F) | (((eff_ellipsis as u8) & 0b11) << 6);
        let mono = match p.monochrome {
            Some(v) => v,
            None => inherited_mono,
        };
        let seg_minus_one = p.segments.clamp(1, 16) - 1;
        let align_raw = ((p.align_cross as u8) & ALIGN_CROSS_MASK)
            | if mono { ALIGN_MONOCHROME_BIT } else { 0 }
            | (seg_minus_one << ALIGN_SEGMENTS_SHIFT);
        // Align uses codes 0..=4. Invert its three bits to keep every live
        // slot distinct from the all-zero sentinel while leaving the other
        // packed properties directly readable.
        #[cfg(liuli_fixed_ranges)]
        let align_raw = align_raw ^ ALIGN_CROSS_MASK;
        Self {
            width: PackedLength::pack(p.width).with_aux4(scope_policy_raw & 0x0F),
            height: PackedLength::pack(p.height).with_aux4(scope_policy_raw >> 4),
            padding: p.padding,
            gap: p.gap,
            align_raw,
            border_width: p.border_width,
            radius: p.radius,
            focus_ring_raw: (p.focus_ring.to_raw() & 0x7F) | (u8::from(p.reduced_motion) << 7),
            press_feedback_raw,
            #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
            mode_flags,
            bg_raw,
            border_raw,
            fg: p.fg,
            accent: p.accent,
            focus_color: p.focus_color,
            overlay_color: p.overlay_color,
            overlay_alpha: p.overlay_alpha,
            text_style_raw,
            extended_font: [p.font; (crate::capacity::FONT_SLOTS > 4) as usize],
            letter_spacing: if scroll_view {
                p.scroll.map_or(0, |s| s.bounce_px.to_le_bytes()[0] as i8)
            } else {
                p.letter_spacing
            },
            line_spacing: if scroll_view {
                p.scroll.map_or(0, |s| s.bounce_px.to_le_bytes()[1] as i8)
            } else {
                p.line_spacing
            },
            geometry: p.geometry,
            text: p.text,
            max_lines: if scroll_view {
                p.scroll.map_or(0, |s| if s.inertia { 2 } else { 1 })
            } else {
                p.max_lines
            },
            value: if scroll_view {
                p.scroll.map_or(0, |s| s.snap_step as i16)
            } else {
                p.value
            },
            #[cfg(liuli_fixed_ranges)]
            standalone_range,
            #[cfg(not(liuli_fixed_ranges))]
            min: p.min,
            #[cfg(not(liuli_fixed_ranges))]
            max: p.max,
            #[cfg(not(liuli_fixed_ranges))]
            step: p.step,
            icon: p.icon,
            series: match kind {
                NodeKind::Sparkline => p.series,
                NodeKind::Grid | NodeKind::TabBar => p.grid_cols,
                _ if p.stay_editing_on_activate
                    || p.active_segment.is_some()
                    || p.mirror_rtl_actions =>
                {
                    0x20 | (u8::from(p.stay_editing_on_activate) << 7)
                        | (u8::from(p.mirror_rtl_actions) << 4)
                        | p.active_segment
                            .map_or(0, |seg| 0x40 | (seg.min(15) & 0x0F))
                }
                _ => p.series,
            },
            theme_id: p.theme_id,
            flags,
            ext_flags,
        }
    }

    #[inline]
    pub const fn align_cross(&self) -> Align {
        let bits = self.align_raw;
        #[cfg(liuli_fixed_ranges)]
        let bits = bits ^ ALIGN_CROSS_MASK;
        Align::from_raw(bits & ALIGN_CROSS_MASK)
    }

    #[inline]
    pub const fn monochrome(&self) -> bool {
        (self.align_raw & ALIGN_MONOCHROME_BIT) != 0
    }

    #[inline]
    pub const fn segments(&self) -> u8 {
        ((self.align_raw >> ALIGN_SEGMENTS_SHIFT) & 0x0F) + 1
    }

    #[inline]
    pub const fn nav_2d(&self) -> bool {
        (self.flags & FLAG_NAV_2D) != 0
    }

    #[inline]
    pub const fn stay_editing_on_activate(&self) -> bool {
        self.editable() && (self.series & 0x20) != 0 && (self.series & 0x80) != 0
    }

    #[inline]
    #[cfg(feature = "output-routing")]
    pub(crate) fn set_active_segment(&mut self, segment: Option<u8>) {
        let other = self.series & 0x90;
        self.series = if let Some(s) = segment {
            other | 0x60 | s.min(15)
        } else if other != 0 {
            other | 0x20
        } else {
            0
        };
    }
    #[doc(hidden)]
    pub fn set_output_text(&mut self, range: TextRange) {
        self.text = TextRef::Dynamic(range);
        self.flags |= FLAG_TEXT_DYN;
    }

    pub const fn active_segment(&self) -> Option<u8> {
        if self.editable() && (self.series & 0x60) == 0x60 {
            Some(self.series & 0x0F)
        } else {
            None
        }
    }

    #[inline]
    pub const fn mirror_rtl_actions(&self) -> bool {
        self.editable() && (self.series & 0x30) == 0x30
    }

    #[inline]
    pub const fn reduced_motion(&self) -> bool {
        (self.focus_ring_raw & 0x80) != 0
    }

    #[inline]
    pub const fn input_spec(&self) -> InputSpec {
        InputSpec {
            focusable: self.focusable(),
            clickable: self.clickable(),
            editable: self.editable(),
            repeatable: self.repeatable(),
            long_press: self.long_press(),
            swipeable: self.swipeable(),
            toggle: self.emits_toggle(),
            pointer_capture: self.pointer_capture(),
            segments: self.segments(),
            nav_2d: self.nav_2d(),
        }
    }

    #[inline]
    pub const fn width_len(&self) -> Length {
        self.width.unpack()
    }

    #[inline]
    pub const fn height_len(&self) -> Length {
        self.height.unpack()
    }

    #[inline]
    pub const fn bg(&self) -> Option<Rgb565> {
        if (self.flags & FLAG_HAS_BG) != 0 {
            Some(self.bg_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn border_color(&self) -> Option<Rgb565> {
        if (self.flags & FLAG_HAS_BORDER) != 0 {
            Some(self.border_raw)
        } else {
            None
        }
    }

    #[inline]
    pub const fn ellipsis(&self) -> EllipsisMode {
        EllipsisMode::from_raw((self.press_feedback_raw >> 6) & 0b11)
    }

    #[inline]
    pub const fn fit_font(&self) -> bool {
        (self.ext_flags & EXT_FIT_FONT) != 0
    }

    #[inline]
    #[cfg(feature = "output-routing")]
    pub fn set_palette(&mut self, p: crate::output::Palette) {
        self.fg = p.foreground;
        self.accent = p.accent;
        self.flags = (self.flags & !FLAG_HAS_BG) | u16::from(p.background.is_some()) * FLAG_HAS_BG;
        self.bg_raw = p.background.unwrap_or_else(|| Rgb565::new(0, 0, 0));
    }
    /// Constrain a value to the validated inclusive range of this control.

    #[cfg(feature = "output-routing")]
    #[inline]
    pub fn set_checked(&mut self, checked: bool) {
        self.flags = (self.flags & !FLAG_CHECKED) | (u16::from(checked) * FLAG_CHECKED);
    }

    pub const fn checked(&self) -> bool {
        (self.flags & FLAG_CHECKED) != 0
    }

    #[inline]
    pub const fn focusable(&self) -> bool {
        (self.flags & FLAG_FOCUSABLE) != 0
    }

    #[inline]
    pub const fn enabled(&self) -> bool {
        (self.flags & FLAG_ENABLED) != 0
    }

    #[inline]
    pub const fn visible(&self) -> bool {
        (self.flags & FLAG_VISIBLE) != 0
    }

    #[inline]
    pub const fn has_state_motion(&self) -> bool {
        self.flags & FLAG_STATE_MOTION != 0
    }

    pub const fn clickable(&self) -> bool {
        (self.flags & FLAG_CLICKABLE) != 0
    }

    #[inline]
    pub const fn text(&self) -> TextRef {
        match self.text {
            TextRef::Dynamic(_) if self.flags & FLAG_TEXT_DYN == 0 => TextRef::Static(""),
            text => text,
        }
    }

    #[inline]
    pub const fn font(&self) -> FontId {
        if let Some(id) = self.extended_font.first() {
            *id
        } else {
            FontId(self.text_style_raw >> 6)
        }
    }

    #[inline]
    pub const fn text_style(&self) -> TextStyleFlags {
        let base = TextStyleFlags(self.text_style_raw & 0x3F);
        if (self.ext_flags & EXT_WRAP_NONE) != 0 {
            base.with_wrap(WrapMode::None)
        } else {
            base
        }
    }

    #[inline]
    pub const fn wrap(&self) -> WrapMode {
        self.text_style().wrap()
    }

    #[inline]
    pub const fn text_gamma(&self) -> TextGamma {
        self.text_style().gamma()
    }

    #[inline]
    pub const fn subpixel(&self) -> SubpixelOrder {
        self.text_style().subpixel()
    }

    #[inline]
    pub const fn underline(&self) -> bool {
        self.text_style().underline()
    }

    #[inline]
    pub const fn strikethrough(&self) -> bool {
        self.text_style().strikethrough()
    }

    #[inline]
    pub const fn letter_spacing(&self) -> i8 {
        self.letter_spacing
    }

    #[inline]
    pub const fn line_spacing(&self) -> i8 {
        self.line_spacing
    }

    #[inline]
    pub const fn text_align(&self) -> TextAlign {
        match (self.flags & TEXT_ALIGN_MASK) >> TEXT_ALIGN_SHIFT {
            1 => TextAlign::Center,
            2 => TextAlign::End,
            _ => TextAlign::Start,
        }
    }

    #[inline]
    pub const fn effective_text_align(&self) -> TextAlign {
        let a = self.text_align();
        if !self.is_rtl() {
            return a;
        }
        match a {
            TextAlign::Start => TextAlign::End,
            TextAlign::End => TextAlign::Start,
            TextAlign::Center => TextAlign::Center,
        }
    }

    #[inline]
    pub const fn anim_easing(&self) -> Easing {
        Easing::from_id(
            (((self.ext_flags >> 12) & 0x07) as u8) << 1
                | ((self.flags & FLAG_EASE_OUT_CUBIC) != 0) as u8,
        )
    }

    #[inline]
    pub const fn swipeable(&self) -> bool {
        self.flags & FLAG_SWIPE != 0
    }
    pub const fn long_press(&self) -> bool {
        self.flags & FLAG_LONG_PRESS != 0
    }
    pub const fn repeatable(&self) -> bool {
        (self.flags & FLAG_REPEATABLE) != 0
    }

    #[inline]
    pub const fn focus_ring(&self) -> FocusRingStyle {
        FocusRingStyle::from_raw(self.focus_ring_raw)
    }

    #[inline]
    pub const fn press_feedback(&self) -> PressFeedback {
        PressFeedback::from_raw(self.press_feedback_raw)
    }

    #[inline]
    pub const fn pointer_capture(&self) -> PointerCaptureMode {
        PointerCaptureMode::from_raw((self.ext_flags & EXT_POINTER_CAPTURE_MASK) as u8)
    }

    #[inline]
    pub const fn emits_toggle(&self) -> bool {
        (self.ext_flags & EXT_POINTER_CAPTURE_MASK) == EXT_CAPTURE_TOGGLE
    }

    #[inline]
    pub const fn is_linear_x(&self) -> bool {
        matches!(self.pointer_capture(), PointerCaptureMode::LinearX)
    }

    #[inline]
    pub const fn editable(&self) -> bool {
        (self.ext_flags & EXT_FLAG_EDITABLE) != 0
    }

    #[inline]
    pub const fn paint_mode(&self) -> PaintMode {
        PaintMode::from_raw(((self.ext_flags & EXT_PAINT_MODE_MASK) >> EXT_PAINT_MODE_SHIFT) as u8)
    }

    #[inline]
    const fn packed_alignment(&self) -> u16 {
        (self.ext_flags & EXT_ALIGNMENT_MASK) >> EXT_ALIGNMENT_SHIFT
    }

    #[inline]
    pub const fn stack_align(&self) -> StackAlign {
        StackAlign::from_raw((self.packed_alignment() % STACK_POSITIONS) as u8)
    }

    #[inline]
    pub const fn justify(&self) -> Justify {
        Justify::from_raw((self.packed_alignment() / STACK_POSITIONS) as u8)
    }

    #[inline]
    pub(crate) const fn mode_bits(&self) -> u8 {
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            self.mode_flags
        }
        #[cfg(not(any(feature = "overlays", feature = "surfaces", feature = "interactions")))]
        {
            0
        }
    }

    #[inline]
    const fn scope_policy_raw(&self) -> u8 {
        self.width.aux4() | (self.height.aux4() << 4)
    }

    #[inline]
    pub const fn overlay_policy(&self) -> OverlayPolicy {
        OverlayPolicy::from_raw((self.scope_policy_raw() & POLICY_MASK) >> POLICY_SHIFT)
    }

    #[inline]
    pub const fn focus_scope(&self) -> FocusScope {
        FocusScope::from_raw(self.scope_policy_raw() & SCOPE_MASK)
    }

    #[inline]
    pub const fn ranged_value(&self) -> bool {
        (self.scope_policy_raw() & FLAG_RANGED_VALUE) != 0
    }

    #[inline]
    pub const fn is_rtl(&self) -> bool {
        (self.scope_policy_raw() & SCOPE_FLAG_RTL) != 0
    }

    #[inline]
    pub const fn layout_dir(&self) -> LayoutDir {
        if self.is_rtl() {
            LayoutDir::Rtl
        } else {
            LayoutDir::Ltr
        }
    }

    #[inline]
    pub const fn clip_children(&self) -> bool {
        (self.scope_policy_raw() & SCOPE_FLAG_CLIP_CHILDREN) != 0
    }

    #[inline]
    pub const fn state_motion_mask(&self) -> StateMotionMask {
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            StateMotionMask((self.mode_flags & MODE_STATE_MOTION_MASK) >> MODE_STATE_MOTION_SHIFT)
        }
        #[cfg(not(any(feature = "overlays", feature = "surfaces", feature = "interactions")))]
        {
            StateMotionMask::NONE
        }
    }

    #[inline]
    pub const fn smooth_corners(&self) -> bool {
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            (self.mode_flags & MODE_SMOOTH_CORNERS) != 0
        }
        #[cfg(not(any(feature = "overlays", feature = "surfaces", feature = "interactions")))]
        {
            false
        }
    }

    #[inline]
    pub const fn unbounded_clip(&self) -> bool {
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            (self.mode_flags & MODE_UNBOUNDED_CLIP) != 0
        }
        #[cfg(not(any(feature = "overlays", feature = "surfaces", feature = "interactions")))]
        {
            false
        }
    }

    #[inline]
    pub const fn has_any_state_motion(&self) -> bool {
        #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
        {
            self.has_state_motion() || (self.mode_flags & MODE_STATE_MOTION_MASK) != 0
        }
        #[cfg(not(any(feature = "overlays", feature = "surfaces", feature = "interactions")))]
        {
            self.has_state_motion()
        }
    }

    #[inline]
    fn aux_range(&self) -> NumericRange {
        #[cfg(liuli_fixed_ranges)]
        {
            *self.own_range()
        }
        #[cfg(not(liuli_fixed_ranges))]
        {
            NumericRange {
                min: self.min,
                max: self.max,
                step: self.step,
            }
        }
    }
    pub(crate) fn key_payload(&self) -> Key {
        Key(unpack_payload(self.aux_range().min, self.aux_range().max))
    }
    pub(crate) fn initial_scroll(&self) -> i32 {
        if self.aux_range().step == SCROLL_OFFSET_PRESENT || self.controls_scroll() {
            unpack_payload(self.aux_range().min, self.aux_range().max) as i32
        } else {
            0
        }
    }
    pub(crate) fn controls_scroll(&self) -> bool {
        #[cfg(feature = "controlled-scroll")]
        {
            self.aux_range().step == SCROLL_OFFSET_CONTROLLED
        }
        #[cfg(not(feature = "controlled-scroll"))]
        {
            false
        }
    }
    pub fn tab_layout(&self) -> TabLayout {
        if self.grid_cols() > 0 {
            TabLayout::Columns(self.grid_cols())
        } else if self.aux_range().max > 1 {
            TabLayout::Wrap {
                max_rows: self.aux_range().max as u8,
            }
        } else {
            TabLayout::Scroll
        }
    }

    pub const fn grid_cols(&self) -> u8 {
        self.series
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SampleRing<const N: usize> {
    buf: [i16; N],
    head: usize,
    len: usize,
}

impl<const N: usize> SampleRing<N> {
    pub const ZERO: Self = Self {
        buf: [0; N],
        head: 0,
        len: 0,
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    #[inline]
    pub fn push(&mut self, value: i16) {
        if N == 0 {
            return;
        }
        self.buf[self.head] = value;
        self.head = (self.head + 1) % N;
        if self.len < N {
            self.len += 1;
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    pub fn copy_ordered(&self, out: &mut [i16]) -> usize {
        if N == 0 || self.len == 0 || out.is_empty() {
            return 0;
        }
        let take = self.len.min(out.len());
        let start = (self.head + N - take) % N;
        for (i, dst) in out[..take].iter_mut().enumerate() {
            *dst = self.buf[(start + i) % N];
        }
        take
    }
}

impl<const N: usize> Default for SampleRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SparklineData {
    pub samples: [i16; MAX_SPARKLINE_SAMPLES],
    pub len: u8,
}

impl SparklineData {
    pub const ZERO: Self = Self {
        samples: [0; MAX_SPARKLINE_SAMPLES],
        len: 0,
    };

    #[inline]
    pub fn as_slice(&self) -> &[i16] {
        let len = (self.len as usize).min(MAX_SPARKLINE_SAMPLES);
        &self.samples[..len]
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SparklinePool {
    pub slots: [SparklineData; MAX_SPARKLINES],
    count: [u8; (MAX_SPARKLINES != 0) as usize],
}

impl SparklinePool {
    pub fn count(&self) -> u8 {
        self.count.first().copied().unwrap_or(0)
    }

    pub const ZERO: Self = Self {
        slots: [SparklineData::ZERO; MAX_SPARKLINES],
        count: [0; (MAX_SPARKLINES != 0) as usize],
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    pub fn reset(&mut self) {
        self.count.fill(0);
        for slot in &mut self.slots {
            slot.len = 0;
        }
    }

    pub fn push_slice(&mut self, samples: &[i16]) -> Result<u8, BuildError> {
        let idx = usize::from(self.count());
        if idx >= MAX_SPARKLINES {
            return Err(BuildError::Sparklines);
        }
        let start = samples.len().saturating_sub(MAX_SPARKLINE_SAMPLES);
        let tail = &samples[start..];
        let slot = &mut self.slots[idx];
        slot.samples[..tail.len()].copy_from_slice(tail);
        slot.len = tail.len() as u8;
        if let Some(n) = self.count.first_mut() {
            *n += 1;
        }
        Ok(idx as u8)
    }

    pub fn push_ring<const N: usize>(&mut self, ring: &SampleRing<N>) -> Result<u8, BuildError> {
        let idx = usize::from(self.count());
        if idx >= MAX_SPARKLINES {
            return Err(BuildError::Sparklines);
        }
        let slot = &mut self.slots[idx];
        let copied = ring.copy_ordered(&mut slot.samples);
        slot.len = copied as u8;
        if let Some(n) = self.count.first_mut() {
            *n += 1;
        }
        Ok(idx as u8)
    }

    #[inline]
    pub fn slice(&self, series: u8) -> &[i16] {
        let idx = series as usize;
        if idx < usize::from(self.count()) && idx < MAX_SPARKLINES {
            self.slots[idx].as_slice()
        } else {
            &[]
        }
    }
}

impl Default for SparklinePool {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct DraftNode {
    pub(crate) motion: MotionBinding,
    pub(crate) motion_ms: u16,
    pub key: Key,
    pub kind: NodeKind,
    pub props: MountedProps,
    pub parent: SlotLink,
    pub first_child: SlotLink,
    pub last_child: SlotLink,
    pub next_sibling: SlotLink,
}

impl DraftNode {
    pub const EMPTY: Self = Self {
        motion: MotionBinding::EMPTY,
        motion_ms: 0,
        key: Key(0),
        kind: NodeKind::Label,
        props: MountedProps::ZERO,
        parent: SlotLink::NONE,
        first_child: SlotLink::NONE,
        last_child: SlotLink::NONE,
        next_sibling: SlotLink::NONE,
    };
}

#[cfg(liuli_output_routes)]
const DYNAMIC_PROGRAMS: usize = if cfg!(liuli_dynamic_routes) {
    crate::scene::LOCAL_PROPERTIES
} else {
    0
};

/// Immutable metadata of the mounted fixed declaration, shared by all its nodes.
#[doc(hidden)]
pub trait FixedPageInfo {
    #[cfg(liuli_page_ranges)]
    fn numeric_range(&self, key: Key, slot: usize) -> NumericRange;
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn active_sources(&self) -> Option<u32>;
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn program(&self, index: usize) -> Option<&'static crate::output::Output>;
    #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
    fn subscribers(&self, source: usize) -> Option<&[u32]>;
}

pub struct DraftTree {
    #[cfg(feature = "inspector")]
    pub inspection: Option<alloc::boxed::Box<crate::style_source::StyleInspection>>,
    pub nodes: [DraftNode; MAX_NODES],
    pub count: u16,
    pub root: SlotLink,
    pub modal: SlotLink,
    #[cfg(feature = "page-transitions")]
    pub page_stage: SlotLink,
    pub(crate) overlays: [SlotLink; crate::node::OVERLAY_POOL],
    overlay_count: [u8; crate::node::HAS_OVERLAY_POOL as usize],
    // Draft slots of the properties installed by the last full declaration.
    pub property_slots: [SlotLink; crate::scene::LOCAL_PROPERTIES],
    pub property_count: usize,
    /// Backing for dynamically registered programs. Use `output_program` for any page.
    #[cfg(liuli_output_routes)]
    pub output_programs: [Option<&'static crate::output::Output>; DYNAMIC_PROGRAMS],
    #[cfg(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes)))]
    fixed_page: Option<&'static dyn FixedPageInfo>,
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    pub widget_field_masks: [u16; crate::scene::LOCAL_PROPERTIES],
    pub invalidate_text_measure: bool,
}

#[cfg(liuli_page_ranges)]
impl MountedProps {
    pub(crate) fn snapshot(&self, range: NumericRange) -> StoredProps {
        #[cfg(liuli_indexed_ranges)]
        let range = range
            .table_index()
            .expect("mounted range checked against the product plan");
        self.with_standalone_range([range])
    }
}
impl DraftTree {
    #[doc(hidden)]
    pub fn fixed_page(&self) -> Option<&'static dyn FixedPageInfo> {
        #[cfg(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes)))]
        {
            self.fixed_page
        }
        #[cfg(not(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes))))]
        {
            None
        }
    }

    #[cfg(liuli_fixed_ranges)]
    fn declared_range(&self, _key: Key, _kind: NodeKind, _slot: usize) -> NumericRange {
        #[cfg(liuli_page_ranges)]
        if _kind.allows_numeric_bounds()
            && let Some(page) = self.fixed_page()
        {
            return page.numeric_range(_key, _slot);
        }
        NumericRange::DEFAULT
    }
    /// Numeric bounds for a mounted draft node.
    pub fn numeric_range(&self, slot: usize) -> NumericRange {
        let node = &self.nodes[slot];
        #[cfg(liuli_fixed_ranges)]
        {
            self.declared_range(node.key, node.kind, slot)
        }
        #[cfg(not(liuli_fixed_ranges))]
        {
            node.props.numeric_range()
        }
    }
    #[cfg(feature = "output-routing")]
    pub fn apply_fields(
        &mut self,
        slot: usize,
        fields: crate::output::LeafFields,
    ) -> Result<(), BuildError> {
        let kind = self.nodes[slot].kind;
        let range = fields.bounds_for_update(kind, || self.numeric_range(slot));
        fields.apply_with_range(kind, &mut self.nodes[slot].props, range)
    }

    /// Read a mounted output within the local transaction budget.
    #[cfg(feature = "output-routing")]
    pub fn output_program(&self, index: usize) -> Option<&'static crate::output::Output> {
        if index >= self.property_count || index >= self.property_slots.len() {
            return None;
        }
        #[cfg(all(liuli_output_routes, liuli_fixed_routes))]
        if let Some(page) = self.fixed_page() {
            return page.program(index);
        }
        #[cfg(liuli_output_routes)]
        {
            self.output_programs.get(index).copied().flatten()
        }
        #[cfg(not(liuli_output_routes))]
        {
            None
        }
    }

    #[cfg(all(liuli_output_routes, liuli_dynamic_routes))]
    fn dynamic_programs_mut(&mut self) -> &mut [Option<&'static crate::output::Output>] {
        #[cfg(liuli_fixed_routes)]
        if self.fixed_page.is_some() {
            return &mut [];
        }
        &mut self.output_programs
    }

    #[inline]
    pub fn overlay_count(&self) -> usize {
        if crate::node::HAS_OVERLAY_POOL {
            usize::from(self.overlay_count[0])
        } else {
            usize::from(self.modal.is_some())
        }
    }

    #[inline]
    pub(crate) fn overlay_slots(&self) -> &[SlotLink] {
        &self.overlays[..self.overlay_count().min(crate::node::OVERLAY_POOL)]
    }

    pub fn part_style<'p>(
        &self,
        pools: &'p crate::node::ScenePools,
        key: Key,
    ) -> &'p crate::part_style::ResolvedParts {
        self.nodes[..usize::from(self.count)]
            .iter()
            .position(|n| n.key == key)
            .map_or(&crate::part_style::ResolvedParts::ZERO, |i| {
                pools.part_styles.get(i)
            })
    }

    #[cfg(feature = "inspector")]
    pub fn enable_inspection(&mut self) {
        if self.inspection.is_none() {
            self.inspection = Some(alloc::boxed::Box::default());
        }
    }

    pub const ZERO: Self = Self {
        #[cfg(feature = "inspector")]
        inspection: None,
        nodes: [DraftNode::EMPTY; MAX_NODES],
        count: 0,
        root: SlotLink::NONE,
        modal: SlotLink::NONE,
        #[cfg(feature = "page-transitions")]
        page_stage: SlotLink::NONE,
        overlays: [SlotLink::NONE; crate::node::OVERLAY_POOL],
        overlay_count: [0; crate::node::HAS_OVERLAY_POOL as usize],
        property_slots: [SlotLink::NONE; crate::scene::LOCAL_PROPERTIES],
        property_count: 0,
        #[cfg(liuli_output_routes)]
        output_programs: [None; DYNAMIC_PROGRAMS],
        #[cfg(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes)))]
        fixed_page: None,
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        widget_field_masks: [0; crate::scene::LOCAL_PROPERTIES],
        invalidate_text_measure: false,
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    pub fn reset(&mut self) {
        #[cfg(feature = "inspector")]
        if let Some(i) = self.inspection.as_mut() {
            i.staging.clear();
        }
        self.count = 0;
        self.root = SlotLink::NONE;
        self.modal = SlotLink::NONE;
        #[cfg(feature = "page-transitions")]
        {
            self.page_stage = SlotLink::NONE;
        }
        self.overlays.fill(SlotLink::NONE);
        self.overlay_count.fill(0);
        #[cfg(all(liuli_output_routes, liuli_dynamic_routes))]
        {
            let count = self.property_count;
            let programs = self.dynamic_programs_mut();
            let used = count.min(programs.len());
            programs[..used].fill(None);
        }
        self.property_count = 0;
        #[cfg(any(liuli_page_ranges, all(liuli_output_routes, liuli_fixed_routes)))]
        {
            self.fixed_page = None;
        }
        self.invalidate_text_measure = false;
    }
}

impl Default for DraftTree {
    fn default() -> Self {
        Self::new()
    }
}

struct DraftTextWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
    overflow: bool,
}

impl Write for DraftTextWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.overflow {
            return Err(fmt::Error);
        }
        let bytes = s.as_bytes();
        if self.len + bytes.len() > self.buf.len() {
            self.overflow = true;
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
#[derive(Copy, Clone)]
struct PoolCheckpoint {
    nodes: usize,
    effects: usize,
    part_styles: usize,
    layout_extras: usize,
    overlays: usize,
    sparklines: u8,
}

#[cfg(all(feature = "scene-planner", not(target_os = "none")))]
impl PoolCheckpoint {
    fn capture(draft: &DraftTree, pools: &crate::node::ScenePools) -> Self {
        Self {
            nodes: usize::from(draft.count),
            effects: pools.effects.len(),
            part_styles: pools.part_styles.used_count(),
            layout_extras: pools.layout_extras.len(),
            overlays: draft.overlay_count(),
            sparklines: pools.sparklines.count(),
        }
    }
}

pub struct ViewBuilder<'a> {
    #[cfg(liuli_output_routes)]
    mounted_structure_sources: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) choices: Option<&'a mut crate::scene::Choices>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) extra_text: Option<usize>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_sources: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_kinds: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_palette_kinds: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_behavior_kinds: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_widget_kinds: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) output_selectors: bool,
    /// Set only by a fixed page whose build contract checks every numeric payload.
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) ranges: crate::component::RangePlan,
    draft: &'a mut DraftTree,
    pools: &'a mut crate::node::ScenePools,
    stack: [SlotLink; MAX_DEPTH],
    depth: usize,
    text_count: usize,
    first_error: Option<BuildError>,
    operation_key: Option<Key>,
    viewport: Size,
    line_height: Option<&'a dyn Fn(FontId) -> u32>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) viewport_read: core::cell::Cell<bool>,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) fonts_read: core::cell::Cell<bool>,
}

/// Scoped child builder passed into container closures.
///
/// ```
/// use liuli_core::node::ScenePools;
/// use liuli_core::{props::Props, view::{DraftTree, Key, ViewBuilder}};
///
/// let mut draft = DraftTree::new();
/// let mut pools = ScenePools::new();
/// let mut vb = ViewBuilder::new(&mut draft, &mut pools);
/// vb.root(Key(1), Props::new(), |ui| {
///     ui.column(Key(2), Props::new(), |ui| {
///         ui.label(Key(3), Props::new())?;
///         Ok(())
///     })
/// }).unwrap();
/// vb.finish().unwrap();
/// ```
///
/// ```compile_fail
/// use liuli_core::node::ScenePools;
/// use liuli_core::{props::Props, view::{DraftTree, Key, ViewBuilder}};
///
/// let mut draft = DraftTree::new();
/// let mut pools = ScenePools::new();
/// let mut vb = ViewBuilder::new(&mut draft, &mut pools);
/// let _ = vb.root(Key(1), Props::new(), |ui| {
///     ui.end()
/// });
/// ```
///
/// ```compile_fail
/// use liuli_core::node::ScenePools;
/// use liuli_core::{props::Props, view::{DraftTree, Key, ViewBuilder}};
///
/// let mut draft = DraftTree::new();
/// let mut pools = ScenePools::new();
/// let mut vb = ViewBuilder::new(&mut draft, &mut pools);
/// let _ = vb.root(Key(1), Props::new(), |ui| {
///     ui.finish()
/// });
/// ```
pub struct Children<'a, 'b> {
    builder: &'b mut ViewBuilder<'a>,
}

impl<'a, 'b> Children<'a, 'b> {
    /// Register fields that affect this mounted branch's structure or layout.
    /// A later mount replaces these subscriptions, including after a row leaves its window.
    pub fn track_structure(&mut self, sources: u32) {
        #[cfg(liuli_output_routes)]
        { self.builder.mounted_structure_sources |= sources; }
        #[cfg(not(liuli_output_routes))]
        let _ = sources;
    }
    #[doc(hidden)]
    pub fn container_key(&self) -> Key {
        self.builder
            .current_container()
            .expect("Children has a mounted parent")
    }
    /// Logical screen viewport size configured on the active [`ViewBuilder`].
    #[inline]
    pub fn viewport_size(&self) -> Size {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        self.builder.viewport_read.set(true);
        self.builder.viewport
    }

    /// Line height supplied by the runtime's active font provider. A capacity
    /// plan for a scene reading this metric must supply the product's fonts.
    pub fn font_line_height(&self, font: FontId) -> Option<u32> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        self.builder.fonts_read.set(true);
        self.builder.line_height.map(|measure| measure(font))
    }

    /// Whether the enclosing container resolves horizontal layout right-to-left.
    #[inline]
    pub fn is_rtl(&self) -> bool {
        self.builder.depth > 0
            && self.builder.stack[self.builder.depth - 1]
                .get()
                .is_some_and(|p| self.builder.draft.nodes[p].props.is_rtl())
    }

    pub(crate) fn used_text_bytes(&self) -> usize {
        self.builder.pools.text_len.into()
    }

    /// Render a child of a typed composite. Its peak text and its siblings'
    /// live text are accounted for independently during host planning.
    #[inline]
    pub fn render_component<C: crate::component::Component>(
        &mut self,
        child: C,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if let Some(before_extra) = self.builder.extra_text {
            let expected = child.planned_text_bytes(self.builder.viewport)?;
            let start = self.used_text_bytes();
            child.render(self)?;
            let extra = self.builder.extra_text.unwrap();
            let accounted = (self.used_text_bytes() - start).saturating_add(extra - before_extra);
            self.builder.extra_text =
                Some(extra.saturating_add(expected.saturating_sub(accounted)));
            return Ok(());
        }
        child.render(self)
    }

    pub(crate) fn render_with_text_limit<C: crate::component::Component>(
        &mut self,
        child: C,
        bytes: usize,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        let outer = self.builder.extra_text.take();
        let start = self.used_text_bytes();
        let result = child.render(self);
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            self.builder.extra_text = outer;
        }
        result?;
        if self.used_text_bytes() - start > bytes {
            return Err(self.builder.fail(BuildError::TextBytes));
        }
        Ok(())
    }

    /// Mount a bounded component in a scoped layout. Its entire declared shape
    /// contributes to the plan even when no rows are currently mounted.
    pub fn show<C: crate::component::Component>(&mut self, child: C) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if self.builder.choices.is_some() {
            let full = self.builder.component_demand::<C>();
            let start = PoolCheckpoint::capture(self.builder.draft, self.builder.pools);
            let start_bindings = self.builder.draft.property_count;
            let choices = self.builder.choices.take();
            let result = self.render_component(child);
            self.builder.choices = choices;
            result?;
            let added =
                &self.builder.draft.nodes[start.nodes..usize::from(self.builder.draft.count)];
            let texts = added.iter().filter(|n| n.kind.uses_text_slot()).count();
            let bound = full.tree;
            let aux = full.aux;
            let added_eff = self
                .builder
                .pools
                .effects
                .len()
                .saturating_sub(start.effects);
            let added_parts = self
                .builder
                .pools
                .part_styles
                .used_count()
                .saturating_sub(start.part_styles);
            let added_extras = self
                .builder
                .pools
                .layout_extras
                .len()
                .saturating_sub(start.layout_extras);
            let added_overlays = self
                .builder
                .draft
                .overlay_count()
                .saturating_sub(start.overlays);
            let added_sparklines = self
                .builder
                .pools
                .sparklines
                .count()
                .saturating_sub(start.sparklines);
            let ch_mut = self.builder.choices.as_mut().unwrap();
            let extra = &mut ch_mut.reserved;
            extra.nodes += bound
                .nodes
                .checked_sub(added.len())
                .expect("component exceeded its node declaration");
            extra.text_slots += bound
                .text_slots
                .checked_sub(texts)
                .expect("component exceeded its text declaration");
            extra.depth = extra.depth.max(self.builder.depth + bound.depth);
            let extra_aux = &mut ch_mut.reserved_aux;
            let built_bindings = self.builder.draft.property_count - start_bindings;
            extra_aux.property_bindings += aux.property_bindings.saturating_sub(built_bindings);
            extra_aux.output_sources |= aux.output_sources;
            extra_aux.output_kinds |= aux.output_kinds;
            extra_aux.output_palette_kinds |= aux.output_palette_kinds;
            extra_aux.output_behavior_kinds |= aux.output_behavior_kinds;
            extra_aux.output_widget_kinds |= aux.output_widget_kinds;
            extra_aux.output_selectors |= aux.output_selectors;
            extra_aux.animation_tail |= aux.animation_tail;
            extra_aux.part_states = extra_aux.part_states.max(aux.part_states);
            extra_aux.node_kinds_mask |= aux.node_kinds_mask;
            extra_aux.content_icon_kinds |= aux.content_icon_kinds;
            extra_aux.effects += aux.effects.saturating_sub(added_eff);
            extra_aux.part_styles += aux.part_styles.saturating_sub(added_parts);
            extra_aux.layout_extras += aux.layout_extras.saturating_sub(added_extras);
            extra_aux.overlays += aux.overlays.saturating_sub(added_overlays);
            extra_aux.sparklines += aux.sparklines.saturating_sub(usize::from(added_sparklines));
            return Ok(());
        }
        self.render_component(child)
    }
    /// Select from a finite set of layout variants. The host planner visits each variant.
    #[inline]
    pub fn variant<T: Copy>(&mut self, selected: T, _domain: &[T]) -> T {
        self.variant_with(selected, _domain.len(), |i| _domain[i])
    }
    /// Select a layout declared in a table without copying its contents.
    #[inline]
    pub fn variant_with<T>(
        &mut self,
        selected: T,
        _count: usize,
        _at: impl FnOnce(usize) -> T,
    ) -> T {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if let Some(choices) = self.builder.choices.as_mut() {
            assert!(_count > 0, "empty layout domain");
            return _at(choices.select(_count));
        }
        selected
    }

    /// Include an optional subtree when calculating the maximum live view.
    #[inline]
    pub fn optional(&self, present: bool) -> bool {
        self.for_capacity(present, true)
    }

    /// Use the business maximum during planning and the current value when rendering.
    #[inline]
    pub fn for_capacity<T>(&self, current: T, _maximum: T) -> T {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if self.builder.choices.is_some() {
            return _maximum;
        }
        current
    }

    /// Plan all `limit` rows, including for an initially empty collection.
    /// Planning samples supply representative data and distinct business keys;
    /// device builds only iterate the live rows.
    pub fn bounded_rows<T>(
        &mut self,
        key: Key,
        items: impl IntoIterator<Item = T>,
        limit: usize,
        _sample: impl Fn(usize) -> T,
        mut render: impl FnMut(&mut Self, T) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        if self.builder.choices.is_some() {
            for index in 0..limit {
                render(self, _sample(index))?;
            }
            return Ok(());
        }
        for (i, item) in items.into_iter().enumerate() {
            if i >= limit {
                return Err(self.business_limit(key));
            }
            render(self, item)?;
        }
        Ok(())
    }

    /// Embed an existing scoped widget builder in a page declaration.
    #[inline]
    pub fn mount_with(
        &mut self,
        build: impl FnOnce(&mut Self) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        build(self)
    }

    /// Initialize an unbound row from its current business record.
    #[doc(hidden)]
    #[cfg(feature = "output-routing")]
    pub fn page_widget(
        &mut self,
        key: Key,
        update: crate::output::LeafUpdate<'_>,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        if self.builder.draft.nodes[slot].kind.is_container() {
            return Err(self.property_error(key, BuildError::InvalidKind));
        }
        self.builder.apply_widget(slot, key, update)
    }
    #[doc(hidden)]
    #[cfg(feature = "output-routing")]
    pub fn page_samples(
        &mut self,
        key: Key,
        copy: impl Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder.apply_samples(slot, &copy)
    }
    pub(crate) fn branch<F>(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.scoped_container(key, kind, props, f)
    }

    pub(crate) fn single_node(
        &mut self,
        key: Key,
        build: impl FnOnce(&mut Self) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        let first = self.builder.draft.count;
        build(self)?;
        if self.builder.draft.count != first + 1
            || self.builder.draft.nodes[first as usize].key != key
        {
            self.builder.operation_key = Some(key);
            return Err(self.builder.fail(BuildError::InvalidKind));
        }
        Ok(())
    }

    pub fn business_limit(&mut self, key: Key) -> BuildError {
        self.builder.operation_key = Some(key);
        self.builder.fail(BuildError::ItemLimit)
    }

    #[inline]
    fn resolve_slot(&mut self, key: Key) -> Result<usize, BuildError> {
        let b = &mut self.builder;
        b.operation_key = Some(key);
        b.draft.nodes[..usize::from(b.draft.count)]
            .iter()
            .rposition(|n| n.key == key)
            .ok_or_else(|| b.fail(BuildError::InvalidRange))
    }

    /// Enable gestures requested by a page handler on a provider-built node.
    /// Keep its focus, edit, capture and disabled state as mounted by the provider.
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn page_gestures(&mut self, key: Key, gestures: InputSpec) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        let props = &mut self.builder.draft.nodes[slot].props;
        if gestures.long_press {
            props.flags |= FLAG_LONG_PRESS;
        }
        if gestures.swipeable {
            props.flags |= FLAG_SWIPE;
        }
        if gestures.nav_2d {
            props.flags |= FLAG_NAV_2D;
        }
        if gestures.toggle && props.pointer_capture() == PointerCaptureMode::None {
            props.ext_flags |= EXT_CAPTURE_TOGGLE;
        }
        Ok(())
    }

    /// Decorate an already declared node without changing its layout or order.
    #[cfg_attr(feature = "inspector", track_caller)]
    pub fn decorate(
        &mut self,
        key: Key,
        style: crate::effects::SurfaceStyle,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .effects
            .add(slot, style)
            .map_err(|err| self.builder.fail(err))?;
        #[cfg(feature = "inspector")]
        if let Some(insp) = self.builder.draft.inspection.as_mut() {
            insp.record_override(key, 13, core::panic::Location::caller());
        }
        Ok(())
    }

    /// Attach or merge part-level and state-aware style overrides on an already declared node.
    #[cfg_attr(feature = "inspector", track_caller)]
    pub fn style_parts(
        &mut self,
        key: Key,
        style: impl Into<crate::part_style::ResolvedParts>,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .part_styles
            .merge(slot, style.into())
            .map_err(|e| self.builder.fail(e))?;
        #[cfg(feature = "inspector")]
        if let Some(insp) = self.builder.draft.inspection.as_mut() {
            insp.record_override(key, 10, core::panic::Location::caller());
        }
        Ok(())
    }

    /// Apply a signed layout pixel offset on any declared child (clipped by its parent container).
    pub fn set_offset(&mut self, key: Key, dx: i16, dy: i16) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_offset(slot, dx, dy)
            .map_err(|err| self.builder.fail(err))
    }

    /// Translate relative to the real parent viewport and resize around the child's centre.
    pub fn set_layout_motion(
        &mut self,
        key: Key,
        motion: crate::part_style::LayoutMotion,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_motion(slot, motion)
            .map_err(|err| self.builder.fail(err))
    }

    /// Smoothly collapse a child's vertical flow slot and adjacent gap in `Column` / `ScrollY`
    /// (`0` = full height + gap, `1000` = `0px` height + `0px` gap) without squashing inner content.
    pub fn set_flow_collapse_y(
        &mut self,
        key: Key,
        collapse_permille: u16,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        #[cfg(feature = "layout-plus")]
        {
            self.builder
                .pools
                .layout_extras
                .set_collapse_y(slot, collapse_permille)
                .map_err(|err| self.builder.fail(err))
        }
        #[cfg(not(feature = "layout-plus"))]
        {
            let _ = slot;
            if collapse_permille != 0 {
                return Err(self.builder.fail(BuildError::UnsupportedEffect));
            }
            Ok(())
        }
    }

    /// Compose opacity, a Y-axis turn, and a 2D permille scale with the node's declared surface.
    pub fn animate_layer_transform(
        &mut self,
        key: Key,
        opacity: u8,
        turn: u8,
        scale_permille: u16,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        if opacity > 15 || !(250..=2000).contains(&scale_permille) {
            return Err(self.builder.fail(BuildError::InvalidRange));
        }
        #[cfg(feature = "layers")]
        {
            self.builder
                .pools
                .effects
                .animate_layer_transform(slot, opacity, turn, scale_permille)
                .map_err(|err| self.builder.fail(err))
        }
        #[cfg(not(feature = "layers"))]
        {
            let _ = slot;
            if opacity < 15 || turn != 0 || scale_permille != 1000 {
                return Err(self.builder.fail(BuildError::UnsupportedEffect));
            }
            Ok(())
        }
    }

    /// Compose opacity and a Y-axis turn with the node's declared surface.
    pub fn animate_layer(&mut self, key: Key, opacity: u8, turn: u8) -> Result<(), BuildError> {
        self.animate_layer_transform(key, opacity, turn, 1000)
    }

    /// Set a clean invalidation revision token for custom/overridden widgets.
    pub fn set_custom_rev(&mut self, key: Key, rev: u32) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_custom_rev(slot, rev)
            .map_err(|err| self.builder.fail(err))
    }

    /// Drive custom animation channel `0..=2` toward `target` (optionally unwrapping modulo `modular_count * 1000`).
    #[cfg(feature = "widget-behaviors")]
    pub fn set_custom_target(
        &mut self,
        key: Key,
        channel: u8,
        target: i32,
        modular_count: u16,
        immediate: bool,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_custom_target(slot, channel, target, modular_count, immediate)
            .map_err(|err| self.builder.fail(err))
    }

    /// Constrain minimum/maximum dimensions for an already declared node.
    pub fn set_layout_constraints(
        &mut self,
        key: Key,
        min_w: Option<u16>,
        max_w: Option<u16>,
        min_h: Option<u16>,
        max_h: Option<u16>,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_constraints(slot, min_w, max_w, min_h, max_h)
            .map_err(|err| self.builder.fail(err))
    }

    /// Attach outer margins around an already declared node.
    pub fn set_margin(&mut self, key: Key, margin: EdgeInsets) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_margin(slot, margin)
            .map_err(|err| self.builder.fail(err))
    }

    /// Enforce `width / height` ratio on a declared node when one axis is `Length::Content`.
    #[cfg(feature = "layout-plus")]
    pub fn set_aspect_ratio(
        &mut self,
        key: Key,
        aspect: crate::part_style::AspectRatio,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_aspect_ratio(slot, aspect)
            .map_err(|err| self.builder.fail(err))
    }

    /// Pin a direct child of `ScrollY` to the viewport top while scrolling past its band.
    #[cfg(feature = "layout-plus")]
    pub fn set_sticky(&mut self, key: Key, sticky: bool) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_sticky(slot, sticky)
            .map_err(|err| self.builder.fail(err))
    }

    /// Position an overlay relative to an already declared anchor target widget.
    #[cfg(feature = "overlays")]
    pub fn set_anchor(
        &mut self,
        key: Key,
        anchor: crate::part_style::AnchorSpec,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_anchor(slot, anchor)
            .map_err(|err| self.builder.fail(err))
    }

    /// Set intra-parent paint & hit z-order tier (`-128..=127`) for an already declared node.
    #[cfg(feature = "overlays")]
    pub fn set_z_index(&mut self, key: Key, z_index: i8) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_z_index(slot, z_index)
            .map_err(|err| self.builder.fail(err))
    }

    /// Expand pointer hit testing outward beyond `layout_rect` (`interactions` feature).
    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_hit_slop(&mut self, key: Key, slop_px: u8) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_hit_slop(slot, slop_px)
            .map_err(|err| self.builder.fail(err))
    }

    /// Expand retained ink bounds and paint clip beyond `layout_rect` (`interactions` feature).
    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_paint_overflow(&mut self, key: Key, overflow_px: u8) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_paint_overflow(slot, overflow_px)
            .map_err(|err| self.builder.fail(err))
    }

    /// Register a node for pointer-proximity hover illumination (`interactions` feature).
    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_proximity_hover(&mut self, key: Key, radius_px: u8) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_proximity_hover(slot, radius_px)
            .map_err(|err| self.builder.fail(err))
    }

    /// Best-effort proximity hover registration without poisoning the frame builder on capacity limits.
    #[cfg(feature = "interactions")]
    #[inline]
    pub fn try_set_proximity_hover(&mut self, key: Key, radius_px: u8) -> bool {
        let count = usize::from(self.builder.draft.count);
        let Some(slot) = self.builder.draft.nodes[..count]
            .iter()
            .rposition(|n| n.key == key)
        else {
            return false;
        };
        self.builder
            .pools
            .layout_extras
            .set_proximity_hover(slot, radius_px)
            .is_ok()
    }

    /// Enable container edge-pan preemption along `edges` within `width_px` (`interactions` feature).
    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_edge_pan(
        &mut self,
        key: Key,
        edges: crate::input::EdgeMask,
        width_px: u8,
    ) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        self.builder
            .pools
            .layout_extras
            .set_edge_pan(slot, edges, width_px)
            .map_err(|err| self.builder.fail(err))
    }

    #[inline]
    pub fn wrap<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.scoped_container(key, NodeKind::Wrap, props, f)
    }

    #[inline]
    pub fn custom_container<F>(
        &mut self,
        key: Key,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::CustomContainer, props, f)
    }

    /// Mount an engine-level container with raw properties, for custom widget authors.
    #[inline]
    pub fn container<F>(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.scoped_container(key, kind, props, f)
    }

    #[inline]
    pub fn row<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.scoped_container(key, NodeKind::Row, props, f)
    }

    #[inline]
    pub fn column<F>(&mut self, key: Key, props: Props<Column>, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::Column, props.container_props(), f)
    }

    #[inline]
    pub fn stack<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::Stack, props, f)
    }

    #[inline]
    pub fn tab_bar<F>(
        &mut self,
        key: Key,
        layout: TabLayout,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::TabBar, props.tab_layout(layout), f)
    }

    pub fn tab_panel<F>(
        &mut self,
        key: Key,
        active_tab: Key,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::TabPanel, props.active_tab(active_tab), f)
    }

    #[inline]
    pub fn scroll_y<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::ScrollY, props, f)
    }

    #[inline]
    pub fn scroll_x<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::ScrollX, props, f)
    }

    #[inline]
    pub fn grid<F>(
        &mut self,
        key: Key,
        cols: u8,
        mut props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        props.grid_cols = cols.max(1);
        self.builder.scoped_container(key, NodeKind::Grid, props, f)
    }

    /// Place direct children in declaration order using fixed, content and weighted tracks.
    /// Hidden children retain their template cell. Portal overlays do not consume a cell.
    #[cfg(feature = "grid-tracks")]
    pub fn grid_tracks<F>(
        &mut self,
        key: Key,
        template: &'static crate::grid::GridTemplate,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.operation_key = Some(key);
        template.validate().map_err(|err| self.builder.fail(err))?;
        let slot = usize::from(self.builder.draft.count);
        self.grid(key, template.columns.len() as u8, props, f)?;
        let mut count = 0;
        let mut child = self.builder.draft.nodes[slot].first_child;
        while let Some(i) = child.get() {
            let node = &self.builder.draft.nodes[i];
            if !crate::node::HAS_OVERLAY_POOL || node.kind != NodeKind::Modal {
                count += 1;
            }
            child = node.next_sibling;
        }
        self.builder.operation_key = Some(key);
        if count > template.cells.len() {
            return Err(self.builder.fail(BuildError::ItemLimit));
        }
        self.builder
            .pools
            .layout_extras
            .set_grid(slot, template)
            .map_err(|err| self.builder.fail(err))
    }

    /// Measure and arrange the same cells using the template selected by this grid's inner width.
    /// Both templates must describe the same number of cells. A content-sized grid reserves at
    /// least the selected breakpoint width so its measured and arranged tracks agree.
    #[cfg(feature = "responsive-grid")]
    pub fn responsive_grid<F>(
        &mut self,
        key: Key,
        base: &'static crate::grid::GridTemplate,
        breakpoint: &'static crate::grid::GridBreakpoint,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder.operation_key = Some(key);
        breakpoint
            .template
            .validate()
            .map_err(|err| self.builder.fail(err))?;
        if breakpoint.template.cells.len() != base.cells.len() {
            return Err(self.builder.fail(BuildError::InvalidRange));
        }
        let slot = usize::from(self.builder.draft.count);
        self.grid_tracks(key, base, props, f)?;
        self.builder
            .pools
            .layout_extras
            .set_grid_breakpoint(slot, breakpoint)
            .map_err(|err| self.builder.fail(err))
    }

    #[inline]
    pub fn modal<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.builder
            .scoped_container(key, NodeKind::Modal, props, f)
    }

    /// Declare an overlay with explicit modal/light-dismiss/modeless policy.
    #[inline]
    pub fn overlay<F>(
        &mut self,
        key: Key,
        policy: OverlayPolicy,
        mut props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        props.overlay_policy = policy;
        self.builder
            .scoped_container(key, NodeKind::Modal, props, f)
    }

    /// Mark an already-declared container as the page transition stage.
    ///
    /// During a dual-page transition, only nodes inside this container slide or fade;
    /// persistent chrome outside it (header, tab bar, overlays) remains stationary.
    #[cfg(feature = "page-transitions")]
    pub fn set_page_stage(&mut self, key: Key) -> Result<(), BuildError> {
        let slot = self.resolve_slot(key)?;
        let Some(link) = SlotLink::from_slot(slot) else {
            return Err(self.builder.fail(BuildError::Nodes));
        };
        self.builder.draft.page_stage = link;
        Ok(())
    }

    /// Declare a column container marked as the page transition stage.
    #[cfg(feature = "page-transitions")]
    pub fn page_stage<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        let slot = usize::from(self.builder.draft.count);
        self.builder
            .scoped_container(key, NodeKind::Column, props, f)?;
        if let Some(link) = SlotLink::from_slot(slot) {
            self.builder.draft.page_stage = link;
        }
        Ok(())
    }

    #[inline]
    pub fn leaf(&mut self, key: Key, kind: NodeKind, props: NodeProps) -> Result<(), BuildError> {
        self.builder.leaf(key, kind, props)
    }

    #[inline]
    pub fn custom(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.builder.leaf(key, NodeKind::Custom, props)
    }

    pub fn label<V, C>(&mut self, key: Key, props: Props<Label, V, C>) -> Result<(), BuildError>
    where
        Props<Label, V, C>: LeafProps<Label>,
    {
        props.mount(self, key)
    }

    #[inline]
    pub fn button<V, C>(&mut self, key: Key, props: Props<Button, V, C>) -> Result<(), BuildError>
    where
        Props<Button, V, C>: LeafProps<Button>,
    {
        props.mount(self, key)
    }

    #[inline]
    pub fn toggle(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.builder.leaf(key, NodeKind::Toggle, props)
    }

    #[inline]
    pub fn slider<V, C>(&mut self, key: Key, props: Props<Slider, V, C>) -> Result<(), BuildError>
    where
        Props<Slider, V, C>: LeafProps<Slider>,
    {
        props.mount(self, key)
    }

    #[cfg(feature = "output-routing")]
    pub(crate) fn property_error(&mut self, key: Key, error: BuildError) -> BuildError {
        if let Some(previous) = self.builder.first_error {
            return previous;
        }
        self.builder.operation_key = Some(key);
        self.builder.fail(error)
    }

    #[cfg(feature = "output-routing")]
    #[inline]
    pub(crate) fn typed_leaf<'model>(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: NodeProps,
        body: Option<crate::props::BindingInput<'model>>,
        colors: Option<crate::props::BindingInput<'model>>,
    ) -> Result<(), BuildError> {
        if body.is_some_and(|(_, p)| !crate::props::valid_program(kind, false, p))
            || colors.is_some_and(|(_, p)| !crate::props::valid_program(kind, true, p))
        {
            return Err(self.property_error(key, BuildError::InvalidKind));
        }
        self.leaf(key, kind, props)?;
        let slot = usize::from(self.builder.draft.count) - 1;
        for (values, program) in [body, colors].into_iter().flatten() {
            self.mount_output(slot, key, values, program)?;
        }
        Ok(())
    }

    #[inline]
    pub fn progress_bar(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.builder.progress_bar(key, props)
    }

    #[inline]
    pub fn sparkline(
        &mut self,
        key: Key,
        samples: &[i16],
        props: NodeProps,
    ) -> Result<(), BuildError> {
        self.builder.sparkline(key, samples, props)
    }

    #[inline]
    pub fn sparkline_ring<const N: usize>(
        &mut self,
        key: Key,
        ring: &SampleRing<N>,
        props: NodeProps,
    ) -> Result<(), BuildError> {
        self.builder.sparkline_ring(key, ring, props)
    }

    #[inline]
    pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<TextRef, BuildError> {
        self.builder.text_fmt(args)
    }

    #[inline]
    #[cfg(feature = "output-routing")]
    pub fn output(
        &mut self,
        key: Key,
        props: NodeProps,
        values: crate::output::OutputValues<'_>,
        program: &'static crate::output::Output,
    ) -> Result<(), BuildError> {
        self.leaf(key, program.kind(), props)?;
        self.mount_output(
            usize::from(self.builder.draft.count) - 1,
            key,
            values,
            program,
        )
    }

    /// Mount independent properties on the same leaf. Each property has one owner.
    #[cfg(feature = "output-routing")]
    pub fn outputs(
        &mut self,
        key: Key,
        props: NodeProps,
        values: crate::output::OutputValues<'_>,
        programs: &[&'static crate::output::Output],
    ) -> Result<(), BuildError> {
        let Some(first) = programs.first() else {
            return Err(self.property_error(key, BuildError::InvalidKind));
        };
        let kind = first.kind();
        let mut seen = 0u8;
        for program in programs {
            // A composite painter owns the entire body, including its colors.
            let role = if program.uses_widget() {
                3
            } else {
                1u8 << u8::from(program.uses_palette())
            };
            if kind != program.kind() || seen & role != 0 {
                return Err(self.property_error(key, BuildError::InvalidKind));
            }
            seen |= role;
        }
        self.leaf(key, kind, props)?;
        for program in programs {
            self.mount_output(
                usize::from(self.builder.draft.count) - 1,
                key,
                values,
                program,
            )?;
        }
        Ok(())
    }

    #[cfg(feature = "output-routing")]
    pub fn bind_output(
        &mut self,
        key: Key,
        values: crate::output::OutputValues<'_>,
        program: &'static crate::output::Output,
    ) -> Result<(), BuildError> {
        if let Some(previous) = self.builder.first_error {
            return Err(previous);
        }
        self.builder.operation_key = Some(key);
        let draft = &self.builder.draft;
        let parent = self.builder.stack[self.builder.depth - 1].get().unwrap();
        // Each scoped builder appends its subtree in preorder before returning.
        let Some(relative) = draft.nodes[parent + 1..usize::from(draft.count)]
            .iter()
            .position(|n| n.key == key && n.kind == program.kind())
        else {
            return Err(self.builder.fail(BuildError::InvalidKind));
        };
        let slot = parent + 1 + relative;
        #[cfg(liuli_output_routes)]
        if draft
            .property_slots
            .iter()
            .zip(&draft.output_programs)
            .take(draft.property_count)
            .any(|(entry, previous)| {
                entry.get() == Some(slot)
                    && previous.is_none_or(|p| {
                        p.uses_widget()
                            || program.uses_widget()
                            || p.uses_palette() == program.uses_palette()
                    })
            })
        {
            return Err(self.builder.fail(BuildError::InvalidKind));
        }
        self.mount_output(slot, key, values, program)
    }

    #[cfg(feature = "output-routing")]
    fn mount_output(
        &mut self,
        slot: usize,
        key: Key,
        values: crate::output::OutputValues<'_>,
        program: &'static crate::output::Output,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            self.builder.output_sources |= program.sources();
            self.builder.output_selectors |= program.has_selector();
            if program.uses_widget() {
                self.builder.output_widget_kinds |= 1 << program.kind() as u8;
            } else if program.uses_behavior() {
                self.builder.output_behavior_kinds |= 1 << program.kind() as u8;
            }
        }
        if let Some(error) = self.builder.first_error {
            return Err(error);
        }
        let index = self.builder.draft.property_count;
        let result = program.emit(
            values,
            key,
            &mut MountedProperty {
                builder: self.builder,
                slot,
            },
        );
        let result = match result {
            Ok(()) if self.builder.draft.property_count != index + 1 => {
                Err(BuildError::InvalidKind)
            }
            result => result,
        };
        if let Err(error) = result {
            self.builder.draft.property_count = index;
            return Err(self.property_error(key, error));
        }
        #[cfg(all(liuli_output_routes, liuli_dynamic_routes))]
        if let Some(entry) = self.builder.draft.dynamic_programs_mut().get_mut(index) {
            *entry = Some(program);
        }
        Ok(())
    }

    #[inline]
    pub fn text_dyn(&mut self, s: &str) -> Result<TextRef, BuildError> {
        self.builder.text_dyn(s)
    }

    #[inline]
    pub fn try_text_dyn(&mut self, s: &str) -> Option<TextRef> {
        self.builder.try_text_dyn(s)
    }
}

impl crate::scene::Properties for ViewBuilder<'_> {
    fn planning(&self) -> bool {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            return self.choices.is_some();
        }
        #[cfg(not(all(feature = "scene-planner", not(target_os = "none"))))]
        {
            false
        }
    }

    fn text(&mut self, key: Key, value: fmt::Arguments<'_>) -> Result<(), BuildError> {
        self.text_for(key, NodeKind::Label, value)
    }
    fn text_for(
        &mut self,
        key: Key,
        kind: NodeKind,
        value: fmt::Arguments<'_>,
    ) -> Result<(), BuildError> {
        if !kind.uses_text_slot() {
            return Err(BuildError::InvalidKind);
        }
        let Some(i) = self.draft.nodes[..usize::from(self.draft.count)]
            .iter()
            .position(|n| n.key == key)
        else {
            return Ok(());
        };
        self.operation_key = Some(key);
        if self.draft.nodes[i].kind != kind {
            return Err(BuildError::InvalidKind);
        }
        self.record_property(i);
        self.set_bound_text(i, key, value)
    }
    fn slider(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        if let Some(i) = self.draft.nodes[..usize::from(self.draft.count)]
            .iter()
            .position(|n| n.key == key)
        {
            self.record_property(i);
            let bounds = self.draft.numeric_range(i);
            let node = &mut self.draft.nodes[i];
            self.operation_key = Some(key);
            if node.kind != NodeKind::Slider {
                return Err(BuildError::InvalidKind);
            }
            node.props.value = value.clamp(bounds.min, bounds.max);
        }
        Ok(())
    }
}

#[cfg(feature = "output-routing")]
struct MountedProperty<'b, 'a> {
    builder: &'b mut ViewBuilder<'a>,
    slot: usize,
}

#[cfg(feature = "output-routing")]
impl crate::scene::Properties for MountedProperty<'_, '_> {
    fn samples(&mut self, key: Key, copy: &dyn Fn(&mut [i16]) -> usize) -> Result<(), BuildError> {
        self.samples_for(key, NodeKind::Sparkline, copy)
    }
    fn samples_for(
        &mut self,
        _: Key,
        kind: NodeKind,
        copy: &dyn Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        if self.builder.draft.nodes[self.slot].kind != kind {
            return Err(BuildError::InvalidKind);
        }
        self.builder.record_property(self.slot);
        self.builder.apply_samples(self.slot, copy)
    }
    fn widget(
        &mut self,
        key: Key,
        kind: NodeKind,
        update: crate::output::LeafUpdate<'_>,
    ) -> Result<(), BuildError> {
        if self.builder.draft.nodes[self.slot].kind != kind {
            return Err(BuildError::InvalidKind);
        }
        #[cfg(liuli_output_widget)]
        if let Some(mask) = self
            .builder
            .draft
            .widget_field_masks
            .get_mut(self.builder.draft.property_count)
        {
            *mask = update.field_mask();
        }
        self.builder.record_property_slot(self.slot);
        self.builder.apply_widget(self.slot, key, update)
    }
    fn text(&mut self, key: Key, value: fmt::Arguments<'_>) -> Result<(), BuildError> {
        self.text_for(key, NodeKind::Label, value)
    }
    fn text_for(
        &mut self,
        key: Key,
        kind: NodeKind,
        args: fmt::Arguments<'_>,
    ) -> Result<(), BuildError> {
        if !kind.uses_text_slot() || self.builder.draft.nodes[self.slot].kind != kind {
            return Err(BuildError::InvalidKind);
        }
        self.builder.record_property(self.slot);
        self.builder.set_bound_text(self.slot, key, args)
    }
    fn slider(&mut self, _: Key, value: i16) -> Result<(), BuildError> {
        self.builder.record_property(self.slot);
        let bounds = self.builder.draft.numeric_range(self.slot);
        let props = &mut self.builder.draft.nodes[self.slot].props;
        props.value = value.clamp(bounds.min, bounds.max);
        Ok(())
    }
    fn value(&mut self, _: Key, kind: NodeKind, value: i16) -> Result<(), BuildError> {
        self.builder.record_property_slot(self.slot);
        let value = if kind == NodeKind::Slider {
            let range = self.builder.draft.numeric_range(self.slot);
            value.clamp(range.min, range.max)
        } else {
            value
        };
        self.builder.draft.nodes[self.slot].props.value = value;
        Ok(())
    }
    fn checked(&mut self, _: Key, _: NodeKind, value: bool) -> Result<(), BuildError> {
        self.builder.record_property_slot(self.slot);
        self.builder.draft.nodes[self.slot].props.set_checked(value);
        Ok(())
    }
    fn foreground(&mut self, key: Key, kind: NodeKind, color: Rgb565) -> Result<(), BuildError> {
        let props = &self.builder.draft.nodes[self.slot].props;
        self.palette(
            key,
            kind,
            crate::output::Palette {
                foreground: color,
                background: props.bg(),
                accent: props.accent,
            },
        )
    }
    fn palette(
        &mut self,
        _key: Key,
        _kind: NodeKind,
        value: crate::output::Palette,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            self.builder.output_palette_kinds |=
                1 << self.builder.draft.nodes[self.slot].kind as u8;
        }
        self.builder.record_property_slot(self.slot);
        self.builder.draft.nodes[self.slot].props.set_palette(value);
        Ok(())
    }
    fn progress(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        self.slider(key, value)
    }
    fn toggle(&mut self, _: Key, checked: bool) -> Result<(), BuildError> {
        self.builder.record_property(self.slot);
        self.builder.draft.nodes[self.slot]
            .props
            .set_checked(checked);
        Ok(())
    }
}

impl<'a> ViewBuilder<'a> {
    #[cfg(feature = "output-routing")]
    fn apply_widget(
        &mut self,
        slot: usize,
        key: Key,
        update: crate::output::LeafUpdate<'_>,
    ) -> Result<(), BuildError> {
        self.draft.apply_fields(slot, update.fields)?;
        if let Some(rev) = update.fields.revision {
            self.pools.layout_extras.set_bound_revision(slot, rev)?;
        }
        if let Some(text) = update.text {
            self.set_bound_text(slot, key, text)?;
        }
        Ok(())
    }
    #[cfg(feature = "output-routing")]
    fn apply_samples(
        &mut self,
        slot: usize,
        copy: &dyn Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        if !matches!(
            self.draft.nodes[slot].kind,
            NodeKind::Sparkline | NodeKind::Custom
        ) {
            return Err(BuildError::InvalidKind);
        }
        let series = self.pools.sparklines.push_slice(&[])?;
        let entry = &mut self.pools.sparklines.slots[usize::from(series)];
        entry.len = u8::try_from(copy(&mut entry.samples))
            .ok()
            .filter(|n| usize::from(*n) <= entry.samples.len())
            .ok_or(BuildError::Sparklines)?;
        self.draft.nodes[slot].props.series = series;
        Ok(())
    }
    fn set_bound_text(
        &mut self,
        i: usize,
        key: Key,
        value: fmt::Arguments<'_>,
    ) -> Result<(), BuildError> {
        let text = self.text_fmt(value);
        self.operation_key = Some(key);
        let text = text?;
        let props = &mut self.draft.nodes[i].props;
        props.text = text;
        props.flags |= FLAG_TEXT_DYN;
        Ok(())
    }
    fn record_property(&mut self, slot: usize) {
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            self.output_kinds |= 1 << self.draft.nodes[slot].kind as u8;
        }
        self.record_property_slot(slot);
    }
    fn record_property_slot(&mut self, slot: usize) {
        if let Some(entry) = self.draft.property_slots.get_mut(self.draft.property_count) {
            *entry = SlotLink::from_slot(slot).unwrap();
        }
        self.draft.property_count += 1;
    }

    pub fn new(draft: &'a mut DraftTree, pools: &'a mut crate::node::ScenePools) -> Self {
        draft.reset();
        pools.reset();
        Self {
            #[cfg(liuli_output_routes)]
            mounted_structure_sources: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            choices: None,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            extra_text: None,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_sources: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_kinds: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_palette_kinds: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_behavior_kinds: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_widget_kinds: 0,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            output_selectors: false,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            ranges: crate::component::RangePlan::Inline,
            draft,
            pools,
            stack: [SlotLink::NONE; MAX_DEPTH],
            depth: 0,
            text_count: 0,
            first_error: None,
            operation_key: None,
            viewport: Size::zero(),
            line_height: None,
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            viewport_read: core::cell::Cell::new(false),
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            fonts_read: core::cell::Cell::new(false),
        }
    }

    #[cfg(liuli_output_routes)]
    #[doc(hidden)]
    pub fn mounted_structure_sources(&self) -> u32 { self.mounted_structure_sources }

    /// Record the active screen viewport so responsive child builders can read [`Children::viewport_size`].
    #[inline]
    pub const fn with_viewport(mut self, viewport: Size) -> Self {
        self.viewport = viewport;
        self
    }

    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) fn component_demand<C: crate::component::Component>(
        &self,
    ) -> crate::component::FullDemand {
        if C::DEMAND_USES_VIEWPORT {
            self.viewport_read.set(true);
        }
        let mut demand = C::demand_for_viewport(self.viewport);
        // render_component accounts for overlapping and inactive text windows.
        demand.aux.text_bytes = 0;
        demand
    }
    /// Supply the line heights used by this scene's layout engine.
    pub const fn with_font_line_height(mut self, measure: &'a dyn Fn(FontId) -> u32) -> Self {
        self.line_height = Some(measure);
        self
    }

    #[inline]
    pub const fn operation_key(&self) -> Option<Key> {
        self.operation_key
    }
    fn current_container(&self) -> Option<Key> {
        self.depth
            .checked_sub(1)
            .and_then(|d| self.stack[d].get())
            .map(|slot| self.draft.nodes[slot].key)
    }

    fn fail(&mut self, err: BuildError) -> BuildError {
        if self.first_error.is_none() {
            self.first_error = Some(err);
        }
        err
    }

    #[inline]
    pub fn root<F>(&mut self, key: Key, props: Props<Root>, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        self.scoped_container(key, NodeKind::Root, props.container_props(), f)
    }

    #[inline(never)]
    fn finish_container(
        &mut self,
        saved_depth: usize,
        res: Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        while self.depth > saved_depth {
            let _ = self.end();
        }
        match res {
            Ok(()) => Ok(()),
            Err(e) => Err(self.fail(e)),
        }
    }

    #[inline]
    fn scoped_container<F>(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'a, '_>) -> Result<(), BuildError>,
    {
        let saved_depth = self.depth;
        self.begin(key, kind, props)?;
        let res = {
            let mut children = Children { builder: self };
            f(&mut children)
        };
        self.finish_container(saved_depth, res)
    }

    pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<TextRef, BuildError> {
        if self.first_error.is_none() {
            self.operation_key = self.current_container();
        }
        let start = self.pools.text_len as usize;
        let mut writer = DraftTextWriter {
            buf: &mut self.pools.text_buf,
            len: start,
            overflow: false,
        };
        if writer.write_fmt(args).is_err() || writer.overflow {
            return Err(self.fail(BuildError::TextBytes));
        }
        let end = writer.len;
        let len = end - start;
        self.pools.text_len = end as u16;
        Ok(TextRef::Dynamic(TextRange {
            start: start as u16,
            len: len as u16,
        }))
    }

    pub fn text_dyn(&mut self, s: &str) -> Result<TextRef, BuildError> {
        if self.first_error.is_none() {
            self.operation_key = self.current_container();
        }
        let start = self.pools.text_len as usize;
        let bytes = s.as_bytes();
        if start + bytes.len() > self.pools.text_buf.len() {
            return Err(self.fail(BuildError::TextBytes));
        }
        self.pools.text_buf[start..start + bytes.len()].copy_from_slice(bytes);
        self.pools.text_len = (start + bytes.len()) as u16;
        Ok(TextRef::Dynamic(TextRange {
            start: start as u16,
            len: bytes.len() as u16,
        }))
    }

    /// Best-effort append of dynamic UTF-8 text into the scratch arena without failing the frame when full.
    pub fn try_text_dyn(&mut self, s: &str) -> Option<TextRef> {
        let start = self.pools.text_len as usize;
        let bytes = s.as_bytes();
        if start.checked_add(bytes.len())? > self.pools.text_buf.len() {
            return None;
        }
        self.pools.text_buf[start..start + bytes.len()].copy_from_slice(bytes);
        self.pools.text_len = (start + bytes.len()) as u16;
        Some(TextRef::Dynamic(TextRange {
            start: start as u16,
            len: bytes.len() as u16,
        }))
    }

    pub fn begin(&mut self, key: Key, kind: NodeKind, props: NodeProps) -> Result<(), BuildError> {
        if self.first_error.is_none() {
            self.operation_key = Some(key);
        }
        if !kind.is_container() {
            return Err(self.fail(BuildError::InvalidKind));
        }
        if kind == NodeKind::Root && self.depth != 0 {
            return Err(self.fail(BuildError::MultipleRoots));
        }
        let idx = self.push_node(key, kind, &props)?;
        self.stack[self.depth] = idx;
        self.depth += 1;
        Ok(())
    }

    pub fn leaf(&mut self, key: Key, kind: NodeKind, props: NodeProps) -> Result<(), BuildError> {
        if self.first_error.is_none() {
            self.operation_key = Some(key);
        }
        if kind.is_container() {
            return Err(self.fail(BuildError::InvalidKind));
        }
        self.push_node(key, kind, &props)?;
        Ok(())
    }

    #[inline]
    pub fn progress_bar(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.leaf(key, NodeKind::ProgressBar, props)
    }

    pub fn sparkline(
        &mut self,
        key: Key,
        samples: &[i16],
        mut props: NodeProps,
    ) -> Result<(), BuildError> {
        if props.min > props.max {
            return Err(self.fail(BuildError::InvalidRange));
        }
        match self.pools.sparklines.push_slice(samples) {
            Ok(series) => {
                props.series = series;
                self.leaf(key, NodeKind::Sparkline, props)
            }
            Err(err) => Err(self.fail(err)),
        }
    }

    pub fn sparkline_ring<const N: usize>(
        &mut self,
        key: Key,
        ring: &SampleRing<N>,
        mut props: NodeProps,
    ) -> Result<(), BuildError> {
        if props.min > props.max {
            return Err(self.fail(BuildError::InvalidRange));
        }
        match self.pools.sparklines.push_ring(ring) {
            Ok(series) => {
                props.series = series;
                self.leaf(key, NodeKind::Sparkline, props)
            }
            Err(err) => Err(self.fail(err)),
        }
    }

    pub fn end(&mut self) -> Result<(), BuildError> {
        if self.depth == 0 {
            return Err(self.fail(BuildError::UnmatchedEnd));
        }
        self.depth -= 1;
        self.stack[self.depth] = SlotLink::NONE;
        Ok(())
    }

    pub fn finish(self) -> Result<(), BuildError> {
        if let Some(err) = self.first_error {
            return Err(err);
        }
        if self.depth != 0 {
            return Err(BuildError::UnclosedContainer);
        }
        if self.draft.root.is_none() {
            return Err(BuildError::NoRoot);
        }
        Ok(())
    }

    fn push_node(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: &NodeProps,
    ) -> Result<SlotLink, BuildError> {
        let parent = self
            .depth
            .checked_sub(1)
            .map_or(SlotLink::NONE, |d| self.stack[d]);
        let previous = parent
            .get()
            .map_or(SlotLink::NONE, |p| self.draft.nodes[p].last_child);
        #[cfg(liuli_fixed_ranges)]
        if !props.numeric_range().same(NumericRange::DEFAULT) {
            return Err(self.fail(BuildError::InvalidRange));
        }
        self.insert_node(
            key,
            kind,
            props,
            parent,
            previous,
            self.depth < MAX_DEPTH,
            false,
        )
    }

    // Fixed pages call this with links resolved by const evaluation. Dynamic
    // builders resolve the same links against their open container stack.
    #[allow(clippy::too_many_arguments)]
    fn insert_node(
        &mut self,
        key: Key,
        kind: NodeKind,
        props: &NodeProps,
        parent_link: SlotLink,
        previous: SlotLink,
        within_depth: bool,
        keys_validated: bool,
    ) -> Result<SlotLink, BuildError> {
        if crate::capacity::FONT_SLOTS <= 4 && props.font.0 >= 4 {
            return Err(self.fail(BuildError::InvalidRange));
        }
        if !within_depth {
            return Err(self.fail(BuildError::Depth));
        }
        let count = usize::from(self.draft.count);
        if count >= MAX_NODES {
            return Err(self.fail(BuildError::Nodes));
        }
        if !keys_validated && self.draft.nodes[..count].iter().any(|node| node.key == key) {
            return Err(self.fail(BuildError::DuplicateKey));
        }
        if !crate::capacity::has_kind(kind) {
            return Err(self.fail(BuildError::InvalidKind));
        }
        if parent_link.is_none() && self.draft.root.is_some() {
            return Err(self.fail(BuildError::MultipleRoots));
        }

        let eff_linear_x = props.pointer_capture == PointerCaptureMode::LinearX
            || (kind == NodeKind::Slider && props.pointer_capture == PointerCaptureMode::None);
        if (kind == NodeKind::Slider || eff_linear_x) && (props.min > props.max || props.step <= 0)
        {
            return Err(self.fail(BuildError::InvalidRange));
        }
        if matches!(kind, NodeKind::ProgressBar | NodeKind::Sparkline) && props.min > props.max {
            return Err(self.fail(BuildError::InvalidRange));
        }

        if kind == NodeKind::Modal {
            #[cfg(not(feature = "overlays"))]
            if props.overlay_policy == OverlayPolicy::LightDismiss {
                return Err(self.fail(BuildError::UnsupportedEffect));
            }
            if crate::capacity::MAX_MODALS == 0
                || self.draft.overlay_count() >= crate::capacity::MAX_MODALS
            {
                return Err(self.fail(BuildError::NestedModal));
            }
        }

        if crate::capacity::MAX_TEXT_SLOTS < MAX_NODES && kind.uses_text_slot() {
            if self.text_count == crate::capacity::MAX_TEXT_SLOTS {
                return Err(self.fail(BuildError::TextSlots));
            }
            self.text_count += 1;
        }
        if let Some(p_idx) = parent_link.get() {
            let pk = self.draft.nodes[p_idx].kind;
            let is_portal = crate::node::HAS_OVERLAY_POOL && kind == NodeKind::Modal;
            if pk == NodeKind::CustomContainer && !is_portal {
                let mut child = self.draft.nodes[p_idx].first_child;
                let mut count = 0;
                while let Some(i) = child.get() {
                    let cn = &self.draft.nodes[i];
                    let child_portal = crate::node::HAS_OVERLAY_POOL && cn.kind == NodeKind::Modal;
                    count += usize::from(!child_portal && cn.props.visible());
                    child = cn.next_sibling;
                }
                if props.visible && count >= crate::capacity::MAX_CUSTOM_CHILDREN {
                    return Err(self.fail(BuildError::CustomChildren));
                }
            }
            if !is_portal
                && ((pk == NodeKind::ScrollY && matches!(props.height, Length::Fill(_)))
                    || (pk == NodeKind::ScrollX && matches!(props.width, Length::Fill(_))))
            {
                return Err(self.fail(BuildError::InvalidScrollFill));
            }
        }

        let Some(link) = SlotLink::from_slot(count) else {
            return Err(self.fail(BuildError::Nodes));
        };
        let mut curve_slot = 0;
        if crate::capacity::MAX_ANIMATIONS != 0
            && (props.motion_state != MotionState::None || !props.state_motion_mask.is_empty())
            && (props.transitions.is_some() || props.motion_ms > 0 && props.motion_curve.is_some())
        {
            let curve = MotionProfile {
                rules: props.transitions,
                pressed: props.pressed_timing,
                curve: props.motion_curve,
            };
            let curves = &mut self.pools.curves;
            let Some(i) = curves
                .iter()
                .position(|c| *c == curve || c.curve.is_none() && c.rules.is_none())
            else {
                return Err(self.fail(BuildError::MotionCurves));
            };
            curves[i] = curve;
            curve_slot = i as u8 + 1;
        }
        self.pools
            .part_styles
            .merge(count, props.parts)
            .map_err(|e| self.fail(e))?;
        // All fallible work is complete. Populate the reserved slot directly to
        // keep an extra draft node off the MCU builder's call stack.
        let inherited_mono = parent_link
            .get()
            .is_some_and(|p| self.draft.nodes[p].props.monochrome());
        let inherited_rtl = parent_link
            .get()
            .is_some_and(|p| self.draft.nodes[p].props.is_rtl());
        let node = &mut self.draft.nodes[count];
        node.props = MountedProps::pack(
            props,
            kind,
            inherited_mono,
            inherited_rtl,
            #[cfg(liuli_fixed_ranges)]
            [],
        );
        node.motion = MotionBinding::new(props.motion_state, curve_slot);
        node.motion_ms = props.motion_ms;
        node.key = key;
        node.kind = kind;
        node.parent = parent_link;
        node.first_child = SlotLink::NONE;
        node.last_child = SlotLink::NONE;
        node.next_sibling = SlotLink::NONE;
        #[cfg(feature = "inspector")]
        if let Some(i) = self.draft.inspection.as_mut() {
            i.staging.push((key, props.style_source));
        }
        self.draft.count += 1;

        if let Some(p) = parent_link.get() {
            if let Some(pl) = previous.get() {
                self.draft.nodes[pl].next_sibling = link;
            } else {
                self.draft.nodes[p].first_child = link;
            }
            self.draft.nodes[p].last_child = link;
        } else {
            self.draft.root = link;
        }

        if kind == NodeKind::Modal {
            if crate::node::HAS_OVERLAY_POOL {
                let idx = self.draft.overlay_count();
                self.draft.overlays[idx] = link;
                self.draft.overlay_count[0] = (idx + 1) as u8;
            }
            if props.overlay_policy.traps_focus() {
                self.draft.modal = link;
            }
        }

        #[cfg(feature = "page-transitions")]
        if kind == NodeKind::TabPanel && self.draft.page_stage.is_none() {
            self.draft.page_stage = link;
        }

        Ok(link)
    }
}

mod order;
pub use order::{DeclaredOrder, PageOrder, PageVisit, walk_page};
