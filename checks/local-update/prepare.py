"""Instrument a disposable export of the pinned source; never patch the user's checkout."""
import pathlib
import shutil
import subprocess
import tarfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "target/local-update"
SRC = WORK / "source"
BASE = "90934982d0b18996f2211d77fe419f4f418edeb8"

def replace(path, before, after):
    f = SRC / path
    s = f.read_text()
    assert s.count(before) == 1, (path, before)
    f.write_text(s.replace(before, after))

def expose(page, start, end, name, expression, args=""):
    f = SRC / f"apps/settings/src/pages/{page}.rs"
    s = f.read_text()
    a, b = s.index(start), s.index(end, s.index(start))
    body = s[a:b].strip().removesuffix("?;")
    s = s[:a] + f"        {name}(model, ui, t{expression})?;\n" + s[b:]
    f.write_text(s + f"\npub fn {name}(model: &TerminalModel, ui: &mut Children<'_, '_>, t: &Theme{args}) -> Result<(), BuildError> {{\n{body}\n}}\n")

def prepare():
    SRC.mkdir(parents=True, exist_ok=True)
    p = subprocess.Popen(["git","-C",str(ROOT),"archive",BASE],stdout=subprocess.PIPE)
    with tarfile.open(fileobj=p.stdout,mode="r|") as tar:
        tar.extractall(SRC, filter="data")
    assert p.wait() == 0
    expose("settings", "        setting_row(ui, tk::SET_ROW_BRIGHTNESS", "        // Row 1", "brightness_row", "")
    expose("dashboard", "            ui.column(tk::DASH_TEMP_CARD", "            ui.column(tk::DASH_LOAD_CARD", "temperature_card", ", card_p", ", card_p: NodeProps")
    # Add the two dependency controls only to the disposable Dashboard fixture.
    model="apps/settings/src/terminal.rs"
    replace(model,"pub struct TerminalModel {","pub struct TerminalModel {\n    pub abc_long_unit: bool, pub abc_wrap: bool,")
    replace(model,"            active_page: PageId::Dashboard,","            abc_long_unit:false, abc_wrap:false,\n            active_page: PageId::Dashboard,")
    dashboard="apps/settings/src/pages/dashboard.rs"
    replace(dashboard,'let temp_txt = ui.text_fmt(format_args!("{whole}.{frac} °C"))?;', 'let unit=if model.abc_long_unit {"degrees Celsius"} else {"°C"}; let temp_txt=ui.text_fmt(format_args!("{whole}.{frac} {unit}"))?;')
    replace(dashboard,"val.text = temp_txt;","val.text = temp_txt; if model.abc_wrap {val.width=Length::Px(19);}")
    replace(dashboard,"val.max_lines = 1;\n                ui.label(tk::DASH_TEMP_VAL", "val.max_lines = if model.abc_wrap || model.abc_long_unit {3} else {1};\n                ui.label(tk::DASH_TEMP_VAL")
    # Retain a single command buffer. C emits a changed slider into free tail slots,
    # checks the span length, then copies just that span back into display order.
    paint = "crates/core/src/paint.rs"
    replace(paint, "    pub cmds: [PaintCmd; MAX_COMMANDS],", "    #[cfg(update_c)] pub abc_slider: (u16,u16),\n    pub cmds: [PaintCmd; MAX_COMMANDS],")
    replace(paint, "        cmds: [PaintCmd::EMPTY; MAX_COMMANDS],", "        #[cfg(update_c)] abc_slider: (0,0),\n        cmds: [PaintCmd::EMPTY; MAX_COMMANDS],")
    replace(paint, "            paint_slider_parts(ctx, true, true, out)\n", """            #[cfg(update_c)] let start = out.count();
            paint_slider_parts(ctx, true, true, out)?;
            #[cfg(update_c)] if let CmdSink::Write(list) = out { list.abc_slider = (start as u16, (list.count-start) as u16); }
            Ok(())
""")
    # Reuse the full painter's geometry, style, clip and state for a leaf.
    replace(paint, "    out.reset(screen);\n\n    let Some(root_idx) = tree.root.get()", """    return abc_emit_from(tree, anims, focus, screen, measurer, out, custom, override_cb, None);
}

#[allow(clippy::too_many_arguments)]
fn abc_emit_from(
    tree: &RetainedTree, anims: &AnimPool, focus: PaintFocusInfo, screen: Rect,
    measurer: Option<&dyn crate::layout::TextMeasurer>, out: &mut CmdSink<'_>,
    mut custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(),BuildError>,
    mut override_cb: impl FnMut(Key, NodeKind, &StoredProps, PaintState, &mut WidgetCanvas<'_>) -> Result<PaintOverride,BuildError>,
    leaf: Option<usize>,
) -> Result<(),BuildError> {
    if leaf.is_none() { out.reset(screen); }
    let Some(root_idx) = leaf.or(tree.root.get())""")
    replace(paint,"    out.set_root_bg(root.props.bg().unwrap_or(Rgb565::new(0, 0, 0)));","    if leaf.is_none() { out.set_root_bg(root.props.bg().unwrap_or(Rgb565::new(0, 0, 0))); }")
    with (SRC/paint).open("a") as f: f.write((HERE/"slider.rs").read_text())
    with (SRC/"crates/liuli/src/engine.rs").open("a") as f: f.write((HERE/"local.rs").read_text())
    replace("crates/core/src/node.rs","    pub fn invalidate_text_measurements(&mut self) {","    pub fn abc_cache(&mut self, slot: usize, cache: TextCache) { self.text_geometry.set(slot, cache); }\n    pub fn invalidate_text_measurements(&mut self) {")
    instrument()
    dest=SRC/"checks/local-update"
    dest.mkdir(parents=True, exist_ok=True)
    for name in ["Cargo.toml","Cargo.lock","build.rs","trace.csv","src"]:
        f=HERE/name
        if f.is_dir(): shutil.copytree(f,dest/name,dirs_exist_ok=True)
        else: shutil.copy2(f,dest/name)

