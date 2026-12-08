"""Build an FK743M2-IIT6 Widget Demo from the checkout or the extracted offline SDK."""
import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import sys
import subprocess

BOARD = Path(__file__).resolve().parent
TARGET = "thumbv7em-none-eabihf"
FLASH = 0x08000000
FLASH_SIZE = 2 * 1024 * 1024


def resolve_package_manifest(board_manifest, package_name, features, offline=False):
    cmd = ["cargo", "metadata", "--format-version=1", "--manifest-path", str(board_manifest)]
    if offline:
        cmd.append("--offline")
    if features:
        cmd.extend(["--no-default-features", "--features", ",".join(features)])
    meta = json.loads(subprocess.check_output(cmd, text=True))
    for pkg in meta["packages"]:
        if pkg["name"] == package_name:
            return Path(pkg["manifest_path"])
    raise RuntimeError(f"package {package_name} not found in cargo metadata")


def binary(elf):
    if elf[:7] != b"\x7fELF\x01\x01\x01" or struct.unpack_from("<H", elf, 18)[0] != 40:
        raise ValueError("expected little-endian ELF32 for ARM")
    phoff = struct.unpack_from("<I", elf, 28)[0]
    step, count = struct.unpack_from("<HH", elf, 42)
    segments = []
    for i in range(count):
        kind, offset, _, address, size, _, _, _ = struct.unpack_from("<8I", elf, phoff + i * step)
        if kind != 1 or size == 0:
            continue
        if not FLASH <= address < address + size <= FLASH + FLASH_SIZE or offset + size > len(elf):
            raise ValueError("loadable data outside internal flash or truncated ELF")
        segments.append((address - FLASH, elf[offset:offset + size]))
    image = bytearray()
    for offset, data in sorted(segments):
        if offset < len(image):
            raise ValueError("overlapping load segments")
        image.extend(b"\xff" * (offset - len(image)))
        image.extend(data)
    stack, reset = struct.unpack_from("<II", image)
    if stack != 0x20020000 or reset & 1 != 1 or not FLASH <= reset - 1 < FLASH + len(image):
        raise ValueError("invalid reset vectors")
    return image


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=["basic", "enhanced"], default="enhanced")
    parser.add_argument("--backend", choices=["st-hal", "embassy"], default="st-hal")
    parser.add_argument("--diagnostics", action="store_true", help="enable the SWD input and screenshot mailbox")
    parser.add_argument("--touch-irq", action="store_true", help="wait for the GT911 INT edge on PG3")
    parser.add_argument("--touch-poll-ms", type=int, default=4)
    parser.add_argument("--band-height", type=int, choices=range(1, 33), default=32, metavar="1..32")
    ui = parser.add_mutually_exclusive_group()
    ui.add_argument("--showcase", dest="app", action="store_const", const="showcase", default="showcase")
    ui.add_argument("--studio", dest="app", action="store_const", const="studio", help="build the Spool recorder example")
    ui.add_argument("--lvgl-widgets", dest="app", action="store_const", const="lvgl-widgets",
                    help="build the native Profile, Analytics and Shop application")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--replay-trace", type=Path, help="build a self-timed SWD frame profiling fixture")
    parser.add_argument("--layer-memory", choices=["default", "contiguous", "blocks"], default="default",
                        help="configure retained layer storage across both frame generations")
    parser.add_argument("--layer-block-bytes", type=int, default=16384, help="pixel block size in bytes")
    parser.add_argument("--accel", choices=["software", "auto", "required"], default="auto",
                        help="select acceleration for RGB565 bulk uploads (H743) or blending (S3)")
    args = parser.parse_args()
    if args.profile == "basic" and args.layer_memory != "default":
        parser.error("layer storage requires an enhanced profile")
    if not 2 <= args.layer_block_bytes <= 65536 or args.layer_block_bytes & (args.layer_block_bytes - 1):
        parser.error("layer block size must be a power of two from 2 to 65536")
    out = args.out.resolve()
    build = out / "cargo"
    cmd = ["cargo", "build", "--locked", "--release", "--target", TARGET, "--target-dir", str(build)]
    if args.offline:
        cmd.append("--offline")
    if not 1 <= args.touch_poll_ms <= 1000:
        parser.error('--touch-poll-ms must be 1..1000')
    features = [args.backend]
    if args.layer_memory != "default":
        features.append("layer-blocks" if args.layer_memory == "blocks" else "layer-budget")
    if args.accel != "auto":
        features.append(args.accel + "-accel")
    if args.touch_irq:
        features.append('touch-irq')
    if args.diagnostics or args.replay_trace:
        features.append("diagnostics")
    if args.replay_trace:
        features.append("frame-replay")
    if args.profile == "enhanced":
        features.append("enhanced")
    if args.app != "studio":
        features.append(args.app)
    cmd.extend(["--no-default-features", "--features", ",".join(features)])
    env = dict(os.environ, FK743_TOUCH_POLL_MS=str(args.touch_poll_ms), FK743_BAND_HEIGHT=str(args.band_height))
    if args.replay_trace:
        env["FK743_REPLAY_TRACE"] = str(args.replay_trace.resolve(strict=True))
    env["LIULI_LAYER_BLOCK_BYTES"] = str(args.layer_block_bytes)
    env.setdefault("LIULI_METRICS", "1" if args.diagnostics or args.replay_trace else "0")
    env.setdefault("LIULI_DMA", "0")
    root = BOARD.parents[1]
    pkg_name = "liuli-lvgl-widgets" if args.app == "lvgl-widgets" else "liuli-widget-demo"
    meta_features = [args.backend, "lvgl-widgets" if args.app == "lvgl-widgets" else "showcase"]
    app = resolve_package_manifest(BOARD / "Cargo.toml", pkg_name, meta_features, offline=args.offline)
    planner = [sys.executable, str(root / "tools/build-ui.py"), "--plan-only", "--plan-aux",
               "--app", str(app), "--firmware", str(BOARD / "Cargo.toml")]
    if any((parent / "Cargo.lock").is_file() for parent in (app.parent, *app.parents)):
        planner.append("--locked")
    if args.app != "lvgl-widgets":
        planner.extend(["--plan-arg", args.app, "--plan-arg", "800", "--plan-arg", "480"])
        if args.profile == "enhanced":
            planner.extend(["--app-features", "enhanced"])
    if args.offline:
        planner.append("--offline")
    plan_lines = subprocess.check_output(planner, text=True).splitlines()
    _, nodes, depth, slots = plan_lines[0].split()
    env.update(LIULI_PLANNED="1", LIULI_MAX_NODES=nodes, LIULI_MAX_DEPTH=depth, LIULI_TEXT_SLOTS_LIMIT=slots)
    for extra in plan_lines[1:]:
        if extra.startswith("liuli-aux-v1 "):
            for tok in extra.split()[1:]:
                if "=" in tok:
                    k, v = tok.split("=", 1)
                    env.setdefault("LIULI_" + k, v)
    if args.app == "showcase":
        # Paint/formatting budgets are independent of the retained tree.
        for name, budget in [("MAX_COMMANDS",512),("MAX_DAMAGE",16),("MAX_TEXT_BYTES",2048),
                             ("MAX_ANIMATIONS",12),("MAX_SPARKLINES",4),("MAX_LAYOUT_EXTRAS",16)]:
            env.setdefault("LIULI_" + name, str(budget))
    print(f"UI storage: {nodes} nodes, {depth} levels, {slots} text slots", flush=True)
    subprocess.run(cmd, cwd=BOARD, env=env, check=True)
    elf = build / TARGET / "release/liuli-fk743m2"
    image = binary(elf.read_bytes())
    name = "lvgl-widgets" if args.app == "lvgl-widgets" else "widget-demo"
    shutil.copyfile(elf, out / (name + ".elf"))
    binary_path = out / (name + ".bin")
    binary_path.write_bytes(image)
    print(f"{binary_path} ({len(image)} bytes at {FLASH:#010x})")


if __name__ == "__main__":
    main()
