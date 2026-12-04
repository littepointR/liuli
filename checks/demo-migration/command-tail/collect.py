"""Collect the two U545 CPU replays, then restore and verify the complete flash backup."""
import argparse
import csv
import hashlib
import json
import tarfile
from pathlib import Path
import re
import struct
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULT = HERE.parent / "results"
DATA = ROOT / "target/command-tail"
SERIAL = "004500263232511639353236"


def probe(name, commands):
    config = DATA / f"{name}.cfg"
    config.write_text("\n".join([*commands, "shutdown"]) + "\n")
    prefix = ["openocd", "-f", "interface/stlink.cfg", "-c", f"adapter serial {SERIAL}",
              "-c", "transport select swd", "-f", "target/stm32u5x.cfg", "-c", "adapter speed 8000",
              "-c", "gdb port disabled", "-c", "tcl port disabled", "-c", "telnet port disabled",
              "-c", "init", "-f", str(config)]
    with (DATA / f"openocd-{name}.log").open("w") as out:
        subprocess.run(prefix, stdout=out, stderr=subprocess.STDOUT, timeout=120, check=True)


def install(binary):
    return ["reset halt", f"flash write_image erase {{{binary}}} 0x08000000 bin",
            f"verify_image {{{binary}}} 0x08000000 bin", "reset run"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--backup", required=True, type=Path)
    args = parser.parse_args()
    backup = args.backup.resolve(strict=True)
    assert backup.stat().st_size == 512 * 1024
    expected = [r for r in csv.DictReader((RESULT / "mono-plan-input.csv").open()) if r["case"] == "mono-controls"]
    assert len(expected) == 16
    variants = []
    for name in ["old", "new"]:
        elf = DATA / f"probe-{name}.elf"
        binary = elf.with_suffix(".bin")
        subprocess.run(["arm-none-eabi-objcopy", "-O", "binary", elf, binary], check=True)
        assert len(binary.read_bytes()) <= backup.stat().st_size
        syms = subprocess.check_output(["arm-none-eabi-nm", "-n", elf], text=True)
        addr = {key: int(val, 16) for val, key in re.findall(r"^(\w+) [\w] (\S+)$", syms, re.M)}
        assert all(key in addr for key in ["DONE", "RECORDS", "MOVE_CYCLES"])
        variants.append((name, binary, addr))
    probe("identity", ["halt", "if {([mrw 0xe0044000] & 4095) != 0x455} {error {unexpected family}}",
                       f"verify_image {{{backup}}} 0x08000000 bin", "resume"])
    rows, moves = [], []
    try:
        for name, binary, addr in variants:
            samples = DATA / f"{name}-cycles.bin"
            suffix = DATA / f"{name}-moves.bin"
            stack = DATA / f"{name}-stack.bin"
            words = 31 * 16 * 4
            done = hex(addr["DONE"])
            low, top = addr["__sheap"], addr["_stack_start"]
            probe(name, install(binary) + [
                "sleep 250",
                f"for {{set i 0}} {{$i < 600 && [mrw {done}] == 0}} {{incr i}} {{sleep 100}}",
                "halt", f"if {{[mrw {done}] != 1}} {{error [format {{benchmark halted with status 0x%08x}} [mrw {done}]]}}",
                f"dump_image {{{samples}}} {addr['RECORDS']:#x} {words * 4}",
                f"dump_image {{{suffix}}} {addr['MOVE_CYCLES']:#x} {31 * 8}",
                f"dump_image {{{stack}}} {low:#x} {top-low}"])
            raw = list(struct.iter_unpack("<4I", samples.read_bytes()))
            for i, (cycles, commands, lo, hi) in enumerate(raw):
                run, frame = divmod(i, 16)
                hash64 = f"{(hi<<32)|lo:016x}"
                actual = expected[frame]
                if run == 0:
                    assert hash64 == actual["full_hash"], (name, frame, hash64, actual["full_hash"])
                assert int(actual["commands"]) == commands and cycles > 0, (name, frame, commands)
                rows.append([name, run, actual["time_ms"], cycles, commands, hash64 if not run else ""])
            moves.extend([name, run, a, b] for run, (a,b) in enumerate(struct.iter_unpack("<2I", suffix.read_bytes())))
    finally:
        restored = DATA / "restored.bin"
        probe("restore", install(backup) + ["halt", f"verify_image {{{backup}}} 0x08000000 bin",
                                            f"dump_image {{{restored}}} 0x08000000 {backup.stat().st_size}", "resume"])
        assert backup.read_bytes() == restored.read_bytes()
        print("U545 restored", hashlib.sha256(restored.read_bytes()).hexdigest(), flush=True)
    highwater = {}
    for name, _, _ in variants:
        stack=(DATA / f"{name}-stack.bin").read_bytes()
        first=next(i for i in range(0,len(stack),4) if stack[i:i+4] != b"\xcc"*4)
        assert 0 < first < len(stack)
        highwater[name]=len(stack)-first
    metadata = {"clock_hz":160000000, "stack_peak_bytes":highwater,
                "flash_restored_bytes":backup.stat().st_size,
                "flash_restored_sha256":hashlib.sha256(restored.read_bytes()).hexdigest()}
    (RESULT/"command-tail-board.json").write_text(json.dumps(metadata, indent=2)+"\n")
    with tarfile.open(RESULT / "command-tail-board.tar.gz", "w:gz") as archive:
        for path in [*(DATA.glob("openocd-*.log")), *(DATA.glob("*-cycles.bin")),
                     *(DATA.glob("*-moves.bin")), *(DATA.glob("*-stack.bin")),
                     *(DATA.glob("probe-*.elf"))]:
            archive.add(path,arcname=path.name)
    for suffix, header, data in [
        ("cycles", ["variant","run","time_ms","cycles","commands","frame_fnv64"], rows),
        ("moves", ["variant","run","move_23_cycles","move_276_cycles"], moves),
    ]:
        with (RESULT / f"command-tail-{suffix}.csv").open("w",newline="") as out:
            writer=csv.writer(out)
            writer.writerow(header)
            writer.writerows(data)


if __name__ == "__main__":
    main()
