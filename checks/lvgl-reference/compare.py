"""Replay matching public UI intents in LVGL and Liuli and export per-renderer evidence."""
import argparse
import csv
import hashlib
import html
import json
import shutil
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BOARD = ROOT / "boards/qemu-m4"
SIZES = ((320, 240), (800, 480), (240, 536))
VARIANTS = ((240, 536, "ar-large-dark"), (320, 240, "en-long-large"), (800, 480, "zh-large"))
APPLICATION = next(path for path in (ROOT / "apps/lvgl-widgets", ROOT / "liuli-lvgl-widgets")
                   if (path / "Cargo.toml").is_file())
INTENTS = dict(line.split("\t") for line in (HERE / "intents.tsv").read_text().splitlines())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def collect_states(directory):
    states = {}
    for line in (directory / "states.tsv").read_text().splitlines():
        name, intent, timestamp = line.split("\t")
        if name in states:
            raise ValueError(f"{directory}: duplicate checkpoint {name}")
        states[name] = (intent, int(timestamp))
    if [(name, value[0]) for name, value in states.items()] != list(INTENTS.items()):
        raise ValueError(f"{directory}: observed intent sequence differs from intents.tsv")
    return states


def compare(output):
    reference = json.loads((output / "upstream/result.json").read_text())
    reference_frames = {(r["width"], r["height"], r["page"]): r for r in reference["frames"]}
    results = []
    traces = {}
    for w, h in SIZES:
        size = f"{w}x{h}"
        c = output / "upstream" / size
        rust = output / "native" / size
        board_dir = output / "board" / size / "lvgl"
        with (rust / "metrics.tsv").open() as data:
            metrics = {
                row["name"]: {key: (value if key == "shot_status" else int(value))
                              for key, value in row.items() if key != "name"}
                for row in csv.DictReader(data, delimiter="\t")
            }
        with (rust / "observations.tsv").open() as data:
            native_observations = {row["name"]: row for row in csv.DictReader(data, delimiter="\t")}
        c_observations = json.loads((c / "observations.json").read_text())
        c_states = collect_states(c)
        rust_states = collect_states(rust)
        board = json.loads((board_dir / "result.json").read_text())
        frames = {r["name"]: r for r in board["frames"]}
        if list(frames) != list(INTENTS) or sha(rust / "input.trace") != board["trace_sha256"]:
            raise ValueError(f"{size}: board did not replay the native intent trace")
        traces[size] = dict(lvgl=sha(c / "input.trace"), liuli=board["trace_sha256"],
                            liuli_firmware=board["firmware_sha256"])
        for name, intent in INTENTS.items():
            raw = rust / (name + ".rgb565")
            rust_hash = sha(raw)
            if raw.stat().st_size != w*h*2 or rust_hash != frames[name]["sha256"]:
                raise ValueError(f"{size}/{name}: independent native host differs from Cortex-M4")
            cpp = reference_frames[w, h, name]
            if cpp["intent"] != intent or cpp["ms"] != c_states[name][1] or frames[name]["ms"] != rust_states[name][1]:
                raise ValueError(f"{size}/{name}: intent or capture time lost")
            results.append(dict(size=size, name=name, intent=intent, lvgl_ms=cpp["ms"],
                                liuli_ms=frames[name]["ms"], pixels=w*h, liuli_metrics=metrics[name], liuli_observations=native_observations[name],
                                lvgl_observations=c_observations.get(name, {}),
                                lvgl_rgb888_sha256=cpp["rgb888_sha256"], liuli_rgb565le_sha256=rust_hash))
    variants = []
    for w, h, name in VARIANTS:
        path = output / "adversarial" / f"{w}x{h}-{name}"
        states = [line.split("\t") for line in (path / "states.tsv").read_text().splitlines()]
        if [row[0] for row in states] != ["profile", "keyboard", "birthday", "chart-pressed", "product"]:
            raise ValueError(f"{path}: missing localized checkpoint")
        captured = [dict(name=key, intent=intent, ms=int(stamp), rgb565le_sha256=sha(path / (key + ".rgb565")))
                    for key, intent, stamp in states]
        variants.append(dict(variant=name, size=f"{w}x{h}", trace=sha(path / "input.trace"), frames=captured))
    assets = {p.name: sha(p) for p in sorted((APPLICATION / "assets").iterdir())
              if p.suffix in (".lf4", ".l565", ".ttf")}
    widgets = next(path for path in (ROOT / "crates/widgets", ROOT / "liuli-widgets")
                   if (path / "examples/assets/ime_body16.lf4").is_file())
    assets["ime_body16.lf4"] = sha(widgets / "examples/assets/ime_body16.lf4")
    source = {"revision": None}
    receipt = ROOT / "sdk-source.json"
    if (ROOT / ".git").exists() and shutil.which("git"):
        git = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True)
        if git.returncode == 0:
            source.update(revision=git.stdout.strip(),
                          dirty=bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT).strip()))
    elif receipt.is_file():
        source = json.loads(receipt.read_text())
    source["rustc"] = subprocess.check_output(["rustc", "--version"], text=True).strip()
    return dict(
        revision=reference["expected_revision"], liuli_source=source,
        source_verification=reference["source_verification"], native_assets=assets, adversarial=variants,
        renderer="RGB565, single display, software rendering", lvgl_seed=42,
        lvgl_host_cm4_checked=True, liuli_host_cm4_checked=True,
        qemu=reference["qemu"], lvgl_firmware=reference["firmware_sha256"],
        lvgl_configuration_sha256=sha(HERE / "lv_conf.h"), lvgl_assets=reference["assets"],
        traces=traces, checkpoints=results,
    )


