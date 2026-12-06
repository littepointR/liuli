//! Validate a property frame against the committed layout before publishing any writes.
use core::fmt::{self, Write};
use liuli_core::{
    capacity::BuildError,
    damage::DamageSet,
    geometry::Rect,
    layout::{TextMeasureSpec, TextMeasurer},
    node::RetainedTree,
    paint::CommandList,
    scene::{LOCAL_PROPERTIES, Properties, Scene},
    view::{Key, NodeKind, SlotLink, TextRange, TextRef},
};

#[derive(Clone, Copy)]
enum Patch {
    None,
    #[cfg(all(feature = "output-routing", liuli_output_samples))]
    Samples {
        slot: usize,
        series: usize,
    },
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    Widget {
        slot: usize,
        fields: liuli_core::output::LeafFields,
        replacement: Option<(TextRange, TextRange)>,
    },
    Text {
        slot: usize,
        start: usize,
        source: TextRange,
    },
    #[cfg(all(feature = "output-routing", liuli_output_value))]
    Behavior {
        slot: usize,
        change: BehaviorValue,
    },
    #[cfg(all(feature = "output-routing", liuli_output_control))]
    Control {
        slot: usize,
        value: i16,
        commands: liuli_core::paint::ControlPatch,
    },
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    Palette {
        slot: usize,
        colors: liuli_core::output::Palette,
        commands: liuli_core::paint::PalettePatch,
    },
    #[cfg(liuli_output_slider)]
    Slider {
        slot: usize,
        value: i16,
        commands: liuli_core::paint::SliderPatch,
    },
}

#[cfg(all(feature = "output-routing", liuli_output_value))]
#[derive(Clone, Copy)]
enum BehaviorValue {
    Value(i16),
    Checked(bool),
}

#[cfg(all(feature = "output-routing", liuli_output_value))]
impl BehaviorValue {
    fn assign(self, props: &mut liuli_core::view::MountedProps) -> bool {
        match self {
            Self::Value(v) if props.value != v => props.value = v,
            Self::Checked(v) if props.checked() != v => props.set_checked(v),
            _ => return false,
        }
        true
    }
}

struct TextBuffer<'a> {
    bytes: &'a mut [u8],
    len: usize,
}
impl Write for TextBuffer<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len.checked_add(text.len()).ok_or(fmt::Error)?;
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(all(
    feature = "output-routing",
    any(liuli_output_widget, liuli_output_toggle_motion)
))]
pub(crate) struct MotionStage<'a> {
    pub(crate) candidate: &'a mut liuli_core::time::AnimPool,
    pub(crate) changed: &'a mut bool,
    pub(crate) now: liuli_core::time::InstantMs,
    #[cfg(liuli_output_widget)]
    pub(crate) direct: Option<liuli_core::node::NodeId>,
}
#[cfg(all(
    feature = "output-routing",
    any(liuli_output_widget, liuli_output_toggle_motion)
))]
impl MotionStage<'_> {
    #[cfg(liuli_output_toggle_motion)]
    fn toggle(
        &mut self,
        active: &liuli_core::time::AnimPool,
        tree: &RetainedTree,
        slot: usize,
        checked: bool,
    ) -> i32 {
        use liuli_core::time::{ANIM_SCALE, AnimProp, TOGGLE_ANIM_DURATION_MS};
        let node = &tree.nodes[slot];
        if !*self.changed {
            self.candidate.copy_from(active);
            *self.changed = true;
        }
        let end = if checked { ANIM_SCALE } else { 0 };
        self.candidate.start_with_easing(
            node.key,
            AnimProp::ToggleKnob,
            if node.props.checked() { ANIM_SCALE } else { 0 },
            end,
            self.now,
            TOGGLE_ANIM_DURATION_MS,
            tree.screen_visible_rect(slot as u16),
            node.props.anim_easing(),
        );
        self.candidate
            .cached_value(node.key, AnimProp::ToggleKnob)
            .unwrap_or(end)
    }

    #[cfg(liuli_output_widget)]
    fn sample<'a>(
        &'a mut self,
        active: &'a liuli_core::time::AnimPool,
        tree: &RetainedTree,
        slot: usize,
        props: liuli_core::view::MountedProps,
    ) -> &'a liuli_core::time::AnimPool {
        let mut node = tree.nodes[slot];
        #[cfg(liuli_output_toggle_motion)]
        if node.kind == NodeKind::Toggle
            && node.props.checked() != props.checked()
            && !tree.motion_nodes.get(slot)
        {
            self.toggle(active, tree, slot, props.checked());
        }
        if liuli_core::capacity::MAX_ANIMATIONS != 0 && node.has_value_motion() {
            node.props = props;
            let target =
                node.motion_target_with_bounds(false, || tree.candidate_range(slot, &node.props));
            let direct = self.direct == Some(node.id(slot as u16));
            if !node.has_style_target(target)
                || direct
                    && active
                        .cached_value(node.key, liuli_core::time::AnimProp::Style)
                        .is_some()
            {
                if !*self.changed {
                    self.candidate.copy_from(active);
                    *self.changed = true;
                }
                tree.sync_leaf_target(slot, &node, target, direct, self.now, self.candidate);
            }
        }
        if *self.changed {
            self.candidate
        } else {
            active
        }
    }
}

