use crate::view::NodeKind;

include!(concat!(env!("OUT_DIR"), "/capacity.rs"));

/// Large fixed range sets store literal bounds beside their page-local control slots.
pub const PAGE_LOCAL_RANGES: bool = cfg!(liuli_direct_ranges);

/// A sampled leaf may change the length of its trailing feedback overlay.
pub const HAS_ANIMATION_TAIL: bool =
    cfg!(all(feature = "output-routing", liuli_output_animation_tail));

// build.rs uses these stable mask bits before the library can be compiled.
const _: () = {
    assert!(NodeKind::Label as u8 == 0 && NodeKind::Button as u8 == 6);
    assert!(
        NodeKind::Toggle as u8 == 7
            && NodeKind::Slider as u8 == 8
            && NodeKind::ProgressBar as u8 == 10
    );
};

#[inline(always)]
pub const fn has_kind(kind: NodeKind) -> bool {
    (USED_NODE_KINDS & (1u32 << (kind as u8))) != 0
}

pub(crate) const fn has_content_icon(kind: NodeKind) -> bool {
    USED_CONTENT_ICON_KINDS & (1 << kind as u8) != 0
}

pub(crate) const LABEL_ICONS: bool = ICONS && has_content_icon(NodeKind::Label);
pub(crate) const BUTTON_OR_TAB_ICONS: bool =
    has_content_icon(NodeKind::Button) || has_content_icon(NodeKind::Tab);

/// Index a reachable application source in the compact per-source cache.
#[inline(always)]
pub const fn output_source_slot(index: usize) -> Option<usize> {
    if index >= u32::BITS as usize {
        return None;
    }
    let bit = 1u32 << index;
    if USED_OUTPUT_SOURCES & bit == 0 {
        return None;
    }
    let slot = if USED_OUTPUT_SOURCES == u32::MAX {
        // Without a host plan, keep the direct numbered slots.
        index
    } else {
        (USED_OUTPUT_SOURCES & (bit - 1)).count_ones() as usize
    };
    if slot < MAX_OUTPUT_SOURCES {
        Some(slot)
    } else {
        None
    }
}

/// Whether any declared output can use this control's local command adapter.
#[inline(always)]
pub const fn has_output_kind(kind: crate::view::NodeKind) -> bool {
    (USED_OUTPUT_KINDS & (1u32 << (kind as u8))) != 0
}

pub(crate) const PALETTE_PATCH_KINDS: u32 = (1 << crate::view::NodeKind::Label as u8)
    | (1 << crate::view::NodeKind::Button as u8)
    | (1 << crate::view::NodeKind::Slider as u8);

/// Whether a bound property can invoke a painter supplied by this kind of widget.
#[inline(always)]
pub const fn has_output_behavior_kind(kind: crate::view::NodeKind) -> bool {
    (USED_BEHAVIOR_KINDS | USED_WIDGET_KINDS) & (1u32 << kind as u8) != 0
}

/// Whether a palette binding needs this kind's local repaint adapter.
#[inline(always)]
pub const fn has_output_palette_kind(kind: crate::view::NodeKind) -> bool {
    USED_PALETTE_KINDS & PALETTE_PATCH_KINDS & (1u32 << kind as u8) != 0
}

#[cfg(not(liuli_wide_slots))]
pub type RawSlot = u8;
#[cfg(liuli_wide_slots)]
pub type RawSlot = u16;

/// A generic arena for host-only tests mounting unrelated and intentionally faulty scenes.
pub const HOST_TESTING: bool = cfg!(all(feature = "host-testing", not(target_os = "none")));
pub const HAS_LAYOUT_PLUS: bool = cfg!(feature = "layout-plus");
pub const MAX_TEXT_SLOTS: usize = if TEXT_SLOTS_LIMIT < MAX_NODES {
    TEXT_SLOTS_LIMIT
} else {
    MAX_NODES
};
pub const MAX_ACTIONS: usize = 8;

/// Compact fixed-size bitset spanning `0..MAX_NODES`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct NodeMask {
    words: [u64; MAX_NODES.div_ceil(64)],
}

impl NodeMask {
    pub const ZERO: Self = Self {
        words: [0; MAX_NODES.div_ceil(64)],
    };

    #[inline]
    pub const fn new() -> Self {
        Self::ZERO
    }

    #[inline]
    pub fn set(&mut self, idx: usize) {
        if idx < MAX_NODES {
            self.words[idx >> 6] |= 1u64 << (idx & 63);
        }
    }

    #[inline]
    pub fn clear(&mut self, idx: usize) {
        if idx < MAX_NODES {
            self.words[idx >> 6] &= !(1u64 << (idx & 63));
        }
    }

