"""Verify scoped updates from archived replay records without device access."""
import base64
import csv
import hashlib
import gzip
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
BASE = HERE.parent / "demo-migration"
sys.path.insert(0, str(BASE))
from product_evidence import archive_digests, verify_products


def rows(name, folder=RESULTS, delimiter=","):
    with (folder / name).open(newline="") as stream:
        return list(csv.DictReader(stream, delimiter=delimiter))


def main():
    verify_products(RESULTS)
    for name, count in [("apps-input.csv", 302), ("mono-plan-input.csv", 86)]:
        current = rows(name)
        assert len(current) == count
        for old, new in zip(rows(name, BASE / "results"), current, strict=True):
            for key in ("case", "animation_capacity", "time_ms", "raw_input", "full_hash"):
                assert old[key] == new[key], (name, key, old, new)
            assert new["commands_equal"] == new["framebuffer_equal"] == "true"
            assert new["routed_hash"] == new["full_hash"]

    widget = rows("widget-input.csv")
    assert len(widget) == 316
    assert all(r["command_count"] == r["full_command_count"]
               and r["screen_fnv64"] == r["full_screen_fnv64"] for r in widget)
    assert rows("menu-direct.csv") == rows("menu-direct.csv", BASE / "results")
    level = rows("widget-level.csv")
    assert len(level) == 16 and all(r["screen_fnv64"] == r["full_screen_fnv64"] for r in level)
    thermal = rows("terminal-samples.csv")
    assert len(thermal) == 42 and thermal[-1]["sequence"] == "38"
    assert all(r["commands_equal"] == r["pixels_equal"] == "true" for r in thermal)

    plans = {r["product"]: r for r in rows("production-plans.csv")}
    assert int(plans["u545-mono"]["max_sources"]) == 10
    assert int(plans["h743-showcase"]["max_sources"]) == 7
    template = rows("template-bindings.csv")
    assert len(template) == 4 and len({r["static_ram"] for r in template}) == 1
    archive_digests(RESULTS / "template-bindings-elfs.tar.gz", {
        f'{r["variant"]}/{r["target"]}.elf': r["sha256"] for r in template
    })
    assert len(rows("sdk-archives.csv")) == 16
    selection = rows("table-routing.csv")
    assert [(int(r["candidate_checks"]), int(r["output_calls"])) for r in selection] == [
        (16, 2), (16, 4), (16, 2), (32, 8), (0, 0), (0, 0), (32, 4), (32, 0), (32, 4)
    ]

    web = rows("doc-wasm.csv")
    record, = rows("doc-wasm-artifact.tsv", delimiter="\t")
    assert len(web) == int(record["rgb565_frames"]) == 4156
    assert len({(r["scene"], r["profile"]) for r in web}) == 31 * 7
    original, = rows("doc-original-input.tsv", delimiter="\t")
    if "matched_inputs" in original:
        assert int(original["matched_inputs"]) == 4097
        assert 0 < int(original["original_pixels"]) <= 4097
    else:
        assert int(original["identical_frames"]) == 4097
    site = gzip.decompress((RESULTS / "site-asset.js.gz").read_bytes())
    assert hashlib.sha256(site).hexdigest() == record["site_asset_sha256"]
    payload = re.fullmatch(rb'window\.LIULI_WASM_B64 = "([A-Za-z0-9+/=]+)";\n', site)
    wasm = base64.b64decode(payload[1], validate=True)
    assert hashlib.sha256(wasm).hexdigest() == record["wasm_sha256"]
    print("Verified both hardware replays, linked products, native and published web frames, and scoped update evidence.")


if __name__ == "__main__":
    main()
