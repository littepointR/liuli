"""Compare product input, state and visible output across two desktop or Web runs."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path


def compare(previous, current, released_menu=False):
    desktop = ("case", "animation_capacity", "time_ms", "raw_input", "routed_hash", "full_hash",
               "commands_equal", "framebuffer_equal", "messages", "page", "focus", "scroll", "model")
    web = ("scene", "profile", "width", "height", "event", "value", "x", "y", "time_ms",
           "stage_commands", "text_utf8_hex", "rgb565_sha256", "invert")
    approved = {}
    if released_menu:
        with (Path(__file__).parent / "results/menu-inversion-reference.csv").open(newline="") as f:
            approved = {(r["scene"], r["profile"], r["time_ms"]): (r["old_sha256"], r["full_sha256"])
                        for r in csv.DictReader(f)}
    with previous.open(newline="") as old, current.open(newline="") as new:
        a, b = csv.DictReader(old), csv.DictReader(new)
        fields = web if "scene" in (a.fieldnames or ()) else desktop
        for reader in (a, b):
            missing = set(fields).difference(reader.fieldnames or ())
            if missing:
                raise ValueError(f"missing checkpoint fields: {sorted(missing)}")
        count = 0
        for count, (left, right) in enumerate(zip_longest(a, b), 1):
            if left is None or right is None:
                raise ValueError(f"checkpoint count differs at record {count}")
            for field in fields:
                if released_menu and field == "rgb565_sha256":
                    pair = approved.pop((left["scene"], left["profile"], left["time_ms"]), None)
                    if pair is not None:
                        if (left[field], right[field]) != pair:
                            raise ValueError(f"unrecognized menu inversion frame at record {count}")
                        continue
                if left[field] != right[field]:
                    raise ValueError(f"record {count} ({left[fields[0]]} at {left['time_ms']} ms): "
                                     f"{field} changed from {left[field]!r} to {right[field]!r}")
        if approved:
            raise ValueError("missing historical inversion frames")
        if count == 0:
            raise ValueError("empty replay")
        return count


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--released-menu", action="store_true", help="require the ten approved full-frame OLED preview hashes")
    args = parser.parse_args()
    print(f"Matched {compare(args.baseline, args.candidate, args.released_menu)} checkpoints")
