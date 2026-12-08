//! Stage changes emitted by a self-contained leaf painter. The bounded journal is
//! shared by the whole transaction, independent of the number of mounted widgets.
use super::*;
use crate::view::MountedProps;
use core::cell::Cell;

#[cfg(liuli_output_widget)]
pub type ModelPainter<'a> = dyn Fn(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>
    + 'a;

// Only differing commands need journal space, regardless of the span being visited.
const EDIT_LIMIT: usize = if cfg!(liuli_output_widget) { 16 } else { 7 };

pub struct BehaviorEdits {
    #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
    runs: core::cell::RefCell<alloc::vec::Vec<(usize, alloc::vec::Vec<u8>)>>,
    #[cfg(all(liuli_output_widget, feature = "owned-images"))]
    surfaces:
        core::cell::RefCell<alloc::vec::Vec<(u16, alloc::sync::Arc<crate::bitmap::OwnedBitmap>)>>,
    entries: [Cell<(u16, PaintCmd)>; EDIT_LIMIT],
    len: Cell<usize>,
}

/// A sampled animation may add or remove a final overlay from one leaf. Keep the
/// pending splice on the sampling stack; ordinary property transactions stay fixed-size.
#[cfg(liuli_output_animation_tail)]
#[derive(Default)]
pub struct AnimationTail(Cell<Option<TailEdit>>);

#[cfg(liuli_output_animation_tail)]
#[derive(Copy, Clone)]
struct TailEdit {
    slot: u16,
    end: u16,
    append: Option<PaintCmd>,
}

#[cfg(liuli_output_animation_tail)]
impl AnimationTail {
    fn stage(
        &self,
        capture: &Capture<'_>,
        command: PaintCmd,
        append: bool,
    ) -> Result<(), BuildError> {
        let bounds = command.bounds();
        if self.0.get().is_some()
            || !matches!(
                command,
                PaintCmd::Overlay { .. } | PaintCmd::RoundedOverlay { .. }
            )
            || (!bounds.is_empty() && bounds.intersect(capture.bounds) != bounds)
        {
            return Err(BuildError::Commands);
        }
        self.0.set(Some(TailEdit {
            slot: capture.slot,
            end: capture.first + capture.previous.len() as u16,
            append: append.then_some(command),
        }));
        Ok(())
    }

    /// Ordinary staged writes use the original indexes. Move the suffix only
    /// after those writes have been published and every sampled owner succeeded.
    pub fn publish(self, edits: BehaviorEdits, list: &mut CommandList) {
        edits.publish(list);
        let Some(edit) = self.0.into_inner() else {
            return;
        };
        let end = usize::from(edit.end);
        let grow = edit.append.is_some();
        let target = if grow { end + 1 } else { end - 1 };
        list.cmds.copy_within(end..list.count, target);
        list.cmd_y_mask.copy_within(end..list.count, target);
        if let Some(cmd) = edit.append {
            list.cmds[end] = cmd;
            list.cmd_y_mask[end] = cmd_strip_mask(&cmd);
            list.count += 1;
        } else {
            list.count -= 1;
        }
        let count = list.tracked_control_count();
        for (tag, start) in &mut list.control_spans[..count] {
            if *start >= ANIMATION_PENDING {
                continue;
            }
            if *tag & SPAN_SLOT_MASK == edit.slot {
                let unit = 1 << SPAN_SHIFT;
                *tag = if grow { *tag + unit } else { *tag - unit };
            } else if *start >= edit.end {
                *start = if grow { *start + 1 } else { *start - 1 };
            }
        }
    }
}

impl BehaviorEdits {
    pub fn new() -> Self {
        Self {
            entries: [const { Cell::new((0, PaintCmd::Empty)) }; EDIT_LIMIT],
            len: Cell::new(0),
            #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
            runs: Default::default(),
            #[cfg(all(liuli_output_widget, feature = "owned-images"))]
            surfaces: Default::default(),
        }
    }

    /// Number of staged command and resource writes. Equal geometry can still change an owned image.
    #[cfg(liuli_output_widget)]
    pub fn writes(&self) -> usize {
        let writes = self.len.get();
        #[cfg(feature = "shaped-inline")]
        let writes = writes + self.runs.borrow().len();
        #[cfg(feature = "owned-images")]
        let writes = writes + self.surfaces.borrow().len();
        writes
    }

