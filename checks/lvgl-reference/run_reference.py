"""Compare the official LVGL Widgets Demo on Cortex-M4 and the native host at three reference sizes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/qemu"))
from runner import firmware_info, png_rows
from profiles import FIRMWARE_BOARDS

BSP = ROOT / "boards/mps2-an386"
BOARD = FIRMWARE_BOARDS[BSP.name]

REV = "80ca777e37a2b176770726a02e07a6fb79ef0b39"
SIZES = ((320, 240), (800, 480), (240, 536))
REF_DIR = ROOT / "checks/lvgl-reference"
INTENTS = [tuple(line.split("\t")) for line in (REF_DIR / "intents.tsv").read_text().splitlines()]


def build(source, directory, extra):
    subprocess.run(["cmake", "-S", source, "-B", directory, "-G", "Ninja",
                    "-DCMAKE_BUILD_TYPE=Release", *extra], check=True)
    subprocess.run(["cmake", "--build", directory, "--target", "widgets-reference", "--parallel", "4"],
                   check=True)


def capture(size, host, firmware, qemu, output):
    width, height = size
    out = output / f"{width}x{height}"
    out.mkdir(parents=True, exist_ok=True)
    results = []
    with tempfile.TemporaryDirectory() as scratch:
        guest = Path(scratch) / "m4"
        native = Path(scratch) / "native"
        guest.mkdir()
        native.mkdir()
        host_trace = subprocess.check_output([host, str(width), str(height)], cwd=native, timeout=90)
        config = f"enable=on,target=native,arg=widgets-reference,arg={width},arg={height}"
        captured = subprocess.run([qemu, *BOARD.boot(BSP.name, firmware), "-cpu", BOARD.cpu.lower(), "-display", "none",
                                   "-monitor", "none", "-serial", "none", "-semihosting-config", config],
                                  cwd=guest, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  timeout=90)
        if captured.returncode:
            raise RuntimeError(captured.stdout.decode(errors="replace"))
        native_lines = host_trace.decode("ascii").splitlines()
        if captured.stdout.decode("ascii").splitlines() != native_lines:
            raise RuntimeError(f"guest tab clicks or capture times differ at {width}x{height}")
        shots = [(f[2], f[3], int(f[0])) for line in native_lines
                 if len(f := line.split()) == 4 and f[1] == "shot"]
        if [(name, intent) for name, intent, ms in shots] != INTENTS:
            raise RuntimeError(f"{width}x{height}: reference intent sequence changed")
        observations = {}
        for line in native_lines:
            fields = line.split()
            if len(fields) == 4 and fields[0] == "obs":
                _, name, key, value = fields
                observations.setdefault(name, {})[key] = value
        (out / "observations.json").write_text(json.dumps(observations, indent=2) + "\n")
        (out / "states.tsv").write_text("".join(f"{n}\t{i}\t{t}\n" for n,i,t in shots))
        (out / "input.trace").write_text("\n".join(native_lines) + "\n")
        for page, intent, stamp in shots:
            filename = page + ".ppm"
            data = (guest / filename).read_bytes()
            ref = (native / filename).read_bytes()
            header = f"P6\n{width} {height}\n255\n".encode()
            if not data.startswith(header) or len(data) != len(header) + width * height * 3:
                raise RuntimeError(f"invalid {filename} capture")
            if data != ref:
                bad = next((i for i, (a, b) in enumerate(zip(data, ref)) if a != b), min(len(data), len(ref)))
                raise RuntimeError(f"{width}x{height}/{page}: first PPM difference at byte {bad}")
            pixels = data[len(header):]
            rows = [b"\x00" + pixels[y*width*3:(y+1)*width*3] for y in range(height)]
            (out / (page + ".png")).write_bytes(png_rows(width, height, 2, rows))
            (out / filename).write_bytes(data)
            results.append(dict(page=page, intent=intent, ms=stamp, width=width, height=height, pixels=width * height,
                                rgb888_sha256=hashlib.sha256(pixels).hexdigest()))
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--archive", type=Path, help="use a local archive and verify its pinned SHA-256")
    sources.add_argument("--upstream", type=Path, help="use a local checkout of the pinned LVGL revision")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu/upstream")
    parser.add_argument("--qemu", default="qemu-system-arm")
    args = parser.parse_args()
    qemu = shutil.which(args.qemu)
    if not qemu:
        parser.error("install qemu-system-arm or pass --qemu")
    work = ROOT / "target/qemu"
    native = work / "upstream-host"
    arm = work / "upstream-cm4"
    ref_dir = REF_DIR
    source = args.upstream.resolve() if args.upstream else None
    archive_url = args.archive.resolve().as_uri() if args.archive else ""
    build(ref_dir, native, [f"-DFETCHCONTENT_SOURCE_DIR_UPSTREAM={source or ''}", f"-DLIULI_LVGL_ARCHIVE={archive_url}"])
    # Use the exact source tree that the host configuration consumed.
    source = source or native / "_deps/upstream-src"
    build(ref_dir, arm, [f"-DFETCHCONTENT_SOURCE_DIR_UPSTREAM={source}",
                         f"-DCMAKE_TOOLCHAIN_FILE={BSP / 'lvgl/toolchain.cmake'}",
                         f"-DLIULI_BSP_DIR={BSP / 'lvgl'}"])
    suffix = ".exe" if os.name == "nt" else ""
    host = native / ("widgets-reference" + suffix)
    firmware = arm / "widgets-reference"
    checks = []
    for size in SIZES:
        checks.extend(capture(size, host, firmware, qemu, args.out))
    resources = sorted((source / "demos/widgets/assets").glob("*.c"))
    resources += [source / f"src/font/lv_font_montserrat_{px}.c" for px in (12,14,16,18,20,22,24,26)]
    summary = dict(expected_revision=REV, source=str(source),
                   assets={str(path.relative_to(source)): hashlib.sha256(path.read_bytes()).hexdigest()
                           for path in resources},
                   source_verification=("caller-provided checkout" if args.upstream else "pinned FetchContent URL_HASH"),
                   machine=BOARD.machine, qemu=subprocess.check_output([qemu, "--version"], text=True).splitlines()[0],
                   **firmware_info(firmware.read_bytes(), BSP.name), frames=checks)
    (args.out / "result.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"PASSED official LVGL Widgets on Cortex-M4: {len(checks)} frames, "
          f"{sum(check['pixels'] for check in checks)} pixels exactly matching the host; {args.out}")


if __name__ == "__main__":
    main()
