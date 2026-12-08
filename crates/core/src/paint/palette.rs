//! Repaint one mounted leaf through its normal body painter. A validated
//! palette edit keeps only changed colors in the transaction journal.
use super::*;
use crate::view::MountedProps;
#[cfg(liuli_output_palette)]
const PALETTE_COMMANDS: usize = 7;

#[derive(Clone, Copy)]
pub struct PalettePatch {
    #[cfg(liuli_output_palette)]
    first: u16,
    #[cfg(liuli_output_palette)]
    changed: u8,
    #[cfg(liuli_output_palette)]
    colors: [Rgb565; PALETTE_COMMANDS],
}

#[cfg(liuli_output_palette)]
pub(crate) struct Capture<'a> {
    previous: &'a [PaintCmd],
    pub(super) root_bg: Rgb565,
    pub(super) next: core::cell::Cell<u8>,
    changed: core::cell::Cell<u8>,
    colors: [core::cell::Cell<Rgb565>; PALETTE_COMMANDS],
}

#[cfg(liuli_output_palette)]
impl Capture<'_> {
    pub(super) fn push(&self, mut cmd: PaintCmd) -> Result<(), BuildError> {
        let ordinal = self.next.get();
        let index = usize::from(ordinal);
        let previous = self.previous.get(index).ok_or(BuildError::Commands)?;
        if *previous != cmd {
            let mut old = *previous;
            let before = *primary_color(&mut old).ok_or(BuildError::Commands)?;
            let color = primary_color(&mut cmd).ok_or(BuildError::Commands)?;
            self.colors[index].set(*color);
            *color = before;
            // A color edit preserves every other field, including the clip,
            // border, glyph, text slot, layering metadata and command kind.
            if cmd != *previous {
                return Err(BuildError::Commands);
            }
            self.changed.set(self.changed.get() | (1 << ordinal));
        }
        self.next.set(ordinal + 1);
        Ok(())
    }
}

#[cfg(liuli_output_palette)]
fn primary_color(cmd: &mut PaintCmd) -> Option<&mut Rgb565> {
    match cmd {
        PaintCmd::FillRect { color, .. }
        | PaintCmd::StrokeRect { color, .. }
        | PaintCmd::StrokeRoundedRect { color, .. }
        | PaintCmd::FillRoundedRect { color, .. }
        | PaintCmd::Text { color, .. }
        | PaintCmd::Icon { color, .. }
        | PaintCmd::WideRound { color, .. }
        | PaintCmd::StaticPath { color, .. } => Some(color),
        #[cfg(feature = "surfaces")]
        PaintCmd::SmoothRoundedRect { fill, .. } => fill.as_mut(),
        _ => None,
    }
}

