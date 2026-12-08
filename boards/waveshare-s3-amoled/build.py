"""Build the Waveshare firmware using an exported ESP-IDF environment and the esp Rust toolchain."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

BOARD = Path(__file__).resolve().parent
TARGET = "xtensa-esp32s3-none-elf"
PLANNER = BOARD.parents[1] / "tools/build-ui.py"


def resolve_package_manifest(board_manifest, package_names, features=(), offline=False):
    cmd = ["cargo", "metadata", "--format-version=1", "--manifest-path", str(board_manifest)]
    if offline:
        cmd.append("--offline")
    if features:
        cmd.extend(["--features", ",".join(features)])
    meta = json.loads(subprocess.check_output(cmd, text=True))
    by_name = {pkg["name"]: Path(pkg["manifest_path"]) for pkg in meta["packages"]}
    for name in package_names:
        if name in by_name:
            return by_name[name]
    raise RuntimeError(f"none of {package_names} found in cargo metadata")

def main():
    parser = argparse.ArgumentParser()
    profiles = ("basic", "enhanced", "benchmark", "sleep-benchmark", "widget-demo")
    parser.add_argument("--profile", choices=profiles, default="basic")
    parser.add_argument("--lvgl-widgets", action="store_true", help="build the native Profile, Analytics and Shop application")
    parser.add_argument("--band-height", type=int, choices=range(1, 33), metavar="1..32")
    parser.add_argument("--out", type=Path, default=BOARD.parents[1] / "target" / "s3")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--rust-only", action="store_true")
    parser.add_argument("--effects-benchmark",action="store_true",help="exercise the widget demo with a fixed clock and report on-board timings")
    parser.add_argument("--trace-input", action="store_true", help="stream accepted inputs and clock advances over the debug serial port")
    parser.add_argument("--replay-trace", type=Path, help="run a liuli-trace 1 showcase touch fixture and log on-board frame timings")
    parser.add_argument("--replay-check-pixels", action="store_true", help="mirror submitted bands and checksum each move and checkpoint")
    parser.add_argument("--menu-replay", action="store_true", help="replay the portrait gallery menu fixture on the real LCD")
    parser.add_argument("--diagnostics", action="store_true", help="collect frame, bus, and heap metrics")
    parser.add_argument("--touch-irq", type=int, metavar="GPIO", help="wired FT3168 interrupt input")
    parser.add_argument("--touch-poll-ms", type=int, default=10)
    parser.add_argument("--layer-memory", choices=["default", "contiguous", "blocks"], default="default",
                        help="configure retained layer storage across both frame generations")
    parser.add_argument("--layer-block-bytes", type=int, default=16384, help="pixel block size in bytes")
    parser.add_argument("--accel", choices=["software", "auto", "required"], default="auto",
                        help="select acceleration for RGB565 bulk uploads (H743) or blending (S3)")
    args = parser.parse_args()
    if args.lvgl_widgets and args.profile not in ("basic", "enhanced"):
        parser.error("--lvgl-widgets requires --profile basic or enhanced")
    if args.profile == "basic" and args.layer_memory != "default":
        parser.error("layer storage requires an enhanced profile")
    if not 2 <= args.layer_block_bytes <= 65536 or args.layer_block_bytes & (args.layer_block_bytes - 1):
        parser.error("layer block size must be a power of two from 2 to 65536")
    if args.accel == "required" and args.profile == "basic":
        parser.error("required accelerated blending needs the enhanced renderer")
    if args.accel != "auto" and (args.profile in ("benchmark","sleep-benchmark") or args.effects_benchmark):
        parser.error("A/B benchmark profiles explicitly exercise both kernels")
    if not 1 <= args.touch_poll_ms <= 1000 or args.touch_irq is not None and not 0 <= args.touch_irq <= 48:
        parser.error("touch poll interval must be 1..1000 ms and GPIO must be 0..48")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    components = "core" if args.profile == "basic" else "core,alloc"
    command = ["cargo", "+esp", "build", "-Zbuild-std=" + components, "--locked",
               "--target", TARGET, "--release", "--ignore-rust-version", "--target-dir", str(out / "rust")]
    features = [] if args.profile == "basic" else [args.profile]
    if args.profile == "basic" or args.accel=="software":
        command.append("--no-default-features")
    if args.layer_memory != "default":
        features.append("layer-blocks" if args.layer_memory == "blocks" else "layer-budget")
    if args.accel != "auto":
        features.append(args.accel + "-accel")
    if args.lvgl_widgets:
        features.append("lvgl-widgets")
    replay = args.menu_replay or args.replay_trace is not None
    diagnostics = args.diagnostics or args.effects_benchmark or replay or args.profile in ("benchmark", "sleep-benchmark")
    if args.menu_replay and args.profile != "widget-demo":
        parser.error("--menu-replay requires --profile widget-demo")
    if replay:
        if (args.profile != "widget-demo" and not args.lvgl_widgets) or args.effects_benchmark:
            parser.error("replay requires --profile widget-demo or --lvgl-widgets")
        features.append("frame-replay" if args.lvgl_widgets else "menu-replay")
    if args.replay_check_pixels:
        if not replay or args.profile == "basic":
            parser.error("--replay-check-pixels requires a replay with PSRAM (enhanced or widget-demo)")
        features.append("panel-scanout")
    if args.diagnostics:
        features.append("diagnostics")
    if args.effects_benchmark:
        if args.profile != "widget-demo":
            parser.error("--effects-benchmark requires --profile widget-demo")
        features.append("effects-benchmark")
    if args.trace_input:
        features.append("input-trace")
    if features:
        command.extend(["--features", ",".join(features)])
    if args.offline:
        command.append("--offline")
    env = os.environ.copy()
    env["LIULI_LAYER_BLOCK_BYTES"] = str(args.layer_block_bytes)
    if args.band_height is not None:
        env["LIULI_S3_BAND_HEIGHT"] = str(args.band_height)
    if args.replay_trace:
        env["LIULI_REPLAY_TRACE"] = str(args.replay_trace.resolve(strict=True))
    env.setdefault('LIULI_METRICS', '1' if diagnostics else '0')
    env.setdefault('LIULI_DMA', '0')
    rust_manifest = BOARD / "rust/Cargo.toml"
    planner_args = []
    if args.lvgl_widgets:
        app = resolve_package_manifest(rust_manifest, ("liuli-lvgl-widgets",), ("lvgl-widgets",), offline=args.offline)
    elif args.profile == "widget-demo":
        app = resolve_package_manifest(rust_manifest, ("liuli-widget-demo",), ("widget-demo",), offline=args.offline)
        view = "studio" if args.effects_benchmark else "showcase"
        planner_args = ["--app-features", "enhanced", "--plan-arg", view,
                        "--plan-arg", "240", "--plan-arg", "536"]
    else:
        app = resolve_package_manifest(rust_manifest, ("liuli-alarms", "device-ui"), offline=args.offline)
    plan = subprocess.check_output([sys.executable, str(PLANNER), "--app", str(app),
                                    "--firmware", str(rust_manifest), "--plan-only", "--plan-aux", *planner_args,
                                    *(["--offline"] if args.offline else [])], text=True)
    plan_lines = plan.splitlines()
    _, nodes, depth, slots = plan_lines[0].split()
    env.update(LIULI_PLANNED="1", LIULI_MAX_NODES=nodes, LIULI_MAX_DEPTH=depth, LIULI_TEXT_SLOTS_LIMIT=slots)
    for extra in plan_lines[1:]:
        if extra.startswith("liuli-aux-v1 "):
            for tok in extra.split()[1:]:
                if "=" in tok:
                    k, v = tok.split("=", 1)
                    env.setdefault("LIULI_" + k, v)
    if args.profile == "widget-demo":
        for name, budget in [("MAX_COMMANDS", 512), ("MAX_DAMAGE", 16), ("MAX_TEXT_BYTES", 2048),
                             ("MAX_ANIMATIONS", 12), ("MAX_SPARKLINES", 4), ("MAX_LAYOUT_EXTRAS", 16)]:
            env.setdefault("LIULI_" + name, str(budget))
    print(f"UI storage: {nodes} nodes, {depth} levels, {slots} text slots", flush=True)
    subprocess.run(command, cwd=BOARD/"rust", env=env, check=True)
    if args.rust_only:
        return
    idf = Path(os.environ["IDF_PATH"]) / "tools/idf.py"
    build = out / "idf"
    library = out / "rust" / TARGET / "release/libliuli_s3_runtime.a"
    subprocess.run([sys.executable, str(idf), "-C", str(BOARD), "-B", str(build),
                    "-DSDKCONFIG=" + (build/"sdkconfig").as_posix(),
                    "-DLIULI_DIAGNOSTICS=" + ("ON" if diagnostics else "OFF"),
                    f"-DLIULI_TOUCH_IRQ={args.touch_irq if args.touch_irq is not None else -1}",
                    f"-DLIULI_TOUCH_POLL_MS={args.touch_poll_ms}",
                    "-DLIULI_SOFTWARE_BLEND=" + ("ON" if args.accel=="software" or args.profile=="basic" else "OFF"),
                    "-DLIULI_RUNTIME=" + library.as_posix(), "build"], check=True)

if __name__ == "__main__":
    main()