def gallery(out, records):
    adversarial = "".join(f'<li>{r["variant"]} · {r["size"]} ' +
                         " ".join(f'<a href="adversarial/{r["size"]}-{r["variant"]}/{f["name"]}.png">{f["name"]}</a>'
                                  for f in r["frames"]) + "</li>" for r in records["adversarial"])
    options = "".join(f'<option>{html.escape(size)}</option>' for size in records["traces"])
    states = "".join(f'<option value="{name}">{html.escape(intent)}</option>' for name,intent in INTENTS.items())
    (out / "index.html").write_text(f"""<!doctype html><html lang="en"><meta charset="utf-8">
<title>Widgets Demo comparison</title><style>body{{font:16px system-ui;margin:2em;color:#24292f}}
main{{display:flex;flex-wrap:wrap;gap:2em}}figure{{margin:1em 0}}img{{display:block;max-width:100%;image-rendering:pixelated}}
label{{margin-right:1em}}figcaption{{margin-bottom:.4em}}</style><h1>Widgets Demo comparison</h1>
<label>Panel <select id="panel">{options}</select></label><label>Intent <select id="intent">{states}</select></label>
<main><figure><figcaption>LVGL 9.6.0 · Cortex-M4</figcaption><img id="lvgl" alt="LVGL framebuffer"></figure>
<figure><figcaption>Liuli · Cortex-M4</figcaption><img id="liuli" alt="Liuli framebuffer"></figure></main>
<h2>Liuli language and font checks</h2><ul>{adversarial}</ul>
<p><a href="result.json">Input traces, hashes and capture times</a></p>
<script>function redraw(){{lvgl.src='upstream/'+panel.value+'/'+intent.value+'.png';
liuli.src='board/'+panel.value+'/lvgl/'+intent.value+'.png'}}panel.onchange=redraw;intent.onchange=redraw;redraw()</script>
""")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--upstream", type=Path, help="already verified local LVGL source directory")
    sources.add_argument("--archive", type=Path, help="offline pinned source archive with verified SHA-256")
    parser.add_argument("--out", type=Path, default=ROOT / "target/lvgl-semantic")
    parser.add_argument("--offline", action="store_true", help="use cached Rust dependencies")
    args = parser.parse_args()
    out = args.out.resolve()
    reference = [sys.executable, str(BOARD / "run_reference.py"), "--out", str(out / "upstream")]
    if args.upstream:
        reference.extend(["--upstream", str(args.upstream.resolve())])
    if args.archive:
        reference.extend(["--archive", str(args.archive.resolve())])
    subprocess.run(reference, cwd=ROOT, check=True)
    offline = ["--offline"] if args.offline else []
    native_command = ["cargo", "run", "--locked", *offline, "--manifest-path", str(APPLICATION / "Cargo.toml"),
                      "--example", "semantic-reference"]
    for w, h in SIZES:
        size = f"{w}x{h}"
        native = out / "native" / size
        subprocess.run([*native_command, "--", str(w), str(h), str(native)], cwd=ROOT, check=True)
        subprocess.run([sys.executable, str(BOARD / "run.py"), *offline, "--demo", "lvgl", "--size", size,
                        "--trace", str(native / "input.trace"), "--out", str(out / "board" / size)],
                       cwd=ROOT, check=True)
    for w, h, variant in VARIANTS:
        directory = out / "adversarial" / f"{w}x{h}-{variant}"
        subprocess.run([*native_command, "--features", "international", "--", str(w), str(h),
                        str(directory), variant], cwd=ROOT, check=True)
    result = compare(out)
    gallery(out, result)
    (out / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"PASSED {len(result['checkpoints'])} shared intent checkpoints; {out / 'index.html'}")


if __name__ == "__main__":
    main()
