use liuli_core::focus::ScrollGesture;
#[cfg(liuli_scroll)]
use liuli_core::focus::ScrollPhase;
use liuli_core::node::{NodeId, RetainedNode, RetainedTree};
use liuli_core::time::{InstantMs, NextWakeup, ScrollPhysics};
use liuli_core::view::{App, Key};
#[cfg(liuli_scroll)]
use liuli_core::view::{Change, NodeKind, ScrollAxis, ScrollPolicy, ScrollUpdate};

/// One native trajectory for the primary pointer. Inactive viewports retain only
/// their layout offset. A bound controller also accepts application commands.
#[cfg(liuli_scroll)]
#[derive(Clone, Copy, Default)]
pub(crate) struct TouchScroll {
    pub owner: Option<(NodeId, Key)>,
    pub pressed_at: InstantMs,
    origin: i32,
    last_gesture_offset: i32,
    pending_view: bool,
    native: ScrollPhysics,
}

#[cfg(liuli_scroll)]
impl TouchScroll {
    #[inline]
    fn scroll_metrics(node: &RetainedNode) -> (ScrollAxis, u32, u32) {
        let (axis, vp) = match node.kind {
            NodeKind::ScrollX | NodeKind::TabBar => (ScrollAxis::Horizontal, node.layout_rect.w),
            _ => (ScrollAxis::Vertical, node.layout_rect.h),
        };
        (axis, vp, node.content_height)
    }

    pub fn take_pending_view(&mut self) -> bool {
        core::mem::take(&mut self.pending_view)
    }

    pub fn active_key(&self) -> Option<Key> {
        self.owner.map(|(_, key)| key)
    }

