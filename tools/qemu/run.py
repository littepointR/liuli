"""Build application firmware, replay raw input and compare every captured pixel."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

from profiles import CONFIGS, DEFAULT_MACHINE, MACHINES
from runner import DEMOS, ROOT, build, compare_checkpoints, default_trace, demo_plan_args, run_demo


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", choices=tuple(DEMOS), action="append", help="run one or more demos (default: all)")
    parser.add_argument("--trace", type=Path, help="liuli-trace 1 file with shot records, for a single --demo")
    parser.add_argument("--size", choices=("96x16", "320x240", "240x536", "800x480", "480x480", "1024x600"),
                        help="panel dimensions for Mono or LVGL")
    parser.add_argument("--offline", action="store_true", help="use Cargo's local dependency cache")
    parser.add_argument("--check-live", action="store_true", help="compare a persistent board session with batch captures")
    parser.add_argument("--live", action="store_true", help="serve one persistent interactive QEMU display on loopback")
    parser.add_argument("--port", type=int, default=0, help="live HTTP port (default: automatically assigned)")
    parser.add_argument("--open", action="store_true", help="open the live display in the default browser")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu/frames")
    parser.add_argument("--qemu", help="override the board emulator executable")
    parser.add_argument("--machine", choices=MACHINES, default=DEFAULT_MACHINE)
    parser.add_argument("--raw", action="store_true", help="also export the guest panel bytes for controller replay")
    parser.add_argument("--baseline", type=Path, help="compare with a previous replay output directory")
    parser.add_argument("--helium", action="store_true", help="use M55 vector instructions for opaque RGB565 fills")
    args = parser.parse_args()
    if args.baseline and args.baseline.resolve() == args.out.resolve():
        parser.error("--baseline and --out must be different directories")
    if args.helium and not CONFIGS[args.machine]["peripherals"].get("helium"):
        parser.error("--helium requires mps3-an547")
    modes = CONFIGS[args.machine]["screen"]["modes"]
    demos = args.demo or (["lvgl"] if args.live and "lvgl" in modes else list(modes))
    if any(demo not in modes for demo in demos):
        parser.error(f"{args.machine} supports the workloads {list(modes)}")
    if args.live and (len(demos) != 1 or args.trace or args.check_live):
        parser.error("--live accepts one demo and live input")
    if not args.live and (args.port or args.open):
        parser.error("--port and --open apply to --live")
    if not 0 <= args.port <= 65535:
        parser.error("invalid TCP port")
    if args.trace and len(demos) != 1:
        parser.error("--trace requires one --demo")
    if args.size and (demos != (["mono"] if args.size == "96x16" else ["lvgl"])
                      or (args.size != "320x240" and not (args.trace or args.live))):
        parser.error("--size requires a matching demo and trace or live mode")
    qemu = shutil.which(args.qemu or MACHINES[args.machine].emulator)
    if not qemu:
        parser.error("install the selected board emulator or pass --qemu")
    version = subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]
    target = ROOT / "target/qemu/cargo"
    report = []
    for demo in dict.fromkeys(demos):
        app, feature, _ = DEMOS[demo]
        size = args.size or modes[demo]
        plan = demo_plan_args(demo, args.machine, size)
        if demo == "mono" and size == "96x16":
            feature = "mono-strip"
        elif demo == "lvgl" and size == "480x480":
            feature = "lvgl-square"
        elif demo == "lvgl" and size == "1024x600":
            feature = "lvgl-wide"
        elif demo == "lvgl" and size == "240x536":
            feature = "lvgl-portrait"
        elif demo == "lvgl" and size == "800x480":
            feature = "lvgl-landscape"
        # Each application plan produces a distinct executable, including the two
        # views sharing the settings dependency. Concurrent runs can use different plans.
        build_dir = target / ("widget" if demo == "menu" else demo)
        if args.size and args.size != "320x240":
            build_dir = target / feature
        if args.helium:
            feature += ",helium"
        binaries = build(app, feature, plan, build_dir, args.offline, args.machine)
        if args.live:
            from live import serve
            return serve(qemu, binaries[1], demo, args.port, args.open, args.machine)
        trace = args.trace or default_trace(demo)
        out_dir = args.out / demo if args.machine == DEFAULT_MACHINE else args.out / args.machine / demo
        result = run_demo(qemu, demo, trace, binaries, out_dir, not args.trace, args.machine, raw=args.raw)
        if args.baseline:
            relative = out_dir.relative_to(args.out)
            previous = json.loads((args.baseline / relative / "result.json").read_text())
            if previous["qemu"] != version:
                raise ValueError(f"{relative}: QEMU version changed")
            compare_checkpoints(previous, result, relative)
        if any(frame["size"] != list(map(int, size.split("x"))) for frame in result["frames"]):
            raise ValueError(f"{args.machine}/{demo}: captured size differs from configured {size}")
        if args.check_live:
            from live import verify
            verify(qemu, binaries[1], demo, trace, out_dir, not args.trace, args.machine)
        report.append(result)
        (out_dir / "result.json").write_text(json.dumps(
            {"machine": args.machine, "qemu": version, **result}, indent=2) + "\n")
    print(f"PASSED {len(report)} demos, {sum(len(r['frames']) for r in report)} pixel-exact {args.machine} captures")


if __name__ == "__main__":
    main()
