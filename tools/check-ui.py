"""Run the same unattended UI regressions in a checkout or an extracted SDK."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]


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


def run_packaged(screenshots):
    alarms = ROOT / "liuli-alarms"
    catalog = ROOT / "liuli-widget-demo"
    manifest = str(alarms / "Cargo.toml")
    sim = next((ROOT / "vendor").glob("liuli-sim-*/Cargo.toml"))
    exe = ".exe" if os.name == "nt" else ""
    demo = [str(ROOT / "tools/bin" / ("liuli-widget-demo" + exe))]
    if screenshots:
        run(*demo, "--studio", "--screenshots", str(screenshots.resolve()))
    else:
        run(*demo, "--studio", "--headless")

    replays = tomllib.loads((catalog / "replays/manifest.toml").read_text(encoding="utf-8"))
    for entry in replays.get("headless", []):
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
    for entry in replays.get("replays", []):
        run(*demo, "--size", entry["size"], "--replay", str(catalog / "replays" / entry["trace"]))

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


def main():
    suite = ROOT / "checks/ui/check-ui.py"
    if suite.is_file():
        run(sys.executable, str(suite), *sys.argv[1:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screenshots", type=Path, help="save the rendered widget gallery")
    run_packaged(parser.parse_args().screenshots)


if __name__ == "__main__":
    main()