def instrument():
    paint = "crates/core/src/paint.rs"
    # Per-operation counters are compiled only into the separately timed audit pass.
    count = "crate::abc_count"
    replace("crates/core/src/view.rs","        self.draft.count += 1;",f"        {count}(0,1);\n        self.draft.count += 1;")
    replace("crates/core/src/reconcile.rs","            candidate.nodes[c_slot].copy_from",f"            {count}(1,1);\n            candidate.nodes[c_slot].copy_from")
    replace(paint,"        let frame = stack[top];\n        let node = &tree.nodes[frame.slot as usize];",f"        let frame = stack[top];\n        if frame.stage == 0 {{ {count}(2,1); }}\n        let node = &tree.nodes[frame.slot as usize];")
    replace(paint,"        self.cmds[self.count] = cmd;",f"        {count}(3,1); crate::abc_peak(0, self.count as u32 + 1);\n        self.cmds[self.count] = cmd;")
    view = SRC/"crates/core/src/view.rs"
    import re
    data, hits = re.subn(r"(self\.pools\.text_len = [^;]+;)", r"\1 crate::abc_peak(1, u32::from(self.pools.text_len));", view.read_text())
    assert hits == 3
    view.write_text(data)
    with (SRC/"crates/core/src/lib.rs").open("a") as f:
        f.write("""
#[cfg(abc_counts)]
pub static ABC_PEAKS: [core::sync::atomic::AtomicU32; 2] = [const {core::sync::atomic::AtomicU32::new(0)};2];
#[inline(always)] pub fn abc_peak(_i:usize,_n:u32) {
    #[cfg(abc_counts)] { ABC_PEAKS[_i].fetch_max(_n,core::sync::atomic::Ordering::Relaxed); }
}
#[cfg(abc_counts)]
pub static ABC_COUNTS: [core::sync::atomic::AtomicU32; 6] = [const {core::sync::atomic::AtomicU32::new(0)};6];
#[inline(always)] pub fn abc_count(_index:usize,_n:u32) {
    #[cfg(abc_counts)] { ABC_COUNTS[_index].fetch_add(_n,core::sync::atomic::Ordering::Relaxed); }
}
""")
    # Timestamp the IRQ that observes successful AUTOEND STOP, and count the
    # actual completed data phase, independently of payload scheduled by Rust.
    board = "boards/nucleo-u545re-q/st/board.c"
    replace(board, "static void i2c_irq(void)", """#ifdef ABC_BUS
volatile uint32_t abc_stops, abc_payload, abc_stop_cycle;
#endif
static void i2c_irq(void)""")
    replace(board, "        if (ok && phase == 1)", """#ifdef ABC_BUS
        if (ok) {
            abc_stop_cycle = DWT->CYCCNT;
            ++abc_stops;
            if (phase == 3) abc_payload += index_tx;
        }
#endif
        if (ok && phase == 1)""")
    replace("boards/nucleo-u545re-q/st/compile.py", '"-mcpu=cortex-m33",', '*(["-DABC_BUS"] if "CARGO_FEATURE_DIAGNOSTICS" in os.environ else []), "-mcpu=cortex-m33",')
if __name__=="__main__": prepare()
