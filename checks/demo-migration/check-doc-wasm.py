"""Build instrumented documentation WASM targets and replay the public ABI."""
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/manual-demo"
WORK = Path(os.environ.get("LIULI_DOC_REPLAY_WORK", ROOT / "target/demo-migration-docs"))


def build(mode, features):
    target_dir = WORK / "build"
    out_js = WORK / (mode + ".js")
    subprocess.run(
        [
            sys.executable,
            str(ROOT / "tools/build-wasm-demos.py"),
            "--work-dir", str(WORK / mode),
            "--target-dir", str(target_dir),
            "--out-js", str(out_js),
            "--app", str(APP),
            "--features", features,
        ],
        cwd=ROOT,
        check=True,
    )
    shutil.copyfile(target_dir / "wasm32-unknown-unknown/release/liuli_wasm_demos.wasm", WORK / (mode + ".wasm"))


if __name__ == "__main__":
    for mode, features in (("routed", "replay-probe"), ("full", "replay-probe,full-rebuild")):
        build(mode, features)
    subprocess.run(["node", str(Path(__file__).with_name("doc-wasm-replay.mjs")), str(WORK)], cwd=ROOT, check=True)
