use liuli_core::damage::DamageSet;
use liuli_core::focus::{FocusState, PointerState, RepeatState};
use liuli_core::node::RetainedTree;
use liuli_core::paint::CommandList;
use liuli_core::time::{AnimPool, ClockTracker};
use liuli_core::view::DraftTree;

pub const CMD_BUFFERS: usize = if cfg!(feature = "layers") { 2 } else { 1 };

pub struct Storage {
    pub(crate) trees: [RetainedTree; 2],
    pub(crate) active_tree_idx: u8,
    pub(crate) cmds: [CommandList; CMD_BUFFERS],
    pub(crate) active_cmd_idx: u8,
    pub(crate) draft: DraftTree,
    pub(crate) damage: DamageSet,
    pub(crate) cand_damage: DamageSet,
    pub(crate) anims: AnimPool,
    pub(crate) cand_anims: AnimPool,
    pub(crate) focus: FocusState,
    #[cfg(liuli_pointer)]
    pub(crate) pointer: PointerState,
    #[cfg(liuli_repeat)]
    pub(crate) repeat: RepeatState,
    pub(crate) clock: ClockTracker,
}

impl Storage {
    pub const ZERO: Self = Self {
        trees: [RetainedTree::ZERO, RetainedTree::ZERO],
        active_tree_idx: 0,
        cmds: [CommandList::ZERO; CMD_BUFFERS],
        active_cmd_idx: 0,
        draft: DraftTree::ZERO,
        damage: DamageSet::new(),
        cand_damage: DamageSet::new(),
        anims: AnimPool::ZERO,
        cand_anims: AnimPool::ZERO,
        focus: FocusState::ZERO,
        #[cfg(liuli_pointer)]
        pointer: PointerState::ZERO,
        #[cfg(liuli_repeat)]
        repeat: RepeatState::ZERO,
        clock: ClockTracker::ZERO,
    };

    pub(crate) const fn pointer_state(&self) -> &PointerState {
        #[cfg(liuli_pointer)]
        {
            &self.pointer
        }
        #[cfg(not(liuli_pointer))]
        {
            &PointerState::ZERO
        }
    }
    pub(crate) fn set_pointer(&mut self, value: PointerState) {
        #[cfg(liuli_pointer)]
        {
            self.pointer = value;
        }
        #[cfg(not(liuli_pointer))]
        let _ = value;
    }
    pub(crate) const fn repeat_state(&self) -> &RepeatState {
        #[cfg(liuli_repeat)]
        {
            &self.repeat
        }
        #[cfg(not(liuli_repeat))]
        {
            &RepeatState::ZERO
        }
    }
    pub(crate) fn set_repeat(&mut self, value: RepeatState) {
        #[cfg(liuli_repeat)]
        {
            self.repeat = value;
        }
        #[cfg(not(liuli_repeat))]
        let _ = value;
    }
    pub const fn new() -> Self {
        Self::ZERO
    }

    /// Configure both frame generations before constructing the engine. All layer slots
    /// are reserved here, including those needed while a candidate frame is built.
    #[cfg(feature = "layer-pool")]
    pub fn configure_layer_memory(
        &mut self,
        memory: liuli_core::layer_memory::LayerMemory,
    ) -> Result<(), liuli_core::capacity::BuildError> {
        CommandList::configure_pair(&mut self.cmds, memory)
    }
    /// Validate simultaneously reserved storage before exposing the engine. Board
    /// reservations include scanout, DMA bands and application-owned working sets.
    #[cfg(feature = "layer-pool")]
    pub fn configure_memory(
        &mut self,
        plan: MemoryPlan,
        memory: liuli_core::layer_memory::LayerMemory,
    ) -> Result<MemoryFootprint, liuli_core::capacity::BuildError> {
        let footprint = plan
            .footprint(&memory)
            .ok_or(liuli_core::capacity::BuildError::LayerPixels)?;
        self.configure_layer_memory(memory)?;
        Ok(footprint)
    }
    /// Reject an undersized plan before allocating the pixel banks. After setup,
    /// validate actual container capacities as well as the predicted layout.
    #[cfg(feature = "layer-pool")]
    pub fn configure_blocks(
        &mut self,
        plan: MemoryPlan,
        layout: liuli_core::layer_memory::BlockLayout,
    ) -> Result<MemoryFootprint, liuli_core::capacity::BuildError> {
        let (pixels, metadata) = layout.required_bytes()?;
        plan.measure(pixels, metadata)
            .ok_or(liuli_core::capacity::BuildError::LayerPixels)?;
        self.configure_memory(plan, liuli_core::layer_memory::LayerMemory::blocks(layout)?)
    }
    pub fn init_in_place(&mut self) {
        self.trees[0].reset();
        self.trees[1].reset();
        self.trees[0].generation_hwm = [0; liuli_core::capacity::MAX_NODES];
        self.trees[1].generation_hwm = [0; liuli_core::capacity::MAX_NODES];
        self.active_tree_idx = 0;
        for cmd in &mut self.cmds {
            cmd.reset();
        }
        self.active_cmd_idx = 0;
        self.draft.reset();
        self.damage.clear();
        self.cand_damage.clear();
        self.anims.reset();
        self.cand_anims.reset();
        self.focus.reset();
        self.set_pointer(PointerState::ZERO);
        self.set_repeat(RepeatState::ZERO);
        self.clock = ClockTracker::ZERO;
    }

    #[cfg(feature = "inspector")]
    pub fn enable_inspection(&mut self) {
        self.draft.enable_inspection();
    }

    #[inline]
    pub fn active_tree(&self) -> &RetainedTree {
        &self.trees[self.active_tree_idx as usize]
    }

