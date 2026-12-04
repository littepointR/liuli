"""Build private instrumented copies of the documentation WASM and replay the public ABI."""
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/manual-demo"
WORK = Path(os.environ.get("LIULI_DOC_REPLAY_WORK", ROOT / "target/demo-migration-docs"))


def build(mode):
    fixture = WORK / mode
    target_dir = WORK / "build"
    out_js = WORK / (mode + ".js")
    # Instrument a private copy of the documentation application.
    source = (APP / "src/lib.rs").read_text()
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
    (fixture / "src").mkdir(parents=True, exist_ok=True)
    (fixture / "src/lib.rs").write_text(source)
    shutil.copytree(APP / "assets", fixture / "assets", dirs_exist_ok=True)
    manifest = (APP / "Cargo.toml").read_text()
    manifest = re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(APP / m[1]).resolve().as_posix()}"', manifest)
    (fixture / "Cargo.toml").write_text(manifest)
    shutil.copy2(APP / "Cargo.lock", fixture / "Cargo.lock")
    subprocess.run(
        [
            sys.executable,
            str(ROOT / "tools/build-wasm-demos.py"),
            "--work-dir", str(fixture),
            "--target-dir", str(target_dir),
            "--out-js", str(out_js),
            "--app", str(fixture),
        ],
        cwd=ROOT,
        check=True,
    )
    shutil.copyfile(target_dir / "wasm32-unknown-unknown/release/liuli_wasm_demos.wasm", WORK / (mode + ".wasm"))


if __name__ == "__main__":
    for mode in ("routed", "full"):
        build(mode)
    subprocess.run(["node", str(Path(__file__).with_name("doc-wasm-replay.mjs")), str(WORK)], cwd=ROOT, check=True)
