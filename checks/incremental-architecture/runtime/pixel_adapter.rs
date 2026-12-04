// Experiment-only adapter appended to a disposable copy of engine.rs.
// This fixture has synchronous output, no animations, no custom painters,
// no scroll controller, immutable fonts and a fixed viewport.
impl<'s, 'f, A: App, F: FontProvider + TextMeasurer> Engine<'s, 'f, A, F> {
    pub fn experiment_full(&mut self, now: InstantMs) -> Result<(), BuildError> {
        self.commit_view_inner(now)
    }
    pub fn experiment_patch(
        &mut self,
        slots: &[liuli_core::view::SlotLink],
        emit: impl Fn(&A::Model, &mut dyn liuli_core::scene::Properties) -> Result<(), BuildError>,
        now: InstantMs,
    ) -> bool {
        if self.is_dma_busy() || self.view_pending || self.property_layout.is_none() {
            return false;
        }
        let values =
            liuli_core::scene::property_scene((), |_, _| Ok(()), |out| emit(&self.model, out));
        let (left, right) = self.storage.trees.split_at_mut(1);
        let (tree, scratch) = if self.storage.active_tree_idx == 0 {
            (&mut left[0], &mut right[0])
        } else {
            (&mut right[0], &mut left[0])
        };
        if !crate::properties::apply(
            &values,
            slots,
            tree,
            &mut self.storage.cmds[self.storage.active_cmd_idx as usize],
            &self.fonts,
            &mut scratch.pools,
            &mut self.storage.damage,
            self.screen,
        ) {
            return false;
        }
        drop(values);
        self.scene_version = self.scene_version.wrapping_add(1);
        A::layout_committed(&mut self.model);
        self.sync_animations(now, false);
        true
    }
}