    pub fn publish(self, list: &mut CommandList) {
        #[cfg(all(liuli_output_widget, feature = "owned-images"))]
        for (index, source) in self.surfaces.into_inner() {
            list.surfaces.items()[usize::from(index)] = source;
        }
        #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
        for (start, bytes) in self.runs.into_inner() {
            list.text_runs.items()[start..start + bytes.len()].copy_from_slice(&bytes);
        }
        for entry in &self.entries[..self.len.get()] {
            let (index, command) = entry.get();
            let i = usize::from(index);
            list.cmd_y_mask[i] = cmd_strip_mask(&command);
            list.cmds[i] = command;
        }
    }
}

pub(crate) struct Capture<'a> {
    edits: &'a BehaviorEdits,
    previous: &'a [PaintCmd],
    first: u16,
    #[cfg(liuli_output_animation_tail)]
    slot: u16,
    #[cfg(liuli_output_animation_tail)]
    tail: Option<&'a AnimationTail>,
    bounds: Rect,
    pub(super) root_bg: Rgb565,
    pub(super) next: Cell<u16>,
    #[cfg(liuli_output_widget)]
    pub(super) text: Option<&'a str>,
    #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
    runs: &'a ResourceList<u8>,
    #[cfg(all(liuli_output_widget, feature = "owned-images"))]
    surfaces: &'a ResourceList<alloc::sync::Arc<crate::bitmap::OwnedBitmap>>,
}

impl Capture<'_> {
    #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_run(
        &self,
        pos: Point,
        clip: Rect,
        text: &str,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        packed_style: u8,
    ) -> Result<(), BuildError> {
        let Some(&PaintCmd::TextRun { start, len, .. }) =
            self.previous.get(usize::from(self.next.get()))
        else {
            return Err(BuildError::Commands);
        };
        if usize::from(len) != text.len() {
            return Err(BuildError::Commands);
        }
        let offset = usize::from(start);
        let previous = self
            .runs
            .as_ref()
            .and_then(|runs| runs.get(offset..offset + text.len()))
            .ok_or(BuildError::TextBytes)?;
        self.push(PaintCmd::TextRun {
            pos,
            clip,
            color,
            wrap_width,
            font,
            packed_style,
            start,
            len,
        })?;
        if previous != text.as_bytes() {
            // A shaped inline run is one physical line. Multi-line runs require fresh shaping.
            if text.contains(['\r', '\n']) || previous.iter().any(|b| matches!(b, b'\r' | b'\n')) {
                return Err(BuildError::TextBytes);
            }
            let mut bytes = alloc::vec::Vec::new();
            bytes
                .try_reserve_exact(text.len())
                .map_err(|_| BuildError::TextBytes)?;
            bytes.extend_from_slice(text.as_bytes());
            let mut journal = self.edits.runs.borrow_mut();
            journal.try_reserve(1).map_err(|_| BuildError::TextBytes)?;
            journal.push((offset, bytes));
        }
        Ok(())
    }
    #[cfg(all(liuli_output_widget, feature = "owned-images"))]
    pub(super) fn surface(
        &self,
        rect: Rect,
        clip: Rect,
        source: alloc::sync::Arc<crate::bitmap::OwnedBitmap>,
        angle: u8,
        fit: crate::bitmap::ImageFit,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let Some(&PaintCmd::Surface { index, .. }) =
            self.previous.get(usize::from(self.next.get()))
        else {
            return Err(BuildError::Commands);
        };
        let previous = self
            .surfaces
            .as_ref()
            .and_then(|items| items.get(usize::from(index)))
            .ok_or(BuildError::Commands)?;
        self.push(PaintCmd::Surface {
            rect,
            clip,
            index,
            angle,
            fit,
            alpha,
        })?;
        if !alloc::sync::Arc::ptr_eq(previous, &source) {
            let mut pending = self.edits.surfaces.borrow_mut();
            pending.try_reserve(1).map_err(|_| BuildError::Commands)?;
            pending.push((index, source));
        }
        Ok(())
    }

    pub(super) fn push(&self, command: PaintCmd) -> Result<(), BuildError> {
        let n = self.next.get();
        #[cfg(liuli_output_animation_tail)]
        if usize::from(n) == self.previous.len()
            && let Some(tail) = self.tail
        {
            tail.stage(self, command, true)?;
            self.next.set(n + 1);
            return Ok(());
        }
        let old = self
            .previous
            .get(usize::from(n))
            .ok_or(BuildError::Commands)?;
        if command != *old {
            // Groups, run indexes and owned resources carry command-list side data.
            // Leave them, and painters that escape their bounds, to the full emitter.
            let supported = match command {
                #[cfg(all(liuli_output_widget, feature = "owned-images"))]
                PaintCmd::Surface { .. } => true,
                #[cfg(feature = "surfaces")]
                PaintCmd::SmoothRoundedRect { .. }
                | PaintCmd::RampRect { .. }
                | PaintCmd::RampArc { .. }
                | PaintCmd::RampCorners { .. }
                | PaintCmd::RampPath { .. } => true,
                PaintCmd::Bitmap { .. }
                | PaintCmd::GradientRect { .. }
                | PaintCmd::FillRect { .. }
                | PaintCmd::FillRoundedRect { .. }
                | PaintCmd::StrokeRect { .. }
                | PaintCmd::StrokeRoundedRect { .. }
                | PaintCmd::Icon { .. }
                | PaintCmd::Line { .. }
                | PaintCmd::Arc { .. }
                | PaintCmd::Circle { .. }
                | PaintCmd::Overlay { .. }
                | PaintCmd::RoundedOverlay { .. }
                | PaintCmd::InlineText { .. }
                | PaintCmd::StaticPath { .. }
                | PaintCmd::Text { .. }
                | PaintCmd::SubText { .. }
                | PaintCmd::TextRun { .. }
                | PaintCmd::WideRound { .. } => true,
                _ => false,
            };
            if !supported
                || core::mem::discriminant(old) != core::mem::discriminant(&command)
                || [old.bounds(), command.bounds()]
                    .into_iter()
                    .any(|r| !r.is_empty() && r.intersect(self.bounds) != r)
                || CommandList::validate_cmd(command)?
            {
                return Err(BuildError::Commands);
            }
            let len = self.edits.len.get();
            self.edits
                .entries
                .get(len)
                .ok_or(BuildError::Commands)?
                .set((self.first + n, command));
            self.edits.len.set(len + 1);
        }
        self.next.set(n + 1);
        Ok(())
    }
}

