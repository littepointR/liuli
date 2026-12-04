"""Count actual selection predicates and emitters in an isolated host build."""
import csv
import os
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/scoped-table-probe"
RESULTS = Path(__file__).resolve().parent / "results"


def replace(path, original, new):
    text = path.read_text()
    if text.count(original) != 1:
        raise RuntimeError(f"unrecognized instrumentation site: {path.name}: {original}")
    path.write_text(text.replace(original, new))


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    source = WORK / "source"
    shutil.copytree(ROOT, source, dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns(".git", "target", "results", "__pycache__", ".DS_Store"))
    widgets = source / "crates/widgets/src/data.rs"
    replace(widgets, "fn changed(key: Key, old: u64, new: u64) -> bool {",
            'fn changed(key: Key, old: u64, new: u64) -> bool { extern crate std; std::eprintln!("CANDIDATE {}", key.0);')
    properties = source / "crates/liuli/src/properties.rs"
    replace(properties, 'program.emit(values, key, j)?;',
            'extern crate std; std::eprintln!("EVALUATE {}", key.0); program.emit(values, key, j)?;')
    regression = source / "crates/widgets/tests/selected_table.rs"
    replace(regression, "live.message(now, msg, true).unwrap();",
            'eprintln!("BATCH {i} {msg:?}"); live.message(now, msg, true).unwrap();')
    env = dict(os.environ, CARGO_TARGET_DIR=str(WORK / "build"), LIULI_OUTPUT_SELECTORS="1")
    command = ["cargo", "test", "--offline", "--release", "-p", "liuli-widgets",
               "--features", "design-system,output-routing", "--test", "selected_table",
               "independent_eight_row_tables", "--", "--nocapture"]
    run = subprocess.run(command, cwd=source, env=env, stdout=subprocess.PIPE,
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
