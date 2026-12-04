use crate::capacity::{MAX_DEPTH, MAX_NODES};
use crate::damage::DamageSet;
use crate::geometry::{Point, Rect};
use crate::input::{
    ActionKind, HoldKey, InputProfile, NavDir, PointerCaptureMode, PointerEvent, PointerId,
    PointerPhase, RawInput, UiAction,
};
use crate::layout::{
    ScrollDeltaLog, ensure_visible_damaged, ensure_visible_logged_damaged,
    relayout_scroll_subtree_with_damage,
};
use crate::node::{NodeId, RetainedTree};
use crate::time::{InstantMs, NextWakeup};
use crate::view::{Key, NodeKind, SlotLink};

const _: () = assert!(MAX_NODES < crate::capacity::RawSlot::MAX as usize);

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum CaptureKind {
    None = 0,
    Button(NodeId) = 1,
    LinearValue {
        id: NodeId,
    } = 2,
    ScrollCandidate {
        candidate: NodeId,
        scroll: Option<NodeId>,
        start_pos: Point,
        start_offset: i32,
        linear_candidate: bool,
    } = 3,
    Scrolling {
        scroll: NodeId,
        start_pos: Point,
        start_offset: i32,
    } = 4,
    CustomPointer {
        id: NodeId,
        start_pos: Point,
    } = 5,
    ScrimDismiss(NodeId) = 6,
    #[cfg(feature = "interactions")]
    EdgePanCandidate {
        pan: NodeId,
        candidate: Option<NodeId>,
        scroll: Option<NodeId>,
        start_pos: Point,
        start_offset: i32,
        edges: u8,
        linear_candidate: bool,
    } = 7,
}

impl CaptureKind {
    /// The captured control whose value follows the pointer without interpolation.
    pub const fn direct_value_owner(self) -> Option<NodeId> {
        match self {
            Self::LinearValue { id } => Some(id),
            #[cfg(feature = "interactions")]
            Self::CustomPointer { id, .. } => Some(id),
            _ => None,
        }
    }