    pub fn set_pressed_at(&mut self, now: InstantMs) {
        self.pressed_at = now;
    }
    pub fn controller<'a, A: App>(
        &'a mut self,
        model: &'a mut A::Model,
        id: NodeId,
        key: Key,
    ) -> Option<(&'a mut ScrollPhysics, i32)> {
        if let Some(controller) = A::scroll_controller(model, key) {
            return Some((controller, 0));
        }
        (self.owner == Some((id, node_key(key)))).then_some((&mut self.native, self.origin))
    }

    pub fn notify_offsets<A: App>(
        &mut self,
        tree: &RetainedTree,
        model: &mut A::Model,
        now: InstantMs,
    ) {
        for (slot, node) in tree.scroll_slots() {
            if let Some(limit) = node.scroll_limit()
                && let Some((motion, origin)) =
                    self.controller::<A>(model, node.id(slot as u16), node.key)
            {
                if motion.is_active() && node.props.scroll_policy().is_some_and(|p| !p.inertia) {
                    motion.settle_immediately(now);
                }
                let b = i32::from(motion.bounce_px);
                let offset = motion
                    .offset()
                    .saturating_add(origin)
                    .clamp(-b, limit.saturating_add(b));
                if let Some(delta) = motion.observe_view_offset(node.scroll_y, offset) {
                    if let Some(msg) = A::on_scroll(model, node.key, offset) {
                        crate::engine::update_app::<A>(model, msg, now);
                    }
                    if A::NESTED_SCROLL {
                        let (axis, viewport_extent, content_extent) = Self::scroll_metrics(node);
                        let _ = crate::engine::observe_app_change::<A, _>(model, |model| {
                            A::on_scroll_update(
                                model,
                                ScrollUpdate {
                                    key: node.key,
                                    axis,
                                    offset,
                                    max_offset: limit,
                                    viewport_extent,
                                    content_extent,
                                    delta,
                                    phase: ScrollPhase::Move,
                                },
                                now,
                            )
                        });
                    }
                }
            }
        }
    }

    pub fn sample<A: App>(
        &mut self,
        tree: &RetainedTree,
        model: &mut A::Model,
        now: InstantMs,
        advance: bool,
    ) -> (bool, NextWakeup) {
        let mut changed = false;
        let mut wake = NextWakeup::OnEvent;
        for (slot, node) in tree.scroll_slots() {
            let Some((motion, origin)) =
                self.controller::<A>(model, node.id(slot as u16), node.key)
            else {
                continue;
            };
            let moved = advance && motion.is_active() && motion.advance(now);
            wake = wake.earlier(motion.next_wakeup(now));
            if moved {
                let limit = node.scroll_limit().unwrap_or(0);
                let b = i32::from(motion.bounce_px);
                let offset = motion
                    .offset()
                    .saturating_add(origin)
                    .clamp(-b, limit.saturating_add(b));
                changed |= offset != node.scroll_y;
            }
        }
        (changed, wake)
    }

    pub fn did_commit<A: App>(
        &mut self,
        model: &mut A::Model,
        active_tree: &RetainedTree,
        cand_tree: &RetainedTree,
        page_switched: bool,
        revealed_tabs: liuli_core::capacity::NodeMask,
    ) {
        if active_tree.scroll_slots().next().is_none() && cand_tree.scroll_slots().next().is_none()
        {
            return;
        }
        let scope = liuli_core::focus::active_scope_root(cand_tree);
        if let Some((id, _)) = self.owner
            && (page_switched
                || !cand_tree.is_id_valid(id)
                || !cand_tree.is_effectively_enabled_and_visible(id.slot())
                || !scope.is_some_and(|root| cand_tree.is_descendant_of(id.slot(), root)))
        {
            self.stop::<A>(model);
        }
        for (idx, node) in active_tree.scroll_slots() {
            if (page_switched || !cand_tree.is_id_valid(node.id(idx as u16)))
                && let Some(controller) = A::scroll_controller(model, node.key)
            {
                controller.view_offset_committed();
                controller.set_offset(controller.offset());
            }
        }
        for (idx, node) in cand_tree.scroll_slots() {
            if let Some(limit) = node.scroll_limit()
                && let Some((controller, origin)) =
                    self.controller::<A>(model, node.id(idx as u16), node.key)
            {
                controller.view_offset_committed();
                controller.set_bounds(-origin, limit.saturating_sub(origin));
                let policy = node.props.scroll_policy();
                if let Some(policy) = policy {
                    controller.snap_step = policy.snap_step;
                    if policy.bounce_px > 0 && controller.bounce_px == 0 {
                        controller.bounce_px = policy.bounce_px;
                    }
                }
                if (!controller.is_overscrolled()
                    && controller.offset().saturating_add(origin) != node.scroll_y)
                    || revealed_tabs.get(idx)
                    || (controller.is_active()
                        && (policy.is_some_and(|p| !p.inertia)
                            || !cand_tree.is_effectively_enabled_and_visible(idx as u16)
                            || !scope
                                .is_some_and(|root| cand_tree.is_descendant_of(idx as u16, root))))
                {
                    controller.set_offset(node.scroll_y - origin);
                }
            }
        }
    }

    pub fn stop<A: App>(&mut self, model: &mut A::Model) {
        if let Some((_, key)) = self.owner.take()
            && let Some(controller) = A::scroll_controller(model, key)
        {
            controller.set_offset(controller.offset());
        }
        self.native = ScrollPhysics::ZERO;
    }

    pub fn input<A: App>(
        &mut self,
        model: &mut A::Model,
        id: NodeId,
        node: &RetainedNode,
        gesture: ScrollGesture,
        now: InstantMs,
        notified: &mut bool,
    ) -> i32 {
        let limit = node.scroll_limit().unwrap_or(0);
        let policy = node.props.scroll_policy().unwrap_or(ScrollPolicy::FREE);
        if gesture.phase == ScrollPhase::Begin {
            self.stop::<A>(model);
            self.owner = Some((id, node.key));
            // Relative Q8 coordinates retain subpixel precision deep inside a large virtual list.
            // Align the origin to the snap grid so local and content stops coincide.
            let step = i32::from(policy.snap_step.max(1));
            self.origin = node.scroll_y / step * step;
            self.native = ScrollPhysics::ZERO
                .with_snap(policy.snap_step)
                .with_bounce(policy.bounce_px);
            self.last_gesture_offset = node.scroll_y;
        } else if self.owner != Some((id, node.key)) {
            return node.scroll_y;
        }
        let step_delta = gesture.offset.saturating_sub(self.last_gesture_offset);
        self.last_gesture_offset = gesture.offset;
        let pressed_at = if now.saturating_sub(self.pressed_at) <= 120 {
            self.pressed_at
        } else {
            InstantMs(now.0.saturating_sub(32))
        };
        if !A::NESTED_SCROLL {
            let Some((motion, origin)) = self.controller::<A>(model, id, node.key) else {
                return node.scroll_y;
            };
            if gesture.phase == ScrollPhase::Begin {
                motion.set_bounds(-origin, limit - origin);
                if policy.bounce_px > 0 && motion.bounce_px == 0 {
                    motion.bounce_px = policy.bounce_px;
                }
                motion.set_offset(node.scroll_y - origin);
                motion.begin_drag(pressed_at);
            }
            let b = i32::from(motion.bounce_px);
            let cur_pos = motion.offset().saturating_add(origin);
            let delta = if motion.observed_view_offset().is_some()
                || (b > 0
                    && (cur_pos < 0
                        || cur_pos > limit
                        || (cur_pos == 0 && step_delta < 0)
                        || (cur_pos == limit && step_delta > 0)))
            {
                step_delta
            } else {
                let desired = gesture.offset.clamp(-b, limit.saturating_add(b)) - origin;
                desired.saturating_sub(motion.offset())
            };
            if gesture.phase == ScrollPhase::Cancel {
                motion.set_offset(motion.observed_view_offset().unwrap_or(node.scroll_y) - origin);
            } else {
                if delta != 0 {
                    motion.drag_by(delta, now);
                }
                if gesture.phase == ScrollPhase::Release {
                    if policy.inertia {
                        motion.release(now);
                    } else {
                        motion.settle_immediately(now);
                    }
                }
            }
            return motion
                .offset()
                .saturating_add(origin)
                .clamp(-b, limit.saturating_add(b));
        }

        let prev_off = {
            let Some((motion, origin)) = self.controller::<A>(model, id, node.key) else {
                return node.scroll_y;
            };
            if gesture.phase == ScrollPhase::Begin {
                motion.set_bounds(-origin, limit - origin);
                if policy.bounce_px > 0 && motion.bounce_px == 0 {
                    motion.bounce_px = policy.bounce_px;
                }
                motion.set_offset(node.scroll_y - origin);
                motion.begin_drag(pressed_at);
            }
            let b = i32::from(motion.bounce_px);
            motion
                .offset()
                .saturating_add(origin)
                .clamp(-b, limit.saturating_add(b))
        };
        *notified = true;
        let (axis, viewport_extent, content_extent) = Self::scroll_metrics(node);
        if gesture.phase == ScrollPhase::Cancel {
            let mut offset = node.scroll_y;
            if let Some((motion, origin)) = self.controller::<A>(model, id, node.key) {
                offset = motion.observed_view_offset().unwrap_or(offset);
                motion.set_offset(offset - origin);
            }
            if crate::engine::observe_app_change::<A, _>(model, |model| {
                A::on_overscroll(model, node.key, 0, false, ScrollPhase::Cancel, now)
            }) != Change::Unchanged
            {
                self.pending_view = true;
            }
            if crate::engine::observe_app_change::<A, _>(model, |model| {
                A::on_scroll_update(
                    model,
                    ScrollUpdate {
                        key: node.key,
                        axis,
                        offset,
                        max_offset: limit,
                        viewport_extent,
                        content_extent,
                        delta: 0,
                        phase: ScrollPhase::Cancel,
                    },
                    now,
                )
            }) != Change::Unchanged
            {
                self.pending_view = true;
            }
            return offset;
        }

        let (raw_consumed, pre_chg) =
            A::on_pre_scroll(model, node.key, step_delta, gesture.phase, now);
        if pre_chg != Change::Unchanged {
            self.pending_view = true;
        }
        let consumed = if step_delta >= 0 {
            raw_consumed.clamp(0, step_delta)
        } else {
            raw_consumed.clamp(step_delta, 0)
        };
        let rem_delta = step_delta.saturating_sub(consumed);
        let unclamped = prev_off.saturating_add(rem_delta);
        let target_off = unclamped.clamp(0, limit);
        let actual_delta = target_off.saturating_sub(prev_off);
        let unconsumed = rem_delta.saturating_sub(actual_delta);

        let next_off = if let Some((motion, origin)) = self.controller::<A>(model, id, node.key) {
            let b = i32::from(motion.bounce_px);
            let motion_delta = if b > 0 {
                unclamped.saturating_sub(prev_off)
            } else {
                (target_off - origin).saturating_sub(motion.offset())
            };
            if motion_delta != 0 {
                motion.drag_by(motion_delta, now);
            }
            if gesture.phase == ScrollPhase::Release {
                if policy.inertia {
                    motion.release(now);
                } else {
                    motion.settle_immediately(now);
                }
            }
            motion
                .offset()
                .saturating_add(origin)
                .clamp(-b, limit.saturating_add(b))
        } else {
            node.scroll_y
        };
        if unconsumed != 0 || gesture.phase == ScrollPhase::Release {
            let at_end = if unconsumed != 0 {
                unclamped > limit
            } else {
                prev_off >= limit && limit > 0
            };
            if crate::engine::observe_app_change::<A, _>(model, |model| {
                A::on_overscroll(model, node.key, unconsumed, at_end, gesture.phase, now)
            }) != Change::Unchanged
            {
                self.pending_view = true;
            }
        }
        if crate::engine::observe_app_change::<A, _>(model, |model| {
            A::on_scroll_update(
                model,
                ScrollUpdate {
                    key: node.key,
                    axis,
                    offset: next_off,
                    max_offset: limit,
                    viewport_extent,
                    content_extent,
                    delta: next_off.saturating_sub(prev_off),
                    phase: gesture.phase,
                },
                now,
            )
        }) != Change::Unchanged
        {
            self.pending_view = true;
        }
        next_off
    }

    pub fn wheel<A: App>(
        &mut self,
        model: &mut A::Model,
        id: NodeId,
        node: &RetainedNode,
        step_delta: i32,
        now: InstantMs,
        notified: &mut bool,
    ) -> i32 {
        let Some(limit) = node.scroll_limit() else {
            return node.scroll_y;
        };
        if step_delta == 0 {
            return node.scroll_y;
        }
        let prev_off = node.scroll_y;
        if let Some(controller) = A::scroll_controller(model, node.key) {
            controller.set_bounds(0, limit);
            controller.set_offset(prev_off);
        } else if self.owner == Some((id, node.key)) {
            self.stop::<A>(model);
        }
        if !A::NESTED_SCROLL {
            let next = prev_off.saturating_add(step_delta).clamp(0, limit);
            if let Some(controller) = A::scroll_controller(model, node.key) {
                controller.set_offset(next);
            }
            return next;
        }
        *notified = true;
        let (axis, viewport_extent, content_extent) = Self::scroll_metrics(node);
        let (raw_consumed, pre_chg) =
            A::on_pre_scroll(model, node.key, step_delta, ScrollPhase::Move, now);
        if pre_chg != Change::Unchanged {
            self.pending_view = true;
        }
        let consumed = if step_delta >= 0 {
            raw_consumed.clamp(0, step_delta)
        } else {
            raw_consumed.clamp(step_delta, 0)
        };
        let rem_delta = step_delta.saturating_sub(consumed);
        let unclamped = prev_off.saturating_add(rem_delta);
        let next_off = unclamped.clamp(0, limit);
        let actual_delta = next_off.saturating_sub(prev_off);
        let unconsumed = rem_delta.saturating_sub(actual_delta);
        if let Some(controller) = A::scroll_controller(model, node.key) {
            controller.set_offset(next_off);
        }
        if unconsumed != 0
            && crate::engine::observe_app_change::<A, _>(model, |model| {
                A::on_overscroll(
                    model,
                    node.key,
                    unconsumed,
                    unclamped > limit,
                    ScrollPhase::Move,
                    now,
                )
            }) != Change::Unchanged
        {
            self.pending_view = true;
        }
        if crate::engine::observe_app_change::<A, _>(model, |model| {
            A::on_scroll_update(
                model,
                ScrollUpdate {
                    key: node.key,
                    axis,
                    offset: next_off,
                    max_offset: limit,
                    viewport_extent,
                    content_extent,
                    delta: next_off.saturating_sub(prev_off),
                    phase: ScrollPhase::Move,
                },
                now,
            )
        }) != Change::Unchanged
        {
            self.pending_view = true;
        }
        next_off
    }
}

