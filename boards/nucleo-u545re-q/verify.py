"""Replay a B1 cycle over ST-LINK and compare every acknowledged OLED frame buffer."""
import argparse
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import time


def flash_segments(elf):
    """Return the ELF32 load ranges actually programmed into the U545 flash."""
    data = elf.read_bytes()
    if data[:6] != b"\x7fELF\x01\x01":
        raise ValueError("expected a little-endian ELF32 firmware")
    offset, = struct.unpack_from("<I", data, 28)
    stride, count = struct.unpack_from("<HH", data, 42)
    segments = []
    for i in range(count):
        kind, start, _, address, size, _, _, _ = struct.unpack_from("<8I", data, offset + i * stride)
        if kind == 1 and size:
            if not (0x08000000 <= address < address + size <= 0x08080000 and start + size <= len(data)):
                raise ValueError("invalid U545 flash load segment")
            segments.append((address, data[start:start + size]))
    if not segments:
        raise ValueError("no flash segments in ELF")
    return segments


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", default="STM32_Programmer_CLI")
    p.add_argument("--serial", required=True)
    p.add_argument("--elf", type=Path, required=True)
    p.add_argument("--reference", type=Path, required=True)
    args = p.parse_args()
    symbols = subprocess.check_output(["llvm-nm", "-n", str(args.elf)], text=True)
    addresses = {name: int(value, 16) for value, name in
                 re.findall(r"^([\da-fA-F]+) [BbDd] (OLED_(?:PULSE_MS|PAGES|STATUS))$", symbols, re.M)}
    if len(addresses) != 3:
        p.error("--elf must be the diagnostics firmware")

    def probe(*ops):
        cmd = [args.cli, "-c", "port=SWD", "sn=" + args.serial, "mode=HOTPLUG", *ops]
        result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=30)
        log = result.stdout.decode(errors="replace")
        if result.returncode or not re.search(r"Board\s*:\s*NUCLEO-U545RE-Q\b", log):
            raise RuntimeError(log)

    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        actual = root / "flash.bin"
        segments = flash_segments(args.elf)
        base = min(address for address, _ in segments)
        end = max(address + len(data) for address, data in segments)
        probe("-halt", "-u", hex(base), str(end - base), str(actual), "-run")
        flash = actual.read_bytes()
        for address, data in segments:
            if flash[address - base:address - base + len(data)] != data:
                raise ValueError(f"board firmware differs from the diagnostics ELF at segment {address:#010x}")
        probe("-rst")
        try:
            previous_seq = None
            for step, line in enumerate((args.reference / "b1-replay.txt").read_text().splitlines()):
                duration_text, name = line.split()
                duration = int(duration_text)
                if step:
                    # CubeProgrammer interprets -w32 data as hexadecimal.
                    probe("-halt", "-w32", hex(addresses["OLED_PULSE_MS"]), hex(duration), "-run")
                    # SWD snapshots halt SysTick. Let the complete pulse and
                    # debounced release run at board speed before sampling it.
                    time.sleep(duration / 1000 + .25)
                frame = root / "frame.bin"
                status = root / "status.bin"
                deadline = time.monotonic() + 6
                while time.monotonic() < deadline:
                    time.sleep(.2)
                    probe("-halt", "-u", hex(addresses["OLED_STATUS"]), "4", str(status),
                          "-u", hex(addresses["OLED_PAGES"]), "1024", str(frame), "-run")
                    word = int.from_bytes(status.read_bytes(), "little")
                    address = (word >> 8) & 0xff
                    if word >> 16 == 0x5545 and address in (0x3c, 0x3d) and word & 255 != previous_seq:
                        previous_seq = word & 255
                        break
                else:
                    raise RuntimeError(f"no completed frame for {name} (status {word:#010x})")
                reference = (args.reference / name).read_bytes()
                if len(reference) != 1024 or reference != frame.read_bytes():
                    raise ValueError(f"{name} pixel mismatch")
                print(f"{name}: B1 {duration} ms, I2C {address:#04x}, all 8192 pixels match")
        finally:
            probe("-rst")


if __name__ == "__main__":
    main()
