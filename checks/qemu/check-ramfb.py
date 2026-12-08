"""Read QEMU's RV32/RV64 display surface after full and dirty application updates."""
import argparse
import hashlib
import json
import struct
import subprocess
import tempfile
from pathlib import Path

from support import CHECKS, DEMOS, FIRMWARE_BOARDS, ROOT, build, check_cpuid, fixtures, png_rows, read_frames, screendump


RAMFB_BOARDS = fixtures("ramfb")


def capture(name, firmware, directory):
    board = FIRMWARE_BOARDS[name]
    args = [board.emulator, *board.boot(name, firmware), "-device", "ramfb", "-display", "none",
            "-monitor", "stdio", "-serial", "none", "-semihosting-config", "enable=on,target=native"]
    ppm = screendump(args, directory)
    check_cpuid(directory, name)
    return ppm


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/ramfb")
    parser.add_argument("--board", choices=[*RAMFB_BOARDS, *(c["platform"] for c in RAMFB_BOARDS.values())])
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    app, feature, plan = DEMOS["settings"]
    trace = (CHECKS / "traces/brightness.trace").read_text().splitlines()
    reports = []
    for board, config in RAMFB_BOARDS.items():
        name = config["platform"]
        if args.board and args.board not in (board, name):
            continue
        fmt = config["screen"]["format"]
        scanout = {"RGB888": "ramfb", "XRGB8888": "ramfb-xrgb"}[fmt]
        reference, elf = build(app, feature + "," + scanout, plan, ROOT / "target/qemu/cargo/settings",
                               args.offline, board)
        for shot in ("initial", "adjusted", "idle"):
            end = next(i for i, op in enumerate(trace) if op.endswith("shot "+shot))
            with tempfile.TemporaryDirectory() as tmp:
                work = Path(tmp)
                (work / "input.txt").write_text("settings\n" + "\n".join(trace[:end+1]) + "\n")
                subprocess.run([reference], cwd=work, check=True, timeout=30)
                frame = list(read_frames((work / "frames.bin").read_bytes()))[-1]
                (work / "frames.bin").unlink()
                ppm = capture(board, elf, work)
            w, h, raw = frame[2], frame[3], frame[-1]
            if [w, h] != config["screen"]["size"]:
                raise ValueError(f"{board}: unexpected framebuffer size {w}x{h}")
            header = f"P6\n{w} {h}\n255\n".encode()
            if not ppm.startswith(header):
                raise ValueError(f"{name}/{shot}: bad display dimensions {ppm[:20]!r}")
            # Reference conversion from the independently rebuilt RGB565 image.
            def rgb(word):
                r, g, b = word >> 11, (word >> 5) & 63, word & 31
                return bytes((r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2))
            expected = b"".join(rgb(v) for v, in struct.iter_unpack("<H", raw))
            got = ppm[len(header):]
            if got != expected:
                pixel = next((i // 3 for i, (a,b) in enumerate(zip(got, expected)) if a != b), -1)
                raise ValueError(f"{name}/{shot}: RGB mismatch at pixel {pixel}")
            rows = [b"\0" + got[y*w*3:(y+1)*w*3] for y in range(h)]
            (args.out / f"{name}-{shot}.png").write_bytes(png_rows(w, h, 2, rows))
            reports.append(dict(machine=name, shot=shot, width=w, height=h, format=fmt,
                                rgb_sha256=hashlib.sha256(got).hexdigest()))
        if not (reports[-3]["rgb_sha256"] != reports[-2]["rgb_sha256"] == reports[-1]["rgb_sha256"]):
            raise ValueError(f"{name}: expected changed scanout followed by identical idle scanout")
    (args.out / "result.json").write_text(json.dumps(reports, indent=2) + "\n")


if __name__ == "__main__":
    main()