    #[inline]
    pub const fn get(&self, idx: usize) -> bool {
        if idx < MAX_NODES {
            (self.words[idx >> 6] & (1u64 << (idx & 63))) != 0
        } else {
            false
        }
    }

    #[inline]
    pub fn any(&self) -> bool {
        self.words.iter().any(|&w| w != 0)
    }

    #[inline]
    pub const fn and_not(self, other: Self) -> Self {
        let mut out = Self::ZERO;
        let mut i = 0;
        while i < out.words.len() {
            out.words[i] = self.words[i] & !other.words[i];
            i += 1;
        }
        out
    }

    pub fn changed(self, other: Self) -> Self {
        let mut result = self;
        for (word, previous) in result.words.iter_mut().zip(other.words) {
            *word ^= previous;
        }
        result
    }

    /// Removes and returns the lowest set node slot index, if any.
    #[inline]
    pub fn pop_first(&mut self) -> Option<usize> {
        for (wi, w) in self.words.iter_mut().enumerate() {
            if *w != 0 {
                let bit = w.trailing_zeros() as usize;
                *w &= *w - 1;
                let idx = (wi << 6) | bit;
                if idx < MAX_NODES {
                    return Some(idx);
                }
            }
        }
        None
    }
}

impl Default for NodeMask {
    fn default() -> Self {
        Self::ZERO
    }
}

pub const DEFAULT_BAND_HEIGHT: usize = 8;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BuildError {
    /// A declared board ceiling is smaller than a reachable page's demand.
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    PageCapacity {
        app: &'static str,
        page: u8,
        resource: &'static str,
        required: usize,
        available: usize,
    },
    ItemLimit,
    CustomChildren,
    Nodes,
    Depth,
    TextBytes,
    TextSlots,
    Commands,
    DuplicateKey,
    UnmatchedEnd,
    UnclosedContainer,
    NestedModal,
    InvalidScrollFill,
    GenerationExhausted,
    NoRoot,
    MultipleRoots,
    InvalidKind,
    InvalidRange,
    /// The planned scene reads viewport geometry. Supply it to capacity_full_for.
    ViewportRequired,
    /// The planned scene reads font metrics. Supply them to capacity_full_with_fonts.
    FontsRequired,
    /// An unmounted component needs a product text bound to plan its future data.
    TextBudgetRequired,
    Sparklines,
    MotionCurves,
    PartStyles,
    Effects,
    LayoutExtras,
    LayerPixels,
    UnsupportedEffect,
    PathEdges,
    Layout(LayoutError),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum LayoutError {
    UnstableViewport,
    InvalidScrollFill,
    EmptyTree,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TimeError {
    WentBackwards,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum DispatchError<E = ()> {
    WentBackwards,
    Busy(E),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TransactionError<E = ()> {
    WentBackwards,
    Busy(E),
    Build(BuildError),
}

impl<E> From<TimeError> for TransactionError<E> {
    fn from(value: TimeError) -> Self {
        match value {
            TimeError::WentBackwards => Self::WentBackwards,
        }
    }
}

impl<E> From<BuildError> for TransactionError<E> {
    fn from(value: BuildError) -> Self {
        Self::Build(value)
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PresentStatus {
    Idle,
    Pending,
    Presented,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PresentError<E> {
    ShortGlyph { needed: usize, actual: usize },
    BufferTooSmall,
    Target(E),
    DmaFaulted,
    DmaBusy,
    NoDamage,
    ViewPending,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct FrameMetrics {
    pub measured_nodes: u32,
    pub bands: u32,
    pub pixels_sent: u32,
    #[cfg(feature = "scroll-copy")]
    pub pixels_copied: u32,
    pub commands_replayed: u32,
}

impl FrameMetrics {
    pub const ZERO: Self = Self {
        measured_nodes: 0,
        bands: 0,
        pixels_sent: 0,
        commands_replayed: 0,
        #[cfg(feature = "scroll-copy")]
        pixels_copied: 0,
    };
}

/// Internal counters disappear from presenters which do not collect frame metrics.
#[derive(Default)]
pub struct FrameCounters([FrameMetrics; METRICS as usize]);
impl FrameCounters {
    #[inline]
    pub fn replayed(&mut self, n: u32) {
        if let Some(m) = self.0.first_mut() {
            m.commands_replayed = m.commands_replayed.saturating_add(n);
        }
    }
    #[inline]
    pub fn sent(&mut self, pixels: u32) {
        if let Some(m) = self.0.first_mut() {
            m.bands = m.bands.saturating_add(1);
            m.pixels_sent = m.pixels_sent.saturating_add(pixels);
        }
    }
    #[inline]
    pub fn snapshot(&self) -> FrameMetrics {
        self.0.first().copied().unwrap_or_default()
    }
}
