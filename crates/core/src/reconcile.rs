use crate::capacity::{BuildError, MAX_NODES, NodeMask};
use crate::damage::DamageSet;
use crate::geometry::Rect;
use crate::layout::{TextMeasurer, layout_tree_with_reveal, refresh_node_ink_rect_with};
use crate::node::{RetainedTree, TextCache};
use crate::time::{ANIM_SCALE, AnimPool, AnimProp, InstantMs, TOGGLE_ANIM_DURATION_MS};
use crate::view::{DraftTree, NodeKind, SlotLink};

const NO_MAP: crate::capacity::RawSlot = crate::capacity::RawSlot::MAX;
const _: () = assert!(MAX_NODES < NO_MAP as usize);

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct ReconcileOutcome {
    pub tree_changed: bool,
    pub relayout_needed: bool,
    pub measured_nodes: u32,
    pub focus_target_invalidated: bool,
    pub capture_target_invalidated: bool,
    pub modal_changed: bool,
    /// Viewports whose selected tab is being revealed by layout this commit.
    pub revealed_tab_bars: NodeMask,
}

/// Reconciles a [`DraftTree`] against `active` directly into `candidate` whose [`crate::node::ScenePools`]
/// were populated by [`crate::view::ViewBuilder::new`].
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn reconcile_into<M: TextMeasurer>(
    draft: &DraftTree,
    active: &RetainedTree,
    candidate: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
    anims: &mut AnimPool,
    focused_slot: Option<u16>,
    captured_slot: Option<u16>,
    now: InstantMs,
    damage: &mut DamageSet,
) -> Result<ReconcileOutcome, BuildError> {
    reconcile_with_sources(
        draft,
        active,
        candidate,
        screen,
        measurer,
        anims,
        focused_slot,
        captured_slot,
        now,
        damage,
        |_| false,
    )
}

