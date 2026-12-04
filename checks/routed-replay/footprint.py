"""Link a planned single-label application on both ARM targets and compare feature costs."""
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROBE = HERE.parent / "cost-probe"
RESULTS = Path(os.environ.get("LIULI_REPLAY_RESULTS", HERE.parent / "workspace-output/results")).resolve()
sys.path.insert(0, str(PROBE))
import measure

def plan(features):
    command = [sys.executable, str(ROOT / "tools/build-ui.py"), "--app", str(PROBE / "Cargo.toml"),
               "--offline", "--locked", "--plan-only", "--plan-aux"]
    if features:
        command.extend(["--app-features", features])
    env = {k: v for k, v in os.environ.items() if not k.startswith("LIULI_")}
    env["CARGO_TARGET_DIR"] = str(ROOT / "target/output-footprint/host")
    spec = subprocess.check_output(command, env=env, text=True).splitlines()
    header, nodes, depth, slots = spec[0].split()
    assert header == "liuli-capacity-v1"
    settings = dict(measure.TRIM, MAX_NODES=int(nodes), MAX_DEPTH=int(depth), TEXT_SLOTS_LIMIT=int(slots))
    for line in spec[1:]:
        version, *fields = line.split()
        assert version == "liuli-aux-v1"
        settings.update((key, int(value)) for key, value in (item.split("=") for item in fields))
    return settings

def link(variant, features, settings):
    for board, target in [("u545", "thumbv8m.main-none-eabi"), ("h743", "thumbv7em-none-eabihf")]:
        measure.TARGET = target
        measure.OUTPUT = ROOT / "target/output-footprint" / board
        stats = measure.build(variant, features, settings)
        elf = measure.OUTPUT / f"{variant}.elf"
        # Compare the actual initialized flash image separately from ELF metadata.
        binary = elf.with_suffix(".bin")
        subprocess.run(["arm-none-eabi-objcopy", "-O", "binary", elf, binary], check=True)
        symbols = subprocess.check_output(["arm-none-eabi-nm", "--demangle", elf], text=True)
        behavior_stages = sum("::stage_behavior" in line or "::paint::behavior::Capture>::push" in line
                              for line in symbols.splitlines())
        yield dict(board=board, variant=variant, features=features,
                   nodes=settings["MAX_NODES"], node_mask=settings["USED_NODE_KINDS"],
                   bindings=settings["MAX_PROPERTY_BINDINGS"],
                   sources=settings["MAX_OUTPUT_SOURCES"], source_mask=settings["USED_OUTPUT_SOURCES"],
                   kind_mask=settings["USED_OUTPUT_KINDS"], palette_mask=settings["USED_PALETTE_KINDS"],
                   palette=settings["OUTPUT_PALETTE"], behavior_mask=settings["USED_BEHAVIOR_KINDS"],
                   widget_mask=settings["USED_WIDGET_KINDS"],
                   behavior_stage_symbols=behavior_stages,
                   **stats, elf_sha256=hashlib.sha256(elf.read_bytes()).hexdigest(),
                   flash_sha256=hashlib.sha256(binary.read_bytes()).hexdigest())

def save(name, rows):
    RESULTS.mkdir(parents=True, exist_ok=True)
    with (RESULTS / name).open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)

def main():
    rows = []
    for variant, features in [("off", ""), ("on", "liuli/output-routing")]:
        settings = plan(features)
        assert settings["MAX_OUTPUT_SOURCES"] == settings["MAX_PROPERTY_BINDINGS"] == settings["USED_OUTPUT_KINDS"] == 0
        assert settings["USED_WIDGET_KINDS"] == settings["USED_BEHAVIOR_KINDS"] == settings["USED_PALETTE_KINDS"] == 0
        rows.extend(link(variant, features, settings))
    for board in ["u545", "h743"]:
        off, on = [row for row in rows if row["board"] == board]
        # LTO may shorten Reset and change final section alignment between two
        # feature graphs. Check the product budget on the linked flash image.
        assert on["flash_span"] <= off["flash_span"], (board, off["flash_span"], on["flash_span"])
        for key in [".data", ".bss"]:
            assert off[key] == on[key], (board, key, off[key], on[key])
        assert off["behavior_stage_symbols"] == on["behavior_stage_symbols"] == 0
    static_rows = rows

    # Both images have the same application, node kinds, source cache and journal.
    # In the control build we force availability of unused local paint adapters.
    features = "routed-reading"
    settings = plan(features)
    assert settings["MAX_OUTPUT_SOURCES"] == settings["MAX_PROPERTY_BINDINGS"] == 1
    assert settings["USED_OUTPUT_SOURCES"] == 1 << 29
    assert settings["USED_OUTPUT_KINDS"] == 1 and settings["USED_PALETTE_KINDS"] == settings["OUTPUT_PALETTE"] == 0
    assert settings["USED_BEHAVIOR_KINDS"] == 0
    assert settings["USED_NODE_KINDS"] == 1 | (1 << 1) | (1 << 7) | (1 << 10) | (1 << 12)
    settings.update(MAX_TEXT_BYTES=16, MAX_COMMANDS=24)
    env = {k: v for k, v in os.environ.items() if not k.startswith("LIULI_")}
    env.update({"LIULI_" + k: str(v) for k, v in settings.items()}, LIULI_PLANNED="1")
    subprocess.run(["cargo", "run", "--quiet", "--offline", "--locked", "--target-dir",
                    ROOT / "target/output-footprint/replay", "--features", "routed-reading,liuli/misc-fixed",
                    "--example", "sparse-source"], env=env, cwd=PROBE, check=True)
    rows = list(link("text-only", features, settings))
    rows.extend(link("all-adapters", features, dict(settings, USED_OUTPUT_KINDS=0xffffffff,
                                                   USED_PALETTE_KINDS=0xffffffff, OUTPUT_PALETTE=1,
                                                   USED_BEHAVIOR_KINDS=0xffffffff, USED_WIDGET_KINDS=0xffffffff)))
    for board in ["u545", "h743"]:
        trimmed, full = [row for row in rows if row["board"] == board]
        assert trimmed["flash_span"] < full["flash_span"], board
        assert trimmed[".data"] + trimmed[".bss"] <= full[".data"] + full[".bss"], board
        assert trimmed["behavior_stage_symbols"] == 0 and full["behavior_stage_symbols"] > 0, board
    save("static-label.csv", static_rows)
    save("active-label.csv", rows)
    with tarfile.open(RESULTS / "footprint-elfs.tar.gz", "w:gz") as archive:
        for row in static_rows + rows:
            name = f'{row["board"]}/{row["variant"]}.elf'
            archive.add(ROOT / "target/output-footprint" / name, arcname=name)

if __name__ == "__main__":
    main()
