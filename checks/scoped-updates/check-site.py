"""Rebuild the shipped module and compare full and routed input on all web demos."""
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TOOLS = HERE.parent / "demo-migration"
WORK = ROOT / "target" / "demo-migration-docs"
RESULTS = Path(os.environ.get("LIULI_DOC_REPLAY_RESULTS", HERE / "results")).resolve()


def records(name):
    with name.open(newline="") as stream:
        return list(csv.DictReader(stream))


def main():
    RESULTS.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, LIULI_DOC_REPLAY_RESULTS=str(RESULTS), LIULI_DOC_TABLE_ROWS="1",
               LIULI_DOC_REPLAY_WORK=str(WORK))
    # Full draft, routed diagnostics and the production build use the current source.
    subprocess.run([sys.executable, TOOLS / "check-doc-wasm.py"], env=env, cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "tools/build-wasm-demos.py"], cwd=ROOT, check=True)
    replay = ["node", TOOLS / "doc-wasm-replay.mjs", WORK]
    subprocess.run([*replay, "--site"], env=env, cwd=ROOT, check=True)

    original = WORK / "same-input"
    original.mkdir(exist_ok=True)
    env.update(LIULI_DOC_REPLAY_RESULTS=str(original), LIULI_DOC_TABLE_ROWS="0")
    subprocess.run(replay, env=env, cwd=ROOT, check=True)
    old = records(TOOLS / "results/doc-wasm.csv")
    new = records(original / "doc-wasm.csv")
    inputs = ["scene", "profile", "width", "height", "event", "value", "x", "y", "time_ms",
              "stage_commands", "text_utf8_hex", "invert"]
    # Chart scrubbing follows the plot. Dropdowns use the installed font and allocated width.
    # Keep the original recordings and pin the corrected frame sequences independently.
    corrected_pixels = {
        "chart": "ac5a1c544a48c8c34d80ebdcbc55b67a451f8f733f6c51365974fbd4e9200e3c",
        "dropdown": "426df90a387954a1a45384a1d8aac840c5c4cce0b12dcec7318a223798a86a95",
    }
    sequences = {scene: hashlib.sha256() for scene in corrected_pixels}
    digest = hashlib.sha256()
    original_pixels = 0
    for before, after in zip(old, new, strict=True):
        assert all(before[k] == after[k] for k in inputs), (before, after)
        pixels = after["rgb565_sha256"]
        original_pixels += pixels == before["rgb565_sha256"]
        if after["scene"] in sequences:
            sequences[after["scene"]].update((pixels + "\n").encode())
        else:
            assert pixels == before["rgb565_sha256"], (before, after)
        digest.update(("\t".join(after[k] for k in inputs + ["rgb565_sha256"]) + "\n").encode())
    assert {scene: seq.hexdigest() for scene, seq in sequences.items()} == corrected_pixels
    assert len(old) == 4097
    with (RESULTS / "doc-original-input.tsv").open("w") as out:
        print("matched_inputs\toriginal_pixels\tinput_pixels_sha256\told_builds\tnew_builds", file=out)
        print(len(old), original_pixels, digest.hexdigest(), sum(int(r["routed_builds"]) for r in old),
              sum(int(r["routed_builds"]) for r in new), sep="\t", file=out)


if __name__ == "__main__":
    main()
