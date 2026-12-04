"""Check measured images, firmware sections, target replays, and archived product ELFs."""
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile


def archive_digests(path, expected):
    with tarfile.open(path) as archive:
        for path, digest in expected.items():
            with archive.extractfile(path) as stream:
                assert hashlib.file_digest(stream, "sha256").hexdigest() == digest, path


def verify_products(results):
    def rows(name):
        with (results / name).open(newline="") as stream:
            return list(csv.DictReader(stream))

    env = dict(os.environ, LIULI_REPLAY_RESULTS=str(results))
    subprocess.run([sys.executable, Path(__file__).resolve().parents[1] / "property-replay/verify.py", "--workspace"],
                   env=env, check=True)
    images = {}
    for board in ["u545", "h743"]:
        for variant in ["production", "timing", "counts"]:
            meta = json.loads((results / board / f"c-{variant}.json").read_text())
            images[f"{board}-c-{variant}"] = meta["elf_sha256"]
    archive_digests(results / "firmware.tar.gz", images)
    costs = rows("active-label.csv") + rows("static-label.csv")
    assert len(costs) == 8
    archive_digests(results / "footprint-elfs.tar.gz", {
        row["board"] + "/" + row["variant"] + ".elf": row["elf_sha256"] for row in costs
    })
    products = rows("production-plans.csv")
    assert {r["product"] for r in products} == {"u545-mono", "h743-lvgl", "h743-studio", "h743-showcase"}
    archive_digests(results / "production-elfs.tar.gz", {
        r["product"] + "/firmware.elf": r["elf_sha256"] for r in products
    })
    xtensa = rows("s3-products.csv")
    assert {r["product"] for r in xtensa} == {"s3-showcase", "s3-alarms", "s3-lvgl"}
    archive_digests(results / "s3-products.tar.gz", {
        r["product"] + "/liuli_amoled." + suffix: r[field]
        for r in xtensa for suffix, field in [("bin", "image_sha256"), ("elf", "elf_sha256")]
    })
    qemu = json.loads((results / "qemu.json").read_text())
    assert {r["demo"] for r in qemu} == {"mono", "widget", "menu", "studio", "settings", "terminal", "alarms", "lvgl"}
    assert sum(len(r["frames"]) for r in qemu) == 24
