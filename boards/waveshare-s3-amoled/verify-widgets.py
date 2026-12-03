"""Verify each native Widgets scene against a captured ESP32-S3 UART log."""
import argparse
import re
from pathlib import Path


FRAME = re.compile(r"widgets_replay ms=(\d+) page=(\d+) fnv=([0-9a-f]{8}) update_present_us=(\d+)")


def fnv32(data):
    value = 2166136261
    for byte in data:
        value = ((value ^ byte) * 16777619) & 0xffffffff
    return value


def verify(reference, log):
    page_ids = {"page.profile": 0, "page.analytics": 1, "page.shop": 2,
                "page.profile-returned": 0, "page.analytics-returned": 1, "page.shop-returned": 2}
    current_page = None
    scenes = {}
    for row in (reference / "states.tsv").read_text().splitlines():
        name, intent, ms = row.split("\t")
        pixels = (reference / (name + ".rgb565")).read_bytes()
        if len(pixels) != 240 * 536 * 2 or ms in scenes:
            raise ValueError(f"{name}: invalid reference dimensions or duplicate timestamp")
        current_page = page_ids.get(intent, current_page)
        if current_page is None:
            raise ValueError(f"{name}: missing page intent")
        scenes[ms] = name, current_page, fnv32(pixels)
    if not scenes:
        raise ValueError("empty scene reference")
    seen = set()
    for ms, page, digest, elapsed in FRAME.findall(log):
        if ms not in scenes:
            continue  # the mirror can also report intermediate moves
        name, expected_page, expected = scenes[ms]
        if int(digest, 16) != expected or int(page) != expected_page:
            raise ValueError(f"{name} at {ms} ms: page={page}, RGB565 FNV={digest}, expected {expected:08x}")
        seen.add(ms)
        print(f"{name}: page={page}, FNV={digest}, update and panel submission {elapsed} us")
    missing = [v[0] for ms, v in scenes.items() if ms not in seen]
    if missing:
        raise ValueError(f"missing board checkpoints: {', '.join(missing)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", required=True, type=Path)
    parser.add_argument("--log", required=True, type=Path)
    args = parser.parse_args()
    verify(args.reference, args.log.read_text(errors="replace"))
