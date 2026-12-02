"""Compare the official LVGL Widgets Demo on Cortex-M4 and the native host at both reference sizes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from run import BOARD, ROOT, firmware_info, png_rows

REV = "80ca777e37a2b176770726a02e07a6fb79ef0b39"
PAGES = ("profile", "analytics", "shop")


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
        captured = subprocess.run([qemu, "-M", "mps2-an386", "-cpu", "cortex-m4", "-display", "none",
                                   "-monitor", "none", "-serial", "none", "-semihosting-config", config,
                                   "-kernel", firmware], cwd=guest, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  timeout=90)
        if captured.returncode:
            raise RuntimeError(captured.stdout.decode(errors="replace"))
        native_lines = host_trace.decode("ascii").splitlines()
        if captured.stdout.decode("ascii").splitlines() != native_lines:
            raise RuntimeError(f"guest tab clicks or capture times differ at {width}x{height}")
        (out / "input.trace").write_text("\n".join(native_lines) + "\n")
        for page in PAGES:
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
            results.append(dict(page=page, width=width, height=height, pixels=width * height,
                                rgb888_sha256=hashlib.sha256(pixels).hexdigest()))
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, help="use a local checkout of the pinned LVGL revision")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-m4/upstream")
    parser.add_argument("--qemu", default="qemu-system-arm")
    args = parser.parse_args()
    qemu = shutil.which(args.qemu)
    if not qemu:
        parser.error("install qemu-system-arm or pass --qemu")
    work = ROOT / "target/qemu-m4"
    native = work / "upstream-host"
    arm = work / "upstream-cm4"
    ref_dir = ROOT / "checks/lvgl-reference"
    source = args.upstream.resolve() if args.upstream else None
    build(ref_dir, native, [f"-DFETCHCONTENT_SOURCE_DIR_UPSTREAM={source or ''}"])
    # Use the exact source tree that the host configuration consumed.
    source = source or native / "_deps/upstream-src"
    build(BOARD / "lvgl", arm, [f"-DFETCHCONTENT_SOURCE_DIR_UPSTREAM={source}",
                                 f"-DCMAKE_TOOLCHAIN_FILE={BOARD / 'lvgl/toolchain.cmake'}"])
    suffix = ".exe" if os.name == "nt" else ""
    host = native / ("widgets-reference" + suffix)
    firmware = arm / "reference/widgets-reference"
    checks = []
    for size in [(320, 240), (800, 480)]:
        checks.extend(capture(size, host, firmware, qemu, args.out))
    summary = dict(expected_revision=REV, source=str(source),
                   source_verification=("caller-provided checkout" if args.upstream else "pinned FetchContent URL_HASH"),
                   machine="mps2-an386", qemu=subprocess.check_output([qemu, "--version"], text=True).splitlines()[0],
                   **firmware_info(firmware.read_bytes()), frames=checks)
    (args.out / "result.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"PASSED official LVGL Widgets on Cortex-M4: {len(checks)} frames, "
          f"{sum(check['pixels'] for check in checks)} pixels exactly matching the host; {args.out}")


if __name__ == "__main__":
    main()