impl CommandList {
    /// Only the node's palette may differ. Validate the complete emitted body
    /// before publishing any command or retained property.
    #[allow(clippy::too_many_arguments, unused_variables)]
    #[doc(hidden)]
    pub fn palette_patch_at(
        &self,
        binding: usize,
        slot: u16,
        tree: &RetainedTree,
        candidate: &MountedProps,
        anims: &AnimPool,
        focus: PaintFocusInfo,
    ) -> Option<PalettePatch> {
        #[cfg(not(liuli_output_palette))]
        return None;
        #[cfg(liuli_output_palette)]
        {
            let old = tree.nodes.get(usize::from(slot))?;
            let enabled = match old.kind {
                NodeKind::Button => crate::capacity::has_output_palette_kind(NodeKind::Button),
                NodeKind::Label => crate::capacity::has_output_palette_kind(NodeKind::Label),
                NodeKind::Slider => crate::capacity::has_output_palette_kind(NodeKind::Slider),
                _ => false,
            };
            // A visible focus decoration is emitted outside the leaf body and
            // can use its background, foreground and accent.
            if !enabled || (focus.ring_visible && focus.focused_slot == Some(slot)) {
                return None;
            }
            let (first, len, hovered) = self.control_span(binding, slot)?;
            if len > PALETTE_COMMANDS {
                return None;
            }
            let previous =
                self.cmds[..self.count].get(usize::from(first)..usize::from(first) + len)?;
            let capture = Capture {
                previous,
                root_bg: self.root_bg,
                next: core::cell::Cell::new(0),
                changed: core::cell::Cell::new(0),
                colors: [const { core::cell::Cell::new(Rgb565::new(0, 0, 0)) }; PALETTE_COMMANDS],
            };
            let part = tree.part_styles.get(usize::from(slot));
            let mut node = *old;
            node.props = *candidate;
            let focused = focus.focused_slot == Some(slot);
            let state = PaintState {
                pressed: node.pressed,
                checked: candidate.checked(),
                enabled: candidate.enabled(),
                focused: focused && focus.ring_visible,
                editing: focused && focus.editing,
                #[cfg(feature = "interactions")]
                hovered,
                ..PaintState::default()
            };
            let resolved = part.for_state(super::node_visual_state(&node, slot, focus));
            let part = resolved.as_ref().unwrap_or(part);
            let ctx = &BuiltinPaintCtx {
                composition: None,
                tree,
                measurer: None,
                node: &node,
                text: tree.text_cache(usize::from(slot)),
                anims,
                focus,
                screen: self.screen,
                part,
                slot,
                root_bg: self.root_bg,
                in_tab_bar: false,
                state,
            };
            let mut sink = CmdSink::Palette(&capture);
            match old.kind {
                NodeKind::Button if crate::capacity::has_output_palette_kind(NodeKind::Button) => {
                    paint_button_node(ctx, &mut sink).ok()?
                }
                NodeKind::Label if crate::capacity::has_output_palette_kind(NodeKind::Label) => {
                    paint_label_node(ctx, &mut sink).ok()?
                }
                NodeKind::Slider if crate::capacity::has_output_palette_kind(NodeKind::Slider) => {
                    paint_slider_parts(ctx, true, true, &mut sink).ok()?
                }
                _ => return None,
            }
            if usize::from(capture.next.get()) != len {
                return None;
            }
            Some(PalettePatch {
                first,
                changed: capture.changed.get(),
                colors: capture.colors.map(core::cell::Cell::into_inner),
            })
        }
    }

    #[allow(unused_variables)]
    #[doc(hidden)]
    pub fn apply_palette_patch(&mut self, patch: PalettePatch) {
        #[cfg(liuli_output_palette)]
        {
            let mut changed = patch.changed;
            while changed != 0 {
                let i = changed.trailing_zeros() as usize;
                changed &= changed - 1;
                if let Some(color) = primary_color(&mut self.cmds[usize::from(patch.first) + i]) {
                    *color = patch.colors[i];
                }
            }
        }
    }
}

#[cfg(all(test, liuli_output_palette))]
mod tests {
    use super::*;
    use crate::view::{LayoutDir, NodeProps, TextRef};
    const RED: Rgb565 = Rgb565::new(31, 0, 0);
    const BLUE: Rgb565 = Rgb565::new(0, 0, 31);
    const WHITE: Rgb565 = Rgb565::new(31, 63, 31);
    const SCREEN: Rect = Rect::new(0, 0, 110, 52);

    fn scene(kind: NodeKind, props: NodeProps) -> RetainedTree {
        let mut tree = RetainedTree::new();
        let slot = SlotLink::from_slot(1).unwrap();
        tree.root = SlotLink::from_slot(0).unwrap();
        for i in 0..2 {
            let r = if i == 0 {
                SCREEN
            } else {
                Rect::new(3, 2, 24, 19)
            };
            let node = &mut tree.nodes[i];
            node.key = Key(i as u32 + 1);
            node.occupied = true;
            node.layout_rect = r;
            node.ink_rect = r;
            node.visible_rect = r;
            node.clip_rect = r.intersect(Rect::new(0, 0, 26, 42));
        }
        let root = &mut tree.nodes[0];
        root.kind = NodeKind::Root;
        root.props = StoredProps::from_props(NodeProps::new().bg(BLUE));
        root.first_child = slot;
        root.last_child = slot;
        tree.nodes[1].parent = tree.root;
        tree.nodes[1].kind = kind;
        tree.nodes[1].props = StoredProps::from_props(props);
        tree
    }

