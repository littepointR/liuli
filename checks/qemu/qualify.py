"""Run the board-free application, display, DMA and sensor qualification."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from support import CHECKS, CONFIGS, DEFAULT_MACHINE, DEMOS, MACHINES, ROOT, TOOLS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix")
    args = parser.parse_args()
    out = args.out.resolve()
    cargo_flags = ["--offline"] if args.offline else []

    def run(script, *options):
        subprocess.run([sys.executable, script, *options], check=True)

    hashes = {}
    for machine in MACHINES:
        run(TOOLS / "run.py", *cargo_flags, "--machine", machine, "--raw", "--out", out)
        folder = out if machine == DEFAULT_MACHINE else out / machine
        for demo in (["mono"] if MACHINES[machine].mono_only else DEMOS):
            record = json.loads((folder / demo / "result.json").read_text())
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
    print(f"PASS. Results in {out / 'summary.json'}")


if __name__ == "__main__":
    main()
