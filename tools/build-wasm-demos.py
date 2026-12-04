#!/usr/bin/env python3
"""Compile real liuli scenes via host/web (`liuli-web`) to offline WASM for interactive docs."""
from __future__ import annotations

import argparse
import base64
import os
import shutil
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "apps" / "manual-demo"
OUT_JS = ROOT / "docs" / "assets" / "liuli-wasm.js"
SCRATCH_DEFAULT = ROOT / "target" / "wasm-demos-scratch"
WORK_DIR = Path(os.environ.get("LIULI_WASM_WORKDIR", SCRATCH_DEFAULT / "wasm-demos"))
TARGET_DIR = Path(os.environ.get("LIULI_WASM_TARGET", SCRATCH_DEFAULT / "wasm-target"))


def ensure_offline_vendor(vendor_dir: Path, work_dir: Path, cargo_home_tmp: Path, lockfile: Path) -> None:
    """Create a sandbox-writable Cargo vendor tree from Cargo.lock cached crates."""
    import json
    import tarfile

    vendor_dir.mkdir(parents=True, exist_ok=True)
    orig_cargo_home = Path(os.environ.get("CARGO_HOME") or (Path.home() / ".cargo"))
    reg_roots = [p for p in (orig_cargo_home / "registry" / "src").glob("*") if p.is_dir()]
    cache_roots = [p for p in (orig_cargo_home / "registry" / "cache").glob("*") if p.is_dir()]
    lock_data = tomllib.loads(lockfile.read_text(encoding="utf-8"))
    for pkg in lock_data.get("package", []):
        csum = pkg.get("checksum")
        if not csum:
            continue
        dirname = f"{pkg['name']}-{pkg['version']}"
        dst_pkg = vendor_dir / dirname
        if (dst_pkg / ".cargo-checksum.json").is_file():
            continue
        copied = False
        for rr in reg_roots:
            cand = rr / dirname
            if cand.is_dir():
                if dst_pkg.exists():
                    shutil.rmtree(dst_pkg)
                shutil.copytree(cand, dst_pkg)
                copied = True
                break
        if not copied:
            for cr in cache_roots:
                tgz = cr / f"{dirname}.crate"
                if tgz.is_file():
                    if dst_pkg.exists():
                        shutil.rmtree(dst_pkg)
                    with tarfile.open(tgz, "r:gz") as tf:
                        tf.extractall(vendor_dir)
                    copied = True
                    break
        if copied and dst_pkg.is_dir():
            (dst_pkg / ".cargo-checksum.json").write_text(
                json.dumps({"package": csum, "files": {}}), encoding="utf-8"
            )

    vendor_posix = vendor_dir.as_posix()
    cfg_txt = (
        f'[source.crates-io]\nreplace-with = "vendored-sources"\n\n'
        f'[source.vendored-sources]\ndirectory = "{vendor_posix}"\n'
    )
    cargo_home_tmp.mkdir(parents=True, exist_ok=True)
    (cargo_home_tmp / "config.toml").write_text(cfg_txt, encoding="utf-8", newline="\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="run host `cargo check --offline` on the documentation application without wasm32",
    )
    parser.add_argument("--work-dir", type=Path, default=WORK_DIR, help="scratch Cargo work directory")
    parser.add_argument("--target-dir", type=Path, default=TARGET_DIR, help="Cargo target directory")
    parser.add_argument("--out-js", type=Path, default=OUT_JS, help="output JS bundle path")
    parser.add_argument("--app", type=Path, default=APP, help="documentation WASM crate directory")
    parser.add_argument("--features", default="", help="comma-separated Cargo features to enable")
    args = parser.parse_args()

    work_dir = args.work_dir.resolve()
    target_dir = args.target_dir.resolve()
    out_js = args.out_js.resolve()
    app = args.app.resolve()

    cargo_cfg = app / ".cargo/config.toml"
    if not cargo_cfg.is_file():
        cargo_cfg = APP / ".cargo/config.toml"

    work_dir.mkdir(parents=True, exist_ok=True)
    target_dir.mkdir(parents=True, exist_ok=True)

    vendor_dir = target_dir.parent / "wasm-vendor"
    cargo_home_tmp = target_dir.parent / "wasm-cargo-home"
    ensure_offline_vendor(vendor_dir, work_dir, cargo_home_tmp, app / "Cargo.lock")

    manifest = app / "Cargo.toml"

    env = os.environ.copy()
    env["CARGO_HOME"] = str(cargo_home_tmp)
    env["CARGO_TARGET_DIR"] = str(target_dir)
    if args.check:
        cmd = [
            "cargo",
            "check",
            "--manifest-path",
            str(manifest),
            "--config", str(cargo_cfg),
            "--locked", "--offline",
        ]
        if args.features:
            cmd.extend(["--features", args.features])
        print("Checking documentation scenes in", app)
        res = subprocess.run(cmd, cwd=str(work_dir), env=env)
        return res.returncode

    cmd = [
        "cargo",
        "build",
        "--manifest-path",
        str(manifest),
        "--target",
        "wasm32-unknown-unknown",
        "--release",
        "--config", str(cargo_cfg),
        "--locked", "--offline",
    ]
    if args.features:
        cmd.extend(["--features", args.features])
    print("Building documentation WASM in", app)
    res = subprocess.run(cmd, cwd=str(work_dir), env=env)
    if res.returncode != 0:
        return res.returncode

    wasm_path = target_dir / "wasm32-unknown-unknown" / "release" / "liuli_wasm_demos.wasm"
    if not wasm_path.is_file():
        print(f"error: expected wasm output at {wasm_path}")
        return 1

    wasm_bytes = wasm_path.read_bytes()
    b64 = base64.b64encode(wasm_bytes).decode("ascii")
    out_js.parent.mkdir(parents=True, exist_ok=True)
    out_js.write_text(f'window.LIULI_WASM_B64 = "{b64}";\n', encoding="utf-8", newline="\n")
    print(f"Wrote {out_js} ({len(wasm_bytes):,} B wasm -> {len(b64) + 28:,} B JS)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
