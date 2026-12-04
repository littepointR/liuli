"""Collect per-frame application calls from the four complex-page regression builds."""
import argparse
import csv
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
COLUMNS = (
    "layers animation_slots width_px time_ms event layout_projection page_build count_text "
    "room_text load_progress armed_toggle status_palette inventory_rows"
).split()


def collect(consumer, layers, animations):
    features = "liuli/host-testing" + (",liuli/layers" if layers else "")
    env = dict(os.environ, LIULI_MAX_ANIMATIONS=str(animations))
    result = subprocess.run(
        ["cargo", "test", "--offline", "--release", "--features", features,
         "--test", "complex_outputs", "--", "--nocapture", "--test-threads=1"],
        cwd=consumer, env=env, stdout=subprocess.PIPE, text=True, check=True,
    )
    records = []
    for line in result.stdout.splitlines():
        _, marker, values = line.partition("complex-calls,")
        if marker:
            record = [layers, animations, *next(csv.reader([values]))]
            if len(record) != len(COLUMNS):
                raise ValueError(f"malformed trace row: {line}")
            records.append(record)
    if {r[2] for r in records} != {"96", "160"}:
        raise ValueError("missing complex-page trace")
    return records


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--consumer", type=Path, default=HERE.parent / "capacity-consumer")
    parser.add_argument("--out", type=Path, default=HERE / "results/complex-calls.csv")
    args = parser.parse_args()
    rows = [row for animations in [8, 0] for layers in [0, 1]
            for row in collect(args.consumer.resolve(), layers, animations)]
    with args.out.open("w", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(COLUMNS)
        writer.writerows(rows)
    print(f"{len(rows)} frame and commit records")
