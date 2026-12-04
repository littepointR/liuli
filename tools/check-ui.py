"""Run the same unattended UI regressions in a checkout or an extracted SDK."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def planned(app, action, features=None, example=None):
    command = [sys.executable, str(ROOT/"tools/build-ui.py"), "--app", str(app/"Cargo.toml"),
               "--offline", "--locked", "--action", action]
    if features:
        command += ["--app-features", features]
    if example:
        command += ["--plan-example", example]
    return [*command, "--", "--release"]


def check(screenshots):
    packaged = (ROOT / "vendor").is_dir() and (ROOT / "liuli-alarms").is_dir()
    alarms = ROOT / ("liuli-alarms" if packaged else "apps/alarms")
    catalog = ROOT / ("liuli-widget-demo" if packaged else "apps/widget-demo")
    manifest = str(alarms / "Cargo.toml")
    sim = next((ROOT / "vendor").glob("liuli-sim-*/Cargo.toml")) if packaged else ROOT / "host/sim/Cargo.toml"
    if packaged:
        exe = ".exe" if os.name == "nt" else ""
        demo = [str(ROOT / "tools/bin" / ("liuli-widget-demo" + exe))]
    else:
        demo = [*planned(catalog, "run", "desktop,enhanced"), "--bin", "liuli-widget-demo", "--"]
    if screenshots:
        run(*demo, "--studio", "--screenshots", str(screenshots.resolve()))
    else:
        run(*demo, "--studio", "--headless")

    landscape = ["--screenshots", str(screenshots.resolve() / "fk743m2")] if screenshots else ["--headless"]
    run(*demo, "--studio", "--size", "800x480", *landscape)
    run(*demo, "--size", "240x536", "--headless")
    run(*demo, "--showcase", *landscape)
    for size, trace in (("800x480", "landscape-widgets.trace"), ("240x536", "portrait-widgets.trace"),
                        ("240x536", "portrait-catalog.trace"), ("240x536", "portrait-composition.trace"),
                        ("800x480", "landscape-strip-fling.trace"), ("800x480", "landscape-composition.trace"),
                        ("800x480", "landscape-focus-shapes.trace")):
        run(*demo, "--size", size, "--replay", str(catalog / "replays" / trace))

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
    run(*editor, str(alarms/"examples/fonts/Arabic.ttf"), str(alarms/"examples/fonts/Devanagari.ttf"), "--headless")
    run(*editor, "--replay", str(ROOT/"docs/hardware/rc1-browser-ime.trace"))
    run(sys.executable, ROOT / "boards/waveshare-s3-amoled/verify-recorded-touch.py")
    print("UI regressions passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screenshots", type=Path, help="save the rendered widget gallery")
    check(parser.parse_args().screenshots)