#[cfg(liuli_scroll)]
#[inline(always)]
const fn node_key(k: Key) -> Key {
    k
}

#[cfg(not(liuli_scroll))]
#[derive(Clone, Copy, Default)]
pub(crate) struct TouchScroll;
#[cfg(not(liuli_scroll))]
#[allow(unused_variables)]
impl TouchScroll {
    pub fn take_pending_view(&mut self) -> bool {
        false
    }
    pub fn active_key(&self) -> Option<Key> {
        None
    }
    pub fn set_pressed_at(&mut self, now: InstantMs) {}
    pub fn stop<A: App>(&mut self, model: &mut A::Model) {}
    pub fn controller<'a, A: App>(
        &'a mut self,
        model: &'a mut A::Model,
        id: NodeId,
        key: Key,
    ) -> Option<(&'a mut ScrollPhysics, i32)> {
        None
    }
    pub fn notify_offsets<A: App>(
        &mut self,
        tree: &RetainedTree,
        model: &mut A::Model,
        now: InstantMs,
    ) {
    }
    pub fn sample<A: App>(
        &mut self,
        tree: &RetainedTree,
        model: &mut A::Model,
        now: InstantMs,
        advance: bool,
    ) -> (bool, NextWakeup) {
        (false, NextWakeup::OnEvent)
    }
    pub fn did_commit<A: App>(
        &mut self,
        model: &mut A::Model,
        old: &RetainedTree,
        new: &RetainedTree,
        switched: bool,
        revealed: liuli_core::capacity::NodeMask,
    ) {
    }
    pub fn input<A: App>(
        &mut self,
        model: &mut A::Model,
        id: NodeId,
        node: &RetainedNode,
        gesture: ScrollGesture,
        now: InstantMs,
        notified: &mut bool,
    ) -> i32 {
        node.scroll_y
    }
    pub fn wheel<A: App>(
        &mut self,
        model: &mut A::Model,
        id: NodeId,
        node: &RetainedNode,
        step_delta: i32,
        now: InstantMs,
        notified: &mut bool,
    ) -> i32 {
        node.scroll_y
    }
}
