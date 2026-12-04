"""Repeat guest-counter measurements with fixed QEMU instruction clock scaling."""
import argparse
import csv
import json
import math
import statistics
import subprocess
from pathlib import Path

from support import CHECKS, CONFIGS, DEMOS, MACHINES, ROOT, build, run_demo


def stats(values):
    ordered = sorted(values)
    return dict(p50=statistics.median(ordered), p95=ordered[math.ceil(.95 * len(ordered)) - 1],
                worst=ordered[-1])


def measure(name, backend, policy, elf, trace, args, writer, expected):
    board = MACHINES[name]
    unit = "guest_instructions" if board.riscv else "virtual_systick_ticks"
    series = {}
    for repetition in range(1, args.repeat + 1):
        result = run_demo(board.emulator, "settings", trace, elf, args.out / name / backend / policy,
                          False, name, performance=True, full_rebuild=(policy == "full"))
        hashes = [frame["sha256"] for frame in result["frames"]]
        initial, adjusted, settled, idle = result["frames"]
        if not (hashes[0] != hashes[1] == hashes[2] == hashes[3]):
            raise ValueError(f"{name}: expected a brightness change followed by stable frames")
        if board.dma and not (initial["dma_pixels"] == initial["pixels"]
                              and 0 < adjusted["dma_pixels"] < initial["pixels"]
                              and adjusted["dma_transfers"] > 0
                              and all(f["dma_pixels"] == f["dma_transfers"] == 0 for f in (settled, idle))):
            raise ValueError(f"{name}: incorrect partial or idle DMA activity")
        if not expected:
            expected.extend(hashes)
        if hashes != expected:
            raise ValueError(f"{name}: raster backend, policy or repetition changed screen contents")
        blocks = result.get("vector_fill_blocks")
        if backend == "helium" and not (blocks and len(blocks) == len(hashes)
                                        and blocks[0] > 0 and blocks[1] > 0 and blocks[-1] == 0):
            raise ValueError(f"{name}: unexpected vector fills between brightness checkpoints: {blocks}")
        for row in result["samples"]:
            d, p = row["dispatch"], row["present"]
            writer.writerow([name, backend, policy, repetition, row["record"], unit, d, p])
            series.setdefault(row["record"], []).append((d, p))
    if not (min(p for _, p in series["first present"]) > max(p for _, p in series["20 kind=adjust&v=2"])
            > max(p for _, p in series["721 shot idle"]) > 0):
        raise ValueError(f"{name}: invalid present counter ordering")
    return dict(machine=name, raster_backend=backend, policy=policy, unit=unit, icount_shift=2,
                repetitions=args.repeat, firmware=result["firmware_sha256"], trace=result["trace_sha256"],
                code_load_bytes=result["code_load_bytes"], static_ram_bytes=result["static_ram_bytes"],
                qemu=subprocess.check_output([board.emulator, "--version"], text=True).splitlines()[0],
                frames=result["frames"], vector_fill_blocks=blocks, records=[
                    dict(record=k, dispatch=stats(d for d, _ in pairs), present=stats(p for _, p in pairs))
                    for k, pairs in series.items()])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    boards = [name for name, board in MACHINES.items() if not board.mono_only]
    parser.add_argument("--machine", action="append", choices=boards)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--repeat", type=int, default=5)
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/performance")
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    args.out.mkdir(parents=True, exist_ok=True)
    trace = CHECKS / "traces/brightness.trace"
    app, feature, plan = DEMOS["settings"]
    totals = []
    with (args.out / "samples.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(["machine", "raster_backend", "policy", "run", "record", "unit", "dispatch", "present"])
        for name in args.machine or boards:
            expected = []
            for backend in (("software", "helium") if CONFIGS[name]["peripherals"].get("helium") else ("software",)):
                features = feature + ",performance" + (",helium" if backend == "helium" else "")
                elf = build(app, features, plan, ROOT / "target/qemu/cargo/settings", args.offline, name)
                for policy in ("local", "full"):
                    totals.append(measure(name, backend, policy, elf, trace, args, writer, expected))
    (args.out / "result.json").write_text(json.dumps(totals, indent=2) + "\n")


if __name__ == "__main__":
    main()
