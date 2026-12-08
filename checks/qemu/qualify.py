"""Run the board-free application, display, DMA and sensor qualification."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from support import CHECKS, CONFIGS, DEFAULT_MACHINE, DEMOS, MACHINES, ROOT, TOOLS, compare_checkpoints


def check_released_menu(record):
    # The two captures are from the same press/release. A spare transition tree
    # previously left tab 14 pressed on the forced-full desktop render.
    expected = [
        ("menu", 900, "7f33d9b9edd7065f6fd8bb487c6d6652f5c141cf1c9dcd7822a75228724b5c1b"),
        ("submenu", 1400, "8a50fa51ff5210abe58876a688ec61ada8aab4ba950278624b2f5f3a386e9402"),
    ]
    frames = [(f["name"], f["ms"], f["sha256"]) for f in record["frames"]]
    if frames != expected or record["trace_sha256"] != "28d0018bdaf1ed1096a83bbb4da43781e342bd81af93b4591fead323346b3b4c":
        raise ValueError(f"{record['machine']}: menu differs from the released-tab reference")


def compare_matrix(baseline, out):
    def load(path):
        return json.loads(path.read_text())

    old_summary, new_summary = load(baseline / "summary.json"), load(out / "summary.json")
    for field in ("qemu", "application_machines", "board_manifests", "demos", "additional_sizes", "application_captures"):
        if old_summary[field] != new_summary[field]:
            raise ValueError(f"matrix configuration or coverage differs: {field}")

    def runs(root):
        found = {}
        for path in root.rglob("result.json"):
            record = load(path)
            if isinstance(record, dict) and "trace_sha256" in record:
                found[path.relative_to(root)] = record
        return found

    old_runs, new_runs = runs(baseline), runs(out)
    if old_runs.keys() != new_runs.keys():
        raise ValueError(f"matrix replay coverage differs: {old_runs.keys() ^ new_runs.keys()}")
    captures = 0
    for name, current in new_runs.items():
        compare_checkpoints(old_runs[name], current, name)
        if current.get("demo") == "menu":
            check_released_menu(current)
        captures += len(current["frames"])

    peripheral_runs = 0
    for name, inputs in [
        ("sensors", ("cpuid", "millidegrees", "brightness", "eeprom_prefix")),
        ("spi-flash", ("machine", "jedec", "temperature_tenths", "brightness", "spi_readback")),
    ]:
        rel = Path(name) / "result.json"
        for old, new in zip(load(baseline / rel), load(out / rel), strict=True):
            if any(old[field] != new[field] for field in inputs):
                raise ValueError(f"{name}: peripheral data changed")
            compare_checkpoints(old, new, f"{name}/{new['brightness']}")
            peripheral_runs += 1
            captures += len(new["frames"])
    for name in ("panels/result.json", "led/result.json", "ramfb/result.json", "drivers/commands.bin"):
        if (baseline / name).read_bytes() != (out / name).read_bytes():
            raise ValueError(f"{name}: scanout or controller transactions changed")

    old_perf = load(baseline / "performance/result.json")
    new_perf = load(out / "performance/result.json")
    periods = []
    for old, new in zip(old_perf, new_perf, strict=True):
        for field in ("machine", "raster_backend", "policy", "unit", "icount_shift", "repetitions", "trace", "qemu"):
            if old[field] != new[field]:
                raise ValueError(f"performance workload or machine differs: {field}")
        for a, b in zip(old["records"], new["records"], strict=True):
            if a["record"] != b["record"]:
                raise ValueError("performance sample name differs")
            row = {field: new[field] for field in ("machine", "raster_backend", "policy", "unit")}
            row["record"] = b["record"]
            for operation in ("dispatch", "present"):
                row[operation] = {p: b[operation][p] - a[operation][p] for p in ("p50", "p95", "worst")}
            periods.append(row)
    (out / "comparison.json").write_text(json.dumps(
        dict(replays=len(new_runs) + peripheral_runs, captures=captures, performance_delta=periods), indent=2) + "\n")
    print(f"Matched {captures} checkpoints in {len(new_runs) + peripheral_runs} replays; {len(periods)} counter comparisons")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--baseline", type=Path, help="directory of a frozen matrix replay")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix")
    parser.add_argument("--compare-only", action="store_true", help="compare two completed matrix directories")
    args = parser.parse_args()
    out = args.out.resolve()
    if args.baseline and args.baseline.resolve() == out:
        parser.error("--baseline and --out must be different directories")
    if args.compare_only:
        if not args.baseline:
            parser.error("--compare-only requires --baseline")
        return compare_matrix(args.baseline, out)
    cargo_flags = ["--offline"] if args.offline else []

    def run(script, *options):
        if args.baseline and script == TOOLS / "run.py":
            folder = Path(options[options.index("--out") + 1])
            options = (*options, "--baseline", args.baseline / folder.relative_to(out))
        subprocess.run([sys.executable, script, *options], check=True)

    hashes = {}
    for machine in MACHINES:
        run(TOOLS / "run.py", *cargo_flags, "--machine", machine, "--raw", "--out", out)
        folder = out if machine == DEFAULT_MACHINE else out / machine
        for demo in (["mono"] if MACHINES[machine].mono_only else DEMOS):
            record = json.loads((folder / demo / "result.json").read_text())
            if demo == "menu":
                check_released_menu(record)
            observed = [(f["name"], f["ms"], f["size"], f["sha256"]) for f in record["frames"]]
            if observed != hashes.setdefault(demo, observed):
                raise RuntimeError(f"{machine}/{demo}: CPU replay diverged")
    run(TOOLS / "run.py", *cargo_flags, "--demo", "lvgl", "--check-live", "--out", out / "live")
    run(TOOLS / "run.py", *cargo_flags, "--machine", "mps2-an505", "--demo", "settings", "--out", out / "partial",
        "--trace", CHECKS / "traces/brightness.trace")
    record = json.loads((out / "partial/mps2-an505/settings/result.json").read_text())
    initial, adjusted, settled, idle = record["frames"]
    if not (initial["dma_pixels"] == initial["pixels"] and
            0 < adjusted["dma_pixels"] < adjusted["pixels"] and adjusted["dma_transfers"] > 0 and
            initial["sha256"] != adjusted["sha256"] and settled["sha256"] == idle["sha256"] and
            idle["dma_pixels"] == idle["dma_transfers"] == 0):
        raise RuntimeError("expected a visible partial DMA update, followed by an idle frame")
    run(TOOLS / "run.py", *cargo_flags, "--demo", "mono", "--size", "96x16", "--raw", "--out", out / "strip",
        "--trace", CHECKS / "traces/mono-strip.trace")
    strip = json.loads((out / "strip/mono/result.json").read_text())["frames"]
    if len(strip) != 2 or strip[0]["sha256"] == strip[1]["sha256"]:
        raise RuntimeError("the narrow OLED tab selection did not change its screen")
    sizes = []
    for machine, size in (("virt-rv32", "480x480"), ("mps3-an547", "1024x600")):
        run(TOOLS / "run.py", *cargo_flags, "--machine", machine, "--demo", "lvgl", "--size", size,
            "--raw", "--trace", CHECKS / f"traces/lvgl-{size}.trace", "--out", out / "sizes")
        frames = json.loads((out / "sizes" / machine / "lvgl/result.json").read_text())["frames"]
        if not (len(frames) == 3 and frames[0]["sha256"] != frames[1]["sha256"] == frames[2]["sha256"]):
            raise ValueError(f"{size}: expected navigation and idle frames")
        sizes.append(dict(machine=machine, size=size, captures=len(frames)))
    run(CHECKS / "check-panels.py", "--frames", out, "--out", out / "panels")
    run(CHECKS / "check-drivers.py", *cargo_flags, "--out", out / "drivers")
    run(CHECKS / "check-sensor.py", *cargo_flags, "--out", out / "sensors")

    run(CHECKS / "check-led.py", "--frames", out, "--out", out / "led")
    run(CHECKS / "check-ramfb.py", *cargo_flags, "--out", out / "ramfb")
    run(CHECKS / "check-flash.py", *cargo_flags, "--out", out / "spi-flash")
    run(TOOLS / "run.py", *cargo_flags, "--machine", "mps3-an547", "--demo", "lvgl", "--helium",
        "--out", out / "helium")
    accelerated = json.loads((out / "helium/mps3-an547/lvgl/result.json").read_text())
    if (not any(accelerated["vector_fill_blocks"]) or len(accelerated["vector_fill_blocks"]) != len(hashes["lvgl"])
            or [f["sha256"] for f in accelerated["frames"]] != [h[3] for h in hashes["lvgl"]]):
        raise RuntimeError("M55 LVGL vector replay must use Helium and agree with the scalar replay")
    run(CHECKS / "check-performance.py", *cargo_flags, "--out", out / "performance")
    run(CHECKS / "wire.py", "--commands", out / "drivers/commands.json", "--out", out / "drivers/wire.json")

    summary = dict(qemu=subprocess.check_output(["qemu-system-arm", "--version"], text=True).splitlines()[0],
                   board_manifests={name: f"boards/{name}/board.toml" for name in CONFIGS},
                   application_machines=list(MACHINES), demos=list(DEMOS), additional_sizes=sizes,
                   led=json.loads((out / "led/result.json").read_text()),
                   ramfb=json.loads((out / "ramfb/result.json").read_text()),
                   spi_flash_captures=sum(len(r["frames"]) for r in json.loads((out / "spi-flash/result.json").read_text())),
                   performance="performance/result.json", raw_timings="performance/samples.csv",
                   helium_replay="helium/mps3-an547/lvgl/result.json",
                   wire_estimates="drivers/wire.json",
                   application_captures=sum(len(hashes["mono"]) if b.mono_only else sum(map(len, hashes.values())) for b in MACHINES.values()),
                   partial_dma_pixels=adjusted["dma_pixels"], full_frame_pixels=initial["pixels"],
                   idle_dma_pixels=idle["dma_pixels"], strip_application_captures=len(strip),
                   panels=json.loads((out / "panels/result.json").read_text()),
                   driver_traces=list(json.loads((out / "drivers/commands.json").read_text())),
                   sensor_captures=sum(len(r["frames"]) for r in json.loads((out / "sensors/result.json").read_text())))
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    if args.baseline:
        compare_matrix(args.baseline, out)
    print(f"PASS. Results in {out / 'summary.json'}")


if __name__ == "__main__":
    main()