struct Journal<'a, F> {
    #[cfg(all(feature = "output-routing", liuli_output_samples))]
    sample_scratch: &'a mut liuli_core::view::SparklinePool,
    tree: &'a RetainedTree,
    #[cfg(any(
        liuli_output_slider,
        liuli_output_control,
        liuli_output_palette,
        liuli_output_behavior
    ))]
    list: &'a CommandList,
    #[cfg(all(
        feature = "output-routing",
        any(
            liuli_output_palette,
            liuli_output_behavior,
            liuli_output_toggle_motion
        )
    ))]
    paint: Option<(
        &'a liuli_core::time::AnimPool,
        liuli_core::paint::PaintFocusInfo,
    )>,
    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
    behavior: &'a liuli_core::paint::BehaviorEdits,
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    mounted_widget_fields: Option<u16>,
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    model_paint: Option<&'a liuli_core::paint::ModelPainter<'a>>,
    #[cfg(all(
        feature = "output-routing",
        any(liuli_output_widget, liuli_output_toggle_motion)
    ))]
    motion: Option<MotionStage<'a>>,
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    pool_end: usize,
    fonts: &'a F,
    slots: &'a [SlotLink],
    next: usize,
    text: TextBuffer<'a>,
    patches: [Patch; LOCAL_PROPERTIES],
    count: usize,
}

impl<F> Journal<'_, F> {
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    fn stage_palette(
        &mut self,
        slot: usize,
        colors: liuli_core::output::Palette,
    ) -> Result<(), BuildError> {
        let old = &self.tree.nodes[slot].props;
        if (old.fg, old.bg(), old.accent) == (colors.foreground, colors.background, colors.accent) {
            return Ok(());
        }
        let mut candidate = *old;
        candidate.set_palette(colors);
        let (anims, focus) = self.paint.ok_or(BuildError::Commands)?;
        let commands = self
            .list
            .palette_patch_at(
                self.next - 1,
                slot as u16,
                self.tree,
                &candidate,
                anims,
                focus,
            )
            .ok_or(BuildError::Commands)?;
        self.patches[self.count] = Patch::Palette {
            slot,
            colors,
            commands,
        };
        self.count += 1;
        Ok(())
    }
    fn slot(&mut self, key: Key, kind: NodeKind) -> Result<Option<usize>, BuildError> {
        let slot = self.slots.get(self.next).and_then(|s| s.get());
        if let Some(i) = slot
            && self.tree.nodes[i].key == key
            && self.tree.nodes[i].kind == kind
        {
            self.next += 1;
            return Ok(Some(i));
        }
        if self.tree.find_slot_by_key(key).is_none() {
            return Ok(None);
        }
        Err(BuildError::InvalidKind)
    }
}

