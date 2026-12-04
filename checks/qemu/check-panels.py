"""Check QEMU I²C, SPI, DMA-backed CLCD and Virtio GPU scanout against guest UI pixels."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import time

from support import CHECKS, CONFIGS, ROOT, fixtures, png_rows


# Crop coordinates are in the source application's original framebuffer.
CASES = [(case["name"], name, config["screen"]["backend"], case["source"], case["shot"],
          *case["crop"], case["bits_per_pixel"])
         for name, config in fixtures("panel").items() for case in config["screen"]["cases"]]


def load_pixels(directory, demo, shot, left, top, width, height):
    report = json.loads((directory / demo / "result.json").read_text())
    record, = [f for f in report["frames"] if f["name"] == shot]
    raw = (directory / demo / (shot + ".raw")).read_bytes()
    if hashlib.sha256(raw).hexdigest() != record["sha256"]:
        raise ValueError(f"{demo}/{shot}: invalid source capture")
    w, h = record["size"]
    if left + width > w or top + height > h:
        raise ValueError("crop exceeds source")
    if record["format"] == "ssd1306-pages":
        return [65535 if raw[(y // 8) * w + x] & (1 << (y % 8)) else 0
                for y in range(top, top + height) for x in range(left, left + width)]
    return [word for y in range(top, top + height)
            for (word,) in struct.iter_unpack("<H", raw[2*(y*w+left):2*(y*w+left+width)])]


def expected_scanout(pixels, width, height, bits):
    scale = 4 if bits <= 4 else 1  # QEMU magnifies the Stellaris OLED surfaces.
    rows = []
    for y in range(height):
        row = bytearray()
        for p in pixels[y * width:(y + 1) * width]:
            rgb = ((p >> 11) * 8, ((p >> 5) & 63) * 4, (p & 31) * 8)
            if bits <= 4:
                level = sum(a*b for a, b in zip(rgb, (77, 150, 29))) // 256
                gray = (255 if level >= 128 else 0) if bits == 1 else 17 * (level // 16)
                rgb = (gray, gray, gray)
            elif bits == 8:
                r, g, b = rgb
                rgb = (round((r >> 5) * 31 / 7) * 8, round((g >> 5) * 31 / 7) * 8,
                       round((b >> 6) * 31 / 3) * 8)
            row += bytes(rgb) * scale
        rows.extend([bytes(row)] * scale)
    return width * scale, height * scale, b"".join(rows)


def firmware(board, directory):
    config = CONFIGS[board]
    board_type = config["screen"]["backend"]
    elf = directory / (board_type + ".elf")
    sources = CHECKS / "panels"
    cpu = config["chip"]["cpu"]
    application_core = cpu.startswith("cortex-a")
    options = [f'-Wl,--defsym,program_base={config["memory"]["code"]}',
               f'-DINPUT={config["memory"]["input_address"]}u']
    if application_core:
        options.append("-Wl,-e,start")
    options.extend(["-I", sources, f'-DSTACK_TOP={config["memory"]["stack_top"]}'])
    subprocess.run(["arm-none-eabi-gcc", "-mcpu=" + cpu, "-marm" if application_core else "-mthumb",
                    "-std=c11", "-Os", "-Wall", "-Wextra", "-Werror", "-ffreestanding", "-nostdlib",
                    *options, "-T", sources / "link.ld", "-Wl,--build-id=none",
                    sources / "panel.c", ROOT / "boards" / board / config["screen"]["firmware"], "-o", elf], check=True)
    return elf


def capture(config, elf, work, rgb565, width, height, bits):
    machine = config["chip"]["machine"]
    gpu = config["screen"]["backend"] == "GPU"
    color = bits >= 8
    (work / "source.bin").write_bytes(struct.pack("<III", width, height, bits)
                                      + struct.pack(f"<{len(rgb565)}H", *rgb565))
    boot = {"loader": ["-device", f"loader,file={elf},cpu-num=0"],
            "kernel": ["-kernel", str(elf)]}[config["chip"]["boot_via"]]
    boot += ["-cpu", config["chip"]["cpu"], *config["peripherals"].get("qemu_args", [])]
    input_address = config["memory"]["input_address"]
    cmd = ["qemu-system-arm", "-M", machine, "-display", "none", "-audio", "none",
           "-serial", "none", "-monitor", "stdio", "-semihosting-config", "enable=on,target=native",
           "-device", f"loader,file=source.bin,addr={input_address},force-raw=on", *boot]
    with (work / "qemu.log").open("w") as log, subprocess.Popen(cmd, cwd=work, stdin=subprocess.PIPE,
                                                               stdout=log, stderr=log) as proc:
        try:
            deadline = time.monotonic() + 15
            while not (work / "done.bin").exists() or (work / "done.bin").stat().st_size < 12:
                if proc.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(f"{machine}: guest failed to finish: {(work/'qemu.log').read_text()[-900:]}")
                time.sleep(0.02)
            error, transfers, copied = struct.unpack("<III", (work / "done.bin").read_bytes())
            if error or (color and (copied != width * height * bits // 8 or not transfers)) or (gpu and transfers != 5):
                raise RuntimeError(f"{machine}: guest error={error}, {transfers} completions, {copied} bytes")
            proc.communicate(b"screendump screen.ppm\nquit\n", timeout=10)
            if proc.returncode:
                raise RuntimeError(f"{machine}: QEMU exited {proc.returncode}")
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    header, dimensions, maximum, rgb = (work / "screen.ppm").read_bytes().split(b"\n", 3)
    if (header, maximum) != (b"P6", b"255"):
        raise ValueError("invalid QEMU screendump")
    w, h = map(int, dimensions.split())
    return (w, h, rgb), transfers, copied


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", type=Path, default=ROOT / "target/qemu-matrix")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/panels")
    parser.add_argument("--case", action="append", choices=[c[0] for c in CASES])
    args = parser.parse_args()
    cases = [case for case in CASES if not args.case or case[0] in args.case]
    args.out.mkdir(parents=True, exist_ok=True)
    reports = []
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        elfs = {}
        for board in dict.fromkeys(c[1] for c in cases):
            build_dir = root / board
            build_dir.mkdir()
            elfs[board] = firmware(board, build_dir)
        for name, machine, kind, demo, shot, x, y, w, h, bits in cases:
            work = root / name
            work.mkdir()
            pixels = load_pixels(args.frames, demo, shot, x, y, w, h)
            expected = expected_scanout(pixels, w, h, bits)
            seen, transfers, copied = capture(CONFIGS[machine], elfs[machine], work, pixels, w, h, bits)
            if seen[:2] != expected[:2] or len(seen[2]) != len(expected[2]):
                raise RuntimeError(f"{name}: unexpected scanout dimensions {seen[:2]}")
            if seen[2] != expected[2]:
                i = next(i for i, (a,b) in enumerate(zip(seen[2],expected[2])) if a != b)
                raise RuntimeError(f"{name}: byte {i}, got {seen[2][i:i+6].hex()}, expected {expected[2][i:i+6].hex()}")
            sw, sh, rgb = seen
            colors = len({rgb[i:i+3] for i in range(0,len(rgb),3)})
            if colors < (2 if bits == 1 else 8):
                raise RuntimeError(f"{name}: inadequate color coverage ({colors})")
            rows = [b"\0" + rgb[i:i+3*sw] for i in range(0,len(rgb),3*sw)]
            (args.out / (name + ".png")).write_bytes(png_rows(sw, sh, 2, rows))
            work_counts = (dict(gpu_commands=transfers, upload_bytes=copied) if kind == "GPU" else
                           dict(dma_transfers=transfers, dma_bytes=copied))
            reports.append(dict(case=name, machine=CONFIGS[machine]["chip"]["machine"], source=f"{demo}/{shot}", crop=[x,y,w,h],
                                bits=bits, scanout=[sw,sh], colors=colors, **work_counts,
                                rgb_sha256=hashlib.sha256(rgb).hexdigest()))
            print(f"{name}: {w}x{h}, {colors} colors, {work_counts}", flush=True)
    (args.out / "result.json").write_text(json.dumps(reports, indent=2) + "\n")


if __name__ == "__main__":
    main()
