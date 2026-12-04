"""Run the unattended UI regression suite across apps and board fixtures."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def planned(app, action, features=None, example=None):
    command = [sys.executable, str(ROOT / "tools/build-ui.py"), "--app", str(app / "Cargo.toml"),
               "--offline", "--locked", "--action", action]
    if features:
        command += ["--app-features", features]
    if example:
        command += ["--plan-example", example]
    return [*command, "--", "--release"]


def run_replay_manifest(demo, catalog, screenshots):
    manifest = tomllib.loads((catalog / "replays/manifest.toml").read_text(encoding="utf-8"))
    for entry in manifest.get("headless", []):
        cmd = [*demo]
        if "mode" in entry:
            cmd.append("--" + entry["mode"])
        if "size" in entry:
            cmd.extend(["--size", entry["size"]])
        if screenshots and "screenshots" in entry:
            cmd.extend(["--screenshots", str(screenshots.resolve() / entry["screenshots"])])
        else:
            cmd.append("--headless")
        run(*cmd)
    for entry in manifest.get("replays", []):
        run(*demo, "--size", entry["size"], "--replay", str(catalog / "replays" / entry["trace"]))


def check(screenshots):
    alarms = ROOT / "apps/alarms"
    catalog = ROOT / "apps/widget-demo"
    manifest = str(alarms / "Cargo.toml")
    sim = ROOT / "host/sim/Cargo.toml"
    demo = [*planned(catalog, "run", "desktop,enhanced"), "--bin", "liuli-widget-demo", "--"]
    if screenshots:
        run(*demo, "--studio", "--screenshots", str(screenshots.resolve()))
    else:
        run(*demo, "--studio", "--headless")

    run_replay_manifest(demo, catalog, screenshots)

    run("cargo", "test", "--offline", "--locked", "--release", "--manifest-path",
        str(catalog / "Cargo.toml"), "--features", "desktop", "--test", "composition", "--test", "geometry")
    run("cargo", "test", "--offline", "--locked", "--release", "--manifest-path",
        str(catalog / "Cargo.toml"), "--features", "desktop,enhanced,layer-pool", "--test", "layer_allocations", "--test", "frame_profile", "--test", "effects",
        "--test", "showcase", "--test", "composition", "--test", "geometry")
    run("cargo", "test", "--offline", "--locked", "--release", "--manifest-path", str(sim), "--test", "transform")
    run("cargo", "test", "--offline", "--locked", "--release", "--manifest-path", manifest,
        "--all-features", "--tests")
    run(*planned(alarms, "run", example="diagnostics"), "--example", "diagnostics")
    editor = [*planned(alarms, "run", "enhanced", "editor"), "--example", "editor", "--"]
    run(*editor, str(alarms / "examples/fonts/Arabic.ttf"), str(alarms / "examples/fonts/Devanagari.ttf"), "--headless")
    run(*editor, "--replay", str(ROOT / "docs/hardware/rc1-browser-ime.trace"))
    run(sys.executable, ROOT / "boards/waveshare-s3-amoled/verify-recorded-touch.py")
    print("UI regressions passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screenshots", type=Path, help="save the rendered widget gallery")
    check(parser.parse_args().screenshots)