#[cfg(all(feature = "output-routing", liuli_output_value))]
impl<F: TextMeasurer> Journal<'_, F> {
    fn stage_behavior(
        &mut self,
        key: Key,
        kind: NodeKind,
        change: BehaviorValue,
    ) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        let mut candidate = self.tree.nodes[slot].props;
        let change = if let (NodeKind::Slider, BehaviorValue::Value(value)) = (kind, change) {
            let range = self.tree.numeric_range(slot);
            BehaviorValue::Value(value.clamp(range.min, range.max))
        } else {
            change
        };
        if change.assign(&mut candidate) {
            let (anims, focus) = self.paint.ok_or(BuildError::Commands)?;
            #[cfg(liuli_output_widget)]
            let anims = if let Some(stage) = self.motion.as_mut() {
                stage.sample(anims, self.tree, slot, candidate)
            } else {
                anims
            };
            self.list.stage_behavior(
                self.behavior,
                self.next - 1,
                slot as u16,
                self.tree,
                candidate,
                anims,
                focus,
                self.fonts,
                #[cfg(all(feature = "output-routing", liuli_output_widget))]
                None,
                #[cfg(liuli_output_animation_tail)]
                None,
            )?;
            self.patches[self.count] = Patch::Behavior { slot, change };
            self.count += 1;
        }
        Ok(())
    }
}
impl<F: TextMeasurer> Properties for Journal<'_, F> {
    #[cfg(all(feature = "output-routing", liuli_output_samples))]
    fn samples(&mut self, key: Key, copy: &dyn Fn(&mut [i16]) -> usize) -> Result<(), BuildError> {
        self.samples_for(key, NodeKind::Sparkline, copy)
    }
    #[cfg(all(feature = "output-routing", liuli_output_samples))]
    fn samples_for(
        &mut self,
        key: Key,
        kind: NodeKind,
        copy: &dyn Fn(&mut [i16]) -> usize,
    ) -> Result<(), BuildError> {
        if !matches!(kind, NodeKind::Sparkline | NodeKind::Custom) {
            return Err(BuildError::InvalidKind);
        }
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        let series = usize::from(self.tree.nodes[slot].props.series);
        let active = self
            .tree
            .sparklines
            .slots
            .get(series)
            .ok_or(BuildError::Sparklines)?;
        let next = &mut self.sample_scratch.slots[series];
        next.len = u8::try_from(copy(&mut next.samples))
            .ok()
            .filter(|n| usize::from(*n) <= next.samples.len())
            .ok_or(BuildError::Sparklines)?;
        if active.as_slice() != next.as_slice() {
            self.patches[self.count] = Patch::Samples { slot, series };
            self.count += 1;
        }
        Ok(())
    }
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    fn widget(
        &mut self,
        key: Key,
        kind: NodeKind,
        update: liuli_core::output::LeafUpdate<'_>,
    ) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        // A different set of overrides needs the original declaration (defaults,
        // text storage and revision ownership), before any staged writes commit.
        if self
            .mounted_widget_fields
            .is_some_and(|mask| mask != update.field_mask())
        {
            return Err(BuildError::Commands);
        }
        let node = &self.tree.nodes[slot];
        let mut candidate = node.props;
        self.tree
            .apply_candidate_fields(slot, &mut candidate, update.fields)?;
        if update.fields.revision.is_some() && !self.tree.layout_extras.has_bound_revision(slot) {
            return Err(BuildError::LayoutExtras);
        }
        let (anims, focus) = self.paint.ok_or(BuildError::Commands)?;
        if focus.editing
            && focus.focused_slot == Some(slot as u16)
            && node.props.active_segment() != candidate.active_segment()
        {
            return Err(BuildError::Commands);
        }
        let mut replacement = None;
        let mut staged_text = None;
        if let Some(args) = update.text {
            let TextRef::Dynamic(old) = node.props.text() else {
                return Err(BuildError::InvalidKind);
            };
            let start = self.text.len;
            self.text
                .write_fmt(args)
                .map_err(|_| BuildError::TextBytes)?;
            let text = core::str::from_utf8(&self.text.bytes[start..self.text.len])
                .map_err(|_| BuildError::TextBytes)?;
            let previous = self.tree.text_str(node.props.text());
            if previous != text {
                let cache = self.tree.text_cache(slot);
                if previous.contains(['\n', '\r'])
                    || text.contains(['\n', '\r'])
                    || candidate.fit_font()
                {
                    return Err(BuildError::InvalidRange);
                }
                if cache.valid() {
                    let measured = self.fonts.measure_with_resolved_align(
                        text,
                        TextMeasureSpec::new(candidate.font(), cache.wrap_width())
                            .max_lines(candidate.max_lines)
                            .align(candidate.effective_text_align())
                            .wrap(candidate.wrap())
                            .ellipsis(candidate.ellipsis())
                            .letter_spacing(candidate.letter_spacing)
                            .line_spacing(candidate.line_spacing),
                        candidate.is_rtl(),
                    );
                    if cache.lines() != 1
                        || measured.lines != 1
                        || !measured.cacheable
                        || measured.size != cache.size()
                        || measured.ink != cache.rel_ink()
                    {
                        return Err(BuildError::InvalidRange);
                    }
                } else if matches!(kind, NodeKind::Label | NodeKind::Button | NodeKind::Tab) {
                    return Err(BuildError::InvalidRange);
                } else if candidate.wrap() != liuli_core::view::WrapMode::None {
                    let measured = self.fonts.measure_with_resolved_align(
                        text,
                        TextMeasureSpec::new(candidate.font(), node.layout_rect.w)
                            .wrap(candidate.wrap())
                            .letter_spacing(candidate.letter_spacing),
                        candidate.is_rtl(),
                    );
                    if measured.lines > 1 {
                        return Err(BuildError::InvalidRange);
                    }
                }
                let len = u16::try_from(text.len()).map_err(|_| BuildError::TextBytes)?;
                let old_end = usize::from(old.start) + usize::from(old.len);
                let at_tail = old.len != 0 && old_end == self.pool_end;
                let dest = if len <= old.len || at_tail {
                    usize::from(old.start)
                } else {
                    self.pool_end
                };
                let end = dest + usize::from(len);
                if end > self.tree.text_buf.len() || end > usize::from(u16::MAX) {
                    return Err(BuildError::TextBytes);
                }
                if at_tail || end > self.pool_end {
                    self.pool_end = end;
                }
                let range = TextRange {
                    start: dest as u16,
                    len,
                };
                candidate.set_output_text(range);
                replacement = Some((
                    range,
                    TextRange {
                        start: start as u16,
                        len,
                    },
                ));
                staged_text = Some(text);
            }
        }
        let painter = self.model_paint.ok_or(BuildError::Commands)?;
        let anims = self
            .motion
            .as_mut()
            .ok_or(BuildError::Commands)?
            .sample(anims, self.tree, slot, candidate);
        let writes = self.behavior.writes();
        self.list.stage_behavior(
            self.behavior,
            self.next - 1,
            slot as u16,
            self.tree,
            candidate,
            anims,
            focus,
            self.fonts,
            Some((painter, staged_text)),
            #[cfg(liuli_output_animation_tail)]
            None,
        )?;
        if candidate == node.props
            && replacement.is_none()
            && writes == self.behavior.writes()
            && update
                .fields
                .revision
                .is_none_or(|revision| self.tree.layout_extras.get(slot).custom_rev == revision)
        {
            return Ok(());
        }
        self.patches[self.count] = Patch::Widget {
            slot,
            fields: update.fields,
            replacement,
        };
        self.count += 1;
        Ok(())
    }
    #[cfg(all(feature = "output-routing", liuli_output_value))]
    fn value(&mut self, key: Key, kind: NodeKind, value: i16) -> Result<(), BuildError> {
        self.stage_behavior(key, kind, BehaviorValue::Value(value))
    }
    #[cfg(all(feature = "output-routing", liuli_output_value))]
    fn checked(&mut self, key: Key, kind: NodeKind, value: bool) -> Result<(), BuildError> {
        self.stage_behavior(key, kind, BehaviorValue::Checked(value))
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
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        let node = &self.tree.nodes[slot];
        let p = &node.props;
        let TextRef::Dynamic(range) = p.text() else {
            return Err(BuildError::InvalidKind);
        };
        let offset = self.text.len;
        self.text
            .write_fmt(value)
            .map_err(|_| BuildError::TextBytes)?;
        let bytes = &self.text.bytes[offset..self.text.len];
        let text = core::str::from_utf8(bytes).map_err(|_| BuildError::TextBytes)?;
        if self.tree.text_str(p.text()) == text {
            return Ok(());
        }
        let cache = self.tree.text_cache(slot);
        if bytes.len() != usize::from(range.len)
            || !cache.valid()
            || cache.lines() != 1
            || p.fit_font()
            || text.contains(['\n', '\r'])
        {
            return Err(BuildError::InvalidRange);
        }
        let new = self.fonts.measure_with_resolved_align(
            text,
            TextMeasureSpec::new(p.font(), cache.wrap_width())
                .max_lines(p.max_lines)
                .align(p.effective_text_align())
                .wrap(p.wrap())
                .ellipsis(p.ellipsis())
                .letter_spacing(p.letter_spacing)
                .line_spacing(p.line_spacing),
            p.is_rtl(),
        );
        // Both the command's origin and its clip depend on ink as well as logical size.
        if !new.cacheable
            || new.lines != 1
            || new.size != cache.size()
            || new.ink != cache.rel_ink()
        {
            return Err(BuildError::InvalidRange);
        }
        self.patches[self.count] = Patch::Text {
            slot,
            start: usize::from(range.start),
            source: TextRange {
                start: offset as u16,
                len: range.len,
            },
        };
        self.count += 1;
        Ok(())
    }
    #[cfg(not(liuli_output_slider))]
    fn slider(&mut self, _key: Key, _value: i16) -> Result<(), BuildError> {
        Err(BuildError::Commands)
    }
    #[cfg(liuli_output_slider)]
    fn slider(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, NodeKind::Slider)? else {
            return Ok(());
        };
        let styled = self.tree.part_styles.get(slot).has_fills();
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        if styled || self.tree.nodes[slot].has_value_motion() && self.motion.is_some() {
            self.next -= 1;
            return self.widget(
                key,
                NodeKind::Slider,
                liuli_core::output::LeafUpdate::new().value(value),
            );
        }
        #[cfg(not(all(feature = "output-routing", liuli_output_widget)))]
        if styled {
            return Err(BuildError::Commands);
        }
        let node = &self.tree.nodes[slot];
        let bounds = self.tree.numeric_range(slot);
        let value = value.clamp(bounds.min, bounds.max);
        if node.props.value != value {
            let commands = self
                .list
                .slider_patch_with_bounds_at(self.next - 1, slot as u16, node, bounds, value)
                .ok_or(BuildError::Commands)?;
            self.patches[self.count] = Patch::Slider {
                slot,
                value,
                commands,
            };
            self.count += 1;
        }
        Ok(())
    }
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    fn palette(
        &mut self,
        key: Key,
        kind: NodeKind,
        colors: liuli_core::output::Palette,
    ) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        self.stage_palette(slot, colors)
    }
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    fn foreground(
        &mut self,
        key: Key,
        kind: NodeKind,
        color: liuli_core::geometry::Rgb565,
    ) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, kind)? else {
            return Ok(());
        };
        let old = &self.tree.nodes[slot].props;
        self.stage_palette(
            slot,
            liuli_core::output::Palette {
                foreground: color,
                background: old.bg(),
                accent: old.accent,
            },
        )
    }
    #[cfg(all(feature = "output-routing", liuli_output_control))]
    fn progress(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, NodeKind::ProgressBar)? else {
            return Ok(());
        };
        let styled = self.tree.part_styles.get(slot).has_fills();
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        if styled || self.tree.nodes[slot].has_value_motion() && self.motion.is_some() {
            self.next -= 1;
            return self.widget(
                key,
                NodeKind::ProgressBar,
                liuli_core::output::LeafUpdate::new().value(value),
            );
        }
        #[cfg(not(all(feature = "output-routing", liuli_output_widget)))]
        if styled {
            return Err(BuildError::Commands);
        }
        if self.tree.nodes[slot].props.value != value {
            let commands = self
                .list
                .progress_patch_at(self.next - 1, slot as u16, self.tree, value)
                .ok_or(BuildError::Commands)?;
            self.patches[self.count] = Patch::Control {
                slot,
                value,
                commands,
            };
            self.count += 1;
        }
        Ok(())
    }
    #[cfg(all(feature = "output-routing", liuli_output_control))]
    fn toggle(&mut self, key: Key, checked: bool) -> Result<(), BuildError> {
        let Some(slot) = self.slot(key, NodeKind::Toggle)? else {
            return Ok(());
        };
        if self.tree.nodes[slot].props.checked() != checked {
            let commands = self
                .list
                .toggle_patch_at(
                    self.next - 1,
                    slot as u16,
                    self.tree,
                    checked,
                    #[cfg(liuli_output_toggle_motion)]
                    {
                        if self.tree.motion_nodes.get(slot) {
                            return Err(BuildError::Commands);
                        }
                        let (active, focus) = self.paint.ok_or(BuildError::Commands)?;
                        if focus.ring_visible && focus.focused_slot == Some(slot as u16) {
                            return Err(BuildError::Commands);
                        }
                        self.motion
                            .as_mut()
                            .ok_or(BuildError::Commands)?
                            .toggle(active, self.tree, slot, checked)
                    },
                )
                .ok_or(BuildError::Commands)?;
            self.patches[self.count] = Patch::Control {
                slot,
                value: i16::from(checked),
                commands,
            };
            self.count += 1;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply<S>(
    scene: &impl Scene<S>,
    slots: &[SlotLink],
    tree: &mut RetainedTree,
    list: &mut CommandList,
    fonts: &impl TextMeasurer,
    scratch: &mut liuli_core::node::ScenePools,
    damage: &mut DamageSet,
    screen: Rect,
) -> bool {
    transaction(
        slots,
        tree,
        list,
        fonts,
        scratch,
        damage,
        screen,
        #[cfg(all(
            feature = "output-routing",
            any(
                liuli_output_palette,
                liuli_output_behavior,
                liuli_output_toggle_motion
            )
        ))]
        None,
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        None,
        #[cfg(all(
            feature = "output-routing",
            any(liuli_output_widget, liuli_output_toggle_motion)
        ))]
        None,
        |journal| {
            scene.properties(journal)?;
            if journal.next != slots.len() {
                return Err(BuildError::InvalidKind);
            }
            Ok(())
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn transaction<F: TextMeasurer>(
    slots: &[SlotLink],
    tree: &mut RetainedTree,
    list: &mut CommandList,
    fonts: &F,
    scratch: &mut liuli_core::node::ScenePools,
    damage: &mut DamageSet,
    screen: Rect,
    #[cfg(all(
        feature = "output-routing",
        any(
            liuli_output_palette,
            liuli_output_behavior,
            liuli_output_toggle_motion
        )
    ))]
    paint: Option<(
        &liuli_core::time::AnimPool,
        liuli_core::paint::PaintFocusInfo,
    )>,
    #[cfg(all(feature = "output-routing", liuli_output_widget))] model_paint: Option<
        &liuli_core::paint::ModelPainter<'_>,
    >,
    #[cfg(all(
        feature = "output-routing",
        any(liuli_output_widget, liuli_output_toggle_motion)
    ))]
    motion: Option<MotionStage<'_>>,
    stage: impl FnOnce(&mut Journal<'_, F>) -> Result<(), BuildError>,
) -> bool {
    #[cfg(not(any(
        liuli_output_slider,
        liuli_output_control,
        liuli_output_palette,
        liuli_output_behavior
    )))]
    let _ = list;
    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
    let behavior = liuli_core::paint::BehaviorEdits::new();
    let mut journal = Journal {
        #[cfg(all(feature = "output-routing", liuli_output_behavior))]
        behavior: &behavior,
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        mounted_widget_fields: None,
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        model_paint,
        #[cfg(all(
            feature = "output-routing",
            any(liuli_output_widget, liuli_output_toggle_motion)
        ))]
        motion,
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        pool_end: usize::from(tree.text_len),
        tree,
        #[cfg(all(feature = "output-routing", liuli_output_samples))]
        sample_scratch: &mut scratch.sparklines,
        #[cfg(any(
            liuli_output_slider,
            liuli_output_control,
            liuli_output_palette,
            liuli_output_behavior
        ))]
        list,
        fonts,
        slots,
        #[cfg(all(
            feature = "output-routing",
            any(
                liuli_output_palette,
                liuli_output_behavior,
                liuli_output_toggle_motion
            )
        ))]
        paint,
        next: 0,
        text: TextBuffer {
            bytes: &mut scratch.text_buf,
            len: 0,
        },
        patches: [Patch::None; LOCAL_PROPERTIES],
        count: 0,
    };
    if stage(&mut journal).is_err() {
        return false;
    }
    let count = journal.count;
    let patches = journal.patches;
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    {
        tree.text_len = journal.pool_end as u16;
    }
    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
    behavior.publish(list);
    for &patch in &patches[..count] {
        let slot = match patch {
            Patch::None => continue,
            #[cfg(all(feature = "output-routing", liuli_output_samples))]
            Patch::Samples { slot, series } => {
                tree.sparklines.slots[series] = scratch.sparklines.slots[series];
                slot
            }
            #[cfg(all(feature = "output-routing", liuli_output_widget))]
            Patch::Widget {
                slot,
                fields,
                replacement,
            } => {
                tree.apply_fields(slot, fields)
                    .expect("validated leaf properties");
                if let Some((dest, source)) = replacement {
                    let start = usize::from(dest.start);
                    let from = usize::from(source.start);
                    let len = usize::from(dest.len);
                    tree.text_buf[start..start + len]
                        .copy_from_slice(&scratch.text_buf[from..from + len]);
                    tree.nodes[slot].props.set_output_text(dest);
                }
                if let Some(rev) = fields.revision {
                    tree.layout_extras
                        .set_bound_revision(slot, rev)
                        .expect("revision reserved at mount");
                }
                slot
            }
            #[cfg(all(feature = "output-routing", liuli_output_value))]
            Patch::Behavior { slot, change } => {
                change.assign(&mut tree.nodes[slot].props);
                slot
            }
            Patch::Text {
                slot,
                start,
                source,
            } => {
                let len = usize::from(source.len);
                let offset = usize::from(source.start);
                tree.text_buf[start..start + len]
                    .copy_from_slice(&scratch.text_buf[offset..offset + len]);
                slot
            }
            #[cfg(all(feature = "output-routing", liuli_output_control))]
            Patch::Control {
                slot,
                value,
                commands,
            } => {
                list.apply_control_patch(commands);
                let n = &mut tree.nodes[slot];
                if n.kind == NodeKind::Toggle {
                    n.props.set_checked(value != 0)
                } else {
                    n.props.value = value;
                }
                slot
            }
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Patch::Palette {
                slot,
                colors,
                commands,
            } => {
                list.apply_palette_patch(commands);
                tree.nodes[slot].props.set_palette(colors);
                slot
            }
            #[cfg(liuli_output_slider)]
            Patch::Slider {
                slot,
                value,
                commands,
            } => {
                list.apply_slider_patch(commands);
                tree.nodes[slot].props.value = value;
                slot
            }
        };
        tree.accept_direct_value(slot);
        damage.add(tree.screen_visible_rect(slot as u16), screen);
    }
    true
}

