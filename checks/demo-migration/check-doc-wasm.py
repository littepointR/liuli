"""Build private instrumented copies of the documentation WASM and replay the public ABI."""
import importlib.util
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORK = Path(os.environ.get("LIULI_DOC_REPLAY_WORK", ROOT / "target/demo-migration-docs"))


def build(mode):
    spec = importlib.util.spec_from_file_location("doc_demos", ROOT / "tools/build-wasm-demos.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.WORK_DIR = WORK / mode
    module.TARGET_DIR = WORK / "build"
    module.OUT_JS = WORK / (mode + ".js")
    # Instrument a private copy of the documentation application.
    source = (module.APP / "src/lib.rs").read_text()
    marker = "fn doc_view(m: &DocModel) -> impl Scene {"
    declaration = "const OUTPUT_VIEW:"
    assert source.count(marker) == source.count(declaration) == 1
    source = source.replace("pub struct DocApp;", """pub struct DocApp;
#[link(wasm_import_module = "liuli_test")]
unsafe extern "C" { fn bounds(key: u32, x: i32, y: i32, w: u32, h: u32); }
static VIEWS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
pub extern "C" fn doc_views() -> u32 { VIEWS.load(core::sync::atomic::Ordering::Relaxed) }
""").replace(marker, marker + "\n        VIEWS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);")
    resolve = "fn resolve_layout(m: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {"
    assert source.count(resolve) == 1
    source = source.replace(resolve, resolve + """
        for key in (99..=250).chain([300, 316, 332]) {
            if let Some(slot) = cx.tree.find_slot_by_key(Key(key)) {
                let r = cx.tree.projected_screen_rect(slot);
                unsafe { bounds(key, r.x, r.y, r.w, r.h); }
            }
        }
""")
    if mode == "full":
        # Use App's default OUTPUT_VIEW and the same product view as the routed build.
        source = source.replace(declaration, "fn view(m: &DocModel) -> impl Scene { doc_view(m) }\n"
                                "    #[cfg(any())]\n    " + declaration)
    sys.argv = [sys.argv[0]]
    fixture = module.WORK_DIR
    (fixture / "src").mkdir(parents=True, exist_ok=True)
    (fixture / "src/lib.rs").write_text(source)
    shutil.copytree(module.APP / "assets", fixture / "assets", dirs_exist_ok=True)
    manifest = (module.APP / "Cargo.toml").read_text()
    manifest = re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(module.APP / m[1]).resolve().as_posix()}"', manifest)
    (fixture / "Cargo.toml").write_text(manifest)
    shutil.copy2(module.APP / "Cargo.lock", fixture / "Cargo.lock")
    if module.main(fixture) != 0:
        raise SystemExit(1)
    shutil.copyfile(module.TARGET_DIR / "wasm32-unknown-unknown/release/liuli_wasm_demos.wasm", WORK / (mode + ".wasm"))


if __name__ == "__main__":
    for mode in ("routed", "full"):
        build(mode)
    subprocess.run(["node", str(Path(__file__).with_name("doc-wasm-replay.mjs")), str(WORK)], cwd=ROOT, check=True)
