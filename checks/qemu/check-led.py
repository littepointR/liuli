"""Check the nRF51 GPIO row waveform and each STM32L475 DM163 display row."""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

from support import CHECKS, ROOT, fixtures, png_rows, screendump


LED_BOARDS = fixtures("led")
load_pixels = importlib.import_module("check-panels").load_pixels


def firmware(work, board, config):
    elf = work / "led.elf"
    (work / "pixels.S").write_text('.section .rodata,"a"\n.balign 2\n.global pixels\npixels: .incbin "pixels.bin"\n')
    subprocess.run(["arm-none-eabi-gcc", "-mcpu=" + config["chip"]["cpu"],
                    "-mthumb", "-ffreestanding", "-Os", "-nostdlib", "-Wall", "-Wextra", "-Werror",
                    "-I", CHECKS / "panels", f'-DSTACK_TOP={config["memory"]["ram"] + config["memory"]["ram_bytes"]}u',
                    f'-Wl,--defsym,program_base={config["memory"]["code"]}', "-T", CHECKS / "panels/link.ld",
                    ROOT / "boards" / board / config["screen"]["firmware"], "pixels.S", "-o", elf], check=True, cwd=work)
    return ["qemu-system-arm", "-M", config["chip"]["machine"], "-display", "none", "-kernel", elf, "-semihosting-config",
            "enable=on,target=native"]


def microbit(work, frames, out, board, config):
    screen = config["screen"]
    reports = []
    for shot in screen["shots"]:
        pixels = load_pixels(frames, screen["source"], shot, *screen["origin"], *screen["size"])
        (work / "pixels.bin").write_bytes(struct.pack("<25H", *pixels))
        command = firmware(work, board, config)
        uart = out / f"microbit-{shot}.uart"
        subprocess.run([*command, "-monitor", "none", "-serial", f"file:{uart.resolve()}",
                        "-icount", "shift=2,sleep=off"], cwd=work, check=True, timeout=15)
        cpuid, direction, *rows, timer = struct.unpack("<6I", uart.read_bytes())
        if cpuid >> 24 != 0x41 or (cpuid >> 4) & 0xfff != 0xc20 or direction != 0xfff0 or timer == 0:
            raise ValueError(f"nRF51 register readback failed: {cpuid:#x}, {direction:#x}, timer {timer}")
        # Physical XY-to-row/column inverse of the v1 board wiring.
        lit = []
        for i in range(25):
            row, col = ((2, 6-i) if i < 7 else (1, 15-i) if i < 16 else
                        (0, 24-i) if i < 20 else (0, i-20))
            lit.append(int(not (rows[row] & (1 << (4+col)))))
        for row, pins in enumerate(rows):
            if pins >> 13 != 1 << row or pins & 15:
                raise ValueError("invalid nRF51 GPIO multiplex row")
        expected = [int((p>>11)*616 + ((p>>5)&63)*600 + (p&31)*232 >= 32768) for p in pixels]
        if lit != expected or len(set(lit)) != 2:
            raise ValueError(f"micro:bit {shot}: physical GPIO scan diverged")
        reports.append(dict(board="microbit", shot=shot, size=[5,5], cpuid=hex(cpuid),
                            gpio_rows=rows, timer_us_virtual=timer, pixels=lit))
    if reports[0]["pixels"] == reports[1]["pixels"]:
        raise ValueError("micro:bit input did not change the display")
    return reports


def dm163(work, frames, out, board, config):
    screen = config["screen"]
    pixels = load_pixels(frames, screen["source"], screen["shots"][0], *screen["origin"], *screen["size"])
    logical = bytearray()
    hashes = []
    for row in range(8):
        directory = work / str(row)
        directory.mkdir()
        (directory / "pixels.bin").write_bytes(struct.pack("<65H", *pixels, row))
        command = firmware(directory, board, config)
        ppm = screendump([*command, "-monitor", "stdio", "-serial", "none"], directory)
        header = b"P6\n800 800\n255\n"
        if not ppm.startswith(header):
            raise ValueError(f"DM163 missing 800x800 display surface: {ppm[:20]!r}")
        rgb = bytearray()
        for p in pixels[row*8:row*8+8]:
            rgb.extend((c * 63 // 64 for c in ((p>>11)*8, ((p>>5)&63)*4, (p&31)*8)))
        band = b"".join(rgb[x:x+3]*100 for x in range(0,24,3)) * 100
        expected = bytes(row*240000) + band + bytes((7-row)*240000)
        got = ppm[len(header):]
        if got != expected:
            i = next(i for i,(a,b) in enumerate(zip(got,expected)) if a!=b)
            raise ValueError(f"DM163 row {row}, pixel {i//3}, got {got[i:i+6].hex()} expected {expected[i:i+6].hex()}")
        hashes.append(hashlib.sha256(got).hexdigest())
        logical.extend(rgb)
    (out / "dm163.png").write_bytes(png_rows(8,8,2,[b"\0"+logical[y:y+24] for y in range(0,192,24)]))
    return [dict(board="b-l475e-iot01a", controller="DM163", size=[8,8], row_rgb_sha256=hashes)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--board", choices=LED_BOARDS)
    parser.add_argument("--frames", type=Path, default=ROOT / "target/qemu-matrix")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/led")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    reports = []
    for name, config in LED_BOARDS.items():
        method = {"microbit": microbit, "dm163": dm163}[config["screen"]["backend"]]
        if args.board in (name, None):
            with TemporaryDirectory() as tmp:
                reports.extend(method(Path(tmp), args.frames, args.out, name, config))
    (args.out / "result.json").write_text(json.dumps(reports, indent=2) + "\n")


if __name__ == "__main__":
    main()