    #[inline]
    pub fn active_cmds(&self) -> &CommandList {
        &self.cmds[self.active_cmd_idx as usize]
    }

    #[inline]
    pub(crate) fn tree_pair_mut(
        trees: &mut [RetainedTree; 2],
        active_idx: u8,
    ) -> (&RetainedTree, &mut RetainedTree) {
        let (pair_a, pair_b) = trees.split_at_mut(1);
        if active_idx == 0 {
            (&pair_a[0], &mut pair_b[0])
        } else {
            (&pair_b[0], &mut pair_a[0])
        }
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(core::mem::size_of::<liuli_core::paint::PaintCmd>() <= 48);
    assert!(core::mem::size_of::<liuli_core::node::RetainedNode>() <= 224);
    // Three effect tables and two command lists also retain layer metadata when enabled.
    // The basic-profile limit is shared with checks/audit-firmware.ps1.
    let layer_metadata = if liuli_core::effects::SurfaceStyle::has_layers_support() {
        384
    } else {
        0
    };
    assert!(
        liuli_core::capacity::CUSTOM_BUDGET
            || core::mem::size_of::<Storage>().saturating_sub(OPT_IN_FEATURE_BUDGET)
                <= 67_456 + layer_metadata
    );
};

#[cfg(target_pointer_width = "64")]
const _: () = {
    let layer_metadata = if liuli_core::effects::SurfaceStyle::has_layers_support() {
        384
    } else {
        0
    };
    assert!(core::mem::size_of::<liuli_core::paint::PaintCmd>() <= 48);
    assert!(core::mem::size_of::<liuli_core::node::RetainedNode>() <= 232);
    assert!(
        liuli_core::capacity::CUSTOM_BUDGET
            || core::mem::size_of::<Storage>().saturating_sub(OPT_IN_FEATURE_BUDGET)
                <= 73_120 + layer_metadata
    );
};

const OPT_IN_FEATURE_BUDGET: usize = {
    let part_styles = liuli_core::part_style::MAX_PART_STYLES
        * 2
        * core::mem::size_of::<liuli_core::part_style::WidgetPartStyle>().saturating_sub(52);
    let surface_delta =
        core::mem::size_of::<liuli_core::effects::SurfaceStyle>().saturating_sub(24);
    let surfaces = liuli_core::effects::MAX_EFFECTS * 2 * surface_delta
        + liuli_core::capacity::MAX_COMMANDS
            * CMD_BUFFERS
            * core::mem::size_of::<liuli_core::paint::PaintCmd>().saturating_sub(44);
    let layout_extras = liuli_core::part_style::MAX_LAYOUT_EXTRAS
        * 2
        * core::mem::size_of::<liuli_core::part_style::LayoutExtra>().saturating_sub(4);
    let overlays = if liuli_core::capacity::MAX_MODALS > 1 || cfg!(feature = "overlays") {
        64
    } else {
        0
    };
    let interactions = if cfg!(feature = "interactions") {
        liuli_core::capacity::MAX_NODES * 6 + 16
    } else {
        0
    };
    let mode_props = if cfg!(any(
        feature = "overlays",
        feature = "surfaces",
        feature = "interactions"
    )) {
        liuli_core::capacity::MAX_NODES * 3 * 4
    } else {
        0
    };
    let extra_cmd_list = (CMD_BUFFERS - 1) * core::mem::size_of::<liuli_core::paint::CommandList>();
    let layers = if liuli_core::effects::SurfaceStyle::has_layers_support() {
        liuli_core::effects::MAX_EFFECTS * 2 * 8 + 128 + extra_cmd_list
    } else {
        0
    };
    part_styles + surfaces + layout_extras + overlays + interactions + mode_props + layers
};

/// Accounted payload and explicit reservations; allocator headers, driver stacks
/// and unrelated allocations are outside this scope.
#[cfg(feature = "layer-pool")]
#[derive(Clone, Copy, Debug)]
pub struct MemoryPlan {
    pub total_bytes: usize,
    pub display_bytes: usize,
    pub scratch_bytes: usize,
    pub cache_bytes: usize,
}
#[cfg(feature = "layer-pool")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryFootprint {
    pub storage_bytes: usize,
    pub layer_slots_bytes: usize,
    pub layer_pixel_bytes: usize,
    pub layer_metadata_bytes: usize,
    pub display_bytes: usize,
    pub scratch_bytes: usize,
    pub cache_bytes: usize,
    pub total_bytes: usize,
}
#[cfg(feature = "layer-pool")]
impl MemoryPlan {
    pub fn footprint(
        self,
        memory: &liuli_core::layer_memory::LayerMemory,
    ) -> Option<MemoryFootprint> {
        let stats = memory.stats();
        self.measure(stats.budget_bytes, stats.pool_metadata_bytes)
    }
    fn measure(
        self,
        layer_pixel_bytes: usize,
        layer_metadata_bytes: usize,
    ) -> Option<MemoryFootprint> {
        let storage_bytes = size_of::<Storage>();
        let layer_slots_bytes =
            2 * liuli_core::effects::MAX_EFFECTS * size_of::<liuli_core::layers::LayerCache>();
        let total = [
            storage_bytes,
            layer_slots_bytes,
            layer_metadata_bytes,
            layer_pixel_bytes,
            self.display_bytes,
            self.cache_bytes,
            self.scratch_bytes,
        ]
        .into_iter()
        .try_fold(0usize, usize::checked_add)?;
        (total <= self.total_bytes).then_some(MemoryFootprint {
            storage_bytes,
            layer_slots_bytes,
            layer_pixel_bytes,
            layer_metadata_bytes,
            display_bytes: self.display_bytes,
            scratch_bytes: self.scratch_bytes,
            cache_bytes: self.cache_bytes,
            total_bytes: total,
        })
    }
}