    fn paint(tree: &RetainedTree, focus: PaintFocusInfo) -> CommandList {
        let mut list = CommandList::new();
        list.track_controls([1].into_iter());
        emit_commands(tree, &AnimPool::new(), focus, SCREEN, &mut list).unwrap();
        list
    }

    #[test]
    fn multiple_output_programs_share_the_leaf_body() {
        let tree = scene(NodeKind::Label, NodeProps::new().bg(BLUE));
        let mut list = CommandList::new();
        list.track_controls([1, 1].into_iter());
        emit_commands(
            &tree,
            &AnimPool::new(),
            PaintFocusInfo::EMPTY,
            SCREEN,
            &mut list,
        )
        .unwrap();
        assert!(list.control_span(0, 1).is_some());
        assert_eq!(list.control_span(0, 1), list.control_span(1, 1));
    }

    #[test]
    fn repaint_only_the_bound_body_preserves_the_complete_reference_stream() {
        for kind in [NodeKind::Button, NodeKind::Label] {
            let mut props = NodeProps::new().bg(RED).text(TextRef::Static("OK"));
            props.icon = IconKind::Warning;
            props.layout_dir = Some(LayoutDir::Rtl);
            props.radius = 3;
            props.fg = WHITE;
            let mut tree = scene(kind, props);
            let mut list = paint(&tree, PaintFocusInfo::EMPTY);
            let previous = list.as_slice().to_vec();
            props.fg = RED;
            props.bg = Some(BLUE);
            let candidate = StoredProps::from_props(props);
            let palette = list
                .palette_patch_at(
                    0,
                    1,
                    &tree,
                    &candidate,
                    &AnimPool::new(),
                    PaintFocusInfo::EMPTY,
                )
                .unwrap();
            assert_eq!(previous, list.as_slice());
            let masks = list.cmd_y_mask;
            list.apply_palette_patch(palette);
            tree.nodes[1].props = candidate;
            let reference = paint(&tree, PaintFocusInfo::EMPTY);
            assert_eq!(list.as_slice(), reference.as_slice());
            assert_eq!(list.cmd_y_mask, masks);
            assert_ne!(list.as_slice(), previous);
            let focus = PaintFocusInfo {
                focused_slot: Some(1),
                ring_visible: true,
                ..PaintFocusInfo::EMPTY
            };
            assert!(
                list.palette_patch_at(0, 1, &tree, &candidate, &AnimPool::new(), focus)
                    .is_none()
            );
            props.bg = None;
            assert!(
                list.palette_patch_at(
                    0,
                    1,
                    &tree,
                    &StoredProps::from_props(props),
                    &AnimPool::new(),
                    PaintFocusInfo::EMPTY
                )
                .is_none()
            );
        }
    }

    #[test]
    fn progress_uses_the_painters_rounding_radius_clip_and_direction() {
        for dir in [LayoutDir::Ltr, LayoutDir::Rtl] {
            let mut props = NodeProps::new().bg(BLUE);
            props.layout_dir = Some(dir);
            props.value = 50;
            props.radius = 8;
            props.border_color = Some(WHITE);
            props.border_width = 2;
            props.accent = RED;
            props.max = 100;
            let mut tree = scene(NodeKind::ProgressBar, props);
            let mut list = paint(&tree, PaintFocusInfo::EMPTY);
            assert!(list.progress_patch_at(0, 1, &tree, 0).is_none());
            for v in [6, 100, 56] {
                let edit = list.progress_patch_at(0, 1, &tree, v).unwrap();
                list.apply_control_patch(edit);
                tree.nodes[1].props.value = v;
                assert_eq!(
                    list.as_slice(),
                    paint(&tree, PaintFocusInfo::EMPTY).as_slice()
                );
            }
        }
    }

