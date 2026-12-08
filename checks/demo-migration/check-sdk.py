"""Check the published crates, version-only starter and Web fixtures outside the workspace."""
import argparse
import csv
import hashlib
import json
import os
import re
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
RESULTS = Path(__file__).resolve().parent / "results"
CACHE = ROOT / "target/demo-migration-sdk"


def run(command, cwd, env=None, **kwargs):
    return subprocess.run(command, cwd=cwd, env=env, check=True, **kwargs)


def prepare():
    cache = CACHE / "pack"
    env = dict(os.environ, CARGO_TARGET_DIR=str(cache))
    run(["cargo", "package", "--workspace", "--no-verify", "--allow-dirty", "--locked", "--offline"], ROOT, env)
    stage = Path(tempfile.mkdtemp(prefix="liuli-sdk-")).resolve()
    vendor = stage / "vendor"
    run(["cargo", "vendor", "--locked", "--offline", "--versioned-dirs", vendor], ROOT)
    unpack = runpy.run_path(str(ROOT / "checks/package-sdk.py"))["unpack_crate"]
    packages = []
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    for member in workspace["members"]:
        pkg = tomllib.loads((ROOT / member / "Cargo.toml").read_text())["package"]
        name = pkg["name"]
        version = workspace["package"]["version"]
        archive = cache / "package" / f"{name}-{version}.crate"
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        unpack(archive, vendor, digest)
        with tarfile.open(archive) as tar:
            for entry in tar:
                path = Path(entry.name).relative_to(archive.stem)
                if entry.isfile() and (path.suffix == ".rs" or path.name == "Cargo.toml.orig"):
                    src = ROOT / member / ("Cargo.toml" if path.name == "Cargo.toml.orig" else path)
                    assert src.read_bytes() == tar.extractfile(entry).read(), src
        packages.append((name, digest))
    with (stage / "archives.csv").open("w", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(["crate", "sha256"])
        writer.writerows(sorted(packages))
    cfg = stage / ".cargo"
    cfg.mkdir()
    (cfg / "config.toml").write_text('[source.crates-io]\nreplace-with="sdk"\n[source.sdk]\ndirectory="vendor"\n')
    tools = stage / "tools"
    tools.mkdir()
    shutil.copy2(ROOT / "tools/build-ui.py", tools)
    shutil.copy2(next(vendor.glob("liuli-web-*/canvas.mjs")), tools / "liuli-web.mjs")
    product = next(vendor.glob("liuli-alarms-*"))
    shutil.copytree(product, stage / "liuli-alarms")
    shutil.copytree(ROOT / "templates/device-ui", stage / "device-ui", ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    app_manifest = stage / "device-ui/Cargo.toml"
    app_manifest.write_text(
        re.sub(r'\s*path\s*=\s*"\.\./\.\./(?:crates|host)/[^"]+",?', "", app_manifest.read_text())
    )
    shutil.copytree(product / "assets", stage / "device-ui/assets", dirs_exist_ok=True)
    shutil.copytree(ROOT / "checks/web-host/consumer", stage / "web-alarms", ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    consumer = stage / "capacity-consumer"
    shutil.copytree(ROOT / "checks/capacity-consumer", consumer, ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    for manifest in consumer.rglob("Cargo.toml"):
        manifest.write_text(re.sub(r', path = "(?:\.\./)+crates/(?:liuli|widgets)"', "", manifest.read_text()))
    return stage


def template(stage):
    app = stage / "device-ui"
    env = dict(os.environ, CARGO_HOME=str(stage / "empty-cargo-home"), CARGO_TARGET_DIR=str(stage / "build"),
               CARGO_NET_OFFLINE="true", RUST_MIN_STACK="33554432")
    cli = [sys.executable, stage / "tools/build-ui.py", "--app", app / "Cargo.toml", "--locked", "--offline"]
    run(["cargo", "generate-lockfile", "--offline"], app, env)
    metadata = run(["cargo", "metadata", "--format-version=1", "--offline"], app, env, capture_output=True)
    assert all(Path(pkg["manifest_path"]).is_relative_to(stage) for pkg in json.loads(metadata.stdout)["packages"])
    run([*cli, "--plan-only", "--plan-aux"], stage, env)
    run([*cli, "--action", "test", "--", "--release", "--example", "preview"], stage, env)
    run([*cli, "--action", "run", "--", "--release", "--example", "preview", "--", "--headless"], stage, env)
    run([*cli, "--", "--release", "--lib", "--target", "thumbv7em-none-eabihf"], stage, env)
    consumer = stage / "capacity-consumer"
    run(["cargo", "generate-lockfile", "--offline"], consumer, env)
    run(["cargo", "test", "--locked", "--offline", "--release", "--features", "liuli/host-testing",
         "--tests"], consumer, env)
    run(["cargo", "test", "--locked", "--offline", "--release", "--features",
         "liuli/host-testing,liuli/scene-planner,part-fills", "--test", "page_dsl"], consumer, env)
    # Exercise the shipped regression tests as an ordinary version-only consumer.
    widgets = next((stage / "vendor").glob("liuli-widgets-*"))
    version = tomllib.loads((widgets / "Cargo.toml").read_text())["package"]["version"]
    regressions = stage / "widget-regressions"
    tests = regressions / "tests"
    tests.mkdir(parents=True, exist_ok=True)
    for name in ["slider_readout.rs", "selected_table.rs"]:
        shutil.copy2(widgets / "tests" / name, tests / name)
    shutil.copytree(widgets / "tests/assets", tests / "assets", dirs_exist_ok=True)
    (regressions / "Cargo.toml").write_text(f'''[workspace]
[package]
name = "widget-public-regressions"
version = "0.0.0"
edition = "2024"
[features]
default = ["interactive-overlays", "output-routing"]
interactive-overlays = ["widget-behaviors", "liuli-widgets/interactive-overlays"]
widget-behaviors = ["liuli-widgets/widget-behaviors"]
output-routing = ["liuli-widgets/output-routing"]
[dependencies]
liuli = {{ version = "={version}", features = ["host-testing", "misc-fixed", "output-routing"] }}
liuli-widgets = "={version}"
liuli-sim = {{ version = "={version}", default-features = false }}
''')
    run(["cargo", "test", "--release", "--offline", "--tests"], regressions, env)
    assert not (stage / "empty-cargo-home/registry/cache").exists()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", help="also replay the native and Web hosts in headless Chromium")
    parser.add_argument("--results", type=Path, default=RESULTS, help="directory for the verified package digests")
    parser.add_argument("--stage", type=Path, help="reuse a previously prepared SDK")
    parser.add_argument("--prepare-only", action="store_true")
    args = parser.parse_args()
    stage = args.stage.resolve() if args.stage else prepare()
    print(f"SDK: {stage}", flush=True)
    if not args.prepare_only:
        template(stage)
        if args.browser:
            run([sys.executable, ROOT / "checks/web-host/check.py", "--sdk", stage, "--browser", args.browser], stage)
        args.results.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(stage / "archives.csv", args.results / "sdk-archives.csv")