    /// Human/replay tag name for the current pointer capture state.
    pub const fn kind_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Button(_) => "button",
            Self::LinearValue { .. } => "slider",
            Self::ScrollCandidate { .. } => "candidate",
            Self::Scrolling { .. } => "scrolling",
            Self::CustomPointer { .. } => "custom_pointer",
            Self::ScrimDismiss(_) => "scrim_dismiss",
            #[cfg(feature = "interactions")]
            Self::EdgePanCandidate { .. } => "edge_pan_candidate",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PointerState {
    has_active: bool,
    active_id: PointerId,
    pub capture: CaptureKind,
    #[cfg(feature = "interactions")]
    press_key: Key,
    #[cfg(feature = "interactions")]
    press_local_x: i16,
    #[cfg(feature = "interactions")]
    press_local_y: i16,
    #[cfg(feature = "interactions")]
    hovered_key: Key,
    #[cfg(feature = "interactions")]
    hover_x: i16,
    #[cfg(feature = "interactions")]
    hover_y: i16,
    #[cfg(feature = "interactions")]
    has_hover_pos: bool,
}

impl PointerState {
    pub const ZERO: Self = Self {
        has_active: false,
        active_id: PointerId(0),
        capture: CaptureKind::None,
        #[cfg(feature = "interactions")]
        press_key: Key(0),
        #[cfg(feature = "interactions")]
        press_local_x: 0,
        #[cfg(feature = "interactions")]
        press_local_y: 0,
        #[cfg(feature = "interactions")]
        hovered_key: Key(0),
        #[cfg(feature = "interactions")]
        hover_x: 0,
        #[cfg(feature = "interactions")]
        hover_y: 0,
        #[cfg(feature = "interactions")]
        has_hover_pos: false,
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn hovered_slot(&self, tree: &RetainedTree) -> Option<u16> {
        if self.hovered_key.0 == 0 {
            return None;
        }
        let slot = tree.find_slot_by_key(self.hovered_key)?;
        tree.is_effectively_enabled_and_visible(slot)
            .then_some(slot)
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_hovered_slot(&mut self, tree: &RetainedTree, slot: Option<u16>) {
        self.hovered_key = slot.map_or(Key(0), |s| tree.nodes[s as usize].key);
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub const fn hover_pos(&self) -> Option<Point> {
        if self.has_hover_pos {
            Some(Point::new(self.hover_x as i32, self.hover_y as i32))
        } else {
            None
        }
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_hover_pos(&mut self, pos: Option<Point>) {
        match pos {
            Some(p) => {
                self.hover_x = p.x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                self.hover_y = p.y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                self.has_hover_pos = true;
            }
            None => {
                self.hover_x = 0;
                self.hover_y = 0;
                self.has_hover_pos = false;
            }
        }
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn press_origin(&self, tree: &RetainedTree) -> Option<(u16, i16, i16)> {
        if self.press_key.0 == 0 {
            return None;
        }
        let slot = tree.find_slot_by_key(self.press_key)?;
        Some((slot, self.press_local_x, self.press_local_y))
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn set_press_origin(&mut self, key: Key, local_x: i16, local_y: i16) {
        self.press_key = key;
        self.press_local_x = local_x;
        self.press_local_y = local_y;
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn clear_press_origin(&mut self) {
        self.press_key = Key(0);
        self.press_local_x = 0;
        self.press_local_y = 0;
    }

    #[inline]
    pub const fn active_id(&self) -> Option<PointerId> {
        if self.has_active {
            Some(self.active_id)
        } else {
            None
        }
    }

    #[inline]
    pub fn set_active_id(&mut self, id: Option<PointerId>) {
        match id {
            Some(p) => {
                self.has_active = true;
                self.active_id = p;
            }
            None => {
                self.has_active = false;
                self.active_id = PointerId(0);
            }
        }
    }

    pub fn clear(&mut self, tree: &mut RetainedTree, damage: &mut DamageSet, screen: Rect) {
        let pressed_id = match self.capture {
            CaptureKind::Button(id)
            | CaptureKind::LinearValue { id }
            | CaptureKind::ScrollCandidate { candidate: id, .. }
            | CaptureKind::CustomPointer { id, .. } => Some(id),
            #[cfg(feature = "interactions")]
            CaptureKind::EdgePanCandidate { candidate, .. } => candidate,
            _ => None,
        };
        if let Some(id) = pressed_id
            && tree.is_id_valid(id)
            && tree.nodes[id.slot() as usize].pressed
        {
            let slot = id.slot();
            tree.nodes[slot as usize].pressed = false;
            damage.add(tree.screen_visible_rect(slot), screen);
        }
        #[cfg(feature = "interactions")]
        {
            if let Some(h) = self.hovered_slot(tree) {
                damage.add(tree.screen_visible_rect(h), screen);
            }
            self.hovered_key = Key(0);
            if let Some(op) = self.hover_pos() {
                damage_proximity_nodes(tree, op, damage, screen);
            }
            self.set_hover_pos(None);
            self.clear_press_origin();
        }
        self.set_active_id(None);
        self.capture = CaptureKind::None;
    }

    pub fn captured_id(&self) -> Option<NodeId> {
        match self.capture {
            CaptureKind::None => None,
            CaptureKind::Button(id)
            | CaptureKind::LinearValue { id }
            | CaptureKind::Scrolling { scroll: id, .. }
            | CaptureKind::CustomPointer { id, .. }
            | CaptureKind::ScrimDismiss(id) => Some(id),
            CaptureKind::ScrollCandidate { candidate, .. } => Some(candidate),
            #[cfg(feature = "interactions")]
            CaptureKind::EdgePanCandidate { candidate, pan, .. } => candidate.or(Some(pan)),
        }
    }

    fn tap_candidate(&self, tree: &RetainedTree) -> Option<(NodeId, Point)> {
        let (id, start) = match self.capture {
            CaptureKind::ScrollCandidate {
                candidate,
                start_pos,
                ..
            } => (candidate, start_pos),
            #[cfg(feature = "interactions")]
            CaptureKind::EdgePanCandidate {
                candidate: Some(id),
                start_pos,
                ..
            } => (id, start_pos),
            _ => return None,
        };
        let node = tree.node_by_id(id)?;
        node.props
            .pointer_capture()
            .observes_tap()
            .then_some((id, start))
    }

    /// Target that has received a pointer down and may require cancellation on a rebuild or transfer.
    pub fn pointer_recipient(&self, tree: &RetainedTree) -> Option<(NodeId, Point)> {
        match self.capture {
            CaptureKind::CustomPointer { id, start_pos } => Some((id, start_pos)),
            _ => self.tap_candidate(tree),
        }
    }

    pub fn captured_slot(&self) -> Option<u16> {
        self.captured_id().map(NodeId::slot)
    }
}

impl Default for PointerState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct FocusState {
    // The most recent eight panels retain a stable child key without keeping their trees alive.
    panel_history: [(Key, Key); crate::capacity::FOCUS_HISTORY],
    history_len: u8,
    has_focus: bool,
    // A deferred keyboard activation belongs to this focus, independently of the shared pressed visual.
    activate_key_down: bool,
    focused_key: Key,
    pub ring_visible: bool,
    pub editing: bool,
    has_modal_trigger: bool,
    pub edit_segment: u8,
    modal_saved_key: Key,
    modal_saved_ring: bool,
    scope_return_key: Key,
    has_scope_return: bool,
    modal_stack: [(Key, u8); crate::node::OVERLAY_POOL],
    modal_stack_len: [u8; crate::node::HAS_OVERLAY_POOL as usize],
}

impl FocusState {
    pub const ZERO: Self = Self {
        panel_history: [(Key(0), Key(0)); crate::capacity::FOCUS_HISTORY],
        history_len: 0,
        has_focus: false,
        activate_key_down: false,
        focused_key: Key(0),
        ring_visible: false,
        editing: false,
        has_modal_trigger: false,
        edit_segment: 0,
        modal_saved_key: Key(0),
        modal_saved_ring: false,
        scope_return_key: Key(0),
        has_scope_return: false,
        modal_stack: [(Key(0), 0); crate::node::OVERLAY_POOL],
        modal_stack_len: [0; crate::node::HAS_OVERLAY_POOL as usize],
    };

    #[inline]
    pub fn set_edit_segment(&mut self, seg: u8) {
        self.edit_segment = seg;
    }

    pub const fn new() -> Self {
        Self::ZERO
    }

    #[inline]
    pub const fn focused_key(&self) -> Option<Key> {
        if self.has_focus {
            Some(self.focused_key)
        } else {
            None
        }
    }

    fn focus_pointer_target(
        &mut self,
        tree: &RetainedTree,
        slot: u16,
        damage: &mut DamageSet,
        screen: Rect,
    ) {
        let node = &tree.nodes[usize::from(slot)];
        if !node.props.focusable() {
            return;
        }
        self.activate_key_down = false;
        if self.focused_key() == Some(node.key) {
            return;
        }
        if let Some(old) = self.focused_slot(tree) {
            damage.add(tree.screen_visible_rect(old), screen);
        }
        self.set_focused_key(Some(node.key));
        damage.add(tree.screen_visible_rect(slot), screen);
    }

    #[inline]
    pub fn set_focused_key(&mut self, key: Option<Key>) {
        match key {
            Some(k) => {
                if !self.has_focus || self.focused_key != k {
                    self.activate_key_down = false;
                    self.edit_segment = 0;
                }
                self.has_focus = true;
                self.focused_key = k;
            }
            None => {
                self.has_focus = false;
                self.activate_key_down = false;
                self.focused_key = Key(0);
                self.edit_segment = 0;
            }
        }
    }

    #[inline]
    pub const fn modal_saved_trigger(&self) -> Option<(Key, bool)> {
        if self.has_modal_trigger {
            Some((self.modal_saved_key, self.modal_saved_ring))
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        *self = Self::ZERO;
    }

    pub fn focused_slot(&self, tree: &RetainedTree) -> Option<u16> {
        self.focused_key().and_then(|k| tree.find_slot_by_key(k))
    }

    pub fn remember_panel_focus(&mut self, tree: &RetainedTree) {
        let Some(slot) = self.focused_slot(tree) else {
            return;
        };
        let Some((_, scope_key)) = remembered_scope_for(tree, slot) else {
            return;
        };
        let key = tree.nodes[slot as usize].key;
        let len = self.history_len as usize;
        let pos = self.panel_history[..len]
            .iter()
            .position(|&(id, _)| id == scope_key);
        let index = pos.unwrap_or(len.min(self.panel_history.len() - 1));
        self.panel_history[..=index].rotate_right(1);
        self.panel_history[0] = (scope_key, key);
        if pos.is_none() && len < self.panel_history.len() {
            self.history_len += 1;
        }
    }

    fn panel_entry(
        &self,
        tree: &RetainedTree,
        old: Option<u16>,
        target: u16,
        forward: bool,
    ) -> u16 {
        if !forward {
            return target;
        }
        let Some((panel, scope_key)) = remembered_scope_for(tree, target) else {
            return target;
        };
        if old.is_some_and(|s| tree.is_descendant_of(s, panel)) {
            return target;
        }
        self.panel_history[..self.history_len as usize]
            .iter()
            .find(|(id, _)| *id == scope_key)
            .and_then(|(_, key)| tree.find_slot_by_key(*key))
            .filter(|&s| is_focus_eligible_in_scope(tree, s, panel))
            .unwrap_or(target)
    }

    pub fn ensure_valid(&mut self, tree: &RetainedTree) {
        let Some(scope_root) = active_scope_root(tree) else {
            self.set_focused_key(None);
            self.editing = false;
            self.edit_segment = 0;
            return;
        };
        if let Some(slot) = self.focused_slot(tree)
            && is_focus_eligible_in_scope(tree, slot, scope_root)
        {
            if let Some(seg) = tree.nodes[slot as usize].props.active_segment() {
                let segs = tree.nodes[slot as usize].props.segments();
                self.edit_segment = seg.min(segs.saturating_sub(1));
            }
            return;
        }
        self.editing = false;
        self.edit_segment = 0;
        let first = first_focusable_in_scope(tree, scope_root).map(|s| tree.nodes[s as usize].key);
        self.set_focused_key(first);
    }

    /// Clear focus if the currently focused node is no longer valid in `active_scope_root`, without allocating a new focus target.
    pub fn prune_invalid_without_alloc(&mut self, tree: &RetainedTree) {
        let Some(scope_root) = active_scope_root(tree) else {
            self.set_focused_key(None);
            self.editing = false;
            self.edit_segment = 0;
            return;
        };
        if let Some(slot) = self.focused_slot(tree)
            && is_focus_eligible_in_scope(tree, slot, scope_root)
        {
            if let Some(seg) = tree.nodes[slot as usize].props.active_segment() {
                let segs = tree.nodes[slot as usize].props.segments();
                self.edit_segment = seg.min(segs.saturating_sub(1));
            }
            return;
        }
        self.set_focused_key(None);
        self.editing = false;
        self.edit_segment = 0;
    }

    /// When the active scope has exactly ONE eligible focusable control (after collapsing single-entry
    /// focus groups) and it is a `Slider` or `editable` control (excluding `Tab`s), focus it and
    /// enter `editing = true` so rotary turns adjust it without an extra click.
    pub fn maybe_auto_edit_single_in_scope(&mut self, tree: &RetainedTree) -> Option<u16> {
        let scope_root = active_scope_root(tree)?;
        let mut list = [0u16; MAX_NODES];
        let raw_cnt = collect_focusables_in_scope(tree, scope_root, &mut list);
        let mut target: Option<u16> = None;
        for &slot in &list[..raw_cnt] {
            if !is_group_entry(tree, slot) {
                continue;
            }
            if target.is_some() {
                return None;
            }
            target = Some(slot);
        }
        let target = target?;
        let n = &tree.nodes[target as usize];
        if n.kind == NodeKind::Tab || !(n.props.is_linear_x() || n.props.editable()) {
            return None;
        }
        self.set_focused_key(Some(n.key));
        self.editing = true;
        self.edit_segment = 0;
        Some(target)
    }

    fn push_modal_frame(&mut self, key: Option<Key>, ring: bool) {
        if !self.has_modal_trigger
            && let Some(prev) = key
        {
            self.has_modal_trigger = true;
            self.modal_saved_key = prev;
            self.modal_saved_ring = ring;
        }
        if crate::node::HAS_OVERLAY_POOL {
            let len = usize::from(self.modal_stack_len[0]);
            if len < crate::node::OVERLAY_POOL {
                let flags = u8::from(key.is_some()) | (u8::from(ring) << 1);
                self.modal_stack[len] = (key.unwrap_or(Key(0)), flags);
                self.modal_stack_len[0] = (len + 1) as u8;
            }
        }
    }

    fn pop_modal_frame(&mut self) -> Option<(Option<Key>, bool)> {
        if crate::node::HAS_OVERLAY_POOL {
            let len = usize::from(self.modal_stack_len[0]);
            if len > 0 {
                let new_len = len - 1;
                self.modal_stack_len[0] = new_len as u8;
                let (k, flags) = self.modal_stack[new_len];
                self.modal_stack[new_len] = (Key(0), 0);
                if new_len == 0 {
                    self.has_modal_trigger = false;
                    self.modal_saved_key = Key(0);
                    self.modal_saved_ring = false;
                }
                return Some(((flags & 1 != 0).then_some(k), (flags & 2) != 0));
            }
        }
        if self.has_modal_trigger {
            let out = (Some(self.modal_saved_key), self.modal_saved_ring);
            self.has_modal_trigger = false;
            self.modal_saved_key = Key(0);
            self.modal_saved_ring = false;
            Some(out)
        } else {
            None
        }
    }

    pub fn focus_top_modal(&mut self, tree: &RetainedTree) {
        self.editing = false;
        self.edit_segment = 0;
        if let Some(modal_slot) = tree.modal.get_u16() {
            let first =
                first_focusable_in_scope(tree, modal_slot).map(|s| tree.nodes[s as usize].key);
            self.set_focused_key(first);
        }
    }

    pub fn on_modal_opened(&mut self, tree: &RetainedTree) {
        if crate::node::HAS_OVERLAY_POOL {
            self.clear_modal_trigger();
            self.push_modal_frame(self.focused_key(), self.ring_visible);
        } else if !self.has_modal_trigger
            && let Some(prev) = self.focused_key()
        {
            self.has_modal_trigger = true;
            self.modal_saved_key = prev;
            self.modal_saved_ring = self.ring_visible;
        }
        self.focus_top_modal(tree);
    }

    pub fn on_modal_pushed(&mut self, tree: &RetainedTree) {
        self.push_modal_frame(self.focused_key(), self.ring_visible);
        self.focus_top_modal(tree);
    }

    pub fn on_modal_popped_to_top(
        &mut self,
        tree: &mut RetainedTree,
        damage: &mut DamageSet,
        screen: Rect,
    ) {
        self.editing = false;
        self.edit_segment = 0;
        let Some(scope_root) = active_scope_root(tree) else {
            self.set_focused_key(None);
            return;
        };
        if let Some((Some(trigger_key), _)) = self.pop_modal_frame()
            && let Some(slot) = tree.find_slot_by_key(trigger_key)
            && is_focus_eligible_in_scope(tree, slot, scope_root)
        {
            self.set_focused_key(Some(trigger_key));
            if let Some(scroll_slot) = ensure_visible_damaged(tree, slot, screen, damage) {
                damage.add(tree.screen_visible_rect(scroll_slot), screen);
            }
            return;
        }
        let first = first_focusable_in_scope(tree, scope_root).map(|s| tree.nodes[s as usize].key);
        self.set_focused_key(first);
    }

    pub fn on_modal_closed(
        &mut self,
        tree: &mut RetainedTree,
        damage: &mut DamageSet,
        screen: Rect,
        is_tab: impl Fn(Key) -> bool,
    ) {
        self.editing = false;
        self.edit_segment = 0;
        let mut root_trigger = None;
        while let Some((key, _)) = self.pop_modal_frame() {
            if key.is_some() {
                root_trigger = key;
            }
        }
        if let Some(trigger_key) = root_trigger
            && let Some(root_slot) = tree.root.get_u16()
            && let Some(slot) = tree.find_slot_by_key(trigger_key)
            && is_focus_eligible_in_scope(tree, slot, root_slot)
        {
            self.set_focused_key(Some(trigger_key));
            if let Some(scroll_slot) = ensure_visible_damaged(tree, slot, screen, damage) {
                damage.add(tree.screen_visible_rect(scroll_slot), screen);
            }
            return;
        }
        let first = self
            .first_content_focusable(tree, is_tab)
            .map(|s| tree.nodes[s as usize].key);
        self.set_focused_key(first);
    }

    #[inline]
    pub fn clear_modal_trigger(&mut self) {
        self.has_modal_trigger = false;
        self.modal_saved_key = Key(0);
        self.modal_saved_ring = false;
        self.modal_stack.fill((Key(0), 0));
        self.modal_stack_len.fill(0);
    }

    pub fn is_slot_eligible_in_scope(&self, tree: &RetainedTree, slot: u16) -> bool {
        let Some(scope_root) = active_scope_root(tree) else {
            return false;
        };
        is_focus_eligible_in_scope(tree, slot, scope_root)
    }

    pub fn first_content_focusable(
        &self,
        tree: &RetainedTree,
        is_tab: impl Fn(Key) -> bool,
    ) -> Option<u16> {
        let scope_root = active_scope_root(tree)?;
        let mut list = [0u16; MAX_NODES];
        let cnt = collect_focusables_in_scope(tree, scope_root, &mut list);
        if cnt == 0 {
            return None;
        }
        for &slot in &list[..cnt] {
            if is_group_entry(tree, slot) && !is_tab(tree.nodes[slot as usize].key) {
                return Some(slot);
            }
        }
        Some(list[0])
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum RepeatSource {
    #[default]
    None = 0,
    Pointer = 1,
    Key = 2,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct RepeatState {
    pub source: RepeatSource,
    pub pointer_id: PointerId,
    pub hold_key: HoldKey,
    pub fired_any: bool,
    pub target_id: NodeId,
    pub key: Key,
    pub adjust_delta: i16,
    pub next_fire_ms: InstantMs,
}

impl RepeatState {
    pub const ZERO: Self = Self {
        source: RepeatSource::None,
        pointer_id: PointerId(0),
        hold_key: HoldKey::Activate,
        fired_any: false,
        target_id: NodeId::ZERO,
        key: Key(0),
        adjust_delta: 0,
        next_fire_ms: InstantMs(0),
    };

    #[inline]
    pub const fn is_active(&self) -> bool {
        !matches!(self.source, RepeatSource::None)
    }

    #[inline]
    pub fn clear(&mut self) {
        *self = Self::ZERO;
    }

    pub fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        if !self.is_active() {
            NextWakeup::OnEvent
        } else if now >= self.next_fire_ms {
            NextWakeup::Now
        } else {
            NextWakeup::At(self.next_fire_ms)
        }
    }
}

impl Default for RepeatState {
    fn default() -> Self {
        Self::ZERO
    }
}

impl Default for FocusState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn active_scope_root(tree: &RetainedTree) -> Option<u16> {
    if let Some(m) = tree.modal.get_u16()
        && tree.is_slot_and_ancestors_visible(m as usize)
    {
        return Some(m);
    }
    tree.root.get_u16()
}

fn has_other_modal_ancestor(tree: &RetainedTree, slot: u16, scope_root: u16) -> bool {
    let mut cur = tree.nodes[slot as usize].parent.get_u16();
    while let Some(anc) = cur {
        if anc == scope_root {
            return false;
        }
        if tree.nodes[anc as usize].kind == NodeKind::Modal {
            return true;
        }
        cur = tree.nodes[anc as usize].parent.get_u16();
    }
    false
}

fn is_focus_eligible_in_scope(tree: &RetainedTree, slot: u16, scope_root: u16) -> bool {
    let n = &tree.nodes[slot as usize];
    n.occupied
        && n.props.focusable()
        && tree.is_effectively_enabled_and_visible(slot)
        && ((tree.is_descendant_of(slot, scope_root)
            && !has_other_modal_ancestor(tree, slot, scope_root))
            || is_in_unblocked_modeless_overlay(tree, slot, scope_root))
}

#[derive(Copy, Clone)]
struct WalkCursor {
    slot: crate::capacity::RawSlot,
    entered: bool,
    next_child: SlotLink,
    #[cfg(any(feature = "overlays", feature = "layout-plus"))]
    cur_z: i16,
    #[cfg(any(feature = "overlays", feature = "layout-plus"))]
    next_z: i16,
}

impl WalkCursor {
    const EMPTY: Self = Self {
        slot: 0,
        entered: false,
        next_child: SlotLink::NONE,
        #[cfg(any(feature = "overlays", feature = "layout-plus"))]
        cur_z: 256,
        #[cfg(any(feature = "overlays", feature = "layout-plus"))]
        next_z: 256,
    };

    #[inline]
    const fn enter(slot: u16) -> Self {
        Self {
            slot: slot as crate::capacity::RawSlot,
            entered: false,
            next_child: SlotLink::NONE,
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            cur_z: 256,
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            next_z: 256,
        }
    }
}

fn is_overlay_unblocked_modeless(
    tree: &RetainedTree,
    ov: u16,
    decl_idx: usize,
    scope_root: u16,
) -> bool {
    let n = &tree.nodes[ov as usize];
    if !n.occupied
        || n.kind != NodeKind::Modal
        || n.props.overlay_policy().traps_focus()
        || !n.props.enabled()
        || !tree.is_slot_and_ancestors_visible(ov as usize)
    {
        return false;
    }
    let modal_slot = tree.modal.get_u16();
    if modal_slot == Some(scope_root) {
        let ms = scope_root as usize;
        let mz = tree.overlay_z_index(ms);
        let md = tree.overlay_decl_index(ms).unwrap_or(0);
        let oz = tree.overlay_z_index(ov as usize);
        oz > mz || (oz == mz && decl_idx > md)
    } else {
        tree.root.get_u16() == Some(scope_root)
    }
}

fn collect_subtree_focusables(
    tree: &RetainedTree,
    subtree_root: u16,
    skip_nested_root_check: bool,
    out: &mut [u16; MAX_NODES],
    count: &mut usize,
) {
    let mut stack = [WalkCursor::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;
    stack[sp] = WalkCursor::enter(subtree_root);
    sp += 1;

    while sp > 0 && *count < MAX_NODES {
        let top = sp - 1;
        let slot = stack[top].slot as usize;
        let n = &tree.nodes[slot];

        if !stack[top].entered {
            let skip_modal = (skip_nested_root_check
                || (crate::node::HAS_OVERLAY_POOL && slot as u16 != subtree_root))
                && n.kind == NodeKind::Modal;
            if !n.occupied || !n.props.visible() || !n.props.enabled() || skip_modal {
                sp -= 1;
                continue;
            }
            if n.props.focusable() {
                out[*count] = slot as u16;
                *count += 1;
            }
            stack[top].entered = true;
            stack[top].next_child = n.first_child;
        } else {
            let next_link = stack[top].next_child;
            let Some(ch) = next_link.get() else {
                sp -= 1;
                continue;
            };
            stack[top].next_child = tree.nodes[ch].next_sibling;
            if sp < stack.len() {
                stack[sp] = WalkCursor::enter(ch as u16);
                sp += 1;
            }
        }
    }
}

fn next_unblocked_modeless_asc(
    tree: &RetainedTree,
    scope_root: u16,
    done: &mut u16,
) -> Option<u16> {
    let mut best: Option<(i16, usize, u16)> = None;
    for (idx, link) in tree.overlay_slots().iter().enumerate() {
        let bit = 1u16 << idx;
        if (*done & bit) != 0 {
            continue;
        }
        let Some(ov) = link.get_u16() else {
            *done |= bit;
            continue;
        };
        if !is_overlay_unblocked_modeless(tree, ov, idx, scope_root) {
            *done |= bit;
            continue;
        }
        let z = tree.overlay_z_index(ov as usize);
        if best.is_none_or(|(bz, _, _)| z < bz) {
            best = Some((z, idx, ov));
        }
    }
    if let Some((_, idx, ov)) = best {
        *done |= 1u16 << idx;
        Some(ov)
    } else {
        None
    }
}

pub fn collect_focusables_in_scope(
    tree: &RetainedTree,
    scope_root: u16,
    out: &mut [u16; MAX_NODES],
) -> usize {
    if (scope_root as usize) >= MAX_NODES || !tree.nodes[scope_root as usize].occupied {
        return 0;
    }
    let modal_skip = tree.root.get_u16() == Some(scope_root);
    let mut count = 0usize;
    collect_subtree_focusables(tree, scope_root, modal_skip, out, &mut count);
    if crate::node::HAS_OVERLAY_POOL
        && tree.overlay_len() > 0
        && (tree.root.get_u16() == Some(scope_root) || tree.modal.get_u16() == Some(scope_root))
    {
        let mut done: u16 = 0;
        while let Some(ov) = next_unblocked_modeless_asc(tree, scope_root, &mut done) {
            if count >= MAX_NODES {
                break;
            }
            collect_subtree_focusables(tree, ov, false, out, &mut count);
        }
    }
    count
}

fn remembered_scope_for(tree: &RetainedTree, slot: u16) -> Option<(u16, Key)> {
    let mut parent = tree.visual_parent_slot(slot);
    while let Some(i) = parent {
        let n = &tree.nodes[i as usize];
        if let Some(tab) = n.active_tab() {
            return Some((i, tab));
        }
        if n.props.focus_scope().remembers_entry() {
            return Some((i, n.key));
        }
        parent = tree.visual_parent_slot(i);
    }
    None
}

#[inline]
fn effective_group_scope(tree: &RetainedTree, parent_slot: u16) -> Option<(bool, bool)> {
    let p = &tree.nodes[parent_slot as usize];
    if let Some(params) = p.props.focus_scope().group_params() {
        Some(params)
    } else if p.kind == NodeKind::TabBar {
        Some((true, true))
    } else {
        None
    }
}

#[inline]
fn is_member_of_group(tree: &RetainedTree, parent_slot: u16, slot: u16) -> bool {
    let p = &tree.nodes[parent_slot as usize];
    let n = &tree.nodes[slot as usize];
    if !(n.occupied && n.props.focusable() && n.props.visible() && n.props.enabled()) {
        return false;
    }
    if p.kind == NodeKind::TabBar && p.props.focus_scope() == crate::view::FocusScope::None {
        n.kind == NodeKind::Tab
    } else {
        true
    }
}

fn group_members(tree: &RetainedTree, parent_slot: u16) -> impl Iterator<Item = u16> + '_ {
    let first = tree.nodes[parent_slot as usize].first_child.get_u16();
    core::iter::successors(first, |&i| tree.nodes[i as usize].next_sibling.get_u16())
        .filter(move |&i| is_member_of_group(tree, parent_slot, i))
}

fn is_group_entry(tree: &RetainedTree, slot: u16) -> bool {
    let n = &tree.nodes[slot as usize];
    let Some(parent_slot) = n.parent.get_u16() else {
        return true;
    };
    if effective_group_scope(tree, parent_slot).is_none()
        || !is_member_of_group(tree, parent_slot, slot)
    {
        return true;
    }
    n.props.checked() || {
        let mut members = group_members(tree, parent_slot);
        members.next() == Some(slot) && !members.any(|i| tree.nodes[i as usize].props.checked())
    }
}

fn group_checked_member(tree: &RetainedTree, slot: u16) -> Option<u16> {
    let parent_slot = tree.nodes[slot as usize].parent.get_u16()?;
    if effective_group_scope(tree, parent_slot).is_none()
        || !is_member_of_group(tree, parent_slot, slot)
    {
        return None;
    }
    group_members(tree, parent_slot).find(|&i| tree.nodes[i as usize].props.checked())
}

fn group_direction_matches(parent_kind: NodeKind, dir: NavDir, editing: bool) -> bool {
    if editing {
        return true;
    }
    match parent_kind {
        NodeKind::Column | NodeKind::ScrollY => matches!(dir, NavDir::Up | NavDir::Down),
        NodeKind::Row
        | NodeKind::TabBar
        | NodeKind::ScrollX
        | NodeKind::Wrap
        | NodeKind::CustomContainer => {
            matches!(dir, NavDir::Left | NavDir::Right)
        }
        _ => matches!(dir, NavDir::Left | NavDir::Right),
    }
}

#[allow(clippy::too_many_arguments)]
fn navigate_group(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    slot: u16,
    parent_slot: u16,
    steps: i16,
    wrap: bool,
    immediate: bool,
    from_arrow: bool,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
) -> Option<(bool, Option<UiAction>, Option<(Key, PointerEvent)>)> {
    let count = group_members(tree, parent_slot).count() as i32;
    let index = group_members(tree, parent_slot).position(|i| i == slot)? as i32;
    if count <= 0 {
        return Some((false, None, None));
    }
    let raw = index + i32::from(steps);
    let next = if wrap {
        raw.rem_euclid(count) as usize
    } else {
        if (raw < 0 || raw >= count) && !focus.editing && from_arrow {
            return None;
        }
        raw.clamp(0, count - 1) as usize
    };
    let dest = group_members(tree, parent_slot).nth(next).unwrap_or(slot);
    if dest == slot && !wrap {
        return Some((false, None, None));
    }
    damage.add(tree.screen_visible_rect(slot), screen);
    let key = tree.nodes[dest as usize].key;
    focus.set_focused_key(Some(key));
    if let Some(s) = ensure_visible_logged_damaged(tree, dest, screen, damage, scroll_log) {
        damage.add(tree.screen_visible_rect(s), screen);
    }
    damage.add(tree.screen_visible_rect(dest), screen);
    Some((
        true,
        (immediate && !focus.editing && dest != slot).then_some(UiAction {
            key,
            kind: ActionKind::Activate,
        }),
        None,
    ))
}

#[inline]
fn enclosing_boundary_slot(tree: &RetainedTree, slot: u16, top_scope: u16) -> u16 {
    if slot == top_scope {
        return top_scope;
    }
    let mut cur = tree.visual_parent_slot(slot);
    while let Some(anc) = cur {
        if anc == top_scope || tree.nodes[anc as usize].props.focus_scope().is_boundary() {
            return anc;
        }
        cur = tree.visual_parent_slot(anc);
    }
    top_scope
}

#[inline]
fn is_ranged_value_node(node: &crate::node::RetainedNode) -> bool {
    node.props.is_linear_x() || (node.props.editable() && node.props.ranged_value())
}

fn first_focusable_in_subtree(
    tree: &RetainedTree,
    subtree_root: u16,
    skip_nested_root_check: bool,
) -> Option<u16> {
    let mut stack = [WalkCursor::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;

    stack[sp] = WalkCursor::enter(subtree_root);
    sp += 1;

    while sp > 0 {
        let top = sp - 1;
        let slot = stack[top].slot as usize;
        let n = &tree.nodes[slot];

        if !stack[top].entered {
            let skip_modal = (skip_nested_root_check
                || (crate::node::HAS_OVERLAY_POOL && slot as u16 != subtree_root))
                && n.kind == NodeKind::Modal;
            if !n.occupied || !n.props.visible() || !n.props.enabled() || skip_modal {
                sp -= 1;
                continue;
            }
            if n.props.focusable() && is_group_entry(tree, slot as u16) {
                return Some(slot as u16);
            }
            stack[top].entered = true;
            stack[top].next_child = n.first_child;
        } else {
            let Some(ch) = stack[top].next_child.get() else {
                sp -= 1;
                continue;
            };
            stack[top].next_child = tree.nodes[ch].next_sibling;
            if sp < stack.len() {
                stack[sp] = WalkCursor::enter(ch as u16);
                sp += 1;
            }
        }
    }
    None
}

fn first_focusable_in_scope(tree: &RetainedTree, scope_root: u16) -> Option<u16> {
    if (scope_root as usize) >= MAX_NODES || !tree.nodes[scope_root as usize].occupied {
        return None;
    }
    let modal_skip = tree.root.get_u16() == Some(scope_root);
    if let Some(found) = first_focusable_in_subtree(tree, scope_root, modal_skip) {
        return Some(found);
    }
    if crate::node::HAS_OVERLAY_POOL
        && tree.overlay_len() > 0
        && (tree.root.get_u16() == Some(scope_root) || tree.modal.get_u16() == Some(scope_root))
    {
        let mut done: u16 = 0;
        while let Some(ov) = next_unblocked_modeless_asc(tree, scope_root, &mut done) {
            if let Some(found) = first_focusable_in_subtree(tree, ov, false) {
                return Some(found);
            }
        }
    }
    None
}

#[inline]
fn build_pointer_event(
    tree: &RetainedTree,
    slot: u16,
    phase: PointerPhase,
    pos: Point,
    start_pos: Point,
    drag_threshold_px: u16,
) -> (Key, PointerEvent) {
    let n = &tree.nodes[slot as usize];
    let projected = tree.local_point(slot, pos).unwrap_or(pos);
    let projected_start = tree.local_point(slot, start_pos).unwrap_or(start_pos);
    let local = Point::new(projected.x - n.layout_rect.x, projected.y - n.layout_rect.y);
    let delta = Point::new(
        projected.x - projected_start.x,
        projected.y - projected_start.y,
    );
    (
        n.key,
        PointerEvent {
            phase,
            rtl: n.props.is_rtl(),
            local,
            delta,
            size: n.layout_rect.size(),
            drag_threshold_px: drag_threshold_px.max(1),
        },
    )
}

pub fn dispatch_input(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
) -> (bool, Option<UiAction>) {
    let (consumed, action, _) = dispatch_input_ext(tree, focus, pointer, input, screen, damage);
    (consumed, action)
}

pub fn dispatch_input_ext(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    let mut scroll_log = ScrollDeltaLog::new();
    dispatch_input_with_scroll(
        tree,
        focus,
        pointer,
        input,
        screen,
        damage,
        &mut scroll_log,
        |_, node, event| {
            let max_s = node.scroll_limit().unwrap_or(0);
            let bounce = node
                .props
                .scroll_policy()
                .map_or(0, |p| i32::from(p.bounce_px));
            event.offset.clamp(-bounce, max_s.saturating_add(bounce))
        },
    )
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ScrollPhase {
    Begin,
    Move,
    Release,
    Cancel,
}

#[derive(Copy, Clone, Debug)]
pub struct ScrollGesture {
    pub phase: ScrollPhase,
    pub offset: i32,
}

#[allow(clippy::too_many_arguments)]
fn dispatch_nav_step(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    scope_root: u16,
    dir: NavDir,
    wrap_ranged: bool,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    let mut clamped_group: Option<u16> = None;
    if let Some(slot) = focus.focused_slot(tree)
        && let Some(parent_slot) = tree.nodes[slot as usize].parent.get_u16()
        && let Some((wrap, immediate)) = effective_group_scope(tree, parent_slot)
        && is_member_of_group(tree, parent_slot, slot)
        && group_direction_matches(tree.nodes[parent_slot as usize].kind, dir, focus.editing)
    {
        let parent_node = &tree.nodes[parent_slot as usize];
        let mut forward = matches!(dir, NavDir::Next | NavDir::Right | NavDir::Down);
        if parent_node.props.is_rtl()
            && matches!(dir, NavDir::Left | NavDir::Right)
            && matches!(
                parent_node.kind,
                NodeKind::TabBar
                    | NodeKind::Row
                    | NodeKind::ScrollX
                    | NodeKind::Wrap
                    | NodeKind::Grid
            )
        {
            forward = !forward;
        }
        if let Some(res) = navigate_group(
            tree,
            focus,
            slot,
            parent_slot,
            if forward { 1 } else { -1 },
            wrap,
            immediate,
            matches!(
                dir,
                NavDir::Up | NavDir::Down | NavDir::Left | NavDir::Right
            ),
            screen,
            damage,
            scroll_log,
        ) {
            return res;
        }
        clamped_group = Some(parent_slot);
    }
    if focus.editing
        && let Some(slot) = focus.focused_slot(tree)
    {
        let node = &tree.nodes[slot as usize];
        if node.props.nav_2d()
            && matches!(
                dir,
                NavDir::Left | NavDir::Right | NavDir::Up | NavDir::Down
            )
        {
            let eff_dir = if node.props.is_rtl() && node.props.mirror_rtl_actions() {
                match dir {
                    NavDir::Left => NavDir::Right,
                    NavDir::Right => NavDir::Left,
                    other => other,
                }
            } else {
                dir
            };
            damage.add(tree.screen_visible_rect(slot), screen);
            return (
                true,
                Some(UiAction {
                    key: node.key,
                    kind: ActionKind::Nav(eff_dir),
                }),
                None,
            );
        }
        let segs = node.props.segments();
        if segs > 1 && node.props.editable() && matches!(dir, NavDir::Left | NavDir::Right) {
            let mirror = node.props.is_rtl() && node.props.mirror_rtl_actions();
            let forward = (dir == NavDir::Right) ^ mirror;
            let kind = if !forward {
                focus.edit_segment = focus.edit_segment.saturating_sub(1);
                ActionKind::SwipeLeft
            } else {
                focus.edit_segment = (focus.edit_segment + 1).min(segs - 1);
                ActionKind::SwipeRight
            };
            damage.add(tree.screen_visible_rect(slot), screen);
            return (
                true,
                Some(UiAction {
                    key: node.key,
                    kind,
                }),
                None,
            );
        }
        let base_delta = match dir {
            NavDir::Next | NavDir::Right | NavDir::Up => 1,
            NavDir::Prev | NavDir::Left | NavDir::Down => -1,
        };
        let delta = if node.props.is_rtl() && matches!(dir, NavDir::Left | NavDir::Right) {
            -base_delta
        } else {
            base_delta
        };
        if is_ranged_value_node(node) {
            let (c, a) =
                adjust_ranged_by_steps(tree, focus, slot, delta, wrap_ranged, damage, screen);
            return (c, a, None);
        } else if node.props.editable() {
            damage.add(tree.screen_visible_rect(slot), screen);
            return (
                true,
                Some(UiAction {
                    key: node.key,
                    kind: ActionKind::Adjust(delta),
                }),
                None,
            );
        }
    }

    let old_slot = focus.focused_slot(tree);
    let boundary = old_slot.map_or(scope_root, |s| enclosing_boundary_slot(tree, s, scope_root));

    let collect_entries = |root: u16, exclude: Option<u16>, buf: &mut [u16; MAX_NODES]| -> usize {
        let total = collect_focusables_in_scope(tree, root, buf);
        let mut written = 0;
        for i in 0..total {
            let s = buf[i];
            if exclude.is_some_and(|ex| tree.is_descendant_of(s, ex)) {
                continue;
            }
            if is_group_entry(tree, s) {
                buf[written] = s;
                written += 1;
            }
        }
        written
    };

    let mut list = [0u16; MAX_NODES];
    let cnt = collect_entries(boundary, clamped_group, &mut list);
    if cnt == 0 {
        return (false, None, None);
    }

    let next_slot = match dir {
        NavDir::Next | NavDir::Prev => {
            match old_slot.and_then(|s| list[..cnt].iter().position(|&x| x == s)) {
                Some(idx) => {
                    if dir == NavDir::Next {
                        list[(idx + 1) % cnt]
                    } else {
                        list[(idx + cnt - 1) % cnt]
                    }
                }
                None => list[0],
            }
        }
        NavDir::Up | NavDir::Down | NavDir::Left | NavDir::Right => {
            let (best_forward, best_wrap) =
                find_spatial_pair(tree, boundary, &list[..cnt], old_slot, dir);
            let picked = match tree.nodes[boundary as usize].props.focus_scope() {
                crate::view::FocusScope::ScopeCycle => best_forward
                    .or(best_wrap)
                    .unwrap_or_else(|| old_slot.unwrap_or(list[0])),
                crate::view::FocusScope::ScopeDirectionalExit => {
                    if let Some(s) = best_forward {
                        s
                    } else if boundary != scope_root {
                        let outer = enclosing_boundary_slot(tree, boundary, scope_root);
                        let mut outer_list = [0u16; MAX_NODES];
                        let outer_cnt = collect_entries(outer, Some(boundary), &mut outer_list);
                        if outer_cnt > 0 {
                            find_spatial_pair(tree, outer, &outer_list[..outer_cnt], old_slot, dir)
                                .0
                                .unwrap_or_else(|| old_slot.unwrap_or(list[0]))
                        } else {
                            old_slot.unwrap_or(list[0])
                        }
                    } else {
                        old_slot.unwrap_or(list[0])
                    }
                }
                _ if clamped_group.is_some() => {
                    best_forward.unwrap_or_else(|| old_slot.unwrap_or(list[0]))
                }
                _ => best_forward
                    .or(best_wrap)
                    .unwrap_or_else(|| old_slot.unwrap_or(list[0])),
            };
            if Some(picked) == old_slot {
                return (false, None, None);
            }
            picked
        }
    };

    let forward_entry = matches!(dir, NavDir::Next | NavDir::Down | NavDir::Right);
    let next_slot = focus.panel_entry(tree, old_slot, next_slot, forward_entry);
    if let Some(os) = old_slot {
        let next_boundary = enclosing_boundary_slot(tree, next_slot, scope_root);
        if next_boundary != boundary
            && tree.nodes[next_boundary as usize]
                .props
                .focus_scope()
                .is_boundary()
            && !tree.is_descendant_of(os, next_boundary)
        {
            focus.scope_return_key = tree.nodes[os as usize].key;
            focus.has_scope_return = true;
        }
    }
    focus.set_focused_key(Some(tree.nodes[next_slot as usize].key));

    if let Some(os) = old_slot
        && os != next_slot
    {
        damage.add(tree.screen_visible_rect(os), screen);
    }
    if let Some(scroll_slot) =
        ensure_visible_logged_damaged(tree, next_slot, screen, damage, scroll_log)
    {
        damage.add(tree.screen_visible_rect(scroll_slot), screen);
    }
    damage.add(tree.screen_visible_rect(next_slot), screen);
    (true, None, None)
}

fn dispatch_non_pointer_input(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    profile: &InputProfile,
    mut input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    input = match input {
        RawInput::KeyDown(HoldKey::AdjustPrev) => RawInput::Adjust(-1),
        RawInput::KeyDown(HoldKey::AdjustNext) => RawInput::Adjust(1),
        other => other,
    };
    let Some(scope_root) = active_scope_root(tree) else {
        return (false, None, None);
    };

    if !profile.focus_nav {
        focus.prune_invalid_without_alloc(tree);
        return match input {
            RawInput::Back => {
                if focus.editing {
                    focus.editing = false;
                    focus.edit_segment = 0;
                    if let Some(slot) = focus.focused_slot(tree) {
                        damage.add(tree.screen_visible_rect(slot), screen);
                    }
                    return (true, None, None);
                }
                if tree.modal.get_u16() == Some(scope_root) {
                    return (
                        true,
                        Some(UiAction {
                            key: tree.nodes[scope_root as usize].key,
                            kind: ActionKind::Dismiss,
                        }),
                        None,
                    );
                }
                if let Some(root_slot) = tree.root.get_u16() {
                    return (
                        false,
                        Some(UiAction {
                            key: tree.nodes[root_slot as usize].key,
                            kind: ActionKind::Dismiss,
                        }),
                        None,
                    );
                }
                (false, None, None)
            }
            _ => (false, None, None),
        };
    }

    focus.ensure_valid(tree);
    focus.remember_panel_focus(tree);

    let show_ring = match input {
        RawInput::Nav(_) | RawInput::Activate | RawInput::KeyDown(HoldKey::Activate) => true,
        RawInput::Adjust(steps) if steps != 0 => true,
        _ => focus.ring_visible,
    };
    if show_ring != focus.ring_visible {
        focus.ring_visible = show_ring;
        if let Some(slot) = focus.focused_slot(tree) {
            damage.add(tree.screen_visible_rect(slot), screen);
        }
    }

    if matches!(
        input,
        RawInput::KeyDown(HoldKey::Activate) | RawInput::KeyUp(HoldKey::Activate)
    ) {
        if let Some(slot) = focus.focused_slot(tree) {
            let node = &tree.nodes[slot as usize];
            if node.props.long_press()
                && !node.props.repeatable()
                && is_interactive_leaf_or_row(node)
            {
                match input {
                    RawInput::KeyDown(_) => {
                        if node.pressed {
                            return (false, None, None);
                        }
                        focus.activate_key_down = true;
                        tree.nodes[slot as usize].pressed = true;
                        damage.add(tree.screen_visible_rect(slot), screen);
                        return (true, None, None);
                    }
                    RawInput::KeyUp(_) => {
                        if core::mem::take(&mut focus.activate_key_down) && node.pressed {
                            tree.nodes[slot as usize].pressed = false;
                            damage.add(tree.screen_visible_rect(slot), screen);
                            input = RawInput::Activate;
                        } else {
                            return (true, None, None);
                        }
                    }
                    _ => {}
                }
            } else if matches!(input, RawInput::KeyDown(_)) {
                input = RawInput::Activate;
            }
        } else if matches!(input, RawInput::KeyDown(_)) {
            input = RawInput::Activate;
        }
    }

    match input {
        RawInput::Nav(dir) => dispatch_nav_step(
            tree,
            focus,
            scope_root,
            dir,
            profile.wrap_ranged_at_bounds,
            screen,
            damage,
            scroll_log,
        ),
        RawInput::Adjust(steps) => {
            let Some(slot) = focus.focused_slot(tree) else {
                return (false, None, None);
            };
            if focus.editing
                && let Some(parent_slot) = tree.nodes[slot as usize].parent.get_u16()
                && let Some((wrap, immediate)) = effective_group_scope(tree, parent_slot)
                && is_member_of_group(tree, parent_slot, slot)
            {
                return navigate_group(
                    tree,
                    focus,
                    slot,
                    parent_slot,
                    steps,
                    wrap,
                    immediate,
                    false,
                    screen,
                    damage,
                    scroll_log,
                )
                .unwrap_or((false, None, None));
            }
            if focus.editing {
                let node = &tree.nodes[slot as usize];
                if is_ranged_value_node(node) {
                    let (c, a) = adjust_ranged_by_steps(
                        tree,
                        focus,
                        slot,
                        steps,
                        profile.wrap_ranged_at_bounds,
                        damage,
                        screen,
                    );
                    return (c, a, None);
                } else if node.props.editable() {
                    if steps == 0 {
                        return (true, None, None);
                    }
                    damage.add(tree.screen_visible_rect(slot), screen);
                    return (
                        true,
                        Some(UiAction {
                            key: node.key,
                            kind: ActionKind::Adjust(steps),
                        }),
                        None,
                    );
                }
            }
            if steps == 0 {
                return (true, None, None);
            }
            let dir = if steps > 0 {
                NavDir::Next
            } else {
                NavDir::Prev
            };
            let count = steps.unsigned_abs();
            let mut consumed = false;
            for step_idx in 0..count {
                if step_idx > 0
                    && let Some(cur) = focus.focused_slot(tree)
                    && is_at_controlled_scroll_edge(tree, cur, scope_root, dir)
                {
                    break;
                }
                let (c, _, _) = dispatch_nav_step(
                    tree,
                    focus,
                    scope_root,
                    dir,
                    profile.wrap_ranged_at_bounds,
                    screen,
                    damage,
                    scroll_log,
                );
                consumed |= c;
            }
            (consumed, None, None)
        }
        RawInput::Activate => {
            let Some(slot) = focus.focused_slot(tree) else {
                return (false, None, None);
            };
            let node = &tree.nodes[slot as usize];
            if let Some(parent_slot) = node.parent.get_u16()
                && let Some((_, immediate)) = effective_group_scope(tree, parent_slot)
                && is_member_of_group(tree, parent_slot, slot)
            {
                if !immediate && !focus.editing && !node.props.checked() {
                    damage.add(tree.screen_visible_rect(slot), screen);
                    return (
                        true,
                        Some(UiAction {
                            key: node.key,
                            kind: ActionKind::Activate,
                        }),
                        None,
                    );
                }
                focus.editing = !focus.editing;
                damage.add(tree.screen_visible_rect(slot), screen);
                return (
                    true,
                    (!focus.editing).then_some(UiAction {
                        key: node.key,
                        kind: ActionKind::Activate,
                    }),
                    None,
                );
            }
            if node.props.is_linear_x() || node.props.editable() {
                let segs = node.props.segments();
                if node.props.clickable()
                    && node.props.pointer_capture() == PointerCaptureMode::LockY
                    && !node.props.long_press()
                    && !is_ranged_value_node(node)
                    && segs == 1
                    && !node.props.nav_2d()
                    && !node.props.stay_editing_on_activate()
                {
                    damage.add(tree.screen_visible_rect(slot), screen);
                    return (
                        true,
                        Some(UiAction {
                            key: node.key,
                            kind: ActionKind::Activate,
                        }),
                        None,
                    );
                }
                if !focus.editing {
                    focus.editing = true;
                    focus.edit_segment = node.props.active_segment().unwrap_or(0).min(segs - 1);
                    damage.add(tree.screen_visible_rect(slot), screen);
                    return (true, None, None);
                }
                if segs > 1 && node.props.editable() {
                    damage.add(tree.screen_visible_rect(slot), screen);
                    let key = node.key;
                    let cur_seg = node
                        .props
                        .active_segment()
                        .unwrap_or(focus.edit_segment)
                        .min(segs - 1);
                    if cur_seg + 1 < segs {
                        focus.edit_segment = cur_seg + 1;
                    } else if !node.props.stay_editing_on_activate() {
                        focus.editing = false;
                        focus.edit_segment = 0;
                    } else {
                        focus.edit_segment = cur_seg;
                    }
                    return (
                        true,
                        Some(UiAction {
                            key,
                            kind: ActionKind::Activate,
                        }),
                        None,
                    );
                }
                if node.props.stay_editing_on_activate()
                    || (node.props.clickable()
                        && node.props.focus_scope() == crate::view::FocusScope::ScopeCycle)
                {
                    damage.add(tree.screen_visible_rect(slot), screen);
                    return (
                        true,
                        Some(UiAction {
                            key: node.key,
                            kind: ActionKind::Activate,
                        }),
                        None,
                    );
                }
                focus.editing = false;
                focus.edit_segment = 0;
                damage.add(tree.screen_visible_rect(slot), screen);
                return (true, None, None);
            }
            if node.props.emits_toggle() {
                (
                    true,
                    Some(UiAction {
                        key: node.key,
                        kind: ActionKind::Toggle,
                    }),
                    None,
                )
            } else {
                match node.kind {
                    NodeKind::Button
                    | NodeKind::Toggle
                    | NodeKind::Tab
                    | NodeKind::Row
                    | NodeKind::Column
                    | NodeKind::Stack
                    | NodeKind::Wrap
                    | NodeKind::CustomContainer
                    | NodeKind::Custom => (
                        true,
                        Some(UiAction {
                            key: node.key,
                            kind: ActionKind::Activate,
                        }),
                        None,
                    ),
                    _ => (false, None, None),
                }
            }
        }
        RawInput::Back => {
            if focus.editing {
                focus.editing = false;
                focus.edit_segment = 0;
                if let Some(slot) = focus.focused_slot(tree) {
                    damage.add(tree.screen_visible_rect(slot), screen);
                    if let Some(i) = group_checked_member(tree, slot) {
                        focus.set_focused_key(Some(tree.nodes[i as usize].key));
                        if let Some(s) =
                            ensure_visible_logged_damaged(tree, i, screen, damage, scroll_log)
                        {
                            damage.add(tree.screen_visible_rect(s), screen);
                        }
                        damage.add(tree.screen_visible_rect(i), screen);
                    }
                }
                return (true, None, None);
            }
            if tree.modal.get_u16() == Some(scope_root) {
                return (
                    true,
                    Some(UiAction {
                        key: tree.nodes[scope_root as usize].key,
                        kind: ActionKind::Dismiss,
                    }),
                    None,
                );
            }
            if let Some(old_slot) = focus.focused_slot(tree) {
                let boundary = enclosing_boundary_slot(tree, old_slot, scope_root);
                if boundary != scope_root {
                    let tab_ret = tree.nodes[boundary as usize]
                        .active_tab()
                        .or_else(|| remembered_scope_for(tree, old_slot).map(|(_, k)| k))
                        .and_then(|k| tree.find_slot_by_key(k))
                        .filter(|&s| {
                            !tree.is_descendant_of(s, boundary)
                                && is_focus_eligible_in_scope(tree, s, scope_root)
                        });
                    let ret_slot = tab_ret.or_else(|| {
                        focus
                            .has_scope_return
                            .then_some(focus.scope_return_key)
                            .and_then(|k| tree.find_slot_by_key(k))
                            .filter(|&s| {
                                !tree.is_descendant_of(s, boundary)
                                    && is_focus_eligible_in_scope(tree, s, scope_root)
                            })
                    });
                    if let Some(ret) = ret_slot {
                        focus.has_scope_return = false;
                        damage.add(tree.screen_visible_rect(old_slot), screen);
                        focus.set_focused_key(Some(tree.nodes[ret as usize].key));
                        if let Some(s) =
                            ensure_visible_logged_damaged(tree, ret, screen, damage, scroll_log)
                        {
                            damage.add(tree.screen_visible_rect(s), screen);
                        }
                        damage.add(tree.screen_visible_rect(ret), screen);
                        return (true, None, None);
                    }
                }
                if tree.nodes[old_slot as usize].props.swipeable() {
                    return (
                        false,
                        Some(UiAction {
                            key: tree.nodes[old_slot as usize].key,
                            kind: ActionKind::Dismiss,
                        }),
                        None,
                    );
                }
            }
            if let Some(root_slot) = tree.root.get_u16() {
                return (
                    false,
                    Some(UiAction {
                        key: tree.nodes[root_slot as usize].key,
                        kind: ActionKind::Dismiss,
                    }),
                    None,
                );
            }
            (false, None, None)
        }
        RawInput::KeyUp(_) => (true, None, None),
        _ => (false, None, None),
    }
}

/// Route a drag to its winning viewport using default [`InputProfile::HYBRID`].
pub fn dispatch_input_with_scroll(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
    scroll_input: impl FnMut(NodeId, &crate::node::RetainedNode, ScrollGesture) -> i32,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    dispatch_input_with_profile(
        tree,
        focus,
        pointer,
        &InputProfile::HYBRID,
        input,
        screen,
        damage,
        scroll_log,
        scroll_input,
    )
}

/// Route an input event under an explicit board/host [`InputProfile`].
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn dispatch_input_with_profile(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    profile: &InputProfile,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
    scroll_input: impl FnMut(NodeId, &crate::node::RetainedNode, ScrollGesture) -> i32,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    let mut scroll = None;
    let result = route_input_with_profile(
        tree,
        focus,
        pointer,
        profile,
        input,
        screen,
        damage,
        scroll_log,
        &mut scroll,
    );
    deliver_scroll_gesture(scroll, tree, screen, damage, scroll_log, scroll_input);
    result
}

/// Resolve input ownership before notifying the winning viewport. A departing tap and its
/// scroll request can share one input; the engine delivers the cancellation first.
#[doc(hidden)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn route_input_with_profile(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    profile: &InputProfile,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
    scroll: &mut Option<(NodeId, ScrollGesture)>,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    *scroll = None;
    let input = if matches!(input, RawInput::KeyCancel(_) | RawInput::CancelAll) {
        if matches!(
            input,
            RawInput::CancelAll | RawInput::KeyCancel(HoldKey::Activate)
        ) {
            focus.activate_key_down = false;
            let pointer_slot = pointer.captured_slot();
            let mut occupied = tree.occupied_mask;
            while let Some(slot) = occupied.pop_first() {
                if tree.nodes[slot].pressed && Some(slot as u16) != pointer_slot {
                    tree.nodes[slot].pressed = false;
                    damage.add(tree.screen_visible_rect(slot as u16), screen);
                }
            }
        }
        if input != RawInput::CancelAll {
            return (profile.focus_nav, None, None);
        }
        if let Some(id) = pointer.active_id() {
            RawInput::PointerCancel { id }
        } else {
            pointer.clear(tree, damage, screen);
            return (true, None, None);
        }
    } else {
        input
    };
    if !matches!(
        input,
        RawInput::PointerDown { .. }
            | RawInput::PointerMove { .. }
            | RawInput::PointerUp { .. }
            | RawInput::PointerCancel { .. }
            | RawInput::PointerHover { .. }
    ) {
        return dispatch_non_pointer_input(tree, focus, profile, input, screen, damage, scroll_log);
    }
    if !crate::capacity::POINTER || !profile.pointer {
        return (false, None, None);
    }

    let previous = match input {
        RawInput::PointerMove { id, .. }
        | RawInput::PointerUp { id, .. }
        | RawInput::PointerCancel { id }
            if pointer.active_id() == Some(id) =>
        {
            pointer.tap_candidate(tree)
        }
        _ => None,
    };
    let (consumed, action, event) =
        route_pointer_input(tree, focus, pointer, profile, input, screen, damage, scroll);
    if consumed
        && let Some(tap) = route_tap(tree, pointer, previous, input, profile, screen, damage)
        && event.is_none_or(|(_, ev)| ev.phase != PointerPhase::Down)
    {
        // A swipe/slider may claim the same move; its action accompanies the losing tap's cancellation.
        let action = if matches!(input, RawInput::PointerMove { .. }) {
            action
        } else {
            None
        };
        return (true, action, Some(tap));
    }
    (consumed, action, event)
}

// Observe physical contact while the normal scroll/edge-pan arbiter decides ownership.
// This also handles a release arriving with no intermediate move sample.
#[allow(clippy::too_many_arguments)]
fn route_tap(
    tree: &mut RetainedTree,
    pointer: &mut PointerState,
    previous: Option<(NodeId, Point)>,
    input: RawInput,
    profile: &InputProfile,
    screen: Rect,
    damage: &mut DamageSet,
) -> Option<(Key, PointerEvent)> {
    if let RawInput::PointerDown { pos, .. } = input {
        let (id, start) = pointer.tap_candidate(tree)?;
        return Some(build_pointer_event(
            tree,
            id.slot(),
            PointerPhase::Down,
            pos,
            start,
            profile.drag_threshold_px,
        ));
    }
    let (id, start) = previous?;
    let (pos, mut phase) = match input {
        RawInput::PointerMove { pos, .. } => (pos, PointerPhase::Move),
        RawInput::PointerUp { pos, .. } => (pos, PointerPhase::Up),
        RawInput::PointerCancel { .. } => (start, PointerPhase::Cancel),
        _ => return None,
    };
    let crossed_threshold = pos.x.abs_diff(start.x).max(pos.y.abs_diff(start.y))
        >= u32::from(profile.drag_threshold_px.max(1));
    if crossed_threshold || (phase == PointerPhase::Up && !pointer_hits_slot(tree, id.slot(), pos))
    {
        phase = PointerPhase::Cancel;
        // A previewing axis lock may have just won the drag on this same
        // node. Preserve its new capture while releasing losing tap candidates.
        if pointer.captured_id() == Some(id)
            && !matches!(pointer.capture, CaptureKind::CustomPointer { .. })
        {
            release_pressed_if_valid(tree, id, damage, screen);
            pointer.capture = CaptureKind::None;
        }
    }
    Some(build_pointer_event(
        tree,
        id.slot(),
        phase,
        pos,
        start,
        profile.drag_threshold_px,
    ))
}

#[allow(clippy::too_many_arguments)]
fn route_pointer_input(
    tree: &mut RetainedTree,
    focus: &mut FocusState,
    pointer: &mut PointerState,
    profile: &InputProfile,
    input: RawInput,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_request: &mut Option<(NodeId, ScrollGesture)>,
) -> (bool, Option<UiAction>, Option<(Key, PointerEvent)>) {
    if profile.focus_nav {
        focus.ensure_valid(tree);
        focus.remember_panel_focus(tree);
    } else {
        focus.prune_invalid_without_alloc(tree);
    }
    let Some(scope_root) = active_scope_root(tree) else {
        return (false, None, None);
    };
    let drag_threshold = i32::from(profile.drag_threshold_px.max(1));

    // A touch landing in-bounds clears the focus ring unless `keep_focus_ring_on_pointer` is set.
    if let RawInput::PointerDown { pos, .. } = input
        && !profile.keep_focus_ring_on_pointer
        && pointer.active_id().is_none()
        && screen.contains_point(pos)
        && focus.ring_visible
    {
        focus.ring_visible = false;
        if let Some(slot) = focus.focused_slot(tree) {
            damage.add(tree.screen_visible_rect(slot), screen);
        }
    }

    match input {
        RawInput::PointerDown { id, pos } => {
            if pointer.active_id().is_some() {
                return (false, None, None);
            }

            let (hit_scope, hit) = if crate::node::HAS_OVERLAY_POOL {
                if let Some((ov_scope, hit_slot)) =
                    hit_unblocked_modeless_overlays(tree, scope_root, pos)
                {
                    (ov_scope, Some(hit_slot))
                } else {
                    (scope_root, hit_test_in_scope(tree, scope_root, pos))
                }
            } else {
                (scope_root, hit_test_in_scope(tree, scope_root, pos))
            };
            let is_modal_scope = tree.modal.get_u16() == Some(hit_scope);
            let Some(hit_slot) = hit else {
                if is_modal_scope {
                    pointer.set_active_id(Some(id));
                    pointer.capture = if crate::node::HAS_OVERLAY_POOL
                        && hits_light_dismiss_backdrop(tree, hit_scope, pos)
                    {
                        CaptureKind::ScrimDismiss(tree.nodes[hit_scope as usize].id(hit_scope))
                    } else {
                        CaptureKind::None
                    };
                    return (true, None, None);
                }
                #[cfg(feature = "interactions")]
                if let Some((pan_slot, matched_edges)) =
                    find_edge_pan_in_scope(tree, hit_scope, pos)
                {
                    pointer.set_active_id(Some(id));
                    pointer.capture = CaptureKind::EdgePanCandidate {
                        pan: tree.nodes[pan_slot as usize].id(pan_slot),
                        candidate: None,
                        scroll: None,
                        start_pos: pos,
                        start_offset: 0,
                        edges: matched_edges.0,
                        linear_candidate: false,
                    };
                    return (true, None, None);
                }
                return (false, None, None);
            };

            pointer.set_active_id(Some(id));

            if focus.editing && focus.focused_slot(tree) != Some(hit_slot) {
                if let Some(old_slot) = focus.focused_slot(tree) {
                    damage.add(tree.screen_visible_rect(old_slot), screen);
                }
                focus.editing = false;
                focus.edit_segment = 0;
            }

            let hit_kind = tree.nodes[hit_slot as usize].kind;
            let hit_cap = tree.nodes[hit_slot as usize].props.pointer_capture();
            let scroll_anc = if hit_kind.is_scroll_view() {
                Some(hit_slot)
            } else {
                find_scroll_ancestor(tree, hit_slot, hit_scope)
            };
            let hit_id = tree.nodes[hit_slot as usize].id(hit_slot);

            if hit_kind == NodeKind::Modal {
                pointer.capture = if crate::node::HAS_OVERLAY_POOL
                    && hits_light_dismiss_backdrop(tree, hit_slot, pos)
                {
                    CaptureKind::ScrimDismiss(hit_id)
                } else {
                    CaptureKind::None
                };
                return (true, None, None);
            }

            #[cfg(feature = "interactions")]
            {
                if let Some(h) = pointer.hovered_slot(tree) {
                    damage.add(tree.screen_visible_rect(h), screen);
                    pointer.set_hovered_slot(tree, None);
                }
                if let Some(op) = pointer.hover_pos() {
                    damage_proximity_nodes(tree, op, damage, screen);
                    pointer.set_hover_pos(None);
                }
                let lp = tree.local_point(hit_slot, pos).unwrap_or(pos);
                let r = tree.nodes[hit_slot as usize].layout_rect;
                let lx = (lp.x - r.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                let ly = (lp.y - r.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                pointer.set_press_origin(tree.nodes[hit_slot as usize].key, lx, ly);
            }

            #[cfg(feature = "interactions")]
            if hit_cap != PointerCaptureMode::Free
                && let Some((pan_slot, matched_edges)) =
                    find_edge_pan_ancestor(tree, hit_slot, hit_scope, pos)
            {
                let has_cand = pan_slot != hit_slot;
                let is_linear = has_cand && tree.nodes[hit_slot as usize].props.is_linear_x();
                if has_cand && is_interactive_leaf_or_row(&tree.nodes[hit_slot as usize]) {
                    tree.nodes[hit_slot as usize].pressed = true;
                    damage.add(tree.screen_visible_rect(hit_slot), screen);
                }
                if has_cand {
                    focus.focus_pointer_target(tree, hit_slot, damage, screen);
                }
                pointer.capture = CaptureKind::EdgePanCandidate {
                    pan: tree.nodes[pan_slot as usize].id(pan_slot),
                    candidate: has_cand.then_some(hit_id),
                    scroll: scroll_anc.map(|s| tree.nodes[s as usize].id(s)),
                    start_pos: pos,
                    start_offset: scroll_anc.map_or(0, |s| tree.nodes[s as usize].scroll_y),
                    edges: matched_edges.0,
                    linear_candidate: is_linear,
                };
                return (true, None, None);
            }

            let lock_anc = find_lock_ancestor(tree, hit_slot, hit_scope);
            if let Some(scroll_slot) = scroll_anc {
                if hit_cap == PointerCaptureMode::Free {
                    focus.focus_pointer_target(tree, hit_slot, damage, screen);
                    tree.nodes[hit_slot as usize].pressed = true;
                    damage.add(tree.screen_visible_rect(hit_slot), screen);
                    pointer.capture = CaptureKind::CustomPointer {
                        id: hit_id,
                        start_pos: pos,
                    };
                    let pev = build_pointer_event(
                        tree,
                        hit_slot,
                        PointerPhase::Down,
                        pos,
                        pos,
                        profile.drag_threshold_px,
                    );
                    return (true, None, Some(pev));
                }
                let scroll_id = tree.nodes[scroll_slot as usize].id(scroll_slot);
                let is_linear = tree.nodes[hit_slot as usize].props.is_linear_x();
                if is_interactive_leaf_or_row(&tree.nodes[hit_slot as usize]) {
                    tree.nodes[hit_slot as usize].pressed = true;
                    damage.add(tree.screen_visible_rect(hit_slot), screen);
                }
                focus.focus_pointer_target(tree, hit_slot, damage, screen);
                pointer.capture = CaptureKind::ScrollCandidate {
                    candidate: hit_id,
                    scroll: Some(scroll_id),
                    start_pos: pos,
                    start_offset: tree.nodes[scroll_slot as usize].scroll_y,
                    linear_candidate: is_linear,
                };
                (true, None, None)
            } else if tree.nodes[hit_slot as usize].props.is_linear_x()
                && !lock_anc.is_some_and(|l| l != hit_slot)
            {
                focus.focus_pointer_target(tree, hit_slot, damage, screen);
                tree.nodes[hit_slot as usize].pressed = true;
                damage.add(tree.screen_visible_rect(hit_slot), screen);
                pointer.capture = CaptureKind::LinearValue { id: hit_id };
                let (_, action) = update_linear_from_pos(tree, hit_slot, pos, damage, screen);
                (true, action, None)
            } else if hit_cap.observes_tap()
                || hit_cap != PointerCaptureMode::Free
                    && ((matches!(
                        hit_cap,
                        PointerCaptureMode::LockX | PointerCaptureMode::LockY
                    ) && (tree.nodes[hit_slot as usize].props.clickable()
                        || tree.nodes[hit_slot as usize].props.swipeable()))
                        || lock_anc.is_some_and(|l| l != hit_slot))
            {
                focus.focus_pointer_target(tree, hit_slot, damage, screen);
                if is_interactive_leaf_or_row(&tree.nodes[hit_slot as usize]) {
                    tree.nodes[hit_slot as usize].pressed = true;
                    damage.add(tree.screen_visible_rect(hit_slot), screen);
                }
                pointer.capture = CaptureKind::ScrollCandidate {
                    candidate: hit_id,
                    scroll: None,
                    start_pos: pos,
                    start_offset: 0,
                    linear_candidate: tree.nodes[hit_slot as usize].props.is_linear_x(),
                };
                (true, None, None)
            } else if hit_cap != PointerCaptureMode::None {
                focus.focus_pointer_target(tree, hit_slot, damage, screen);
                tree.nodes[hit_slot as usize].pressed = true;
                damage.add(tree.screen_visible_rect(hit_slot), screen);
                pointer.capture = CaptureKind::CustomPointer {
                    id: hit_id,
                    start_pos: pos,
                };
                let pev = build_pointer_event(
                    tree,
                    hit_slot,
                    PointerPhase::Down,
                    pos,
                    pos,
                    profile.drag_threshold_px,
                );
                (true, None, Some(pev))
            } else if is_interactive_leaf_or_row(&tree.nodes[hit_slot as usize]) {
                focus.focus_pointer_target(tree, hit_slot, damage, screen);
                tree.nodes[hit_slot as usize].pressed = true;
                damage.add(tree.screen_visible_rect(hit_slot), screen);
                pointer.capture = CaptureKind::Button(hit_id);
                (true, None, None)
            } else {
                #[cfg(feature = "interactions")]
                pointer.clear_press_origin();
                pointer.capture = CaptureKind::None;
                (is_modal_scope, None, None)
            }
        }
        RawInput::PointerMove { id, pos } => {
            if pointer.active_id() != Some(id) {
                return (false, None, None);
            }

            match pointer.capture {
                CaptureKind::None => (false, None, None),
                CaptureKind::Button(target_id) => {
                    let Some(slot) = capture_id_in_scope(tree, target_id, scope_root) else {
                        pointer.clear(tree, damage, screen);
                        return (false, None, None);
                    };
                    let inside = pointer_hits_slot(tree, slot, pos);
                    if tree.nodes[slot as usize].pressed != inside {
                        tree.nodes[slot as usize].pressed = inside;
                        damage.add(tree.screen_visible_rect(slot), screen);
                    }
                    (true, None, None)
                }
                CaptureKind::CustomPointer {
                    id: target_id,
                    start_pos,
                } => {
                    let Some(slot) = valid_custom_capture_slot(tree, target_id, scope_root) else {
                        let cancel_ev = build_pointer_cancel_event_with_threshold(
                            tree,
                            target_id,
                            start_pos,
                            profile.drag_threshold_px,
                        );
                        pointer.clear(tree, damage, screen);
                        return (cancel_ev.is_some(), None, cancel_ev);
                    };
                    let pev = build_pointer_event(
                        tree,
                        slot,
                        PointerPhase::Move,
                        pos,
                        start_pos,
                        profile.drag_threshold_px,
                    );
                    (true, None, Some(pev))
                }
                CaptureKind::LinearValue { id: target_id } => {
                    let Some(slot) = capture_id_in_scope(tree, target_id, scope_root) else {
                        pointer.clear(tree, damage, screen);
                        return (false, None, None);
                    };
                    let (_, action) = update_linear_from_pos(tree, slot, pos, damage, screen);
                    (true, action, None)
                }
                CaptureKind::ScrollCandidate {
                    candidate,
                    scroll,
                    start_pos,
                    start_offset,
                    linear_candidate,
                } => {
                    let Some(candidate_slot) = capture_id_in_scope(tree, candidate, scope_root)
                    else {
                        pointer.clear(tree, damage, screen);
                        return (false, None, None);
                    };
                    let scroll_slot = match scroll {
                        Some(scroll_id) => {
                            let Some(slot) = capture_id_in_scope(tree, scroll_id, scope_root)
                            else {
                                pointer.clear(tree, damage, screen);
                                return (false, None, None);
                            };
                            Some(slot)
                        }
                        None => None,
                    };

                    let dx = pos.x.saturating_sub(start_pos.x);
                    let dy = pos.y.saturating_sub(start_pos.y);
                    let adx = dx.saturating_abs();
                    let ady = dy.saturating_abs();

                    if tree.nodes[candidate_slot as usize].props.swipeable()
                        && adx >= drag_threshold
                        && adx > ady
                    {
                        release_pressed_if_valid(tree, candidate, damage, screen);
                        pointer.capture = CaptureKind::None;
                        return (
                            true,
                            Some(UiAction {
                                key: tree.nodes[candidate_slot as usize].key,
                                kind: if dx < 0 {
                                    ActionKind::SwipeLeft
                                } else {
                                    ActionKind::SwipeRight
                                },
                            }),
                            None,
                        );
                    }
                    if linear_candidate && adx >= drag_threshold && adx > ady {
                        pointer.capture = CaptureKind::LinearValue { id: candidate };
                        let (_, action) =
                            update_linear_from_pos(tree, candidate_slot, pos, damage, screen);
                        return (true, action, None);
                    }

                    let horizontal = adx > ady;
                    let axis_delta = if horizontal { dx } else { dy };
                    if adx.max(ady) >= drag_threshold
                        && let Some(owner) = resolve_drag_owner(
                            tree,
                            candidate_slot,
                            scope_root,
                            horizontal,
                            axis_delta,
                        )
                    {
                        match owner {
                            DragOwner::CustomLock(lock_slot) => {
                                if lock_slot != candidate_slot
                                    && tree.nodes[candidate_slot as usize].pressed
                                {
                                    tree.nodes[candidate_slot as usize].pressed = false;
                                    damage.add(tree.screen_visible_rect(candidate_slot), screen);
                                }
                                tree.nodes[lock_slot as usize].pressed = true;
                                damage.add(tree.screen_visible_rect(lock_slot), screen);
                                let lock_id = tree.nodes[lock_slot as usize].id(lock_slot);
                                pointer.capture = CaptureKind::CustomPointer {
                                    id: lock_id,
                                    start_pos,
                                };
                                let pev = build_pointer_event(
                                    tree,
                                    lock_slot,
                                    PointerPhase::Down,
                                    pos,
                                    start_pos,
                                    profile.drag_threshold_px,
                                );
                                return (true, None, Some(pev));
                            }
                            DragOwner::Scroll(owner_slot) => {
                                if tree.nodes[candidate_slot as usize].pressed {
                                    tree.nodes[candidate_slot as usize].pressed = false;
                                    damage.add(tree.screen_visible_rect(candidate_slot), screen);
                                }
                                let node = &tree.nodes[owner_slot as usize];
                                let s_off = if Some(owner_slot) == scroll_slot {
                                    start_offset
                                } else {
                                    node.scroll_y
                                };
                                pointer.capture = CaptureKind::Scrolling {
                                    scroll: node.id(owner_slot),
                                    start_pos,
                                    start_offset: s_off,
                                };
                                let eff_delta = if node.kind.scrolls_x() && node.props.is_rtl() {
                                    -axis_delta
                                } else {
                                    axis_delta
                                };
                                *scroll_request = Some((
                                    node.id(owner_slot),
                                    ScrollGesture {
                                        phase: ScrollPhase::Begin,
                                        offset: s_off.saturating_sub(eff_delta),
                                    },
                                ));
                                return (true, None, None);
                            }
                        }
                    }

                    if is_interactive_leaf_or_row(&tree.nodes[candidate_slot as usize]) {
                        let inside = pointer_hits_slot(tree, candidate_slot, pos);
                        if tree.nodes[candidate_slot as usize].pressed != inside {
                            tree.nodes[candidate_slot as usize].pressed = inside;
                            damage.add(tree.screen_visible_rect(candidate_slot), screen);
                        }
                    }
                    (true, None, None)
                }
                CaptureKind::ScrimDismiss(_) => (true, None, None),
                CaptureKind::Scrolling {
                    scroll,
                    start_pos,
                    start_offset,
                } => {
                    let Some(scroll_slot) = capture_id_in_scope(tree, scroll, scope_root) else {
                        pointer.clear(tree, damage, screen);
                        return (false, None, None);
                    };
                    let is_scroll_x = tree.nodes[scroll_slot as usize].kind.scrolls_x();
                    let axis_delta = if is_scroll_x {
                        pos.x.saturating_sub(start_pos.x)
                    } else {
                        pos.y.saturating_sub(start_pos.y)
                    };
                    let node = &tree.nodes[scroll_slot as usize];
                    let eff_delta = if is_scroll_x && node.props.is_rtl() {
                        -axis_delta
                    } else {
                        axis_delta
                    };
                    *scroll_request = Some((
                        scroll,
                        ScrollGesture {
                            phase: ScrollPhase::Move,
                            offset: start_offset.saturating_sub(eff_delta),
                        },
                    ));
                    (true, None, None)
                }
                #[cfg(feature = "interactions")]
                CaptureKind::EdgePanCandidate {
                    pan,
                    candidate,
                    scroll,
                    start_pos,
                    start_offset,
                    edges,
                    linear_candidate,
                } => {
                    use crate::input::EdgeMask;
                    let Some(pan_slot) = valid_custom_capture_slot(tree, pan, scope_root) else {
                        pointer.clear(tree, damage, screen);
                        return (false, None, None);
                    };
                    let dx = pos.x.saturating_sub(start_pos.x);
                    let dy = pos.y.saturating_sub(start_pos.y);
                    let adx = dx.saturating_abs();
                    let ady = dy.saturating_abs();
                    let horiz_in = ((edges & EdgeMask::LEFT.0 != 0 && dx >= drag_threshold)
                        || (edges & EdgeMask::RIGHT.0 != 0 && dx <= -drag_threshold))
                        && adx > ady;
                    let vert_in = ((edges & EdgeMask::TOP.0 != 0 && dy >= drag_threshold)
                        || (edges & EdgeMask::BOTTOM.0 != 0 && dy <= -drag_threshold))
                        && ady >= adx;
                    if horiz_in || vert_in {
                        if let Some(cid) = candidate {
                            release_pressed_if_valid(tree, cid, damage, screen);
                        }
                        tree.nodes[pan_slot as usize].pressed = true;
                        damage.add(tree.screen_visible_rect(pan_slot), screen);
                        pointer.capture = CaptureKind::CustomPointer { id: pan, start_pos };
                        let pev = build_pointer_event(
                            tree,
                            pan_slot,
                            PointerPhase::Down,
                            pos,
                            start_pos,
                            profile.drag_threshold_px,
                        );
                        return (true, None, Some(pev));
                    }
                    let cslot =
                        candidate.and_then(|cid| capture_id_in_scope(tree, cid, scope_root));
                    if adx.max(ady) >= drag_threshold {
                        if let Some(cid) = candidate
                            && let Some(cs) = cslot
                        {
                            if tree.nodes[cs as usize].props.swipeable()
                                && adx >= drag_threshold
                                && adx > ady
                            {
                                release_pressed_if_valid(tree, cid, damage, screen);
                                pointer.capture = CaptureKind::None;
                                return (
                                    true,
                                    Some(UiAction {
                                        key: tree.nodes[cs as usize].key,
                                        kind: if dx < 0 {
                                            ActionKind::SwipeLeft
                                        } else {
                                            ActionKind::SwipeRight
                                        },
                                    }),
                                    None,
                                );
                            }
                            if linear_candidate && adx >= drag_threshold && adx > ady {
                                pointer.capture = CaptureKind::LinearValue { id: cid };
                                let (_, action) =
                                    update_linear_from_pos(tree, cs, pos, damage, screen);
                                return (true, action, None);
                            }
                        }
                        let horizontal = adx > ady;
                        let axis_delta = if horizontal { dx } else { dy };
                        let sslot =
                            scroll.and_then(|sid| capture_id_in_scope(tree, sid, scope_root));
                        if let Some(start_s) = cslot.or(sslot)
                            && let Some(owner) = resolve_drag_owner(
                                tree, start_s, scope_root, horizontal, axis_delta,
                            )
                        {
                            match owner {
                                DragOwner::CustomLock(lock_slot) => {
                                    if let Some(cs) = cslot
                                        && cs != lock_slot
                                        && tree.nodes[cs as usize].pressed
                                    {
                                        tree.nodes[cs as usize].pressed = false;
                                        damage.add(tree.screen_visible_rect(cs), screen);
                                    }
                                    tree.nodes[lock_slot as usize].pressed = true;
                                    damage.add(tree.screen_visible_rect(lock_slot), screen);
                                    let lock_id = tree.nodes[lock_slot as usize].id(lock_slot);
                                    pointer.capture = CaptureKind::CustomPointer {
                                        id: lock_id,
                                        start_pos,
                                    };
                                    let pev = build_pointer_event(
                                        tree,
                                        lock_slot,
                                        PointerPhase::Down,
                                        pos,
                                        start_pos,
                                        profile.drag_threshold_px,
                                    );
                                    return (true, None, Some(pev));
                                }
                                DragOwner::Scroll(owner_slot) => {
                                    if let Some(cs) = cslot
                                        && tree.nodes[cs as usize].pressed
                                    {
                                        tree.nodes[cs as usize].pressed = false;
                                        damage.add(tree.screen_visible_rect(cs), screen);
                                    }
                                    let node = &tree.nodes[owner_slot as usize];
                                    let s_off = if Some(owner_slot) == sslot {
                                        start_offset
                                    } else {
                                        node.scroll_y
                                    };
                                    pointer.capture = CaptureKind::Scrolling {
                                        scroll: node.id(owner_slot),
                                        start_pos,
                                        start_offset: s_off,
                                    };
                                    let eff_delta = if node.kind.scrolls_x() && node.props.is_rtl()
                                    {
                                        -axis_delta
                                    } else {
                                        axis_delta
                                    };
                                    *scroll_request = Some((
                                        node.id(owner_slot),
                                        ScrollGesture {
                                            phase: ScrollPhase::Begin,
                                            offset: s_off.saturating_sub(eff_delta),
                                        },
                                    ));
                                    return (true, None, None);
                                }
                            }
                        }
                        if let Some(cid) = candidate
                            && let Some(cs) = cslot
                        {
                            pointer.capture = CaptureKind::Button(cid);
                            let inside = pointer_hits_slot(tree, cs, pos);
                            if tree.nodes[cs as usize].pressed != inside {
                                tree.nodes[cs as usize].pressed = inside;
                                damage.add(tree.screen_visible_rect(cs), screen);
                            }
                        }
                        return (true, None, None);
                    }
                    if let Some(cs) = cslot
                        && is_interactive_leaf_or_row(&tree.nodes[cs as usize])
                    {
                        let inside = pointer_hits_slot(tree, cs, pos);
                        if tree.nodes[cs as usize].pressed != inside {
                            tree.nodes[cs as usize].pressed = inside;
                            damage.add(tree.screen_visible_rect(cs), screen);
                        }
                    }
                    (true, None, None)
                }
            }
        }
        RawInput::PointerUp { id, pos } => {
            if pointer.active_id() != Some(id) {
                return (false, None, None);
            }
            let cap = pointer.capture;
            pointer.set_active_id(None);
            pointer.capture = CaptureKind::None;

            match cap {
                CaptureKind::None => (false, None, None),
                CaptureKind::Button(target_id) => {
                    if let Some(slot) = capture_id_in_scope(tree, target_id, scope_root) {
                        let (c, a) = activate_if_hit_on_up(tree, slot, pos, damage, screen);
                        (c, a, None)
                    } else {
                        release_pressed_if_valid(tree, target_id, damage, screen);
                        (false, None, None)
                    }
                }
                CaptureKind::CustomPointer {
                    id: target_id,
                    start_pos,
                } => {
                    if let Some(slot) = valid_custom_capture_slot(tree, target_id, scope_root) {
                        tree.nodes[slot as usize].pressed = false;
                        damage.add(tree.screen_visible_rect(slot), screen);
                        let pev = build_pointer_event(
                            tree,
                            slot,
                            PointerPhase::Up,
                            pos,
                            start_pos,
                            profile.drag_threshold_px,
                        );
                        (true, None, Some(pev))
                    } else {
                        release_pressed_if_valid(tree, target_id, damage, screen);
                        let cancel_ev = build_pointer_cancel_event_with_threshold(
                            tree,
                            target_id,
                            start_pos,
                            profile.drag_threshold_px,
                        );
                        (cancel_ev.is_some(), None, cancel_ev)
                    }
                }
                CaptureKind::LinearValue { id: target_id } => {
                    release_pressed_if_valid(tree, target_id, damage, screen);
                    let Some(slot) = capture_id_in_scope(tree, target_id, scope_root) else {
                        return (false, None, None);
                    };
                    let (_, action) = update_linear_from_pos(tree, slot, pos, damage, screen);
                    (true, action, None)
                }
                CaptureKind::ScrollCandidate {
                    candidate,
                    start_pos,
                    ..
                } => {
                    if let Some(candidate_slot) = capture_id_in_scope(tree, candidate, scope_root) {
                        if tree.nodes[candidate_slot as usize].props.is_linear_x() {
                            release_pressed_if_valid(tree, candidate, damage, screen);
                            let (_, action) =
                                update_linear_from_pos(tree, candidate_slot, pos, damage, screen);
                            (true, action, None)
                        } else if !tree.nodes[candidate_slot as usize].props.clickable()
                            && tree.nodes[candidate_slot as usize].props.pointer_capture()
                                != PointerCaptureMode::None
                        {
                            tree.nodes[candidate_slot as usize].pressed = false;
                            damage.add(tree.screen_visible_rect(candidate_slot), screen);
                            let pev = build_pointer_event(
                                tree,
                                candidate_slot,
                                PointerPhase::Up,
                                pos,
                                start_pos,
                                profile.drag_threshold_px,
                            );
                            (true, None, Some(pev))
                        } else {
                            let (c, a) =
                                activate_if_hit_on_up(tree, candidate_slot, pos, damage, screen);
                            (c, a, None)
                        }
                    } else {
                        release_pressed_if_valid(tree, candidate, damage, screen);
                        (false, None, None)
                    }
                }
                CaptureKind::ScrimDismiss(modal_id) => {
                    if crate::node::HAS_OVERLAY_POOL
                        && tree.is_id_valid(modal_id)
                        && hits_light_dismiss_backdrop(tree, modal_id.slot(), pos)
                    {
                        let key = tree.nodes[modal_id.slot() as usize].key;
                        (
                            true,
                            Some(UiAction {
                                key,
                                kind: ActionKind::Dismiss,
                            }),
                            None,
                        )
                    } else {
                        (true, None, None)
                    }
                }
                CaptureKind::Scrolling {
                    scroll,
                    start_pos,
                    start_offset,
                } => {
                    if let Some(slot) = capture_id_in_scope(tree, scroll, scope_root) {
                        let node = &tree.nodes[slot as usize];
                        let delta = if node.kind.scrolls_x() {
                            let d = pos.x.saturating_sub(start_pos.x);
                            if node.props.is_rtl() { -d } else { d }
                        } else {
                            pos.y.saturating_sub(start_pos.y)
                        };
                        *scroll_request = Some((
                            scroll,
                            ScrollGesture {
                                phase: ScrollPhase::Release,
                                offset: start_offset.saturating_sub(delta),
                            },
                        ));
                        (true, None, None)
                    } else {
                        (false, None, None)
                    }
                }
                #[cfg(feature = "interactions")]
                CaptureKind::EdgePanCandidate {
                    candidate,
                    start_pos,
                    ..
                } => {
                    if let Some(cand_id) = candidate {
                        if let Some(candidate_slot) = capture_id_in_scope(tree, cand_id, scope_root)
                        {
                            if tree.nodes[candidate_slot as usize].props.is_linear_x() {
                                release_pressed_if_valid(tree, cand_id, damage, screen);
                                let (_, action) = update_linear_from_pos(
                                    tree,
                                    candidate_slot,
                                    pos,
                                    damage,
                                    screen,
                                );
                                (true, action, None)
                            } else if !tree.nodes[candidate_slot as usize].props.clickable()
                                && tree.nodes[candidate_slot as usize].props.pointer_capture()
                                    != PointerCaptureMode::None
                            {
                                tree.nodes[candidate_slot as usize].pressed = false;
                                damage.add(tree.screen_visible_rect(candidate_slot), screen);
                                let pev = build_pointer_event(
                                    tree,
                                    candidate_slot,
                                    PointerPhase::Up,
                                    pos,
                                    start_pos,
                                    profile.drag_threshold_px,
                                );
                                (true, None, Some(pev))
                            } else {
                                let (c, a) = activate_if_hit_on_up(
                                    tree,
                                    candidate_slot,
                                    pos,
                                    damage,
                                    screen,
                                );
                                (c, a, None)
                            }
                        } else {
                            release_pressed_if_valid(tree, cand_id, damage, screen);
                            (false, None, None)
                        }
                    } else {
                        (true, None, None)
                    }
                }
            }
        }
        RawInput::PointerCancel { id } => {
            if pointer.active_id() != Some(id) {
                return (false, None, None);
            }
            if let CaptureKind::Scrolling { scroll, .. } = pointer.capture
                && let Some(node) = tree.node_by_id(scroll)
            {
                *scroll_request = Some((
                    scroll,
                    ScrollGesture {
                        phase: ScrollPhase::Cancel,
                        offset: node.scroll_y,
                    },
                ));
            }
            let cancel_ev = if let CaptureKind::CustomPointer {
                id: target_id,
                start_pos,
            } = pointer.capture
            {
                build_pointer_cancel_event_with_threshold(
                    tree,
                    target_id,
                    start_pos,
                    profile.drag_threshold_px,
                )
            } else {
                None
            };
            pointer.clear(tree, damage, screen);
            (true, None, cancel_ev)
        }
        RawInput::PointerHover { id: _, pos } => {
            #[cfg(feature = "interactions")]
            {
                if pointer.active_id().is_some() {
                    return (false, None, None);
                }
                let mut changed = false;
                let old_pos = pointer.hover_pos();
                if old_pos != Some(pos) {
                    if let Some(op) = old_pos {
                        changed |= damage_proximity_nodes(tree, op, damage, screen);
                    }
                    changed |= damage_proximity_nodes(tree, pos, damage, screen);
                    pointer.set_hover_pos(Some(pos));
                }
                let hit = if crate::node::HAS_OVERLAY_POOL {
                    if let Some((_, hit_slot)) =
                        hit_unblocked_modeless_overlays(tree, scope_root, pos)
                    {
                        Some(hit_slot)
                    } else {
                        hit_test_in_scope(tree, scope_root, pos)
                    }
                } else {
                    hit_test_in_scope(tree, scope_root, pos)
                };
                let new_hover =
                    hit.filter(|&s| is_interactive_leaf_or_row(&tree.nodes[s as usize]));
                let old_hover = pointer.hovered_slot(tree);
                if new_hover != old_hover {
                    if let Some(old) = old_hover {
                        damage.add(tree.screen_visible_rect(old), screen);
                    }
                    if let Some(new) = new_hover {
                        damage.add(tree.screen_visible_rect(new), screen);
                    }
                    pointer.set_hovered_slot(tree, new_hover);
                    changed = true;
                }
                (changed, None, None)
            }
            #[cfg(not(feature = "interactions"))]
            {
                let _ = pos;
                (false, None, None)
            }
        }
        _ => (false, None, None),
    }
}

#[cfg(feature = "interactions")]
fn damage_proximity_nodes(
    tree: &RetainedTree,
    pos: Point,
    damage: &mut DamageSet,
    screen: Rect,
) -> bool {
    if tree.layout_extras.is_empty() {
        return false;
    }
    let modal_slot = tree.modal.get_u16();
    let root_slot = tree.root.get_u16();
    let mut any = false;
    for (slot, n) in tree.nodes.iter().enumerate() {
        if !n.occupied || !n.props.visible() || n.visible_rect.is_empty() {
            continue;
        }
        let r = tree.layout_extras.proximity_hover(slot);
        if r == 0 {
            continue;
        }
        let s16 = slot as u16;
        let in_scope = if let Some(ms) = modal_slot {
            tree.is_descendant_of(s16, ms) || is_in_unblocked_modeless_overlay(tree, s16, ms)
        } else if let Some(rs) = root_slot {
            tree.is_descendant_of(s16, rs)
        } else {
            false
        };
        if !in_scope {
            continue;
        }
        if let Some(lp) = tree.local_point(s16, pos)
            && n.layout_rect.expand(u32::from(r)).contains_point(lp)
        {
            damage.add(tree.screen_visible_rect(s16), screen);
            any = true;
        }
    }
    any
}

#[cfg(feature = "interactions")]
fn find_edge_pan_ancestor(
    tree: &RetainedTree,
    start_slot: u16,
    scope_root: u16,
    global_pos: Point,
) -> Option<(u16, crate::input::EdgeMask)> {
    use crate::input::EdgeMask;
    if tree.layout_extras.is_empty() {
        return None;
    }
    let mut best = None;
    let mut cur_opt = Some(start_slot);
    while let Some(cur) = cur_opt {
        let node = &tree.nodes[cur as usize];
        if node.props.enabled()
            && node.props.visible()
            && let Some((edges, width_px)) = tree.layout_extras.edge_pan(cur as usize)
            && let Some(lp) = tree.local_point(cur, global_pos)
        {
            let r = node.layout_rect;
            let w = i32::from(width_px);
            if r.contains_point(lp) {
                let mut matched = EdgeMask::NONE;
                if edges.contains(EdgeMask::LEFT) && lp.x < r.x.saturating_add(w) {
                    matched = matched.union(EdgeMask::LEFT);
                }
                if edges.contains(EdgeMask::RIGHT)
                    && lp.x >= r.x.saturating_add(r.w as i32).saturating_sub(w)
                {
                    matched = matched.union(EdgeMask::RIGHT);
                }
                if edges.contains(EdgeMask::TOP) && lp.y < r.y.saturating_add(w) {
                    matched = matched.union(EdgeMask::TOP);
                }
                if edges.contains(EdgeMask::BOTTOM)
                    && lp.y >= r.y.saturating_add(r.h as i32).saturating_sub(w)
                {
                    matched = matched.union(EdgeMask::BOTTOM);
                }
                if !matched.is_empty() {
                    best = Some((cur, matched));
                }
            }
        }
        if cur == scope_root {
            break;
        }
        cur_opt = tree.visual_parent_slot(cur);
    }
    best
}

#[cfg(feature = "interactions")]
fn find_edge_pan_in_scope(
    tree: &RetainedTree,
    scope_root: u16,
    global_pos: Point,
) -> Option<(u16, crate::input::EdgeMask)> {
    if tree.layout_extras.is_empty() {
        return None;
    }
    let mut best = None;
    for slot in 0..(tree.nodes.len() as u16) {
        if !tree.nodes[slot as usize].occupied {
            continue;
        }
        if tree.layout_extras.edge_pan(slot as usize).is_none() {
            continue;
        }
        if !tree.is_descendant_of(slot, scope_root)
            || !tree.is_effectively_enabled_and_visible(slot)
        {
            continue;
        }
        if let Some(found) = find_edge_pan_ancestor(tree, slot, slot, global_pos) {
            best = Some(found);
        }
    }
    best
}

fn is_in_unblocked_modeless_overlay(tree: &RetainedTree, slot: u16, scope_root: u16) -> bool {
    if !crate::node::HAS_OVERLAY_POOL || tree.overlay_len() == 0 {
        return false;
    }
    for (idx, link) in tree.overlay_slots().iter().enumerate() {
        let Some(ov) = link.get_u16() else {
            continue;
        };
        if is_overlay_unblocked_modeless(tree, ov, idx, scope_root)
            && tree.is_descendant_of(slot, ov)
        {
            return true;
        }
    }
    false
}

#[inline]
fn valid_custom_capture_slot(tree: &RetainedTree, id: NodeId, scope_root: u16) -> Option<u16> {
    if !tree.is_id_valid(id) {
        return None;
    }
    let slot = id.slot();
    if let Some(s) = capture_id_in_scope(tree, id, scope_root)
        && tree.is_effectively_enabled_and_visible(s)
    {
        return Some(s);
    }
    if tree.is_descendant_of(scope_root, slot) && tree.is_effectively_enabled_and_visible(slot) {
        return Some(slot);
    }
    None
}

pub fn build_pointer_cancel_event_with_threshold(
    tree: &RetainedTree,
    id: NodeId,
    start_pos: Point,
    drag_threshold_px: u16,
) -> Option<(Key, PointerEvent)> {
    tree.is_id_valid(id).then(|| {
        build_pointer_event(
            tree,
            id.slot(),
            PointerPhase::Cancel,
            start_pos,
            start_pos,
            drag_threshold_px,
        )
    })
}

pub fn build_pointer_cancel_event(
    tree: &RetainedTree,
    id: NodeId,
    start_pos: Point,
) -> Option<(Key, PointerEvent)> {
    build_pointer_cancel_event_with_threshold(
        tree,
        id,
        start_pos,
        crate::capacity::DRAG_THRESHOLD_PX as u16,
    )
}

pub fn valid_custom_capture_in_scope(tree: &RetainedTree, id: NodeId) -> Option<u16> {
    let scope_root = active_scope_root(tree)?;
    valid_custom_capture_slot(tree, id, scope_root)
}

#[inline]
fn capture_id_in_scope(tree: &RetainedTree, id: NodeId, scope_root: u16) -> Option<u16> {
    if tree.is_id_valid(id)
        && ((tree.is_descendant_of(id.slot(), scope_root)
            && !has_other_modal_ancestor(tree, id.slot(), scope_root))
            || is_in_unblocked_modeless_overlay(tree, id.slot(), scope_root))
    {
        Some(id.slot())
    } else {
        None
    }
}

#[inline]
fn release_pressed_if_valid(
    tree: &mut RetainedTree,
    id: NodeId,
    damage: &mut DamageSet,
    screen: Rect,
) {
    if tree.is_id_valid(id) {
        let slot = id.slot() as usize;
        if tree.nodes[slot].pressed {
            tree.nodes[slot].pressed = false;
            damage.add(tree.screen_visible_rect(id.slot()), screen);
        }
    }
}

pub fn adjust_slider_by_steps_pub(
    tree: &mut RetainedTree,
    slot: u16,
    steps: i16,
    wrap_at_bounds: bool,
    damage: &mut DamageSet,
    screen: Rect,
) -> (bool, Option<UiAction>) {
    let dummy = FocusState::ZERO;
    adjust_ranged_by_steps(tree, &dummy, slot, steps, wrap_at_bounds, damage, screen)
}

pub fn pointer_hits_id_in_scope(tree: &RetainedTree, id: NodeId, pos: Point) -> bool {
    let Some(scope_root) = active_scope_root(tree) else {
        return false;
    };
    let Some(slot) = capture_id_in_scope(tree, id, scope_root) else {
        return false;
    };
    pointer_hits_slot(tree, slot, pos)
}

pub fn is_valid_repeat_target(
    tree: &RetainedTree,
    focus: &FocusState,
    pointer: &PointerState,
    repeat: &RepeatState,
) -> bool {
    let Some(scope_root) = active_scope_root(tree) else {
        return false;
    };
    match repeat.source {
        RepeatSource::None => false,
        RepeatSource::Pointer => {
            if pointer.active_id() != Some(repeat.pointer_id)
                || pointer.captured_id() != Some(repeat.target_id)
            {
                return false;
            }
            let Some(slot) = capture_id_in_scope(tree, repeat.target_id, scope_root) else {
                return false;
            };
            let n = &tree.nodes[slot as usize];
            n.occupied
                && n.pressed
                && n.key == repeat.key
                && is_interactive_leaf_or_row(n)
                && (n.props.repeatable() || n.props.long_press())
                && tree.is_effectively_enabled_and_visible(slot)
        }
        RepeatSource::Key => {
            if focus.focused_key() != Some(repeat.key) {
                return false;
            }
            let Some(slot) = focus.focused_slot(tree) else {
                return false;
            };
            if !is_focus_eligible_in_scope(tree, slot, scope_root) {
                return false;
            }
            let n = &tree.nodes[slot as usize];
            if repeat.adjust_delta != 0 {
                focus.editing && (n.props.is_linear_x() || n.props.editable())
            } else {
                is_interactive_leaf_or_row(n) && (n.props.repeatable() || n.props.long_press())
            }
        }
    }
}

fn adjust_ranged_by_steps(
    tree: &mut RetainedTree,
    _focus: &FocusState,
    slot: u16,
    steps: i16,
    wrap_at_bounds: bool,
    damage: &mut DamageSet,
    screen: Rect,
) -> (bool, Option<UiAction>) {
    let n = &tree.nodes[slot as usize];
    if !crate::capacity::has_kind(n.kind) {
        return (false, None);
    }
    let range = tree.numeric_range(usize::from(slot));
    if range.min >= range.max || range.step <= 0 || steps == 0 {
        return (true, None);
    }
    let min = i32::from(range.min);
    let max = i32::from(range.max);
    let step = i32::from(range.step);
    let clamped = i32::from(n.props.value.clamp(range.min, range.max));
    let new_val = if wrap_at_bounds && steps > 0 && clamped >= max {
        min as i16
    } else if wrap_at_bounds && steps < 0 && clamped <= min {
        (min + ((max - min) / step) * step).clamp(min, max) as i16
    } else {
        crate::input::advance_stepped_value(
            range.min,
            range.max,
            range.step,
            n.props.value,
            i32::from(steps),
        )
    };
    if new_val == n.props.value {
        return (true, None);
    }
    let key = n.key;
    damage.add(tree.screen_visible_rect(slot), screen);
    (
        true,
        Some(UiAction {
            key,
            kind: ActionKind::SetValue(new_val),
        }),
    )
}

fn update_linear_from_pos(
    tree: &mut RetainedTree,
    slot: u16,
    pos: Point,
    damage: &mut DamageSet,
    screen: Rect,
) -> (bool, Option<UiAction>) {
    let n = &tree.nodes[slot as usize];
    if !crate::capacity::has_kind(n.kind)
        || !n.occupied
        || !tree.is_effectively_enabled_and_visible(slot)
    {
        return (false, None);
    }
    let range = tree.numeric_range(usize::from(slot));
    if range.min >= range.max || range.step <= 0 {
        return (true, None);
    }
    let rect = n.layout_rect;
    let Some(pos) = tree.local_point(slot, pos) else {
        return (true, None);
    };
    let part = tree.part_style(n.key);
    let knob_w = if let Some((w, _)) = part.knob_size() {
        rect.w.min(u32::from(w.max(2)))
    } else if n.kind == NodeKind::Slider {
        part.slider_knob_size(rect.size()).0
    } else {
        0
    };
    if rect.w <= knob_w {
        return (true, None);
    }
    let snapped = crate::input::map_linear_x_value_insets(
        pos.x - rect.x,
        rect.w,
        knob_w / 2,
        knob_w,
        range.min,
        range.max,
        range.step,
        n.props.is_rtl(),
    );

    if snapped == n.props.value {
        return (true, None);
    }
    let key = n.key;
    damage.add(tree.screen_visible_rect(slot), screen);
    (
        true,
        Some(UiAction {
            key,
            kind: ActionKind::SetValue(snapped),
        }),
    )
}

fn activate_if_hit_on_up(
    tree: &mut RetainedTree,
    slot: u16,
    pos: Point,
    damage: &mut DamageSet,
    screen: Rect,
) -> (bool, Option<UiAction>) {
    if (slot as usize) >= MAX_NODES || !tree.nodes[slot as usize].occupied {
        return (false, None);
    }
    let was_pressed = tree.nodes[slot as usize].pressed;
    tree.nodes[slot as usize].pressed = false;
    damage.add(tree.screen_visible_rect(slot), screen);

    if was_pressed
        && tree.is_effectively_enabled_and_visible(slot)
        && pointer_hits_slot(tree, slot, pos)
    {
        let n = &tree.nodes[slot as usize];
        let kind = if n.props.emits_toggle() {
            ActionKind::Toggle
        } else {
            ActionKind::Activate
        };
        return (true, Some(UiAction { key: n.key, kind }));
    }
    (true, None)
}

/// Deliver the routed scroll phase and apply the viewport's accepted offset.
#[doc(hidden)]
#[inline]
pub fn deliver_scroll_gesture(
    request: Option<(NodeId, ScrollGesture)>,
    tree: &mut RetainedTree,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
    mut scroll_input: impl FnMut(NodeId, &crate::node::RetainedNode, ScrollGesture) -> i32,
) {
    if let Some((id, gesture)) = request
        && let Some(node) = tree.node_by_id(id)
    {
        let offset = scroll_input(id, node, gesture);
        if gesture.phase != ScrollPhase::Cancel {
            apply_scroll_drag(tree, id.slot(), offset, screen, damage, scroll_log);
        }
    }
}

fn apply_scroll_drag(
    tree: &mut RetainedTree,
    scroll_slot: u16,
    desired_offset: i32,
    screen: Rect,
    damage: &mut DamageSet,
    scroll_log: &mut ScrollDeltaLog,
) {
    let sv = &tree.nodes[scroll_slot as usize];
    let max_scroll = sv.scroll_limit().unwrap_or(0);
    let new_offset = desired_offset.clamp(
        -(i32::from(u16::MAX)),
        max_scroll.saturating_add(i32::from(u16::MAX)),
    );
    if new_offset != sv.scroll_y {
        scroll_log.record(scroll_slot, sv.scroll_y);
        tree.nodes[scroll_slot as usize].scroll_y = new_offset;
        relayout_scroll_subtree_with_damage(tree, scroll_slot, screen, damage);
        damage.add(tree.screen_visible_rect(scroll_slot), screen);
    }
}

fn is_at_controlled_scroll_edge(
    tree: &RetainedTree,
    cur: u16,
    scope_root: u16,
    dir: NavDir,
) -> bool {
    let Some(sv) = find_scroll_ancestor(tree, cur, scope_root) else {
        return false;
    };
    let sv_node = &tree.nodes[sv as usize];
    if !sv_node.props.controls_scroll() {
        return false;
    }
    let Some(limit) = sv_node.scroll_limit() else {
        return false;
    };
    let can_scroll_more = match dir {
        NavDir::Next => sv_node.scroll_y < limit,
        NavDir::Prev => sv_node.scroll_y > 0,
        _ => false,
    };
    if !can_scroll_more {
        return false;
    }
    let mut sv_list = [0u16; MAX_NODES];
    let raw = collect_focusables_in_scope(tree, sv, &mut sv_list);
    let mut filtered = 0usize;
    for i in 0..raw {
        if is_group_entry(tree, sv_list[i]) {
            sv_list[filtered] = sv_list[i];
            filtered += 1;
        }
    }
    if filtered == 0 {
        return false;
    }
    match dir {
        NavDir::Next => sv_list[filtered - 1] == cur,
        NavDir::Prev => sv_list[0] == cur,
        _ => false,
    }
}

fn find_spatial_pair(
    tree: &RetainedTree,
    search_root: u16,
    candidates: &[u16],
    cur_slot: Option<u16>,
    dir: NavDir,
) -> (Option<u16>, Option<u16>) {
    let Some(cur) = cur_slot else {
        return (Some(candidates[0]), Some(candidates[0]));
    };
    let rect_of = |slot: u16| -> Rect {
        let r = tree.nodes[slot as usize].layout_rect;
        if r.w == 0 && r.h == 0 {
            tree.nodes[slot as usize].ink_rect
        } else {
            r
        }
    };
    let center_of = |r: Rect| -> (i32, i32) {
        (
            r.x.saturating_add((r.w / 2) as i32),
            r.y.saturating_add((r.h / 2) as i32),
        )
    };
    let (cx, cy) = center_of(rect_of(cur));
    let mut best_forward: Option<(i64, u32, u16)> = None;
    let mut best_wrap: Option<(i64, u32, u16)> = None;

    for &cand in candidates {
        if cand == cur {
            continue;
        }
        let (mut tx, mut ty) = center_of(rect_of(cand));
        // Express targets outside a scrollable ancestor of `cur` in `cur`'s unscrolled content
        // space so scrolled-off siblings remain closer than external chrome (e.g. a top TabBar).
        let mut anc_opt = tree.visual_parent_slot(cur);
        while let Some(anc) = anc_opt {
            let anc_node = &tree.nodes[anc as usize];
            if anc_node.kind.is_scroll_view() && !tree.is_visual_descendant_of(cand, anc) {
                let limit = anc_node.scroll_limit().unwrap_or(0);
                let scroll_pos = anc_node.scroll_y.clamp(0, limit);
                let scroll_rem = limit.saturating_sub(scroll_pos);
                match anc_node.kind {
                    NodeKind::ScrollY => {
                        if ty <= anc_node.layout_rect.y {
                            ty = ty.saturating_sub(scroll_pos);
                        } else if i64::from(ty) >= anc_node.layout_rect.bottom64() {
                            ty = ty.saturating_add(scroll_rem);
                        }
                    }
                    NodeKind::ScrollX | NodeKind::TabBar => {
                        if anc_node.props.is_rtl() {
                            if tx <= anc_node.layout_rect.x {
                                tx = tx.saturating_sub(scroll_rem);
                            } else if i64::from(tx) >= anc_node.layout_rect.right64() {
                                tx = tx.saturating_add(scroll_pos);
                            }
                        } else if tx <= anc_node.layout_rect.x {
                            tx = tx.saturating_sub(scroll_pos);
                        } else if i64::from(tx) >= anc_node.layout_rect.right64() {
                            tx = tx.saturating_add(scroll_rem);
                        }
                    }
                    _ => {}
                }
            }
            if anc == search_root {
                break;
            }
            anc_opt = tree.visual_parent_slot(anc);
        }
        let (primary, cross) = match dir {
            NavDir::Right => (tx.saturating_sub(cx), ty.saturating_sub(cy).unsigned_abs()),
            NavDir::Left => (cx.saturating_sub(tx), ty.saturating_sub(cy).unsigned_abs()),
            NavDir::Down => (ty.saturating_sub(cy), tx.saturating_sub(cx).unsigned_abs()),
            NavDir::Up => (cy.saturating_sub(ty), tx.saturating_sub(cx).unsigned_abs()),
            NavDir::Next | NavDir::Prev => return (Some(candidates[0]), Some(candidates[0])),
        };
        let score = i64::from(primary) + 3 * i64::from(cross);
        if primary > 0 {
            let replace = match best_forward {
                None => true,
                Some((bs, bc, _)) => score < bs || (score == bs && cross < bc),
            };
            if replace {
                best_forward = Some((score, cross, cand));
            }
        } else {
            let replace = match best_wrap {
                None => true,
                Some((bs, bc, _)) => score < bs || (score == bs && cross < bc),
            };
            if replace {
                best_wrap = Some((score, cross, cand));
            }
        }
    }

    (
        best_forward.map(|(_, _, slot)| slot),
        best_wrap.map(|(_, _, slot)| slot),
    )
}

/// Interactive hit-test matching pointer dispatch priority, returning `(effective_scope_root, hit_slot)`.
pub fn hit_test_pointer_with_scope(tree: &RetainedTree, pos: Point) -> Option<(u16, u16)> {
    let scope_root = active_scope_root(tree)?;
    if crate::node::HAS_OVERLAY_POOL
        && let Some((ov_scope, hit_slot)) = hit_unblocked_modeless_overlays(tree, scope_root, pos)
    {
        return Some((ov_scope, hit_slot));
    }
    hit_test_in_scope(tree, scope_root, pos).map(|hit| (scope_root, hit))
}

/// Interactive hit-test matching pointer dispatch priority (including unblocked modeless overlays & z-order).
pub fn hit_test_interactive(tree: &RetainedTree, pos: Point) -> Option<u16> {
    hit_test_pointer_with_scope(tree, pos).map(|(_, hit)| hit)
}

/// Resolve the nearest scrollable viewport (`ScrollY`, `ScrollX`, or `TabBar`) under `pos` that
/// can advance along `delta`, walking outward at boundaries for nested scrolling.
pub fn find_wheel_scroll_target(
    tree: &RetainedTree,
    pos: Point,
    delta: Point,
) -> Option<(u16, i32)> {
    if delta.x == 0 && delta.y == 0 {
        return None;
    }
    let scope_root = active_scope_root(tree)?;
    let (start_scope, hit_opt) = if crate::node::HAS_OVERLAY_POOL {
        if let Some((ov_scope, hit_slot)) = hit_unblocked_modeless_overlays(tree, scope_root, pos) {
            (ov_scope, Some(hit_slot))
        } else {
            (scope_root, hit_test_in_scope(tree, scope_root, pos))
        }
    } else {
        (scope_root, hit_test_in_scope(tree, scope_root, pos))
    };
    let start_slot = hit_opt.unwrap_or(start_scope);
    let mut cur_opt = Some(start_slot);
    let mut prev_child = start_slot;
    let mut fallback: Option<(u16, i32)> = None;

    while let Some(idx) = cur_opt {
        let node = &tree.nodes[idx as usize];
        if node.occupied
            && node.props.enabled()
            && node.props.visible()
            && node.kind.is_scroll_view()
        {
            let step = match node.kind {
                NodeKind::ScrollY => delta.y,
                NodeKind::ScrollX | NodeKind::TabBar => {
                    if delta.x != 0 {
                        if node.props.is_rtl() {
                            -delta.x
                        } else {
                            delta.x
                        }
                    } else {
                        delta.y
                    }
                }
                _ => 0,
            };
            let tab_bar_ok = node.kind != NodeKind::TabBar
                || idx == start_slot
                || tree.nodes[prev_child as usize].kind == NodeKind::Tab;
            if step != 0
                && tab_bar_ok
                && let Some(limit) = node.scroll_limit()
                && limit > 0
            {
                fallback.get_or_insert((idx, step));
                let can_move =
                    (step > 0 && node.scroll_y < limit) || (step < 0 && node.scroll_y > 0);
                if can_move {
                    return Some((idx, step));
                }
            }
        }
        if idx == start_scope {
            break;
        }
        prev_child = idx;
        cur_opt = tree.visual_parent_slot(idx);
    }
    fallback
}

pub fn is_interactive_leaf_or_row(n: &crate::node::RetainedNode) -> bool {
    n.kind == NodeKind::Button
        || n.props.clickable()
        || n.props.emits_toggle()
        || n.props.pointer_capture() != PointerCaptureMode::None
        || n.props.editable()
}

fn pointer_hits_slot(tree: &RetainedTree, slot: u16, pos: Point) -> bool {
    let n = &tree.nodes[slot as usize];
    if !n.occupied || !tree.is_effectively_enabled_and_visible(slot) {
        return false;
    }
    if tree
        .hit_point(slot, pos)
        .is_some_and(|p| n.layout_rect.intersect(n.clip_rect).contains_point(p))
    {
        return true;
    }
    #[cfg(feature = "interactions")]
    {
        let slop = u32::from(tree.layout_extras.hit_slop(slot as usize));
        if slop > 0
            && let Some(p) = tree.hit_point_slop(slot, pos, slop)
        {
            return n
                .layout_rect
                .expand(slop)
                .intersect(n.clip_rect)
                .contains_point(p);
        }
    }
    false
}

fn find_scroll_ancestor(tree: &RetainedTree, slot: u16, scope_root: u16) -> Option<u16> {
    let mut child = slot;
    let mut cur_opt = tree.visual_parent_slot(slot);
    while let Some(idx) = cur_opt {
        let kind = tree.nodes[idx as usize].kind;
        if kind.is_scroll_view()
            && (kind != NodeKind::TabBar || tree.nodes[child as usize].kind == NodeKind::Tab)
        {
            return Some(idx);
        }
        if idx == scope_root {
            break;
        }
        child = idx;
        cur_opt = tree.visual_parent_slot(idx);
    }
    None
}

fn find_lock_ancestor(tree: &RetainedTree, slot: u16, scope_root: u16) -> Option<u16> {
    let mut cur_opt = Some(slot);
    while let Some(idx) = cur_opt {
        let node = &tree.nodes[idx as usize];
        if matches!(
            node.props.pointer_capture().drag_mode(),
            PointerCaptureMode::LockX | PointerCaptureMode::LockY
        ) {
            return Some(idx);
        }
        if idx == scope_root {
            break;
        }
        cur_opt = tree.visual_parent_slot(idx);
    }
    None
}

enum DragOwner {
    CustomLock(u16),
    Scroll(u16),
}

// Lock once, to the nearest LockX/LockY container or movable ScrollX/ScrollY along the dominant drag axis.
// When an inner scroll view is already at its boundary, continue walking up so an outer sheet/drawer can take over;
// if no outer lock exists, still fall back to the nearest scroll view for overscroll feedback.
fn resolve_drag_owner(
    tree: &RetainedTree,
    start_slot: u16,
    scope_root: u16,
    horizontal: bool,
    axis_delta: i32,
) -> Option<DragOwner> {
    let want_lock = if horizontal {
        PointerCaptureMode::LockX
    } else {
        PointerCaptureMode::LockY
    };
    let want_scroll = if horizontal {
        NodeKind::ScrollX
    } else {
        NodeKind::ScrollY
    };
    let mut cur_opt = Some(start_slot);
    let mut prev_child = start_slot;
    let mut nearest_scroll = None;
    while let Some(idx) = cur_opt {
        let node = &tree.nodes[idx as usize];
        if node.props.pointer_capture().drag_mode() == want_lock {
            return Some(DragOwner::CustomLock(idx));
        }
        let is_matching_scroll = (node.kind == want_scroll)
            || (horizontal
                && node.kind == NodeKind::TabBar
                && (idx == start_slot || tree.nodes[prev_child as usize].kind == NodeKind::Tab));
        if is_matching_scroll {
            nearest_scroll.get_or_insert(idx);
            let eff_delta = if horizontal && node.props.is_rtl() {
                -axis_delta
            } else {
                axis_delta
            };
            if let Some(limit) = node.scroll_limit()
                && ((eff_delta > 0 && node.scroll_y > 0)
                    || (eff_delta < 0 && node.scroll_y < limit))
            {
                return Some(DragOwner::Scroll(idx));
            }
        }
        if idx == scope_root {
            break;
        }
        prev_child = idx;
        cur_opt = tree.visual_parent_slot(idx);
    }
    nearest_scroll.map(DragOwner::Scroll)
}

fn hit_unblocked_modeless_overlays(
    tree: &RetainedTree,
    scope_root: u16,
    pos: Point,
) -> Option<(u16, u16)> {
    if !crate::node::HAS_OVERLAY_POOL || tree.overlay_len() == 0 {
        return None;
    }
    let modal_slot = tree.modal.get_u16();
    let is_modal = modal_slot == Some(scope_root);
    let mut done: u16 = 0;
    for _ in 0..tree.overlay_len() {
        let mut best: Option<(i16, usize, u16)> = None;
        for (idx, link) in tree.overlay_slots().iter().enumerate() {
            if (done & (1u16 << idx)) != 0 {
                continue;
            }
            let Some(ov) = link.get_u16() else {
                continue;
            };
            #[cfg(feature = "overlays")]
            let z = i16::from(tree.layout_extras.z_index(ov as usize));
            #[cfg(not(feature = "overlays"))]
            let z = 0i16;
            if best.is_none_or(|(bz, bidx, _)| z > bz || (z == bz && idx > bidx)) {
                best = Some((z, idx, ov));
            }
        }
        let Some((_, idx, ov)) = best else {
            break;
        };
        done |= 1u16 << idx;
        if is_modal && Some(ov) == modal_slot {
            break;
        }
        if !is_overlay_unblocked_modeless(tree, ov, idx, scope_root) {
            continue;
        }
        if let Some(hit) = hit_test_in_scope(tree, ov, pos) {
            return Some((ov, hit));
        }
    }
    None
}

#[cfg(any(feature = "overlays", feature = "layout-plus"))]
fn min_child_z_focus(tree: &RetainedTree, parent_kind: NodeKind, first_child: SlotLink) -> i16 {
    let mut best = 256i16;
    let mut link = first_child;
    while let Some(idx) = link.get() {
        let cn = &tree.nodes[idx];
        if cn.occupied
            && cn.props.visible()
            && (!crate::node::HAS_OVERLAY_POOL || cn.kind != NodeKind::Modal)
        {
            best = best.min(tree.child_effective_z(parent_kind, idx));
        }
        link = cn.next_sibling;
    }
    best
}

fn modal_child_blocks_backdrop(n: &crate::node::RetainedNode) -> bool {
    let has_text = match n.props.text() {
        crate::view::TextRef::Dynamic(r) => r.len > 0,
        crate::view::TextRef::Static(s) => !s.is_empty(),
    };
    is_interactive_leaf_or_row(n)
        || n.kind.is_scroll_view()
        || n.props.bg().is_some()
        || n.props.border_width > 0
        || has_text
        || n.props.icon != crate::view::IconKind::None
        || matches!(
            n.kind,
            NodeKind::ProgressBar | NodeKind::Sparkline | NodeKind::Custom
        )
}

fn hits_light_dismiss_backdrop(tree: &RetainedTree, modal_slot: u16, pos: Point) -> bool {
    if (modal_slot as usize) >= MAX_NODES {
        return false;
    }
    let modal = &tree.nodes[modal_slot as usize];
    if !modal.occupied
        || !modal.props.visible()
        || !modal.props.enabled()
        || modal.kind != NodeKind::Modal
        || modal.props.overlay_policy() != crate::view::OverlayPolicy::LightDismiss
    {
        return false;
    }

    let mut stack = [WalkCursor::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;
    stack[sp] = WalkCursor::enter(modal_slot);
    sp += 1;

    while sp > 0 {
        let top = sp - 1;
        let slot = stack[top].slot as usize;
        let n = &tree.nodes[slot];

        if !stack[top].entered {
            let skip = !n.occupied
                || !n.props.visible()
                || (n.kind == NodeKind::Modal && slot as u16 != modal_slot);
            if skip {
                sp -= 1;
                continue;
            }
            let is_modal_card =
                slot as u16 == modal_slot && (n.props.bg().is_some() || n.props.border_width > 0);
            if (slot as u16 != modal_slot && modal_child_blocks_backdrop(n)) || is_modal_card {
                let hit_box = n.layout_rect.intersect(n.clip_rect);
                if tree
                    .hit_point(slot as u16, pos)
                    .is_some_and(|p| hit_box.contains_point(p))
                {
                    return false;
                }
            }
            stack[top].entered = true;
            stack[top].next_child = n.first_child;
        } else {
            let mut next_link = stack[top].next_child;
            let mut found = None;
            while let Some(ch) = next_link.get() {
                let cn = &tree.nodes[ch];
                if cn.occupied && cn.props.visible() && cn.kind != NodeKind::Modal {
                    found = Some((ch, cn.next_sibling));
                    break;
                }
                next_link = cn.next_sibling;
            }
            let Some((ch, after)) = found else {
                sp -= 1;
                continue;
            };
            stack[top].next_child = after;
            if sp < stack.len() {
                stack[sp] = WalkCursor::enter(ch as u16);
                sp += 1;
            }
        }
    }
    true
}

pub fn hit_test_in_scope(tree: &RetainedTree, scope_root: u16, pos: Point) -> Option<u16> {
    if (scope_root as usize) >= MAX_NODES || !tree.nodes[scope_root as usize].occupied {
        return None;
    }
    let modal_skip = tree.root.get_u16() == Some(scope_root);
    let mut order = [0 as crate::capacity::RawSlot; MAX_NODES];
    let mut order_len = 0usize;

    let mut stack = [WalkCursor::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;
    stack[sp] = WalkCursor::enter(scope_root);
    sp += 1;

    while sp > 0 {
        let top = sp - 1;
        let slot = stack[top].slot as usize;
        let n = &tree.nodes[slot];

        if !stack[top].entered {
            let skip_modal = n.kind == NodeKind::Modal
                && ((modal_skip && n.props.overlay_policy().traps_focus())
                    || (crate::node::HAS_OVERLAY_POOL && slot as u16 != scope_root));
            if !n.occupied || !n.props.visible() || !n.props.enabled() || skip_modal {
                sp -= 1;
                continue;
            }
            order[order_len] = slot as crate::capacity::RawSlot;
            order_len += 1;
            stack[top].entered = true;
            stack[top].next_child = n.first_child;
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            {
                stack[top].cur_z = min_child_z_focus(tree, n.kind, n.first_child);
                stack[top].next_z = 256;
            }
        } else {
            let mut next_link = stack[top].next_child;
            let mut found = None;
            while let Some(ch) = next_link.get() {
                let cn = &tree.nodes[ch];
                if cn.occupied
                    && cn.props.visible()
                    && cn.props.enabled()
                    && (!crate::node::HAS_OVERLAY_POOL || cn.kind != NodeKind::Modal)
                {
                    #[cfg(any(feature = "overlays", feature = "layout-plus"))]
                    {
                        let cz = tree.child_effective_z(n.kind, ch as usize);
                        if cz == stack[top].cur_z {
                            found = Some((ch, cn.next_sibling));
                            break;
                        } else if cz > stack[top].cur_z && cz < stack[top].next_z {
                            stack[top].next_z = cz;
                        }
                    }
                    #[cfg(not(any(feature = "overlays", feature = "layout-plus")))]
                    {
                        found = Some((ch, cn.next_sibling));
                        break;
                    }
                }
                next_link = cn.next_sibling;
            }
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            if found.is_none() && stack[top].next_z <= i16::from(i8::MAX) {
                stack[top].cur_z = stack[top].next_z;
                stack[top].next_z = 256;
                stack[top].next_child = tree.nodes[slot].first_child;
                continue;
            }
            let Some((ch, after)) = found else {
                sp -= 1;
                continue;
            };
            stack[top].next_child = after;
            if sp < stack.len() {
                stack[sp] = WalkCursor::enter(ch as u16);
                sp += 1;
            }
        }
    }

    #[cfg(feature = "interactions")]
    let mut best_slop: Option<(u16, i64)> = None;
    for &slot_raw in order[..order_len].iter().rev() {
        let slot = slot_raw as usize;
        let n = &tree.nodes[slot];
        if !n.props.enabled() {
            continue;
        }
        if !(is_interactive_leaf_or_row(n)
            || n.kind.is_scroll_view()
            || (n.kind == NodeKind::Modal && n.props.overlay_policy().traps_focus()))
        {
            continue;
        }
        let hit_box = n.layout_rect.intersect(n.clip_rect);
        if tree
            .hit_point(slot as u16, pos)
            .is_some_and(|p| hit_box.contains_point(p))
        {
            return Some(slot as u16);
        }
        #[cfg(feature = "interactions")]
        {
            let slop = u32::from(tree.layout_extras.hit_slop(slot));
            if slop > 0
                && let Some(p) = tree.hit_point_slop(slot as u16, pos, slop)
                && n.layout_rect
                    .expand(slop)
                    .intersect(n.clip_rect)
                    .contains_point(p)
            {
                let cx = i64::from(n.layout_rect.x) + i64::from(n.layout_rect.w) / 2;
                let cy = i64::from(n.layout_rect.y) + i64::from(n.layout_rect.h) / 2;
                let dx = i64::from(p.x) - cx;
                let dy = i64::from(p.y) - cy;
                let dist2 = dx * dx + dy * dy;
                if best_slop.is_none_or(|(_, best)| dist2 < best) {
                    best_slop = Some((slot as u16, dist2));
                }
            }
        }
    }
    #[cfg(feature = "interactions")]
    {
        best_slop.map(|(slot, _)| slot)
    }
    #[cfg(not(feature = "interactions"))]
    {
        None
    }
}