    #[test]
    fn settled_toggle_matches_reference_with_or_without_motion_capacity() {
        let mut props = NodeProps::new().bg(BLUE);
        props.fg = WHITE;
        props.accent = RED;
        props.layout_dir = Some(LayoutDir::Rtl);
        let mut tree = scene(NodeKind::Toggle, props);
        let mut list = paint(&tree, PaintFocusInfo::EMPTY);
        let edit = list.toggle_patch_at(
            0,
            1,
            &tree,
            true,
            #[cfg(liuli_output_toggle_motion)]
            ANIM_SCALE,
        );
        list.apply_control_patch(edit.unwrap());
        tree.nodes[1].props.set_checked(true);
        assert_eq!(
            list.as_slice(),
            paint(&tree, PaintFocusInfo::EMPTY).as_slice()
        );
    }

    #[cfg(all(feature = "part-painters", liuli_output_behavior))]
    #[test]
    fn a_part_painters_foreground_is_in_the_same_transaction_as_its_body() {
        use crate::layout::{TextMeasureOut, TextMeasureSpec, TextMeasurer};
        use crate::part_style::WidgetPart;
        struct Fonts;
        impl TextMeasurer for Fonts {
            fn line_height(&self, _: FontId) -> u32 {
                1
            }
            fn measure(&self, _: &str, _: TextMeasureSpec) -> TextMeasureOut {
                unreachable!()
            }
        }
        static PAINTER: PartPainter = PartPainter(|part, props, canvas| {
            let color = if props.value <= 0 { BLUE } else { WHITE };
            match part.role {
                WidgetPart::Main => canvas.fill(Rect::new(0, 0, 5, 4), color)?,
                WidgetPart::Foreground if props.value != 2 => {
                    canvas.fill(Rect::new(2, 1, 2, 2), color)?
                }
                _ => return Ok(PaintOverride::Default),
            }
            Ok(PaintOverride::Handled)
        });
        let mut tree = scene(NodeKind::Slider, NodeProps::new());
        tree.part_styles
            .merge(1, ResolvedParts::new().with_painter(Some(&PAINTER)))
            .unwrap();
        let mut list = paint(&tree, PaintFocusInfo::EMPTY);
        let before = list.as_slice().to_vec();
        let mut candidate = tree.nodes[1].props;
        candidate.value = 1;
        let edits = BehaviorEdits::new();
        list.stage_behavior(
            &edits,
            0,
            1,
            &tree,
            candidate,
            &AnimPool::new(),
            PaintFocusInfo::EMPTY,
            &Fonts,
            #[cfg(liuli_output_widget)]
            None,
            #[cfg(liuli_output_animation_tail)]
            None,
        )
        .unwrap();
        assert_eq!(list.as_slice(), before);
        edits.publish(&mut list);
        tree.nodes[1].props = candidate;
        assert_ne!(list.as_slice(), before);
        assert_eq!(
            list.as_slice(),
            paint(&tree, PaintFocusInfo::EMPTY).as_slice()
        );
        let before = list.as_slice().to_vec();
        candidate.value = 2;
        assert!(
            list.stage_behavior(
                &BehaviorEdits::new(),
                0,
                1,
                &tree,
                candidate,
                &AnimPool::new(),
                PaintFocusInfo::EMPTY,
                &Fonts,
                #[cfg(liuli_output_widget)]
                None,
                #[cfg(liuli_output_animation_tail)]
                None,
            )
            .is_err()
        );
        assert_eq!(list.as_slice(), before);
    }