impl CommandList {
    /// A part painter can draw a second pass after the children. A leaf owns
    /// that pass only when it immediately follows its recorded body.
    #[cfg(feature = "part-painters")]
    pub(super) fn extend_behavior_span(&mut self, slot: u16, foreground: usize) {
        let entries = self.tracked_control_count();
        for (tag, first) in &mut self.control_spans[..entries] {
            if *tag & SPAN_SLOT_MASK != slot || *first >= ANIMATION_PENDING {
                continue;
            }
            let start = usize::from(*first);
            let len = usize::from((*tag & !SPAN_HOVERED) >> SPAN_SHIFT);
            let total = self.count - start;
            if start + len == foreground && total <= MAX_SPAN {
                *tag = (*tag & (SPAN_HOVERED | SPAN_SLOT_MASK)) | ((total as u16) << SPAN_SHIFT);
            } else {
                *first = u16::MAX;
            }
        }
    }

    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn stage_behavior(
        &self,
        edits: &BehaviorEdits,
        binding: usize,
        slot: u16,
        tree: &RetainedTree,
        candidate: MountedProps,
        anims: &AnimPool,
        focus: PaintFocusInfo,
        fonts: &dyn crate::layout::TextMeasurer,
        #[cfg(liuli_output_widget)] widget: Option<(&ModelPainter<'_>, Option<&str>)>,
        #[cfg(liuli_output_animation_tail)] tail: Option<&AnimationTail>,
    ) -> Result<(), BuildError> {
        let part = tree.part_styles.get(usize::from(slot));
        let old = &tree.nodes[usize::from(slot)];
        // The bar owns both the sliding indicator and reveal-on-selection scroll.
        if old.kind == NodeKind::Tab
            && old.props.checked() != candidate.checked()
            && old
                .parent
                .get()
                .is_some_and(|p| tree.nodes[p].kind == NodeKind::TabBar)
        {
            return Err(BuildError::Commands);
        }
        let behavior = crate::part_style::effective_behavior(&old.props, part);
        if behavior.is_some_and(|b| {
            b.layout.is_some()
                || b.measure.is_some()
                    && (old.props.width_len() == crate::view::Length::Content
                        || old.props.height_len() == crate::view::Length::Content)
        }) || (old.first_child.is_some()
            && !(plain_box(old.kind)
                && old.props.paint_mode() == PaintMode::Default
                && !part.has_painter()
                && behavior.is_none()))
            || (crate::capacity::MAX_ANIMATIONS != 0
                && old.kind == NodeKind::Toggle
                && old.props.checked() != candidate.checked()
                && (tree.motion_nodes.get(usize::from(slot))
                    || anims.cached_value(old.key, AnimProp::ToggleKnob).is_none()))
            || (focus.ring_visible && focus.focused_slot == Some(slot))
        {
            return Err(BuildError::Commands);
        }
        let (first, len, _) = self
            .control_span(binding, slot)
            .ok_or(BuildError::Commands)?;
        let capture = Capture {
            edits,
            #[cfg(liuli_output_animation_tail)]
            slot,
            #[cfg(liuli_output_animation_tail)]
            tail,
            #[cfg(all(liuli_output_widget, feature = "shaped-inline"))]
            runs: &self.text_runs,
            #[cfg(liuli_output_widget)]
            text: widget.and_then(|(_, text)| text),
            #[cfg(all(liuli_output_widget, feature = "owned-images"))]
            surfaces: &self.surfaces,
            previous: self
                .as_slice()
                .get(usize::from(first)..usize::from(first) + len)
                .ok_or(BuildError::Commands)?,
            first,
            bounds: old.layout_rect.intersect(old.clip_rect),
            root_bg: self.root_bg,
            next: Cell::new(0),
        };
        let mut node = *old;
        node.props = candidate;
        let state = leaf_paint_state(tree, &node, slot, focus, anims);
        let resolved = part.for_state(super::node_visual_state(&node, slot, focus));
        let part = resolved.as_ref().unwrap_or(part);
        let ctx = &BuiltinPaintCtx {
            composition: None,
            tree,
            measurer: Some(fonts),
            node: &node,
            text: tree.text_cache(usize::from(slot)),
            anims,
            focus,
            screen: self.screen,
            part,
            slot,
            root_bg: self.root_bg,
            in_tab_bar: node.kind == NodeKind::Tab
                && node
                    .parent
                    .get()
                    .is_some_and(|p| tree.nodes[p].kind == NodeKind::TabBar),
            state,
        };
        let mut sink = CmdSink::Behavior(&capture);
        let rect = node.layout_rect;
        let clip = node.clip_rect;
        let main = ctx.paint_part(
            crate::part_style::WidgetPart::Main,
            rect,
            clip,
            ctx.state_fg(),
            15,
            &mut sink,
        )?;
        if main != PaintOverride::Handled {
            let handled = if node.kind == NodeKind::Custom
                || node.props.paint_mode() == PaintMode::Override
            {
                let mut canvas = ctx.canvas(rect, clip, sink.reborrow());
                let handled = if let Some(paint) = behavior.and_then(|b| b.paint) {
                    tree.with_candidate_props(slot as usize, &node.props, |props| {
                        paint(props, state, &mut canvas)
                    })? == PaintOverride::Handled
                } else {
                    false
                };
                #[cfg(liuli_output_widget)]
                let handled = if !handled {
                    let (paint, _) = widget.ok_or(BuildError::Commands)?;
                    tree.with_candidate_props(slot as usize, &node.props, |props| {
                        paint(node.key, node.kind, props, state, &mut canvas)
                    })? == PaintOverride::Handled
                } else {
                    true
                };
                handled
            } else {
                false
            };
            if !handled {
                #[cfg(liuli_output_widget)]
                if widget.is_some() {
                    paint_builtin_node(ctx, &mut sink)?;
                } else {
                    return Err(BuildError::Commands);
                }
                #[cfg(not(liuli_output_widget))]
                return Err(BuildError::Commands);
            }
        }
        #[cfg(feature = "part-painters")]
        if part.has_painter() {
            let mut foreground = *ctx;
            foreground.in_tab_bar = false;
            foreground.state.anim_progress =
                anims.cached_value(node.key, AnimProp::Style).unwrap_or(0);
            foreground.paint_part(
                crate::part_style::WidgetPart::Foreground,
                rect,
                clip,
                foreground.state_fg(),
                15,
                &mut sink,
            )?;
        }
        let emitted = usize::from(capture.next.get());
        if emitted == len {
            return Ok(());
        }
        #[cfg(liuli_output_animation_tail)]
        if let Some(tail) = tail
            && old.first_child.is_none()
            && !self.has_mask_groups()
            && tree.effects.is_empty()
            && len > 0
            && emitted > 0
        {
            #[cfg(feature = "layers")]
            if self.used_layers != 0 {
                return Err(BuildError::Commands);
            }
            if emitted == len + 1 && emitted <= MAX_SPAN && self.count < self.cmds.len() {
                return Ok(());
            }
            if emitted + 1 == len {
                return tail.stage(&capture, capture.previous[emitted], false);
            }
        }
        Err(BuildError::Commands)
    }
}
