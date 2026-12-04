"""Build one variant with identical capacity and release settings per board."""
import argparse
import os
import shutil
import subprocess

from prepare import SRC, WORK

TARGETS = {"u545": "thumbv8m.main-none-eabi", "h743": "thumbv7em-none-eabihf"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("board", choices=["host", *TARGETS])
    parser.add_argument("mode", choices=list("abc"))
    parser.add_argument("passname", choices=["timing", "counts", "production"])
    args = parser.parse_args()
    target = TARGETS.get(args.board)
    diagnostics = args.passname != "production"
    nodes = 40 if args.board == "u545" else 100
    capacity = dict(
        PLANNED=1, MAX_NODES=nodes, MAX_DEPTH=10, TEXT_SLOTS_LIMIT=32,
        MAX_COMMANDS=nodes + 100, MAX_TEXT_BYTES=192, MAX_MODALS=0,
        MAX_ANIMATIONS=2, MAX_EFFECTS=0, MAX_SPARKLINES=1, MAX_LAYOUT_EXTRAS=2,
        MAX_PART_STYLES=2, MASKS=0, SHADOWS=0, PATHS=0, BITMAPS=0, VECTORS=0,
        MAX_CUSTOM_CHILDREN=4, USED_NODE_KINDS=4095, METRICS=int(diagnostics), DMA=0,
    )
    dest = WORK / "build" / args.board
    dest.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env.update({f"LIULI_{key}": str(value) for key, value in capacity.items()})
    flags = ["-Aunexpected_cfgs", "-Aunused", "--cfg", "update_" + args.mode]
    features = []
    if args.passname == "counts":
        flags += ["--cfg", "abc_counts"]
    if args.board == "u545":
        env["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "s"
        flags += ["--cfg", "oled"]
        features.append("liuli/mono")
    if args.board == "h743":
        features.append("st-hal")
    if diagnostics:
        features.append("diagnostics")
        if args.board == "h743":
            features.append("frame-profile")
    env.update(RUSTFLAGS=" ".join(flags), CARGO_TARGET_DIR=str(dest), CARGO_INCREMENTAL="0")
    cmd = ["cargo", "build", "--locked", "--offline", "--release",
           "--manifest-path", str(SRC / "checks/local-update/Cargo.toml")]
    if target:
        cmd += ["--target", target]
    if features:
        cmd += ["--features", ",".join(features)]
    subprocess.run(cmd, env=env, check=True)
    elf = dest / (target or "") / "release/local-update"
    shutil.copy2(elf, WORK / f"{args.board}-{args.mode}-{args.passname}")


if __name__ == "__main__":
    main()