#[cfg(all(feature = "output-routing", liuli_output_routes))]
pub(crate) mod routed {
    use super::*;
    use liuli_core::{
        capacity::{MAX_OUTPUT_SOURCES, output_source_slot},
        output::{OutputValues, Source, SourceValue},
        view::{Change, DraftTree},
    };

    // One bitmap per source. A compound output can appear in several rows.
    const WORDS: usize = LOCAL_PROPERTIES.div_ceil(32);
    pub(crate) struct Routes {
        active: u32,
        #[cfg(liuli_dynamic_routes)]
        subscribers: [[u32; WORDS]; MAX_OUTPUT_SOURCES],
        keyed: u32,
        published: [u64; MAX_OUTPUT_SOURCES],
    }

    impl Routes {
        pub(crate) const EMPTY: Self = Self {
            active: 0,
            keyed: 0,
            #[cfg(liuli_dynamic_routes)]
            subscribers: [[0; WORDS]; MAX_OUTPUT_SOURCES],
            published: [0; MAX_OUTPUT_SOURCES],
        };

        pub(crate) fn mount<'m>(
            &mut self,
            draft: &DraftTree,
            read: impl Fn(Source) -> Option<SourceValue<'m>>,
        ) -> bool {
            self.keyed = 0;
            #[cfg(not(any(liuli_fixed_routes, liuli_dynamic_routes)))]
            let _ = draft;
            #[cfg(liuli_fixed_routes)]
            let fixed = draft.fixed_page().and_then(|page| page.active_sources());
            #[cfg(not(liuli_fixed_routes))]
            let fixed = None;
            if let Some(active) = fixed {
                self.active = active;
            } else {
                #[cfg(not(liuli_dynamic_routes))]
                return false;
                #[cfg(liuli_dynamic_routes)]
                {
                    self.active = 0;
                    for index in 0..draft.property_count {
                        let Some(program) = draft.output_program(index) else {
                            return false;
                        };
                        for source in bits(program.sources()) {
                            let Some(slot) = output_source_slot(source) else {
                                return false;
                            };
                            let row = &mut self.subscribers[slot];
                            if self.active & (1 << source) == 0 {
                                row.fill(0);
                                self.active |= 1 << source;
                            }
                            row[index / 32] |= 1 << (index % 32);
                        }
                    }
                }
            }
            for index in bits(self.active) {
                let Some(value) = read(Source::new(index as u8)) else {
                    return false;
                };
                if let Some(key) = value.key() {
                    self.published[output_source_slot(index).unwrap()] = key;
                    self.keyed |= 1 << index;
                }
            }
            true
        }

