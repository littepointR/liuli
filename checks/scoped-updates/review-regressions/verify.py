"""Compare the fixed engine with the previous C build on identical frames."""
import csv
import hashlib
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "results"
RESULTS = HERE / "results"
CHECKS = HERE.parents[1]
sys.path.insert(0, str(CHECKS / "demo-migration"))
from product_evidence import verify_products


def rows(directory, name):
    with (directory / name).open(newline="") as stream:
        return list(csv.DictReader(stream))


def same_frames(name, fields, count, baseline=PREVIOUS):
    old = rows(baseline, name)
    new = rows(RESULTS, name)
    assert len(new) == count
    for a, b in zip(old, new, strict=True):
        assert all(a[k] == b[k] for k in fields), (name, b)


def main():
    verify_products(RESULTS)
    same_frames("verified-frames.csv", ("board", "build", "scale", "frame", "sha256"), 312)
    for board in ("u545", "h743"):
        counts = f"{board}/c-counts.csv"
        fields = [key for key in rows(PREVIOUS, counts)[0] if not key.endswith("_cycles")]
        same_frames(counts, fields, 3 * 2 * 26)
    native = ("case", "animation_capacity", "time_ms", "raw_input", "routed_hash", "full_hash",
              "commands_equal", "framebuffer_equal")
    same_frames("apps-input.csv", native, 302)
    same_frames("mono-plan-input.csv", native, 86, CHECKS / "demo-migration/results")
    same_frames("doc-wasm.csv", ("scene", "profile", "event", "value", "x", "y", "time_ms", "width", "height", "rgb565_sha256", "invert"), 4156)
    for row in rows(RESULTS, "apps-input.csv"):
        assert row["commands_equal"] == row["framebuffer_equal"] == "true"

    with (RESULTS / "doc-wasm-artifact.tsv").open(newline="") as stream:
        site, = csv.DictReader(stream, delimiter="\t")
    live_js = CHECKS.parent / "docs/assets/liuli-wasm.js"
    assert hashlib.sha256(live_js.read_bytes()).hexdigest() == site["site_asset_sha256"]
    keys = ("board", "scale", "frame", "case", "events", "metric", "samples")
    with (RESULTS / "before-after.csv").open("w", newline="") as out:
        writer = csv.writer(out)
        writer.writerow([*keys, "before_p50", "after_p50", "before_p95", "after_p95", "before_worst", "after_worst"])
        for a, b in zip(rows(PREVIOUS, "timing-summary.csv"), rows(RESULTS, "timing-summary.csv"), strict=True):
            assert all(a[k] == b[k] for k in keys)
            writer.writerow([*(a[k] for k in keys), *(r[k] for k in ("p50", "p95", "worst") for r in (a, b))])
    print("Matched both hardware captures, native and web replays, released site and measured firmware.")


if __name__ == "__main__":
    main()