/// Include custom widgets whose callbacks read changed model fields directly.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn reconcile_with_sources<M: TextMeasurer>(
    draft: &DraftTree,
    active: &RetainedTree,
    candidate: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
    anims: &mut AnimPool,
    focused_slot: Option<u16>,
    captured_slot: Option<u16>,
    now: InstantMs,
    damage: &mut DamageSet,
    custom_changed: impl Fn(crate::view::Key) -> bool,
) -> Result<ReconcileOutcome, BuildError> {
    let mut matched_from_old = [NO_MAP; MAX_NODES];
    let (mut outcome, global_invalidate) = reconcile_prepare(
        draft,
        active,
        candidate,
        screen,
        measurer,
        anims,
        focused_slot,
        captured_slot,
        now,
        damage,
        &mut matched_from_old,
        custom_changed,
    )?;

    outcome.measured_nodes =
        layout_tree_with_reveal(candidate, screen, measurer, outcome.revealed_tab_bars)
            .map_err(BuildError::Layout)?;

    // Update running animation dirty_rect to new visible_rect.
    let mut anim_mask = candidate.occupied_mask;
    while let Some(idx) = anim_mask.pop_first() {
        let vr = candidate.screen_visible_rect(idx as u16);
        let n = &candidate.nodes[idx];
        if n.kind == NodeKind::Toggle {
            anims.update_rect(n.key, AnimProp::ToggleKnob, vr);
        }
        if n.kind == NodeKind::Custom || n.props.paint_mode() == crate::view::PaintMode::Override {
            for ch in 0..4u8 {
                anims.update_rect(n.key, AnimProp::custom(ch), vr);
            }
        }
    }

    // Add dirty rectangles to DamageSet.
    if global_invalidate {
        damage.mark_full_screen(screen);
    } else {
        let mut dmg_mask = candidate.occupied_mask;
        while let Some(c_idx) = dmg_mask.pop_first() {
            let n = &candidate.nodes[c_idx];
            let old_slot = matched_from_old[c_idx];
            if crate::capacity::MAX_MODALS > 0 && n.kind == NodeKind::Modal {
                let new_scrim = n.has_active_scrim();
                let scrim_changed = if old_slot != NO_MAP {
                    let old_n = &active.nodes[usize::from(old_slot)];
                    let old_scrim = old_n.has_active_scrim();
                    old_scrim != new_scrim
                        || (new_scrim
                            && (old_n.props.overlay_alpha != n.props.overlay_alpha
                                || old_n.props.overlay_color != n.props.overlay_color))
                } else {
                    new_scrim
                };
                if scrim_changed {
                    damage.mark_full_screen(screen);
                }
            }
            let previous = if old_slot != NO_MAP {
                active
                    .projected_style_bounds(usize::from(old_slot))
                    .union(active.screen_visible_rect(u16::from(old_slot)))
            } else {
                Rect::ZERO
            };
            let next = candidate
                .projected_style_bounds(c_idx)
                .union(candidate.screen_visible_rect(c_idx as u16));
            let moved = old_slot != NO_MAP
                && (active.nodes[usize::from(old_slot)].layout_rect != n.layout_rect
                    || active.nodes[usize::from(old_slot)].visible_rect != n.visible_rect);
            if n.dirty_paint || n.dirty_measure || moved || previous != next {
                damage.add(previous, screen);
                damage.add(next, screen);
            } else if crate::capacity::SCROLL
                && matches!(n.kind, NodeKind::ScrollY | NodeKind::ScrollX)
                && old_slot != NO_MAP
            {
                let o_idx = usize::from(old_slot);
                let old_n = &active.nodes[o_idx];
                if old_n.content_height != n.content_height || old_n.scroll_y != n.scroll_y {
                    let prev_sb = active.projected_rect(
                        u16::from(old_slot),
                        old_n
                            .scroll_thumb_rect(active.part_styles.get(o_idx))
                            .unwrap_or(Rect::ZERO)
                            .intersect(old_n.clip_rect),
                    );
                    let next_sb = candidate.projected_rect(
                        c_idx as u16,
                        n.scroll_thumb_rect(candidate.part_styles.get(c_idx))
                            .unwrap_or(Rect::ZERO)
                            .intersect(n.clip_rect),
                    );
                    if prev_sb != next_sb {
                        #[cfg(feature = "interactions")]
                        let (ps, ns) = (
                            u32::from(active.layout_extras.hit_slop(o_idx)),
                            u32::from(candidate.layout_extras.hit_slop(c_idx)),
                        );
                        #[cfg(not(feature = "interactions"))]
                        let (ps, ns) = (0u32, 0u32);
                        damage.add(prev_sb.expand(ps), screen);
                        damage.add(next_sb.expand(ns), screen);
                    }
                }
            }
        }
    }

    Ok(outcome)
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn reconcile_prepare<M: TextMeasurer>(
    draft: &DraftTree,
    active: &RetainedTree,
    candidate: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
    anims: &mut AnimPool,
    focused_slot: Option<u16>,
    captured_slot: Option<u16>,
    now: InstantMs,
    damage: &mut DamageSet,
    matched_from_old: &mut [crate::capacity::RawSlot; MAX_NODES],
    custom_changed: impl Fn(crate::view::Key) -> bool,
) -> Result<(ReconcileOutcome, bool), BuildError> {
    let Some(draft_root) = draft.root.get() else {
        return Err(BuildError::NoRoot);
    };
    candidate.reset_nodes_preserving_pools();
    #[cfg(liuli_page_ranges)]
    {
        candidate.fixed_page = draft.fixed_page();
    }
    // Each matched key has immutable bounds for the lifetime of its declaration.
    #[cfg(liuli_page_ranges)]
    let compare_ranges = match (active.fixed_page, candidate.fixed_page) {
        (Some(a), Some(b)) => !core::ptr::eq(a, b),
        (None, None) => false,
        _ => true,
    };
    #[cfg(not(liuli_page_ranges))]
    let compare_ranges = !cfg!(liuli_fixed_ranges);
    let has_active = active.root.is_some();

    candidate.generation_hwm = active.generation_hwm;

    let d_count = draft.count as usize;
    let mut draft_to_cand = [NO_MAP; MAX_NODES];
    matched_from_old.fill(NO_MAP);
    let mut matched_old_mask = NodeMask::ZERO;
    let mut cand_occupied_mask = NodeMask::ZERO;

    // Pass 1: match nodes with identical Key + Kind, preserving their exact slot and NodeId.
    for d_idx in 0..d_count {
        let d = &draft.nodes[d_idx];
        let matched = if d_idx < MAX_NODES
            && active.occupied_mask.get(d_idx)
            && !matched_old_mask.get(d_idx)
            && active.nodes[d_idx].key == d.key
            && active.nodes[d_idx].kind == d.kind
        {
            Some(d_idx as u16)
        } else if let Some(old_slot) = active.find_slot_by_key(d.key) {
            let old = &active.nodes[old_slot as usize];
            (old.kind == d.kind).then_some(old_slot)
        } else {
            None
        };
        if let Some(old_slot) = matched {
            let s_raw = old_slot as crate::capacity::RawSlot;
            draft_to_cand[d_idx] = s_raw;
            matched_old_mask.set(old_slot as usize);
            cand_occupied_mask.set(old_slot as usize);
            matched_from_old[old_slot as usize] = s_raw;
        }
    }

    // Pass 2: assign freed or unused slots to newly inserted / kind-changed nodes.
    let mut next_free = 0usize;
    let mut saw_exhausted = false;
    for slot in draft_to_cand.iter_mut().take(d_count) {
        if *slot != NO_MAP {
            continue;
        }
        loop {
            while next_free < MAX_NODES && cand_occupied_mask.get(next_free) {
                next_free += 1;
            }
            if next_free >= MAX_NODES {
                return Err(if saw_exhausted {
                    BuildError::GenerationExhausted
                } else {
                    BuildError::Nodes
                });
            }
            let prev_gen = candidate.generation_hwm[next_free];
            if prev_gen == u32::MAX {
                saw_exhausted = true;
                next_free += 1;
                continue;
            }
            candidate.generation_hwm[next_free] = prev_gen + 1;
            cand_occupied_mask.set(next_free);
            *slot = next_free as crate::capacity::RawSlot;
            next_free += 1;
            break;
        }
    }

    candidate
        .pools
        .remap_bindings_in_place(&draft_to_cand[..d_count]);

    // Track deleted or kind-changed nodes for damage, animation cleanup, and focus/capture cleanup.
    let mut outcome = ReconcileOutcome::default();
    let mut deleted_parent_dirty = NodeMask::ZERO;
    let mut deleted = active.occupied_mask.and_not(matched_old_mask);
    while let Some(old_idx) = deleted.pop_first() {
        let old = &active.nodes[old_idx];
        outcome.tree_changed = true;
        if let Some(old_p) = old.parent.get()
            && matched_old_mask.get(old_p)
        {
            deleted_parent_dirty.set(old_p);
        }
        damage.add(active.projected_style_bounds(old_idx), screen);
        if old.has_active_scrim() {
            damage.mark_full_screen(screen);
        }
        anims.cancel_for_key(old.key);
        if focused_slot == Some(old_idx as u16) {
            outcome.focus_target_invalidated = true;
        }
        if captured_slot == Some(old_idx as u16) {
            outcome.capture_target_invalidated = true;
        }
    }

    // Populate candidate nodes in-place & rebuild parent/child/sibling pointers.
    let map_link = |link: SlotLink| -> SlotLink {
        match link.get() {
            Some(d_i) => {
                let s = draft_to_cand[d_i];
                if s == NO_MAP {
                    SlotLink::NONE
                } else {
                    SlotLink::from_slot(s as usize).unwrap_or(SlotLink::NONE)
                }
            }
            None => SlotLink::NONE,
        }
    };

    let mut text_count = 0;
    for d_idx in 0..d_count {
        let d = &draft.nodes[d_idx];
        let c_slot = draft_to_cand[d_idx] as usize;
        let old_slot = matched_from_old[c_slot];

        if old_slot != NO_MAP {
            candidate.nodes[c_slot].copy_from(&active.nodes[old_slot as usize]);
            candidate.nodes[c_slot].dirty_measure = false;
            candidate.nodes[c_slot].dirty_paint = false;
        } else {
            let new_gen = candidate.generation_hwm[c_slot];
            candidate.nodes[c_slot].clear_fresh(new_gen);
        }

        if matches!(d.kind, NodeKind::Label | NodeKind::Button | NodeKind::Tab) {
            let cache = if old_slot == NO_MAP || draft.invalidate_text_measure {
                TextCache::ZERO
            } else {
                *active.text_cache(usize::from(old_slot))
            };
            candidate.text_geometry.bind(c_slot, text_count, cache)?;
            text_count += 1;
        }
        candidate.occupied_mask.set(c_slot);
        let has_motion = d.motion.state() != crate::view::MotionState::None
            || {
                #[cfg(feature = "interactions")]
                {
                    !d.props.state_motion_mask().is_empty()
                }
                #[cfg(not(feature = "interactions"))]
                {
                    false
                }
            }
            || {
                #[cfg(feature = "widget-behaviors")]
                {
                    candidate.pools.layout_extras.has_custom_targets(c_slot)
                }
                #[cfg(not(feature = "widget-behaviors"))]
                {
                    false
                }
            };
        if has_motion {
            candidate.motion_nodes.set(c_slot);
        }
        let node = &mut candidate.nodes[c_slot];
        node.occupied = true;
        node.key = d.key;
        if d.kind.is_scroll_view()
            && let Some(slots) = candidate.scroll_views.first_mut()
        {
            slots.set(c_slot);
        }
        node.kind = d.kind;
        node.props = d.props;
        if matches!(d.kind, NodeKind::ScrollX | NodeKind::ScrollY)
            && (old_slot == NO_MAP || d.props.controls_scroll())
        {
            node.scroll_y = d.props.initial_scroll();
        }
        node.motion = d.motion;
        node.motion_ms = d.motion_ms;
        node.parent = map_link(d.parent);
        node.first_child = map_link(d.first_child);
        node.last_child = map_link(d.last_child);
        node.next_sibling = map_link(d.next_sibling);
    }

    let root_c = draft_to_cand[draft_root] as usize;
    candidate.root = SlotLink::from_slot(root_c).unwrap_or(SlotLink::NONE);
    #[cfg(feature = "page-transitions")]
    {
        candidate.page_stage = map_link(draft.page_stage);
    }
    if crate::node::HAS_OVERLAY_POOL {
        let slots = draft.overlay_slots();
        for (i, &link) in slots.iter().enumerate() {
            candidate.overlays[i] = map_link(link);
        }
        candidate.overlay_count[0] = slots.len() as u8;
    }
    candidate.modal = candidate.resolve_active_modal();
    candidate.active_count = draft.count;

    // Global theme / modal / initial screen checks.
    let active_theme = match active.root.get() {
        Some(r) => active.nodes[r].props.theme_id,
        None => 0,
    };
    let cand_theme = candidate.nodes[root_c].props.theme_id;
    let old_screen = match active.root.get() {
        Some(r) => active.nodes[r].layout_rect,
        None => Rect::ZERO,
    };
    let modal_changed =
        active.modal_key() != candidate.modal_key() || !active.visible_overlay_set_eq(&candidate);
    let global_invalidate = !has_active
        || active_theme != cand_theme
        || old_screen != screen
        || modal_changed
        || draft.invalidate_text_measure;
    outcome.modal_changed = modal_changed;

    // Check diffs per node.
    let mut cand_mask = candidate.occupied_mask;
    while let Some(c_idx) = cand_mask.pop_first() {
        let old_slot = matched_from_old[c_idx];
        if old_slot == NO_MAP {
            outcome.tree_changed = true;
            candidate.nodes[c_idx].dirty_measure = true;
            candidate.nodes[c_idx].dirty_paint = true;
            continue;
        }

        let old = &active.nodes[old_slot as usize];
        let node = &candidate.nodes[c_idx];

        let old_parent_key = old.parent.get().map(|i| active.nodes[i].key);
        let new_parent_key = node.parent.get().map(|i| candidate.nodes[i].key);
        let old_next_key = old.next_sibling.get().map(|i| active.nodes[i].key);
        let new_next_key = node.next_sibling.get().map(|i| candidate.nodes[i].key);
        let old_first_key = old.first_child.get().map(|i| active.nodes[i].key);
        let new_first_key = node.first_child.get().map(|i| candidate.nodes[i].key);
        let old_last_key = old.last_child.get().map(|i| active.nodes[i].key);
        let new_last_key = node.last_child.get().map(|i| candidate.nodes[i].key);

        let order_changed = deleted_parent_dirty.get(c_idx)
            || old_parent_key != new_parent_key
            || old_next_key != new_next_key
            || old_first_key != new_first_key
            || old_last_key != new_last_key;

        let old_part = active.part_styles.get(usize::from(old_slot));
        let new_part = candidate.pools.part_styles.get(c_idx);
        let old_effect = active.effects.get(usize::from(old_slot));
        let new_effect = candidate.pools.effects.get(c_idx);
        let part_changed = old_part != new_part;
        let part_btn_measure = old_part.affects_button_measure(new_part);
        let old_extra = active.layout_extras.get(usize::from(old_slot));
        #[allow(unused_mut)]
        let mut new_extra = candidate.pools.layout_extras.get(c_idx);
        #[cfg(feature = "widget-behaviors")]
        {
            let cmask = new_extra.custom_mask & 0x07;
            if cmask != 0 {
                for ch in 0..3u8 {
                    let bit = 1u8 << ch;
                    if (cmask & bit) == 0 || (old_extra.custom_mask & bit) == 0 {
                        continue;
                    }
                    let idx = usize::from(ch);
                    let ring_count = new_extra.custom_ring[idx];
                    if ring_count > 1 {
                        let prev = old_extra.custom_targets[idx];
                        let raw = new_extra.custom_targets[idx];
                        let span = i64::from(ring_count) * 1000;
                        let rem = (i64::from(raw) - i64::from(prev)).rem_euclid(span);
                        let delta = if rem > span / 2 { rem - span } else { rem };
                        let resolved = (i64::from(prev) + delta)
                            .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                            as i32;
                        if resolved != raw {
                            new_extra.custom_targets[idx] = resolved;
                            candidate
                                .pools
                                .layout_extras
                                .resolve_custom_target(c_idx, ch, resolved);
                        }
                    }
                }
            }
        }
        let button_part_measure =
            matches!(node.kind, NodeKind::Button | NodeKind::Tab) && part_btn_measure;

        let old_cache = active.text_cache(usize::from(old_slot));
        let op = &old.props;
        let np = &node.props;
        let old_behavior = crate::part_style::effective_behavior(op, &old_part);
        let new_behavior = crate::part_style::effective_behavior(np, &new_part);
        // A plain label does not read numeric bounds in layout or paint.
        // A custom painter or a value animation can observe them on any ranged control.
        #[cfg(liuli_page_ranges)]
        let compare_here = compare_ranges
            && (node
                .kind
                .uses_numeric_bounds(op.ranged_value() || np.ranged_value())
                || np.paint_mode() != crate::view::PaintMode::Default
                || new_part.has_painter()
                || new_behavior.is_some()
                || np.geometry.is_some()
                || np.has_any_state_motion());
        #[cfg(not(liuli_page_ranges))]
        let compare_here = compare_ranges;
        let (bounds_changed, min_changed) = if compare_here {
            let old = active.numeric_range(old_slot as usize);
            let new = candidate.numeric_range(c_idx);
            (old != new, old.min != new.min)
        } else {
            (false, false)
        };
        let external_change = node.uses_model_callbacks() && custom_changed(node.key);
        let structural_changed = external_change
            || op.width_len() != np.width_len()
            || (cfg!(feature = "controlled-scroll") && old.scroll_y != node.scroll_y)
            || op.height_len() != np.height_len()
            || op.padding != np.padding
            || op.gap != np.gap
            || op.align_cross() != np.align_cross()
            || op.max_lines != np.max_lines
            || op.ellipsis() != np.ellipsis()
            || op.fit_font() != np.fit_font()
            || op.visible() != np.visible()
            || op.icon != np.icon
            || op.border_width != np.border_width
            || op.radius != np.radius
            || op.font() != np.font()
            || op.text_align() != np.text_align()
            || op.wrap() != np.wrap()
            || op.letter_spacing != np.letter_spacing
            || op.line_spacing != np.line_spacing
            || op.stack_align() != np.stack_align()
            || op.paint_mode() != np.paint_mode()
            || op.justify() != np.justify()
            || op.overlay_policy() != np.overlay_policy()
            || op.is_rtl() != np.is_rtl()
            || op.clip_children() != np.clip_children()
            || op.scroll_policy() != np.scroll_policy()
            || (node.kind == NodeKind::Grid && op.grid_cols() != np.grid_cols())
            || (node.kind == NodeKind::TabBar && op.tab_layout() != np.tab_layout())
            || (node.kind == NodeKind::Tab && min_changed)
            || old_extra.offset_x != new_extra.offset_x
            || old_extra.offset_y != new_extra.offset_y
            || old_extra.motion != new_extra.motion
            || old_extra.min_w != new_extra.min_w
            || old_extra.max_w != new_extra.max_w
            || old_extra.min_h != new_extra.min_h
            || old_extra.max_h != new_extra.max_h
            || {
                #[cfg(feature = "grid-tracks")]
                {
                    #[cfg(feature = "responsive-grid")]
                    let different_breakpoint =
                        old_extra.grid_breakpoint != new_extra.grid_breakpoint;
                    #[cfg(not(feature = "responsive-grid"))]
                    let different_breakpoint = false;
                    old_extra.grid != new_extra.grid || different_breakpoint
                }
                #[cfg(not(feature = "grid-tracks"))]
                {
                    false
                }
            }
            || old_extra.margin != new_extra.margin
            || {
                #[cfg(feature = "overlays")]
                {
                    old_extra.anchor != new_extra.anchor || old_extra.z_index != new_extra.z_index
                }
                #[cfg(not(feature = "overlays"))]
                {
                    false
                }
            }
            || {
                #[cfg(feature = "layout-plus")]
                {
                    old_extra.aspect != new_extra.aspect
                        || old_extra.sticky != new_extra.sticky
                        || old_extra.collapse_y != new_extra.collapse_y
                }
                #[cfg(not(feature = "layout-plus"))]
                {
                    false
                }
            }
            || button_part_measure
            || (matches!(node.kind, NodeKind::Custom | NodeKind::CustomContainer)
                && (old_behavior != new_behavior
                    || ((op != np || bounds_changed)
                        && new_behavior
                            .is_some_and(|b| b.measure.is_some() || b.layout.is_some()))
                    || (node.kind == NodeKind::Custom
                        && part_changed
                        && old_part.metrics() != new_part.metrics())))
            || {
                #[cfg(feature = "layers")]
                let layer_diff = old_effect
                    .layer
                    .map_or((1000, crate::effects::Projection(0)), |l| {
                        (l.scale_permille, l.projection)
                    })
                    != new_effect
                        .layer
                        .map_or((1000, crate::effects::Projection(0)), |l| {
                            (l.scale_permille, l.projection)
                        });
                #[cfg(not(feature = "layers"))]
                let layer_diff = false;
                #[cfg(feature = "surfaces")]
                let reveal_diff = old_effect.reveal.is_some() != new_effect.reveal.is_some();
                #[cfg(not(feature = "surfaces"))]
                let reveal_diff = false;
                let comp_diff = (crate::capacity::MASKS || cfg!(feature = "surfaces"))
                    && old_effect.composition != new_effect.composition;
                layer_diff || comp_diff || reveal_diff
            }
            || (matches!(
                node.kind,
                NodeKind::Toggle | NodeKind::Slider | NodeKind::ProgressBar
            ) && part_changed
                && old_part.metrics() != new_part.metrics());

        let mut text_changed_measure = false;
        let old_text = active.text_str(op.text());
        let new_text = candidate.text_str(np.text());
        let text_changed = old_text != new_text;
        let mut updated_cache: Option<TextCache> = None;

        if text_changed {
            if !structural_changed && !order_changed && old_cache.valid() {
                let wrap_w = old_cache.wrap_width();
                let ellipsis = np.ellipsis();
                let base_max_lines = if matches!(node.kind, NodeKind::Button | NodeKind::Tab) {
                    np.max_lines.max(1)
                } else {
                    np.max_lines
                };
                let font = np.font();
                let align = if node.kind == NodeKind::Label {
                    np.effective_text_align()
                } else {
                    np.text_align()
                };
                let fixed_inner_h = match np.height_len() {
                    crate::view::Length::Px(px) => Some(px.saturating_sub(np.padding.vertical())),
                    crate::view::Length::Fill(_) => {
                        Some(old.layout_rect.h.saturating_sub(np.padding.vertical()))
                    }
                    crate::view::Length::Content => None,
                };
                let mut eff_max_lines = if let Some(avail_h) = fixed_inner_h {
                    crate::layout::resolve_effective_max_lines(
                        base_max_lines,
                        ellipsis,
                        avail_h,
                        measurer.line_height(font),
                        np.line_spacing,
                    )
                } else {
                    base_max_lines
                };
                let eff_font = crate::layout::resolve_fitted_font(
                    font,
                    np.fit_font(),
                    new_text,
                    wrap_w,
                    eff_max_lines,
                    np.letter_spacing,
                    np.line_spacing,
                    measurer,
                );
                if eff_font != font
                    && let Some(avail_h) = fixed_inner_h
                {
                    eff_max_lines = crate::layout::resolve_effective_max_lines(
                        base_max_lines,
                        ellipsis,
                        avail_h,
                        measurer.line_height(eff_font),
                        np.line_spacing,
                    );
                }
                let new_tm = measurer.measure_with_resolved_align(
                    new_text,
                    crate::layout::TextMeasureSpec::new(eff_font, wrap_w)
                        .max_lines(eff_max_lines)
                        .ellipsis(ellipsis)
                        .align(align)
                        .wrap(np.wrap())
                        .letter_spacing(np.letter_spacing)
                        .line_spacing(np.line_spacing),
                    (node.kind == NodeKind::Label && np.is_rtl())
                        || matches!(node.kind, NodeKind::Button | NodeKind::Tab),
                );
                let fixed_width_label = node.kind == NodeKind::Label
                    && !matches!(np.width_len(), crate::view::Length::Content);
                let size_same = if node.kind == NodeKind::Label {
                    let height = |logical, ink| {
                        crate::layout::label_vertical_bounds(np.height_len(), logical, ink).1
                    };
                    height(new_tm.size.height, new_tm.ink)
                        == height(old_cache.size().height, old_cache.rel_ink())
                        && (fixed_width_label
                            || new_tm.size.width.max(new_tm.ink.w)
                                == old_cache.size().width.max(old_cache.rel_ink().w))
                } else {
                    new_tm.size == old_cache.size()
                };
                let font_same = old_cache.resolved_font(np.fit_font(), font) == eff_font;
                let inner_w = old.layout_rect.w.saturating_sub(np.padding.horizontal()) as i64;
                let inner_h = old.layout_rect.h.saturating_sub(np.padding.vertical()) as i64;
                let ink_same_or_inside = new_tm.ink == old_cache.rel_ink()
                    || (new_tm.ink.x >= 0
                        && new_tm.ink.y >= 0
                        && new_tm.ink.right64() <= inner_w
                        && new_tm.ink.bottom64() <= inner_h);

                if !new_tm.cacheable {
                    updated_cache = Some(TextCache::ZERO);
                    text_changed_measure = true;
                } else {
                    updated_cache = Some(TextCache::new_with_font(
                        wrap_w,
                        new_tm.size,
                        new_tm.ink,
                        new_tm.lines,
                        true,
                        align,
                        eff_font,
                    ));
                    if !size_same || !font_same || !ink_same_or_inside {
                        text_changed_measure = true;
                    }
                }
            } else {
                text_changed_measure = true;
            }
        }

        let sparkline_changed = matches!(node.kind, NodeKind::Sparkline | NodeKind::Custom)
            && active.sparklines.slice(op.series) != candidate.sparklines.slice(np.series);

        let timing_changed = old.motion_ms != node.motion_ms
            || old.motion.profile(&active.curves) != node.motion.profile(&candidate.curves)
            || op.anim_easing() != np.anim_easing()
            || {
                #[cfg(feature = "interactions")]
                {
                    op.state_motion_mask() != np.state_motion_mask()
                }
                #[cfg(not(feature = "interactions"))]
                {
                    false
                }
            };
        #[cfg(feature = "interactions")]
        let (old_overflow, new_overflow, overflow_or_slop_changed) = (
            old_extra.paint_overflow,
            new_extra.paint_overflow,
            old_extra.paint_overflow != new_extra.paint_overflow
                || old_extra.hit_slop != new_extra.hit_slop
                || old_extra.proximity_radius != new_extra.proximity_radius,
        );
        #[cfg(not(feature = "interactions"))]
        let (old_overflow, new_overflow, overflow_or_slop_changed) = (0u8, 0u8, false);
        let _ = old_overflow;
        let visual_changed = ((node.kind == NodeKind::Custom || new_part.has_painter())
            && op != np)
            || op.bg() != np.bg()
            || op.border_color() != np.border_color()
            || op.fg != np.fg
            || op.accent != np.accent
            || op.focus_color != np.focus_color
            || op.overlay_color != np.overlay_color
            || op.overlay_alpha != np.overlay_alpha
            || op.value != np.value
            || bounds_changed
            || old.motion.state() != node.motion.state()
            || timing_changed
            || op.checked() != np.checked()
            || ((node.kind == NodeKind::Slider || node.props.editable()) && op.series != np.series)
            || op.enabled() != np.enabled()
            || op.focusable() != np.focusable()
            || op.clickable() != np.clickable()
            || op.monochrome() != np.monochrome()
            || old_effect != new_effect
            || op.focus_ring_raw != np.focus_ring_raw
            || op.geometry != np.geometry
            || op.press_feedback_raw != np.press_feedback_raw
            || op.text_style() != np.text_style()
            || op.theme_id != np.theme_id
            || op.paint_mode() != np.paint_mode()
            || op.editable() != np.editable()
            || op.pointer_capture() != np.pointer_capture()
            || op.mode_bits() != np.mode_bits()
            || part_changed
            || old_extra.custom_rev != new_extra.custom_rev
            || {
                #[cfg(feature = "widget-behaviors")]
                {
                    old_extra.custom_mask != new_extra.custom_mask
                        || old_extra.custom_targets != new_extra.custom_targets
                }
                #[cfg(not(feature = "widget-behaviors"))]
                {
                    false
                }
            }
            || overflow_or_slop_changed
            || sparkline_changed;

        let binding_changed = old.motion.state() != node.motion.state();
        let toggle_changed = node.motion.state() == crate::view::MotionState::None
            && node.kind == NodeKind::Toggle
            && op.checked() != np.checked();
        let node_key = node.key;
        let old_vis_rect = active.screen_visible_rect(old_slot as u16);
        let old_checked = op.checked();
        let new_checked = np.checked();
        let anim_easing = np.anim_easing();
        let focus_lost = focused_slot == Some(old_slot as u16)
            && (!candidate.is_effectively_enabled_and_visible(c_idx as u16) || !np.focusable());
        let pointer_handler = |behavior: Option<&crate::part_style::WidgetBehavior>| {
            behavior.and_then(|b| b.on_pointer).map(|f| f as usize)
        };
        let cap_lost = captured_slot == Some(old_slot as u16)
            && (op.pointer_capture() != np.pointer_capture()
                || (op.pointer_capture() != crate::input::PointerCaptureMode::None
                    && pointer_handler(old_behavior) != pointer_handler(new_behavior))
                || !candidate.is_effectively_enabled_and_visible(c_idx as u16));

        let focus_ink_changed = (op.focus_ring_raw & 0x7F) != (np.focus_ring_raw & 0x7F)
            || op.focusable() != np.focusable()
            || op.geometry != np.geometry
            || op.radius != np.radius
            || old_effect != new_effect
            || overflow_or_slop_changed
            || op.unbounded_clip() != np.unbounded_clip()
            || (np
                .geometry
                .is_some_and(|g| !matches!(g.focus, crate::composition::FocusTarget::Main))
                && (part_changed || op != np || bounds_changed));
        #[cfg(feature = "interactions")]
        let (old_mask, new_mask) = (op.state_motion_mask(), np.state_motion_mask());
        let c_node = &mut candidate.nodes[c_idx];
        if let Some(cache) = updated_cache {
            candidate.text_geometry.set(c_idx, cache);
        }
        if !text_changed_measure && (updated_cache.is_some() || focus_ink_changed) {
            refresh_node_ink_rect_with(
                c_node,
                candidate.text_geometry.get(c_idx),
                new_part,
                &new_effect,
                new_overflow,
            );
        }
        if order_changed
            || structural_changed
            || text_changed_measure
            || draft.invalidate_text_measure
        {
            outcome.tree_changed = true;
            c_node.dirty_measure = true;
            c_node.dirty_paint = true;
        } else if text_changed || visual_changed {
            outcome.tree_changed = true;
            c_node.dirty_paint = true;
        }
        if new_effect.shadow.is_none()
            || !new_effect.press_depth.is_enabled()
            || new_effect.press_depth.duration_ms() == 0
        {
            anims.clear_property(node_key, AnimProp::PressDepth);
        }
        #[cfg(feature = "interactions")]
        {
            let mut bits = active.state_bits[old_slot as usize];
            let mut val_target = active.state_val_targets[old_slot as usize];
            for (flag, prop, shift) in [
                (
                    crate::view::StateMotionMask::PRESSED,
                    AnimProp::StatePressed,
                    0u8,
                ),
                (
                    crate::view::StateMotionMask::CHECKED,
                    AnimProp::StateChecked,
                    2u8,
                ),
                (
                    crate::view::StateMotionMask::FOCUSED,
                    AnimProp::StateFocused,
                    4u8,
                ),
            ] {
                if !old_mask.contains(flag) || !new_mask.contains(flag) {
                    bits &= !(0x03u8 << shift);
                }
                if !new_mask.contains(flag) {
                    anims.clear_property(node_key, prop);
                }
            }
            if !old_mask.contains(crate::view::StateMotionMask::VALUE)
                || !new_mask.contains(crate::view::StateMotionMask::VALUE)
            {
                val_target = 0;
            }
            if !new_mask.contains(crate::view::StateMotionMask::VALUE) {
                anims.clear_property(node_key, AnimProp::StateValue);
            }
            candidate.state_bits[c_idx] = bits;
            candidate.state_val_targets[c_idx] = val_target;
        }
        if binding_changed {
            c_node.reset_style_target();
            anims.clear_property(node_key, AnimProp::Style);
            anims.clear_property(node_key, AnimProp::ToggleKnob);
        }
        if !binding_changed
            && timing_changed
            && let Some(target) = anims.active_target(node_key, AnimProp::Style)
            && old.transition_timing(old.motion.state(), target, &active.curves)
                != c_node.transition_timing(c_node.motion.state(), target, &candidate.pools.curves)
        {
            let timing =
                c_node.transition_timing(c_node.motion.state(), target, &candidate.pools.curves);
            anims.start_with_curve(
                node_key,
                AnimProp::Style,
                target,
                target,
                now,
                timing.duration_ms.into(),
                old_vis_rect,
                timing.easing,
                timing.curve,
            );
        }
        #[cfg(feature = "interactions")]
        if timing_changed && !new_mask.is_empty() {
            use crate::view::MotionState;
            for (prop, state) in [
                (AnimProp::StatePressed, MotionState::Pressed),
                (AnimProp::StateChecked, MotionState::Checked),
                (AnimProp::StateFocused, MotionState::Focused),
                (AnimProp::StateValue, MotionState::Value),
            ] {
                if let Some(target) = anims.active_target(node_key, prop)
                    && old.transition_timing(state, target, &active.curves)
                        != c_node.transition_timing(state, target, &candidate.pools.curves)
                {
                    let timing = c_node.transition_timing(state, target, &candidate.pools.curves);
                    anims.start_with_curve(
                        node_key,
                        prop,
                        target,
                        target,
                        now,
                        timing.duration_ms.into(),
                        old_vis_rect,
                        timing.easing,
                        timing.curve,
                    );
                }
            }
        }
        #[cfg(feature = "widget-behaviors")]
        {
            let cmask = new_extra.custom_mask & 0x07;
            let omask = old_extra.custom_mask & 0x07;
            if (cmask | omask) != 0 {
                let curve = c_node.motion.curve(&candidate.pools.curves);
                for ch in 0..3u8 {
                    let bit = 1u8 << ch;
                    let prop = AnimProp::custom(ch);
                    if (cmask & bit) == 0 {
                        if (omask & bit) != 0 {
                            anims.clear_property(node_key, prop);
                        }
                        continue;
                    }
                    let idx = usize::from(ch);
                    let resolved = new_extra.custom_targets[idx];
                    let immediate = (new_extra.custom_mask & (1u8 << (ch + 4))) != 0;
                    if (omask & bit) == 0 || c_node.motion_ms == 0 || immediate {
                        anims.clear_property(node_key, prop);
                    } else {
                        let prev = old_extra.custom_targets[idx];
                        if resolved != prev
                            || (timing_changed
                                && anims.active_cached_value(node_key, prop).is_some())
                        {
                            let cur_val = anims
                                .active_cached_value(node_key, prop)
                                .and_then(|_| anims.current_value(node_key, prop, now))
                                .unwrap_or(prev);
                            anims.start_transient_with_curve(
                                node_key,
                                prop,
                                cur_val,
                                resolved,
                                now,
                                c_node.motion_ms.into(),
                                old_vis_rect,
                                anim_easing,
                                curve,
                            );
                        }
                    }
                }
            }
        }
        if toggle_changed {
            let start_def = if old_checked { ANIM_SCALE } else { 0 };
            let end_val = if new_checked { ANIM_SCALE } else { 0 };
            anims.start_with_easing(
                node_key,
                AnimProp::ToggleKnob,
                start_def,
                end_val,
                now,
                TOGGLE_ANIM_DURATION_MS,
                old_vis_rect,
                anim_easing,
            );
        }
        if focus_lost {
            outcome.focus_target_invalidated = true;
        }
        if cap_lost {
            outcome.capture_target_invalidated = true;
            c_node.pressed = false;
        }
    }

    if global_invalidate {
        candidate.nodes[root_c].dirty_measure |=
            !has_active || old_screen != screen || modal_changed || draft.invalidate_text_measure;
        candidate.nodes[root_c].dirty_paint = true;
        outcome.tree_changed = true;
    }

    // Reveal a newly selected page once while preserving the current TabBar scroll offset.
    for i in 0..d_count {
        let slot = usize::from(draft_to_cand[i]);
        let node = &candidate.nodes[slot];
        if node.kind == NodeKind::Tab
            && node.props.checked()
            && (matched_from_old[slot] == NO_MAP || !active.nodes[slot].props.checked())
            && let Some(parent) = node.parent.get()
            && candidate.nodes[parent].kind == NodeKind::TabBar
        {
            outcome.revealed_tab_bars.set(parent);
            candidate.nodes[parent].dirty_measure = true;
        }
    }

    // Propagate dirty_measure up parent chain using bitmask.
    let mut dirty_mask = NodeMask::ZERO;
    let mut occ_mask = candidate.occupied_mask;
    while let Some(idx) = occ_mask.pop_first() {
        if candidate.nodes[idx].dirty_measure {
            dirty_mask.set(idx);
        }
    }
    while let Some(idx) = dirty_mask.pop_first() {
        let mut p = candidate.nodes[idx].parent;
        while let Some(p_idx) = p.get() {
            if candidate.nodes[p_idx].dirty_measure {
                break;
            }
            candidate.nodes[p_idx].dirty_measure = true;
            p = candidate.nodes[p_idx].parent;
        }
    }

    outcome.relayout_needed = candidate.nodes[root_c].dirty_measure;
    Ok((outcome, global_invalidate))
}

#[cfg(feature = "page-transitions")]
#[derive(Copy, Clone)]
struct InPlacePrev {
    key: crate::view::Key,
    generation: u32,
    scroll_y: i32,
    kind: NodeKind,
    occupied: bool,
    pressed: bool,
}

#[cfg(feature = "page-transitions")]
impl InPlacePrev {
    const EMPTY: Self = Self {
        key: crate::view::Key(0),
        generation: 0,
        scroll_y: 0,
        kind: NodeKind::Label,
        occupied: false,
        pressed: false,
    };
}

/// Reconciles `draft` directly into `target` in-place while preserving `target.pools`
/// (which `ViewBuilder` already populated for `draft`), node slot/generation identity
/// for matching `(key, kind)` nodes, scroll offsets, and pressed flags.
///
/// Used during dual-page transitions when the sibling `RetainedTree` slot holds the
/// other visible page and cannot be used as double-buffered scratch.
#[cfg(feature = "page-transitions")]
#[inline(never)]
pub fn reconcile_in_place<M: TextMeasurer>(
    draft: &DraftTree,
    target: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
) -> Result<u32, BuildError> {
    let Some(draft_root) = draft.root.get() else {
        return Err(BuildError::NoRoot);
    };
    let d_count = usize::from(draft.count);

    // Snapshot minimal identity & stateful fields before resetting `target`'s node array.
    let mut prev = [InPlacePrev::EMPTY; MAX_NODES];
    let mut old_mask = target.occupied_mask;
    while let Some(idx) = old_mask.pop_first() {
        let n = &target.nodes[idx];
        prev[idx] = InPlacePrev {
            key: n.key,
            generation: n.generation,
            scroll_y: n.scroll_y,
            kind: n.kind,
            occupied: true,
            pressed: n.pressed,
        };
    }

    target.reset_nodes_preserving_pools();
    #[cfg(liuli_page_ranges)]
    {
        target.fixed_page = draft.fixed_page();
    }

    let mut draft_to_cand = [NO_MAP; MAX_NODES];
    let mut matched_prev = [false; MAX_NODES];
    let mut cand_occupied = NodeMask::ZERO;

    // Pass 1: preserve existing slot and generation for matching (key, kind) nodes.
    for d_idx in 0..d_count {
        let d = &draft.nodes[d_idx];
        if d_idx < MAX_NODES
            && prev[d_idx].occupied
            && !matched_prev[d_idx]
            && prev[d_idx].key == d.key
            && prev[d_idx].kind == d.kind
        {
            draft_to_cand[d_idx] = d_idx as crate::capacity::RawSlot;
            matched_prev[d_idx] = true;
            cand_occupied.set(d_idx);
            continue;
        }
        for slot in 0..MAX_NODES {
            if prev[slot].occupied
                && !matched_prev[slot]
                && prev[slot].key == d.key
                && prev[slot].kind == d.kind
            {
                draft_to_cand[d_idx] = slot as crate::capacity::RawSlot;
                matched_prev[slot] = true;
                cand_occupied.set(slot);
                break;
            }
        }
    }

    // Pass 2: assign free slots to new or kind-changed nodes.
    let mut next_free = 0usize;
    let mut saw_exhausted = false;
    for slot in draft_to_cand.iter_mut().take(d_count) {
        if *slot != NO_MAP {
            continue;
        }
        loop {
            while next_free < MAX_NODES && cand_occupied.get(next_free) {
                next_free += 1;
            }
            if next_free >= MAX_NODES {
                return Err(if saw_exhausted {
                    BuildError::GenerationExhausted
                } else {
                    BuildError::Nodes
                });
            }
            let prev_gen = target.generation_hwm[next_free];
            if prev_gen == u32::MAX {
                saw_exhausted = true;
                next_free += 1;
                continue;
            }
            target.generation_hwm[next_free] = prev_gen + 1;
            cand_occupied.set(next_free);
            *slot = next_free as crate::capacity::RawSlot;
            next_free += 1;
            break;
        }
    }

    target
        .pools
        .remap_bindings_in_place(&draft_to_cand[..d_count]);

    let map_link = |link: SlotLink| -> SlotLink {
        match link.get() {
            Some(d_i) => {
                let s = draft_to_cand[d_i];
                if s == NO_MAP {
                    SlotLink::NONE
                } else {
                    SlotLink::from_slot(s as usize).unwrap_or(SlotLink::NONE)
                }
            }
            None => SlotLink::NONE,
        }
    };

    let mut text_count = 0;
    for d_idx in 0..d_count {
        let d = &draft.nodes[d_idx];
        let c_slot = draft_to_cand[d_idx] as usize;
        if matched_prev[c_slot] {
            target.nodes[c_slot].clear_fresh(prev[c_slot].generation);
            target.nodes[c_slot].pressed = prev[c_slot].pressed;
            target.nodes[c_slot].scroll_y = prev[c_slot].scroll_y;
        } else {
            let new_gen = target.generation_hwm[c_slot];
            target.nodes[c_slot].clear_fresh(new_gen);
        }

        if matches!(d.kind, NodeKind::Label | NodeKind::Button | NodeKind::Tab) {
            target
                .text_geometry
                .bind(c_slot, text_count, TextCache::ZERO)?;
            text_count += 1;
        }
        target.occupied_mask.set(c_slot);
        let has_motion = d.motion.state() != crate::view::MotionState::None
            || {
                #[cfg(feature = "interactions")]
                {
                    !d.props.state_motion_mask().is_empty()
                }
                #[cfg(not(feature = "interactions"))]
                {
                    false
                }
            }
            || {
                #[cfg(feature = "widget-behaviors")]
                {
                    target.pools.layout_extras.has_custom_targets(c_slot)
                }
                #[cfg(not(feature = "widget-behaviors"))]
                {
                    false
                }
            };
        if has_motion {
            target.motion_nodes.set(c_slot);
        }
        let node = &mut target.nodes[c_slot];
        node.occupied = true;
        node.key = d.key;
        if d.kind.is_scroll_view()
            && let Some(slots) = target.scroll_views.first_mut()
        {
            slots.set(c_slot);
        }
        node.kind = d.kind;
        node.props = d.props;
        if matches!(d.kind, NodeKind::ScrollX | NodeKind::ScrollY)
            && (!matched_prev[c_slot] || d.props.controls_scroll())
        {
            node.scroll_y = d.props.initial_scroll();
        }
        node.motion = d.motion;
        node.motion_ms = d.motion_ms;
        node.parent = map_link(d.parent);
        node.first_child = map_link(d.first_child);
        node.last_child = map_link(d.last_child);
        node.next_sibling = map_link(d.next_sibling);
        node.dirty_measure = true;
        node.dirty_paint = true;
    }

    let root_c = draft_to_cand[draft_root] as usize;
    target.root = SlotLink::from_slot(root_c).unwrap_or(SlotLink::NONE);
    target.page_stage = map_link(draft.page_stage);
    if crate::node::HAS_OVERLAY_POOL {
        let slots = draft.overlay_slots();
        for (i, &link) in slots.iter().enumerate() {
            target.overlays[i] = map_link(link);
        }
        target.overlay_count[0] = slots.len() as u8;
    }
    target.modal = target.resolve_active_modal();
    target.active_count = draft.count;

    layout_tree_with_reveal(target, screen, measurer, NodeMask::ZERO).map_err(BuildError::Layout)
}
