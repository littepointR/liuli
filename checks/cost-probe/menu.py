"""Measure the complete U545 binary and check which menu paths survive linking."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys

from measure import elf_report

ROOT = Path(__file__).resolve().parents[2]
BOARD = ROOT / "boards/nucleo-u545re-q"
TARGET = "thumbv8m.main-none-eabi"


def llvm_tool(name):
    path = shutil.which(name)
    if path:
        return path
    host = next(line.split()[1] for line in subprocess.check_output(["rustc", "-vV"], text=True)
                .splitlines() if line.startswith("host:"))
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    path = shutil.which(name, path=str(sysroot / "lib/rustlib" / host / "bin"))
    if path:
        return path
    if sys.platform == "darwin":
        return subprocess.check_output(["xcrun", "--find", name], text=True).strip()
    raise FileNotFoundError(f"{name} is required to inspect linked ARM firmware")


def measure(profile, features, board, output):
    out = output / f"u545-unified-{profile}"
    subprocess.run(["cargo", "build", "--manifest-path", board / "Cargo.toml",
                    "--bin", "oled", "--release", "--locked", "--offline",
                    "--target", TARGET, "--target-dir", out, *features], check=True)
    elf = out / TARGET / "release/oled"
    report = elf_report(elf)
    nm = llvm_tool("llvm-nm")
    symbols = subprocess.check_output([nm, "-S", "--demangle", elf], text=True)
    for name in ("PageTransition", "draw_shadow", "draw_sparkline", "EngineStorage::init_in_place",
                 "DraftTree::new", "RetainedTree::new", "CommandList::new",
                 "scroll_copy::", "RepairWindows", "PendingRepair", "TouchQueue<", "RasterProfile", "RasterSpan",
                 "layer_memory::", "surface::Plane"):
        assert name not in symbols, f"{profile} linked unused UI code: {name}"
    has_spring = "SpringDetents<1>" in symbols
    assert has_spring == (profile == "prod"), (profile, has_spring)
    rows = {row[3]: (int(row[0], 16), int(row[1], 16))
            for line in symbols.splitlines() if len(row := line.split(maxsplit=3)) == 4}
    buffers = {name: rows[name][1] for name in ("oled::NEXT", "oled::OLED_PAGES")}
    assert list(buffers.values()) == [1024, 1024]
    stack_capacity = rows["_stack_start"][0] - rows["_stack_end"][0]
    ram = report.get(".data", 0) + report[".bss"]
    assert ram + stack_capacity == 6144
    flash = report["flash_span"]
    assert flash <= (30 * 1024 if profile == "prod" else 32768) and ram <= 2084, (profile, flash, ram)
    print(f"{profile}: Flash {flash} B, static RAM {ram} B, spring code {has_spring}")
    chain = runpy.run_path(str(BOARD / "tests/qemu/stack.py"))["rendering_chain"](elf, llvm_tool("llvm-objdump"))
    return {**report, "static_ram": ram, "render_call_chain": chain, "framebuffers": buffers,
            "stack_capacity": stack_capacity, "sha256": hashlib.sha256(elf.read_bytes()).hexdigest()}


def check_frames(motion, board, output):
    out = output / ("u545-check-motion" if motion else "u545-check-still")
    options = [] if motion else ["--no-default-features"]
    subprocess.run(["cargo", "run", "--manifest-path", board / "Cargo.toml", "--release",
                    "--locked", "--offline", "--example", "reference", *options, "--", out], check=True)
    for line in (board / "examples/menu-frames.sha256").read_text().splitlines():
        expected, name = line.split()
        if motion or name.startswith("menu-"):
            assert hashlib.sha256((out / name).read_bytes()).hexdigest() == expected, name


def compare_transfers(before, after):
    # SysTick samples and stack sentinels change when the code changes. Compare
    # only the controller transactions, aborts and checkpoint boundaries.
    def packets(path):
        data = memoryview(path.read_bytes())
        pos = 0
        while pos < len(data):
            header = data[pos:pos + 4]
            if len(header) != 4 or header[0] not in (1, 2, 3, 4, 5):
                raise ValueError(f"invalid replay packet at {path}:{pos}")
            kind = header[0]
            size = header[3] if kind == 1 else {2: 4, 3: 8, 4: 0, 5: 4}[kind]
            end = pos + 4 + size
            if end > len(data):
                raise ValueError(f"truncated replay packet at {path}:{pos}")
            if kind in (1, 2, 4):
                yield data[pos:end]
            pos = end
    for index, (old, new) in enumerate(zip(packets(before), packets(after), strict=True)):
        if old != new:
            raise ValueError(f"SSD1306 transaction {index} differs: {after}")


def menu_work(board):
    app = board.parents[1] / "apps/menu-demo/Cargo.toml"
    command = ["cargo", "test", "--locked", "--offline", "--manifest-path", app,
               "--features", "mono,liuli-widgets/routing-trace", "menu_work_checkpoints",
               "--", "--nocapture"]
    raw = subprocess.check_output(command, stderr=subprocess.STDOUT, text=True)
    records, row = {}, None
    for line in raw.splitlines():
        parts = line.split()
        if parts[:1] == ["PAGE_CASE"]:
            row = records[parts[1]] = {"outputs": [], "measured": [], "checked_rows": [], "paint_rects": []}
        elif row is not None and parts:
            field = {"PAGE_OUTPUT": "outputs", "PAGE_MEASURE": "measured", "PAGE_CHECK": "checked_rows"}.get(parts[0])
            if field:
                row[field].append(int(parts[1]))
            elif parts[0] == "PAGE_PAINT":
                row["paint_rects"].append(list(map(int, parts[1:])))
            elif parts[0] == "PAGE_BYTES":
                row["ssd1306_span_bytes"] = int(parts[1])
                row = None
    expected = {"same-width", "wider-title", "hidden-presets", "visible-presets", "two-fields", "idle"}
    if records.keys() != expected:
        raise ValueError(f"incomplete menu work trace: {records.keys()}")
    for case, sample in records.items():
        assert sample["outputs"] == ([] if case == "idle" else [803, 804]), (case, sample)
        assert sample["measured"] == ([803, 804] if case == "wider-title" else []), (case, sample)
        if case == "visible-presets":
            assert sample["checked_rows"] == [35, 60, 85], (case, sample)
        else:
            assert not sample["checked_rows"], (case, sample)
        if case == "idle":
            assert sample["ssd1306_span_bytes"] == 0 and not sample["paint_rects"]
        else:
            assert sample["ssd1306_span_bytes"] > 0 and sample["paint_rects"]
            assert all(y + height <= (54 if case == "visible-presets" else 14)
                       for _, y, _, height in sample["paint_rects"]), (case, sample)
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=BOARD, help="board package to measure")
    parser.add_argument("--out", type=Path, default=ROOT / "target")
    parser.add_argument("--baseline", type=Path, help="frozen output directory for pixel and cost comparison")
    parser.add_argument("--qemu", action="store_true", help="also exercise the M33 guest and SSD1306 transfers")
    parser.add_argument("--work-counts", action="store_true", help="record actual leaf evaluations, measurements and dirty rectangles on the host")
    args = parser.parse_args()
    board, out = args.source.resolve(), args.out.resolve()
    if args.baseline and args.baseline.resolve() == out:
        parser.error("--baseline and --out must be different directories")
    images = {
        "prod": measure("prod", [], board, out),
        "still": measure("still", ["--no-default-features"], board, out),
        "unused": measure("unused", ["--no-default-features", "--features",
                                     "liuli-widgets/menu-motion,liuli-widgets/flow-elevation"], board, out),
    }
    assert images["still"]["flash_span"] < images["prod"]["flash_span"]
    assert images["still"]["static_ram"] == images["unused"]["static_ram"]
    for motion in [True, False]:
        check_frames(motion, board, out)
    report = dict(rustc=subprocess.check_output(["rustc", "-vV"], text=True), target=TARGET, images=images)
    if args.work_counts:
        report["host_work"] = menu_work(board)
    if args.baseline:
        baseline = args.baseline.resolve()
        compiler = json.loads((baseline / "m33/motion/cargo/.rustc_info.json").read_text())
        if report["rustc"] not in (r.get("stdout") for r in compiler["outputs"].values()):
            raise ValueError("rustc differs from the preserved U545 build")
        old = {"images": {}}
        for name in images:
            elf = baseline / "elfs" / f"oled-{name}.elf"
            row = elf_report(elf)
            old["images"][name] = {**row, "static_ram": row[".bss"] + row.get(".data", 0)}
        report["delta_bytes"] = {name: {key: row[key] - old["images"][name][key]
                                       for key in ["flash_span", "static_ram"]}
                                 for name, row in images.items()}
        read_chain = runpy.run_path(str(BOARD / "tests/qemu/stack.py"))["rendering_chain"]
        report["baseline_render_call_chains"] = {
            name: read_chain(baseline / "elfs" / f"oled-{name}.elf", llvm_tool("llvm-objdump"))
            for name in images
        }
    if args.qemu:
        replay = BOARD / "tests/qemu/replay.py"
        subprocess.run([sys.executable, replay, "--source", board, "--reference",
                        out, "--out", out / "m33"], check=True)
        report["qemu"] = subprocess.check_output(["qemu-system-arm", "--version"], text=True).splitlines()[0]
        if args.baseline:
            for path in sorted((out / "m33").glob("*/*/result.json")):
                rel = path.relative_to(out)
                previous = json.loads((baseline / rel).read_text())
                current = json.loads(path.read_text())
                compare_transfers(baseline / rel.parent / "output.bin", path.parent / "output.bin")
                if (baseline / rel.parent / "input.bin").read_bytes() != (path.parent / "input.bin").read_bytes():
                    raise ValueError(f"QEMU input changed: {rel}")
                if previous["frames"] != current["frames"]:
                    raise ValueError(f"SSD1306 checkpoint bytes changed: {rel}")
                if json.loads((baseline / "matrix/summary.json").read_text())["qemu"] != report["qemu"]:
                    raise ValueError("QEMU version differs from the baseline")
                report.setdefault("qemu_delta", {})[str(rel.parent)] = {
                    "stack_used": current["stack_used"] - previous["stack_used"],
                    "virtual_systick": {p: v - previous["virtual_systick"][p]
                                        for p, v in current["virtual_systick"].items()},
                }
    (out / "menu-cost.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
