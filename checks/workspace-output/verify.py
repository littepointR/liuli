"""Verify workspace app traces and production ELFs, then check both board readbacks."""
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def read(name):
    with (RESULTS / name).open() as data:
        return list(csv.DictReader(data))


def verify_replay(name, count):
    rows = read(name)
    assert len(rows) == count, (name, len(rows))
    assert {row["max_animations"] for row in rows} == {"0", "8"}, name
    for row in rows:
        expected = row.get("full_screen_fnv64") or row["reference_screen_fnv64"]
        assert row["screen_fnv64"] == expected, (name, row)
        assert row.get("commands_equal", "true") == "true", (name, row)
        if "full_command_count" in row:
            assert row["command_count"] == row["full_command_count"], (name, row)


def verify_elfs(archive, hashes):
    with tarfile.open(RESULTS / archive) as bundle:
        for name, digest in hashes.items():
            with bundle.extractfile(name) as elf:
                assert hashlib.file_digest(elf, "sha256").hexdigest() == digest, name


def main():
    subprocess.run([sys.executable, str(HERE.parent / "property-replay/verify.py"), "--workspace"], check=True)
    traces = {"alarms-input.csv": 32, "lvgl-input.csv": 86, "mono-input.csv": 26,
              "widget-demo-input.csv": 232, "theme-forms-input.csv": 20}
    for name, count in traces.items():
        verify_replay(name, count)

    production = read("production-plans.csv")
    assert len(production) == 4
    verify_elfs("production-elfs.tar.gz", {
        f"{row['product']}/firmware.elf": row["elf_sha256"] for row in production
    })
    static = read("static-label.csv")
    active = read("active-label.csv")
    assert len(static) == len(active) == 4
    verify_elfs("footprint-elfs.tar.gz", {
        f"{row['board']}/{row['variant']}.elf": row["elf_sha256"] for row in static + active
    })
    measured = {}
    for board in ("u545", "h743"):
        off, on = sorted((r for r in static if r["board"] == board), key=lambda r: r["variant"])
        assert (off["flash_span"], off[".bss"], off[".data"]) == (on["flash_span"], on[".bss"], on[".data"])
        all_adapters, text = sorted((r for r in active if r["board"] == board), key=lambda r: r["variant"])
        assert int(text["flash_span"]) < int(all_adapters["flash_span"])
        assert text["behavior_stage_symbols"] == "0" and int(all_adapters["behavior_stage_symbols"]) > 0
        for role in ("production", "timing", "counts"):
            stats = json.loads((RESULTS / board / f"c-{role}.json").read_text())
            measured[f"{board}-c-{role}"] = stats["elf_sha256"]
    verify_elfs("firmware.tar.gz", measured)
    print(f"{sum(traces.values())} app frame records and 18 linked ELFs verified")


if __name__ == "__main__":
    main()
