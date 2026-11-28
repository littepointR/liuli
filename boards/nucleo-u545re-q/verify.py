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


def stack_watermark(probe, addresses, dest):
    low, top = addresses["__sheap"], addresses["_stack_start"]
    probe("-halt", "-u", hex(low), str(top-low), str(dest), "-run")
    stack = dest.read_bytes()
    if len(stack) != top-low:
        raise ValueError("short stack snapshot")
    untouched = next((i for i in range(0, len(stack), 4) if stack[i:i+4] != b"\xcc"*4), len(stack))
    if untouched == 0:
        raise ValueError("stack reached the static storage boundary")
    print(f"stack high-water {len(stack)-untouched} B, untouched margin {untouched} B")


def production_replay(probe, addresses, root, reference):
    # U545, non-secure GPIOC. Keep PC13 configured as input throughout. An internal
    # weak pull applies the level to the real GPIO input, with no firmware hooks.
    gpio = 0x42020800
    time.sleep(.25)
    snapshot = root / "gpio.bin"
    probe("-halt", "-u", hex(gpio), "20", str(snapshot), "-run")
    mode, _, _, pulls, inputs = struct.unpack("<5I", snapshot.read_bytes())
    if (mode >> 26) & 3 or (pulls >> 26) & 3 != 2 or inputs & (1 << 13):
        raise ValueError("expected idle PC13 input with pull-down")
    up = (pulls & ~(3 << 26)) | (1 << 26)
    for line in (reference / "b1-replay.txt").read_text().splitlines():
        ms, name = line.split()
        if int(ms):
            probe("-halt", "-w32", hex(gpio+12), hex(up), "-run")
            time.sleep(int(ms)/1000)
            probe("-halt", "-w32", hex(gpio+12), hex(pulls), "-run")
        expected = (reference / name).read_bytes()
        deadline = time.monotonic()+5
        while time.monotonic()<deadline:
            time.sleep(.2)
            probe("-halt", "-u", hex(addresses["OLED_PAGES"]), "1024", str(snapshot), "-run")
            if len(expected) == 1024 and snapshot.read_bytes() == expected:
                break
        else:
            raise ValueError(f"production GPIO replay pixel mismatch at {name}")
        print(f"production {name}: PC13 input, all 8192 pixels match")
    stack_watermark(probe, addresses, root/"stack.bin")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", default="STM32_Programmer_CLI")
    p.add_argument("--serial", required=True)
    p.add_argument("--elf", type=Path, required=True)
    p.add_argument("--reference", type=Path, required=True)
    p.add_argument("--production", action="store_true", help="replay PC13 via weak internal pulls on the normal firmware")
    args = p.parse_args()
    symbols = subprocess.check_output(["llvm-nm", "-n", "--demangle", str(args.elf)], text=True)
    addresses = {name: int(value, 16) for value, name in
                 re.findall(r"^([\da-fA-F]+) [ABbDd] (OLED_\w+|__sheap|_stack_start)$", symbols, re.M)}
    if args.production:
        pages = re.search(r"^([\da-fA-F]+) [Bb] oled::OLED_PAGES$", symbols, re.M)
        if not pages or "OLED_STEP_ACK" in addresses:
            p.error("--production requires the normal OLED ELF")
        addresses["OLED_PAGES"] = int(pages[1], 16)
    elif "OLED_STEP_ACK" not in addresses:
        p.error("--elf must be the diagnostics firmware")

    def probe(*ops):
        cmd = [args.cli, "-c", "port=SWD", "sn=" + args.serial, "mode=HOTPLUG", "freq=3300", *ops]
        # A transient probe enumeration failure may be retried for reads.
        # Never repeat a pulse write, which could duplicate the input.
        for attempt in range(4):
            result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=30)
            log = result.stdout.decode(errors="replace")
            if not result.returncode and re.search(r"Board\s*:\s*NUCLEO-U545RE-Q\b", log):
                return
            if "-u" not in ops and ("Device name" in log or "Core halted" in log):
                break
            time.sleep(.25)
        raise RuntimeError(f"CubeProgrammer exit {result.returncode}\n{log}")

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
                raise ValueError(f"board firmware differs from the supplied ELF at segment {address:#010x}")
        probe("-rst")
        try:
            if args.production:
                production_replay(probe, addresses, root, args.reference)
                return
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
                    if (word >> 16 == 0x5545 and address in (0x3c, 0x3d) and word & 255 != previous_seq
                            and frame.read_bytes() == (args.reference / name).read_bytes()):
                        previous_seq = word & 255
                        break
                else:
                    raise RuntimeError(f"no completed frame for {name} (status {word:#010x})")
                reference = (args.reference / name).read_bytes()
                if len(reference) != 1024 or reference != frame.read_bytes():
                    raise ValueError(f"{name} pixel mismatch")
                print(f"{name}: B1 {duration} ms, I2C {address:#04x}, all 8192 pixels match")
            for counter in ("OLED_TRANSFER_MS", "OLED_INTERVAL_MS"):
                probe("-halt", "-u", hex(addresses[counter]), "260", str(status), "-run")
                hist = struct.unpack("<65I", status.read_bytes())
                total = sum(hist)
                if not total:
                    raise ValueError(f"no measured frames in {counter}")
                def percentile(percent):
                    return next(i for i in range(len(hist)) if sum(hist[:i+1])*100 >= total*percent)
                print(f"{counter} n={total} P50={percentile(50)} P95={percentile(95)} ms (64=64+)")
            probe("-halt", "-u", hex(addresses["OLED_BYTES"]), "4", str(status), "-run")
            print(f"acknowledged page data: {int.from_bytes(status.read_bytes(), 'little')} bytes")
            probe("-halt", "-u", hex(addresses["OLED_PRESS_MS"]), "12", str(status), "-run")
            count, duration, longest = struct.unpack("<III", status.read_bytes())
            if count != step:
                raise ValueError(f"missing on-press feedback: {count} of {step}")
            print(f"raw B1 down to acknowledged pressed frame n={count} mean={duration/count:.1f} max={longest} ms")
            stack_watermark(probe, addresses, root/"stack.bin")
            # Step once per fixture entry; each acknowledgment includes the panel STOP.
            probe("-rst")
            time.sleep(.25)
            for line in (args.reference / "motion-replay.txt").read_text().splitlines():
                time_ms, pressed, name = line.split()
                step = (1 << 30) | int(pressed) << 31 | int(time_ms)
                probe("-halt", "-w32", hex(addresses["OLED_STEP"]), hex(step), "-run")
                deadline = time.monotonic() + 4
                while time.monotonic() < deadline:
                    time.sleep(.05)
                    probe("-halt", "-u", hex(addresses["OLED_STEP_ACK"]), "4", str(status),
                          "-u", hex(addresses["OLED_PAGES"]), "1024", str(frame), "-run")
                    if int.from_bytes(status.read_bytes(), "little") == step:
                        break
                else:
                    raise ValueError(f"board did not acknowledge {name}")
                if (args.reference / name).read_bytes() != frame.read_bytes():
                    raise ValueError(f"{name} interrupted motion pixel mismatch at {time_ms} ms")
                print(f"{name}: t={time_ms} ms B1={pressed}, all 8192 pixels match")
        finally:
            probe("-rst")


if __name__ == "__main__":
    main()
