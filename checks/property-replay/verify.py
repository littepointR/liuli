"""Verify archived readbacks and summarize matched frame batches against A."""
import csv
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "local-update"
OUT = HERE / "results"
sys.path.insert(0, str(BASE))
from collect import STEPS, decoded

def read(path):
    with path.open() as file:
        return list(csv.DictReader(file))

def write(name, rows):
    with (OUT / name).open("w") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0].keys())
        writer.writeheader()
        writer.writerows(rows)

def stats(values):
    ordered = sorted(values)
    return dict(samples=len(ordered), p50=round(median(ordered), 4),
                p95=round(ordered[math.ceil(len(ordered) * .95) - 1], 4),
                worst=round(ordered[-1], 4))

def main():
    global OUT
    routed = "--routed" in sys.argv
    workspace = "--workspace" in sys.argv
    generic = "--general" in sys.argv or workspace
    if generic:
        OUT = HERE.parent / ("workspace-output" if workspace else "general-output") / "results"
    elif routed:
        OUT = HERE.parent / "routed-replay/results"
    OUT = Path(os.environ.get("LIULI_REPLAY_RESULTS", OUT)).resolve()
    before = OUT / "flash-before.json"
    expected_flash = json.loads(before.read_text()) if before.exists() else {
        "u545": {"bytes": 524288, "sha256": "def8eea14dc9e42cb89206f89631d0fde6ef975bff6574f7bda5bc0d24b79050"},
        "h743": {"bytes": 2097152, "sha256": "2d0cd9e0893c864e162dd2c2d5dd244cf8a6c7d43242de26f48947d2cead48ad"},
    }
    oracle = {(int(r["width"]), int(r["scale"]), int(r["frame"])): r
              for r in read(BASE / "results/host-reference.csv")}
    clocks = {"u545": (128, 160), "h743": (800, 400)}
    display_work = ("case", "events", "pixels_sent", "replayed", "dma_uploads",
                    "repair_pixels", "i2c_payload", "i2c_stops", "commands", "presented")
    timings, frames, memory = [], [], []
    for board, (width, mhz) in clocks.items():
        previous = BASE / "results" / board
        current = OUT / board
        for role in ["counts", "timing"]:
            rows = read(current / f"c-{role}.csv")
            a = read(previous / f"a-{role}.csv")
            reference = {(r["scale"], r["run"], r["frame"]): r for r in a}
            seen = set()
            for row in rows:
                key = tuple(row[k] for k in ("scale", "run", "frame"))
                assert key not in seen
                seen.add(key)
                assert all(row[k] == reference[key][k] for k in display_work), (board, key)
            assert seen == reference.keys()
            for scale in range(3):
                capture = gzip.decompress((current / f"c-{role}-{scale}.frames.gz").read_bytes())
                for i, step in enumerate(STEPS):
                    batch = [r for r in rows if (int(r["scale"]), int(r["frame"])) == (scale, i)]
                    row = next(r for r in batch if int(r["run"]) == 0)
                    offset, size = int(row["image_offset"]), int(row["image_length"])
                    image = decoded(capture[offset:offset+size], board == "u545")
                    expected = oracle[(width, scale, i)]
                    sha = hashlib.sha256(image).hexdigest()
                    assert sha == expected["sha256"] and len(image) == int(expected["bytes"])
                    frames.append(dict(board=board, build=role, scale=scale, frame=i, bytes=len(image), sha256=sha))
                    if role == "counts":
                        if i in (1, 2, 4, 13, 14, 16):
                            assert all(int(row[k]) == 0 for k in ("declared", "retained_copies", "paint_visits", "emitted"))
                        if i in (13, 14, 16):
                            assert int(row["command_copies"]) == 2
                        if i in (8, 9, 12, 18, 19, 23, 24):
                            assert int(row["declared"]) == int(row["nodes"])
                        continue
                    steady = [r for r in batch if int(r["run"]) > 0]
                    assert len(steady) == 30
                    for metric in ("build", "total", "transport_wait", "swap", "stop_irq"):
                        timings.append(dict(board=board, scale=scale, frame=i, **step, metric=metric+"_us",
                                            **stats([int(r[metric+"_cycles"]) / mhz for r in steady])))
        restored = json.loads((current / "restore.json").read_text())
        assert restored["full_readback_equal"]
        assert restored["bytes"] == expected_flash[board]["bytes"]
        assert restored["sha256"] == expected_flash[board]["sha256"]
        variants = [("A", previous, "a"), ("prototype C", previous, "c"),
                    ("engine C", HERE/"results"/board, "c")]
        if generic:
            variants.extend([("routed C", HERE.parent/"routed-replay/results"/board, "c"), ("typed outputs", current, "c")])
        if workspace:
            variants.insert(1, ("B", previous, "b"))
            variants[-1:] = [("typed outputs", HERE.parent/"general-output/results"/board, "c"), ("workspace outputs", current, "c")]
        if routed:
            variants.insert(1, ("B", previous, "b"))
            variants.extend([("reserved slider", OUT.parent/"results-reserved"/board, "c"),
                             ("routed C", current, "c")])
        for label, folder, prefix in variants:
            memory.append(dict(board=board, implementation=label,
                               **json.loads((folder / f"{prefix}-production.json").read_text())))
    if workspace:
        # A and B used the same ordered input batches, scales and sample count.
        # Keep the recorded timings intact and check the framebuffer identity for B.
        history = read(BASE / "results/timing-summary.csv")
        hashes = {(r["board"], r["build"], int(r["scale"]), int(r["frame"])): r["sha256"]
                  for r in read(BASE / "results/verified-frames.csv") if r["mode"] == "b"}
        assert len(hashes) == len(frames)
        assert all(hashes[r["board"], r["build"], r["scale"], r["frame"]] == r["sha256"] for r in frames)
        comparison = [{**r, "mode": r["mode"].upper()} for r in history
                      if r["mode"] in ("a", "b") and r["metric"] == "build_us"]
        comparison += [dict(mode="C", **r) for r in timings if r["metric"] == "build_us"]
        write("abc-build.csv", comparison)
    write("timing-summary.csv", timings)
    write("verified-frames.csv", frames)
    write("production-memory.csv", memory)
    print(f"{len(frames)} complete framebuffer hashes matched")
if __name__ == "__main__":
    main()