    #[cfg(all(feature = "part-painters", liuli_output_animation_tail))]
    #[test]
    fn animated_overlay_splice_preserves_the_clipped_sibling_and_rejects_partial_frames() {
        use crate::layout::{TextMeasureOut, TextMeasureSpec, TextMeasurer};
        use crate::part_style::WidgetPart;
        struct Fonts;
        impl TextMeasurer for Fonts {
            fn line_height(&self, _: FontId) -> u32 {
                1
            }
            fn measure(&self, _: &str, _: TextMeasureSpec) -> TextMeasureOut {
                unreachable!()
            }
        }
        static PAINTER: PartPainter = PartPainter(|part, props, canvas| {
            match part.role {
                WidgetPart::Main => canvas.fill(
                    Rect::new(0, 0, 8, 8),
                    if props.value >= 2 { WHITE } else { BLUE },
                )?,
                WidgetPart::Foreground if props.value % 2 == 1 => {
                    canvas.overlay(Rect::new(1, 1, 22, 10), RED, 9)?
                }
                _ => return Ok(PaintOverride::Default),
            }
            Ok(PaintOverride::Handled)
        });
        let mut tree = scene(NodeKind::Button, NodeProps::new());
        tree.nodes[2] = tree.nodes[1];
        tree.nodes[2].key = Key(3);
        tree.nodes[2].layout_rect.y = 33;
        tree.nodes[2].clip_rect = Rect::new(3, 35, 8, 4);
        tree.nodes[2].visible_rect = tree.nodes[2].layout_rect.intersect(tree.nodes[2].clip_rect);
        tree.nodes[2].ink_rect = tree.nodes[2].visible_rect;
        tree.nodes[1].next_sibling = SlotLink::from_slot(2).unwrap();
        tree.nodes[0].last_child = tree.nodes[1].next_sibling;
        for slot in [1, 2] {
            tree.part_styles
                .merge(slot, ResolvedParts::new().with_painter(Some(&PAINTER)))
                .unwrap();
        }
        let render = |tree: &RetainedTree| {
            let mut list = CommandList::new();
            list.track_controls([1, 2].into_iter());
            emit_commands(
                tree,
                &AnimPool::new(),
                PaintFocusInfo::EMPTY,
                SCREEN,
                &mut list,
            )
            .unwrap();
            list
        };
        let mut list = render(&tree);
        let stage = |list: &CommandList,
                     tree: &RetainedTree,
                     edits: &BehaviorEdits,
                     tail: &AnimationTail,
                     slot: u16,
                     value: i16| {
            let mut candidate = tree.nodes[usize::from(slot)].props;
            candidate.value = value;
            list.stage_behavior(
                edits,
                usize::from(slot - 1),
                slot,
                tree,
                candidate,
                &AnimPool::new(),
                PaintFocusInfo::EMPTY,
                &Fonts,
                None,
                Some(tail),
            )
        };

        // Both leaves ask for an overlay. Reject the second change before the
        // first transition or either leaf's new fill is visible.
        let initial = list.as_slice().to_vec();
        let edits = BehaviorEdits::new();
        let tail = AnimationTail::default();
        stage(&list, &tree, &edits, &tail, 1, 3).unwrap();
        assert!(stage(&list, &tree, &edits, &tail, 2, 3).is_err());
        assert_eq!(list.as_slice(), initial);

        let original_count = list.count;
        while list.count < list.cmds.len() {
            list.push(PaintCmd::Empty).unwrap();
        }
        let full = list.as_slice().to_vec();
        assert!(
            stage(
                &list,
                &tree,
                &BehaviorEdits::new(),
                &AnimationTail::default(),
                1,
                1
            )
            .is_err()
        );
        assert_eq!(list.as_slice(), full);
        list.count = original_count;

        // Shift the following leaf's commands, change its fill in the same
        // transaction, then change its own length using the relocated span.
        for values in [[1, 2], [1, 3], [0, 3], [0, 2], [1, 0]] {
            let edits = BehaviorEdits::new();
            let tail = AnimationTail::default();
            for (index, &value) in values.iter().enumerate() {
                stage(&list, &tree, &edits, &tail, (index + 1) as u16, value).unwrap();
            }
            tail.publish(edits, &mut list);
            for (index, value) in values.into_iter().enumerate() {
                tree.nodes[index + 1].props.value = value;
            }
            let full = render(&tree);
            assert_eq!(list.as_slice(), full.as_slice());
            assert_eq!(list.cmd_y_mask[..list.count], full.cmd_y_mask[..full.count]);
        }
    }
}
