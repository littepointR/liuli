"""Run RAM-only kernels through SWD, restart the installed image, and compare flash readbacks."""
import argparse
import csv
import hashlib
import json
import re
import struct
import subprocess
from pathlib import Path
from run import BUILD, MODES, RESULTS, SCALES, run, write_csv

CASES = ["visible_brightness", "hidden_rows", "two_sources", "net_zero"]
MAGIC = 0x52545549


def capture(board, serial, modes):
    oled = board == "u545"
    base = 0x20000000 if oled else 0x24000000
    flash_size = 524288 if oled else 2097152
    work = BUILD / f"probe-{board}"
    work.mkdir(parents=True, exist_ok=True)
    logs = RESULTS / board
    logs.mkdir(exist_ok=True)

    def probe(name, commands):
        script = work / ("commands.cfg" if oled else "commands.jlink")
        if oled:
            script.write_text("\n".join(commands + ["shutdown"]) + "\n")
            cmd = ["openocd", "-f", "interface/stlink.cfg", "-c", f"adapter serial {serial}",
                   "-c", "transport select swd", "-f", "target/stm32u5x.cfg",
                   "-c", "stm32u5x.cpu configure -work-area-phys 0x20010000 -work-area-size 2048 -work-area-backup 1",
                   "-c", "adapter speed 4000", "-c", "gdb port disabled",
                   "-c", "tcl port disabled", "-c", "telnet port disabled",
                   "-c", "init", "-f", str(script)]
        else:
            script.write_text("\n".join(["connect", *commands, "exit", ""]))
            cmd = ["JLinkExe", "-USB", serial, "-Device", "STM32H743II", "-If", "SWD",
                   "-Speed", "4000", "-AutoConnect", "0", "-ExitOnError", "1",
                   "-CommandFile", str(script)]
        res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             timeout=80, text=True, errors="replace")
        (logs / f"{name}.log").write_text(res.stdout)
        if res.returncode or re.search(r"^Error:|FAILED|Verification failed", res.stdout, re.M):
            raise RuntimeError(res.stdout[-1700:])
        return res.stdout

    def flash_hash(name):
        dest = work / f"{name}.bin"
        if oled:
            probe(name, ["halt", f"dump_image {dest} 0x08000000 {flash_size}", "resume"])
        else:
            probe(name, ["h", f"savebin {dest},0x08000000,{flash_size:#x}", "g"])
        data = dest.read_bytes()
        assert len(data) == flash_size
        return hashlib.sha256(data).hexdigest()

    idaddr = "0xe0044000" if oled else "0x5c001000"
    identity = probe("identify", [f"echo [format {{TARGET_ID=0x%08x}} [mrw {idaddr}]]"
                                  if oled else f"mem32 {idaddr},1"])
    expected = r"TARGET_ID=0x[0-9a-f]{5}455" if oled else r"5C001000 = [0-9a-f]{5}450"
    if not re.search(expected, identity, re.I):
        raise ValueError("target identity mismatch")
    batch = "" if modes == MODES else "-".join(modes)+"-"
    before = flash_hash(batch+"flash-before")
    rows = []
    peaks = []
    try:
        for scale in SCALES[board]:
            for mode in modes:
                exe = BUILD / f"{board}-{mode}-{scale}-1-0" / "consumer"
                symbols = {line.split()[2]: int(line.split()[0], 16)
                           for line in run(["arm-none-eabi-nm", "-n", exe]).splitlines()
                           if len(line.split()) == 3}
                entry, report = symbols["entry"], symbols["REPORT"]
                assert entry == base and base < report < symbols["__stack_top"] <= base+65536
                binary = work / "kernel.bin"
                run(["arm-none-eabi-objcopy", "-O", "binary", exe, binary])
                assert 0 < binary.stat().st_size < report - base
                raw = work / f"{scale}-{mode}.bin"
                tag = f"{scale}-{mode}"
                if oled:
                    probe(tag, ["reset halt", f"load_image {binary} {base:#x} bin",
                                f"verify_image {binary} {base:#x} bin", f"mww {report:#x} 0",
                                f"resume {entry:#x}",
                                f"set i 0; while {{[mrw {report:#x}] != {MAGIC:#x}}} {{sleep 50; incr i; if {{$i > 800}} {{halt; reg; error {{kernel timeout}}}}}}",
                                "halt", f"dump_image {raw} {report:#x} 508"])
                else:
                    probe(tag, ["r", "h", f"loadbin {binary},{base:#x}",
                                f"verifybin {binary},{base:#x}", f"w4 {report:#x},0",
                                f"SetPC {entry:#x}", "g", "sleep 3000", "h",
                                f"savebin {raw},{report:#x},0x1fc"])
                magic, stack, state, *cycles = struct.unpack("<127I", raw.read_bytes())
                if magic != MAGIC or not all(cycles) or not (0 < stack < 8192):
                    raise ValueError((tag, hex(magic), stack, state, cycles[:4]))
                peaks.append(dict(scale=scale, mode=mode, stack_peak=stack, state_bytes=state,
                                  elf_sha256=hashlib.sha256(exe.read_bytes()).hexdigest()))
                rows.extend(dict(scale=scale, mode=mode, case=CASES[i//31], run=i%31,
                                 commits=64, cycles=c) for i, c in enumerate(cycles))
    finally:
        probe(batch+"restart", ["reset run"] if oled else ["r", "g"])
        after = flash_hash(batch+"flash-after")
        (logs/(batch+"flash.json")).write_text(json.dumps(dict(bytes=flash_size, before=before, after=after),
                                                  indent=2) + "\n")
        if after != before:
            raise ValueError("installed flash readbacks differ")
    for name, current in [("cycles.csv", rows), ("memory.csv", peaks)]:
        path = logs/name
        if path.exists() and modes != MODES:
            with path.open() as f:
                current = [r for r in csv.DictReader(f) if r["mode"] not in modes] + current
        write_csv(f"{board}/{name}", current)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("board", choices=["u545", "h743"])
    p.add_argument("serial")
    p.add_argument("--modes", nargs="+", choices=MODES, default=MODES)
    a = p.parse_args()
    capture(a.board, a.serial, a.modes)
