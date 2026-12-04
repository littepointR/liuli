"""List and run QEMU boards declared in boards/<board>/board.toml."""
import argparse
from pathlib import Path
import subprocess
import sys

from profiles import BOARDS_DIR, CONFIGS, DEFAULT_MACHINE
from runner import DEMOS, ROOT, TOOLS

CHECKS = ROOT / "checks/qemu"


def run(script, *options):
    subprocess.run([sys.executable, script, *options], check=True)


def prepare(source, size, frames, cargo):
    if source == "strip/mono":
        run(TOOLS / "run.py", *cargo, "--demo", "mono", "--size", "96x16", "--trace", CHECKS / "traces/mono-strip.trace",
            "--raw", "--out", frames / "strip")
    elif source.startswith("sizes/"):
        _, machine, demo = source.split("/")
        run(TOOLS / "run.py", *cargo, "--demo", demo, "--machine", machine, "--size", size,
            "--trace", CHECKS / f"traces/lvgl-{size}.trace", "--raw", "--out", frames / "sizes")
    else:
        run(TOOLS / "run.py", *cargo, "--demo", source, "--raw", "--out", frames)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["list", "run", "bench"])
    parser.add_argument("board", nargs="?", choices=CONFIGS, help="defaults to the current board directory")
    parser.add_argument("--demo", choices=DEMOS)
    parser.add_argument("--live", action="store_true")
    parser.add_argument("--helium", action="store_true", help="use the Cortex-M55 vector fill backend")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/sim-boards")
    args = parser.parse_args()
    if args.action == "list":
        for name, config in CONFIGS.items():
            print(f"{name:22} {config['chip']['model']}, {config['screen']['controller']} ({config['runner']})")
        return

    cwd = Path.cwd()
    name = args.board or (cwd.name if cwd.parent == BOARDS_DIR else None)
    if name not in CONFIGS:
        parser.error("supply a board ID or run from its board directory")
    config = CONFIGS[name]
    kind = config["runner"]
    if (args.demo or args.live or args.action == "bench") and kind != "application":
        parser.error("--demo, --live and bench require an application board")
    if args.helium and (args.action != "run" or not config["peripherals"].get("helium")):
        parser.error("--helium requires run on a board with Helium")
    screen = config["screen"]
    out = args.out.resolve() / name
    cargo = ["--offline"] if args.offline else []
    if args.action == "bench":
        if "settings" not in screen["modes"] or args.demo or args.live:
            parser.error("bench requires the board's fixed Settings workload")
        run(CHECKS / "check-performance.py", *cargo, "--machine", name, "--out", out / "performance")
    elif kind == "application":
        demo = args.demo or ("settings" if "settings" in screen["modes"] else next(iter(screen["modes"])))
        run(TOOLS / "run.py", *cargo, "--machine", name, "--demo", demo,
            "--out", out if name == DEFAULT_MACHINE else args.out.resolve(),
            *(["--live"] if args.live else []), *(["--helium"] if args.helium else []))
    elif kind in ("ramfb", "flash", "sensor", "drivers"):
        run(CHECKS / f"check-{kind}.py", *cargo, "--board", name, "--out", out)
        if kind == "drivers":
            run(CHECKS / "wire.py", "--commands", out / "commands.json", "--out", out / "wire.json")
    elif kind == "led":
        prepare(screen["source"], None, out / "frames", cargo)
        run(CHECKS / "check-led.py", "--board", name, "--frames", out / "frames", "--out", out)
    elif kind == "panel":
        sources = {case["source"]: "x".join(map(str, case["crop"][2:])) for case in screen["cases"]}
        for source, size in sources.items():
            prepare(source, size, out / "frames", cargo)
        run(CHECKS / "check-panels.py", "--frames", out / "frames", "--out", out,
            *(arg for case in screen["cases"] for arg in ("--case", case["name"])))
    else:
        parser.error(f"{name}: unknown runner {kind}")


if __name__ == "__main__":
    main()
