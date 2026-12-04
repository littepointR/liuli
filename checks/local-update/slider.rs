#[cfg(update_c)]
pub fn abc_repaint_slider(
    tree: &RetainedTree,
    slot: usize,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    list: &mut CommandList,
) -> Result<bool, BuildError> {
    let (first, width) = list.abc_slider;
    let total = list.count;
    let screen = list.screen;
    let result = abc_emit_from(
        tree,
        anims,
        focus,
        screen,
        None,
        &mut CmdSink::Write(list),
        |_, _, _| Ok(()),
        |_, _, _, _, _| Ok(PaintOverride::Default),
        Some(slot),
    );
    let count = list.count - total;
    list.count = total;
    list.abc_slider = (first, width);
    if result.is_err() || count != usize::from(width) || width == 0 {
        return Ok(false);
    }
    list.cmds
        .copy_within(total..total + count, usize::from(first));
    list.cmd_y_mask
        .copy_within(total..total + count, usize::from(first));
    crate::abc_count(5, count as u32);
    Ok(true)
}
