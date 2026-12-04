// Experimental paths only for the synchronous fixed-topology pages in this replay.
#[cfg(any(update_b, update_c))]
impl<'s, 'f, A: App, F: FontProvider + TextMeasurer> Engine<'s, 'f, A, F> {
    pub fn abc_subtree(
        &mut self,
        build: impl FnOnce(&A::Model, &mut ViewBuilder<'_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        let other = 1 - usize::from(self.storage.active_tree_idx);
        let mut vb = ViewBuilder::new(
            &mut self.storage.draft,
            &mut self.storage.trees[other].pools,
        );
        build(&self.model, &mut vb)?;
        vb.finish()
    }
    pub fn abc_apply(
        &mut self,
        label: usize,
        slider: Option<usize>,
        direct_text: &str,
        direct_value: i16,
        now: InstantMs,
    ) -> Result<(), BuildError> {
        use liuli_core::{layout::TextMeasureSpec, node::TextCache, view::TextRef};
        let i = usize::from(self.storage.active_tree_idx);
        let (x, y) = self.storage.trees.split_at_mut(1);
        let (tree, scratch) = if i == 0 {
            (&mut x[0], &y[0])
        } else {
            (&mut y[0], &x[0])
        };
        let (mut new_text, mut new_value) = (direct_text, direct_value);
        #[cfg(update_b)]
        {
            // The fixture's subtree topology is fixed. Inspect every redeclared
            // node. The two fields below are its only model-dependent properties.
            let mut found = false;
            for n in &self.storage.draft.nodes[..usize::from(self.storage.draft.count)] {
                liuli_core::abc_count(4, 1);
                if n.key == tree.nodes[label].key {
                    new_text = scratch.text_str(n.props.text());
                    found = true;
                }
                if slider.is_some_and(|s| tree.nodes[s].key == n.key) {
                    new_value = n.props.value;
                }
            }
            if !found {
                return self.commit_view_inner(now);
            }
        }
        let n = &tree.nodes[label];
        let p = n.props;
        let Some(range) = (match p.text() {
            TextRef::Dynamic(r) => Some(r),
            _ => None,
        }) else {
            return self.commit_view_inner(now);
        };
        let changed = tree.text_str(p.text()) != new_text;
        if changed {
            let cache = *tree.text_cache(label);
            if usize::from(range.len) != new_text.len()
                || !cache.valid()
                || cache.lines() != 1
                || p.max_lines != 1
            {
                return self.commit_view_inner(now);
            }
            let align = p.effective_text_align();
            let tm = self.fonts.measure_with_resolved_align(
                new_text,
                TextMeasureSpec::new(p.font(), cache.wrap_width())
                    .max_lines(1)
                    .align(align)
                    .ellipsis(p.ellipsis())
                    .wrap(p.wrap()),
                p.is_rtl(),
            );
            if !tm.cacheable
                || tm.lines != 1
                || tm.size != cache.size()
                || tm.ink.y != cache.rel_ink().y
                || tm.ink.h != cache.rel_ink().h
            {
                return self.commit_view_inner(now);
            }
            let rect = tree.screen_visible_rect(label as u16);
            let j = usize::from(range.start);
            tree.text_buf[j..j + new_text.len()].copy_from_slice(new_text.as_bytes());
            tree.abc_cache(
                label,
                TextCache::new_with_font(
                    cache.wrap_width(),
                    tm.size,
                    tm.ink,
                    tm.lines,
                    true,
                    align,
                    p.font(),
                ),
            );
            self.storage.damage.add(rect, self.screen);
        }
        if let Some(slot) = slider
            && tree.nodes[slot].props.value != new_value
        {
            let old = tree.nodes[slot].props.value;
            tree.nodes[slot].props.value = new_value;
            #[cfg(update_c)]
            {
                let focus = Self::paint_focus_info_for(
                    tree,
                    &self.storage.focus,
                    &liuli_core::focus::PointerState::ZERO,
                );
                if !liuli_core::paint::abc_repaint_slider(
                    tree,
                    slot,
                    &self.storage.anims,
                    focus,
                    &mut self.storage.cmds[0],
                )? {
                    tree.nodes[slot].props.value = old;
                    return self.commit_view_inner(now);
                }
            }
            self.storage
                .damage
                .add(tree.screen_visible_rect(slot as u16), self.screen);
        }
        #[cfg(update_b)]
        self.commit_commands(false, None)?;
        Ok(())
    }
}
