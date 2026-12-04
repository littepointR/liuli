"""Count actual selection predicates and emitters in an isolated host build."""
import csv
import os
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/scoped-table-probe"
RESULTS = Path(__file__).resolve().parent / "results"


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(WORK / "build"), LIULI_OUTPUT_SELECTORS="1")
    command = ["cargo", "test", "--offline", "--release", "-p", "liuli-widgets",
               "--features", "design-system,output-routing,routing-trace", "--test", "selected_table",
               "independent_eight_row_tables", "--", "--nocapture"]
    run = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True)
    RESULTS.mkdir(parents=True, exist_ok=True)
    (RESULTS / "table-probe.log").write_text(run.stdout)
    run.check_returncode()
    batches = []
    for line in run.stdout.splitlines():
        if match := re.fullmatch(r"BATCH (\d+) (.+)", line):
            batches.append(dict(batch=int(match[1]), message=match[2], CANDIDATE=[], EVALUATE=[]))
        elif match := re.fullmatch(r"(CANDIDATE|EVALUATE) (\d+)", line):
            batches[-1][match[1]].append(int(match[2]))
    # Each row has one surface and one cell. The two eight-row tables use independent
    # fields. A theme change remounts from the model and bypasses the local emitters.
    assert [len(row["CANDIDATE"]) for row in batches] == [16, 16, 16, 32, 0, 0, 32, 32, 32]
    assert [len(row["EVALUATE"]) for row in batches] == [2, 4, 2, 8, 0, 0, 4, 0, 4]
    def keys(base, *indices):
        return {base + 100 + 16 * i + off for i in indices for off in [0, 1]}
    expected = [keys(50, 0), keys(50, 0, 7), keys(500, 7), keys(50, 7, 5) | keys(500, 7, 2),
                set(), set(), keys(50, 3) | keys(500, 4), set(), keys(50, 0) | keys(500, 0)]
    with (RESULTS / "table-routing.csv").open("w", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(["batch", "message", "candidate_checks", "output_calls", "output_keys"])
        for row, expected_keys in zip(batches, expected, strict=True):
            assert set(row["EVALUATE"]) == expected_keys, row
            writer.writerow([row['batch'], row['message'], len(row["CANDIDATE"]), len(row["EVALUATE"]),
                             "|".join(map(str, row["EVALUATE"]))])


if __name__ == "__main__":
    main()
