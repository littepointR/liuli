"""Verify the checked-in evidence without connecting a probe or building a firmware."""
import base64
import csv
import gzip
import hashlib
from pathlib import Path
import re
from product_evidence import verify_products

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def rows(name, delimiter=","):
    with (RESULTS / name).open(newline="") as stream:
        return list(csv.DictReader(stream, delimiter=delimiter))


def main():
    verify_products(RESULTS)
    for name, count in [("apps-input.csv", 302), ("mono-plan-input.csv", 86)]:
        captures = rows(name)
        assert len(captures) == count
        assert all(r["commands_equal"] == r["framebuffer_equal"] == "true"
                   and r["routed_hash"] == r["full_hash"] for r in captures)
    widget = rows("widget-input.csv")
    assert len(widget) == 316
    assert all(r["screen_fnv64"] == r["full_screen_fnv64"]
               and r["command_count"] == r["full_command_count"] for r in widget)
    samples = rows("terminal-samples.csv")
    assert len(samples) == 42 and samples[-1]["sequence"] == "38"
    assert all(r["commands_equal"] == r["pixels_equal"] == "true" for r in samples)
    ime = rows("ime-pointer.csv")
    assert len(ime) == 60 and sum(r["tree_reused"] == "true" for r in ime) == 44
    assert len(rows("menu-direct.csv")) == 34
    assert len(rows("sdk-archives.csv")) == 16

    site = gzip.decompress((RESULTS / "site-asset.js.gz").read_bytes())
    payload = re.fullmatch(rb'window\.LIULI_WASM_B64 = "([A-Za-z0-9+/=]+)";\n', site)
    wasm = base64.b64decode(payload[1], validate=True)
    record, = rows("doc-wasm-artifact.tsv", "\t")
    assert hashlib.sha256(wasm).hexdigest() == record["wasm_sha256"]
    assert hashlib.sha256(site).hexdigest() == record["site_asset_sha256"]
    web = rows("doc-wasm.csv")
    assert len(web) == int(record["rgb565_frames"]) == 4097
    assert len({(r["scene"], r["profile"]) for r in web}) == 31 * 7
    print("Verified board and product archives, application replays and archived site module.")


if __name__ == "__main__":
    main()
