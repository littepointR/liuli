"""Replay the production OLED loop on Cortex-M33 using a simulated B1 and SSD1306 transport."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tomllib

HERE = Path(__file__).resolve().parent
BOARD = HERE.parents[1]
TARGET = "thumbv8m.main-none-eabi"


def build(source, machine, out, motion, steps):
    out.mkdir(parents=True, exist_ok=True)
    memory = (source / "oled-memory.x").read_text()
    for region, address in [("FLASH", machine["memory"]["code"]), ("RAM", machine["memory"]["ram"])]:
        memory, count = re.subn(rf"({region}\s*:\s*ORIGIN\s*=\s*)0x[\da-fA-F]+",
                                lambda m: f"{m[1]}{address:#x}", memory)
        assert count == 1
    link_map = out / "oled-memory.x"
    link_map.write_text(memory)
    cmd = ["cargo", "build", "--release", "--locked", "--offline", "--bin", "oled",
           "--manifest-path", source / "Cargo.toml", "--target", TARGET, "--target-dir", out / "cargo"]
    if not motion:
        cmd.append("--no-default-features")
    if steps:
        cmd += ["--features", "diagnostics"]
    subprocess.run(cmd, check=True, env={**os.environ, "LIULI_OLED_REPLAY_MEMORY": str(link_map)})
    elf = out / ("stepped.elf" if steps else "replay.elf")
    shutil.copyfile(out / "cargo" / TARGET / "release/oled", elf)
    return elf


def samples(reference, steps, retry):
    records, names = [], []
    if steps:
        for line in (reference / "motion-replay.txt").read_text().splitlines():
            time, down, name = line.split()
            records.append((int(time), int(down), 1))
            names.append(name)
    else:
        now = 0
        records.append((now, 0, 2 if retry else 0))
        for line in (reference / "b1-replay.txt").read_text().splitlines():
            duration, name = line.split()
            duration = int(duration)
            for elapsed in range(0, duration + 1201, 4):
                now += 4
                records.append((now, int(elapsed < duration), 0))
            records[-1] = (now, 0, 1)
            names.append(name)
        records.append((records[-1][0] + 32, 0, 1))
        names.append(names[-1])
    return records, names


def replay(elf, machine, reference, out, steps, retry=False):
    out.mkdir(exist_ok=True)
    records, names = samples(reference, steps, retry)
    (out / "input.bin").write_bytes(b"".join(struct.pack("<III", *row) for row in records))
    subprocess.run(["qemu-system-arm", "-M", machine["chip"]["machine"], "-display", "none",
                    "-monitor", "none", "-serial", "none", "-icount", "shift=2,align=off,sleep=off",
                    "-semihosting-config", "enable=on,target=native", "-kernel", elf],
                   cwd=out, check=True, timeout=90)
    stream = (out / "output.bin").read_bytes()
    panel = bytearray(1024)
    frames, ticks = [], []
    pos = count = aborts = 0
    unused = stack = None
    checks = [(row[0], name) for row, name in zip((r for r in records if r[2] & 1), names, strict=True)]
    while pos < len(stream):
        tag, page, column, size = stream[pos:pos+4]
        pos += 4
        if tag == 1:
            assert page < 8 and 0 < size <= 128 - column and pos + size <= len(stream)
            panel[page * 128 + column:page * 128 + column + size] = stream[pos:pos+size]
            pos += size
            count += size
        elif tag == 2:
            time, = struct.unpack_from("<I", stream, pos)
            pos += 4
            expected_time, name = checks[len(frames)]
            assert time == expected_time and panel == (reference / name).read_bytes(), (time, name)
            frames.append(dict(ms=time, frame=name, sha256=hashlib.sha256(panel).hexdigest(), bytes=count))
            count = 0
        elif tag == 3:
            unused, stack = struct.unpack_from("<II", stream, pos)
            pos += 8
            assert pos == len(stream)
        elif tag == 4:
            aborts += 1
        elif tag == 5:
            value, = struct.unpack_from("<I", stream, pos)
            ticks.append(value)
            pos += 4
        else:
            raise ValueError(f"invalid transport record {tag}")
    assert len(frames) == len(checks) and len(ticks) == len(records)
    assert aborts == int(retry) and unused and stack
    if not steps:
        assert frames[-1]["bytes"] == 0
    budget = re.search(r"RAM\s*:\s*ORIGIN\s*=\s*0x[0-9a-fA-F]+,\s*LENGTH\s*=\s*(\d+)K",
                       (elf.parent / "oled-memory.x").read_text())
    assert budget
    ram = int(budget[1]) * 1024
    static = ram - stack - unused
    assert 2 * len(panel) <= static < ram
    ticks.sort()
    report = dict(frames=frames, aborted=aborts, static_region=static, observed_ram=static + stack,
                  stack_used=stack, stack_free=unused,
                  tick_samples=len(ticks), virtual_systick={f"p{p}": ticks[math.ceil(p/100*len(ticks))-1]
                                                           for p in [50, 95, 100]})
    (out / "result.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"{out.name}: {len(frames)} checkpoints, stack used {stack} B, free {unused} B", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=BOARD, help="board package of the version under test")
    parser.add_argument("--reference", type=Path, required=True, help="directory of frozen u545-check-{motion,still}")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    machine = tomllib.loads((BOARD.parent / "mps2-an505/board.toml").read_text())
    for motion in [True, False]:
        name = "motion" if motion else "still"
        out = args.out.resolve() / name
        ref = args.reference.resolve() / f"u545-check-{name}"
        elf = build(args.source.resolve(), machine, out, motion, False)
        replay(elf, machine, ref, out / "settled", False)
        replay(elf, machine, ref, out / "retry", False, True)
        elf = build(args.source.resolve(), machine, out, motion, True)
        replay(elf, machine, ref, out / "interrupted", True)


if __name__ == "__main__":
    main()