        #[allow(clippy::too_many_arguments)]
        pub(crate) fn apply<'m>(
            &mut self,
            page: u8,
            change: Change,
            direct_value: Option<liuli_core::node::NodeId>,
            #[cfg(all(feature = "output-routing", liuli_output_widget))] interaction: (
                liuli_core::capacity::NodeMask,
                u32,
            ),
            #[cfg(all(
                feature = "output-routing",
                any(liuli_output_widget, liuli_output_toggle_motion)
            ))]
            motion: super::MotionStage<'_>,
            #[cfg(all(feature = "output-routing", liuli_output_widget))]
            model_paint: &liuli_core::paint::ModelPainter<'_>,
            read: impl Fn(Source) -> Option<SourceValue<'m>>,
            draft: &DraftTree,
            tree: &mut RetainedTree,
            list: &mut CommandList,
            fonts: &impl TextMeasurer,
            scratch: &mut liuli_core::node::ScenePools,
            damage: &mut DamageSet,
            screen: Rect,
            #[cfg(all(
                feature = "output-routing",
                any(
                    liuli_output_palette,
                    liuli_output_behavior,
                    liuli_output_toggle_motion
                )
            ))]
            paint: (
                &liuli_core::time::AnimPool,
                liuli_core::paint::PaintFocusInfo,
            ),
        ) -> bool {
            let selected = self.active
                & match change {
                    Change::Sources(mask) => mask,
                    Change::View => u32::MAX,
                    Change::Unchanged => 0,
                };
            #[cfg(liuli_output_widget)]
            let forced = interaction.0.any();
            #[cfg(not(liuli_output_widget))]
            let forced = false;
            if selected == 0 && !forced {
                return true;
            }
            // Borrow the current values only for this transaction. No model references live
            // in the engine between calls. Compound subscribers share their inputs.
            let cache = [const { core::cell::Cell::new(None) }; MAX_OUTPUT_SOURCES];
            let cached = |source: Source| {
                let entry = &cache[output_source_slot(source.index())?];
                if let Some(value) = entry.get() {
                    return Some(value);
                }
                let value = read(source)?;
                entry.set(Some(value));
                Some(value)
            };
            let mut affected = [0u32; WORDS];
            let mut changed = 0u32;
            for source in bits(selected) {
                let Some(value) = cached(Source::new(source as u8)) else {
                    return false;
                };
                let slot = output_source_slot(source).unwrap();
                if self.keyed & (1 << source) != 0 && value.key() == Some(self.published[slot]) {
                    continue;
                }
                changed |= 1 << source;
                #[cfg(liuli_dynamic_routes)]
                let subscribers = Some(&self.subscribers[slot][..]);
                #[cfg(not(liuli_dynamic_routes))]
                let subscribers: Option<&[u32]> = None;
                #[cfg(liuli_fixed_routes)]
                let subscribers = draft
                    .fixed_page()
                    .and_then(|p| p.subscribers(source))
                    .or(subscribers);
                let Some(subscribers) = subscribers else {
                    return false;
                };
                for (dst, src) in affected.iter_mut().zip(subscribers) {
                    *dst |= *src;
                }
            }
            #[cfg(liuli_output_widget)]
            if forced {
                let (mut remaining, blocked_sources) = interaction;
                for index in 0..draft.property_count {
                    let Some(slot) = draft.property_slots[index].get() else {
                        return false;
                    };
                    if remaining.get(slot) {
                        let Some(program) = draft.output_program(index) else {
                            return false;
                        };
                        if !program.uses_widget()
                            || program.sources() & blocked_sources != 0
                            || tree.motion_nodes.get(slot)
                            || (tree.nodes[slot].first_child.is_some()
                                && tree.nodes[slot].kind != NodeKind::Row)
                        {
                            return false;
                        }
                        affected[index / 32] |= 1 << (index % 32);
                        remaining.clear(slot);
                    }
                }
                if remaining.any() {
                    return false;
                }
            }
            if changed == 0 && !forced {
                return true;
            }
            let values = OutputValues::in_page(&cached, page);
            let slots = &draft.property_slots[..draft.property_count];
            let committed = transaction(
                slots,
                tree,
                list,
                fonts,
                scratch,
                damage,
                screen,
                #[cfg(all(
                    feature = "output-routing",
                    any(
                        liuli_output_palette,
                        liuli_output_behavior,
                        liuli_output_toggle_motion
                    )
                ))]
                Some(paint),
                #[cfg(all(feature = "output-routing", liuli_output_widget))]
                Some(model_paint),
                #[cfg(all(
                    feature = "output-routing",
                    any(liuli_output_widget, liuli_output_toggle_motion)
                ))]
                Some(motion),
                |j| {
                    for (word, mask) in affected.into_iter().enumerate() {
                        for bit in bits(mask) {
                            let index = word * 32 + bit;
                            let program =
                                draft.output_program(index).ok_or(BuildError::InvalidKind)?;
                            let slot = slots[index].get().ok_or(BuildError::InvalidKind)?;
                            let node = &j.tree.nodes[slot];
                            #[cfg(liuli_output_selectors)]
                            {
                                #[cfg(liuli_output_widget)]
                                let force_leaf = interaction.0.get(slot);
                                #[cfg(not(liuli_output_widget))]
                                let force_leaf = false;
                                if !force_leaf
                                    && !program.affected_by(node.key, page, changed, |source| {
                                        let slot = output_source_slot(source)?;
                                        let new = cache[slot].get()?.key()?;
                                        (self.keyed & (1 << source) != 0)
                                            .then_some((self.published[slot], new))
                                    })
                                {
                                    continue;
                                }
                            }
                            if liuli_core::capacity::MAX_ANIMATIONS != 0
                                && node.has_value_motion()
                                && !(cfg!(liuli_output_widget)
                                    && (program.uses_behavior()
                                        || matches!(
                                            node.kind,
                                            NodeKind::Slider | NodeKind::ProgressBar
                                        )))
                                && direct_value != Some(node.id(slot as u16))
                            {
                                return Err(BuildError::Commands);
                            }
                            let key = j.tree.nodes[slot].key;
                            #[cfg(liuli_output_widget)]
                            {
                                j.mounted_widget_fields = program
                                    .uses_widget()
                                    .then(|| draft.widget_field_masks[index]);
                            }
                            j.next = index;
                            #[cfg(all(feature = "routing-trace", not(target_os = "none")))]
                            {
                                extern crate std;
                                std::eprintln!("EVALUATE {}", key.0);
                            }
                            program.emit(values, key, j)?;
                            if j.next != index + 1 {
                                return Err(BuildError::InvalidKind);
                            }
                        }
                    }
                    Ok(())
                },
            );
            if committed {
                for source in bits(changed) {
                    let slot = output_source_slot(source).unwrap();
                    if let Some(token) = cache[slot].get().and_then(SourceValue::key) {
                        self.published[slot] = token;
                        self.keyed |= 1 << source;
                    } else {
                        self.keyed &= !(1 << source);
                    }
                }
            }
            committed
        }
    }

    fn bits(mut mask: u32) -> impl Iterator<Item = usize> {
        core::iter::from_fn(move || {
            if mask == 0 {
                return None;
            }
            let index = mask.trailing_zeros();
            mask &= mask - 1;
            Some(index as usize)
        })
    }
}
