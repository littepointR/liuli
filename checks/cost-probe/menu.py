"""Measure the complete U545 binary and check which menu paths survive linking."""
import hashlib
from pathlib import Path
import shutil
import subprocess

from measure import elf_report

ROOT = Path(__file__).resolve().parents[2]
BOARD = ROOT / "boards/nucleo-u545re-q"
TARGET = "thumbv8m.main-none-eabi"


def measure(profile, features):
    out = ROOT / "target" / f"u545-unified-{profile}"
    subprocess.run(["cargo", "build", "--manifest-path", BOARD / "Cargo.toml",
                    "--bin", "oled", "--release", "--locked", "--offline",
                    "--target", TARGET, "--target-dir", out, *features], check=True)
    elf = out / TARGET / "release/oled"
    report = elf_report(elf)
    nm = shutil.which("llvm-nm")
    if nm is None:
        host = next(line.split()[1] for line in subprocess.check_output(["rustc", "-vV"], text=True)
                    .splitlines() if line.startswith("host:"))
        sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
        nm = shutil.which("llvm-nm", path=str(sysroot / "lib/rustlib" / host / "bin"))
    symbols = subprocess.check_output([nm or "llvm-nm", "--demangle", elf], text=True)
    for name in ("PageTransition", "draw_shadow", "draw_sparkline", "raster::", "Engine<",
                 "scroll_copy::", "RepairWindows", "PendingRepair", "TouchQueue<", "RasterProfile", "RasterSpan",
                 "layer_memory::", "surface::Plane"):
        assert name not in symbols, f"{profile} linked unused UI code: {name}"
    has_spring = "SpringDetents<1>" in symbols
    assert has_spring == (profile == "prod"), (profile, has_spring)
    ram = report.get(".data", 0) + report[".bss"]
    flash = report["flash_span"]
    assert flash <= 32768 and ram < 6144
    print(f"{profile}: Flash {flash} B, static RAM {ram} B, spring code {has_spring}")
    return flash, ram


def check_frames(motion):
    out = ROOT / "target" / ("u545-check-motion" if motion else "u545-check-still")
    options = [] if motion else ["--no-default-features"]
    subprocess.run(["cargo", "run", "--manifest-path", BOARD / "Cargo.toml", "--release",
                    "--locked", "--offline", "--example", "reference", *options, "--", out], check=True)
    for line in (BOARD / "examples/menu-frames.sha256").read_text().splitlines():
        expected, name = line.split()
        if motion or name.startswith("menu-"):
            assert hashlib.sha256((out / name).read_bytes()).hexdigest() == expected, name


if __name__ == "__main__":
    enabled = measure("prod", [])
    cut = measure("still", ["--no-default-features"])
    unused = measure("unused", ["--no-default-features", "--features",
                                 "liuli-widgets/menu-motion,liuli-widgets/flow-elevation"])
    assert cut[0] < enabled[0]
    assert cut[1] == unused[1]
    print(f"Motion on - off = {enabled[0] - cut[0]} B Flash; enabling unused retained effects "
          f"changes Flash by {unused[0] - cut[0]:+d} B.")

    check_frames(True)
    check_frames(False)
