"""Build and collect a mounted-output replay against the original A framebuffer captures."""
import csv
import gzip
import hashlib
import os
from pathlib import Path
import shutil
import tarfile
import json
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = HERE.parent / "local-update"
RESULTS = Path(os.environ.get("LIULI_REPLAY_RESULTS", HERE.parent / "workspace-output/results")).resolve()
WORK = ROOT / "target/general-output"
SRC = WORK / "source"
sys.path.insert(0, str(BASE))
import prepare

prepare.SRC, prepare.WORK = SRC, WORK

def export():
    tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
    # Test the actual checkout, including newly introduced modules and assets.
    product = subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard", "-z",
                                       "--", "crates", "apps", "checks/cost-probe/src"], cwd=ROOT)
    for name in filter(None, (tracked + product).decode().split("\0")):
        if Path(name).name == ".DS_Store":
            continue
        dest = SRC / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, dest)
    for name in ["Cargo.toml", "Cargo.lock", "trace.csv", "build.rs", "src/main.rs", "src/device.rs"]:
        dest = SRC / "checks/local-update" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(BASE / name, dest)
    shutil.copy2(HERE / "src/lib.rs", SRC / "checks/local-update/src/lib.rs")
    prepare.replace("apps/settings/src/terminal.rs", "pub struct TerminalLayout {",
                    "pub struct TerminalLayout {\n    pub replay_wrap: bool, pub replay_long_unit: bool,")
    prepare.replace("apps/settings/src/terminal.rs", "    TerminalLayout {\n        active_page,",
                    "    TerminalLayout {\n        replay_wrap: false, replay_long_unit: false,\n        active_page,")
    prepare.replace("apps/settings/src/pages/dashboard.rs", "ui.output(tk::DASH_TEMP_VAL, val, values, &crate::view::TEMPERATURE)",
                    """if _layout.replay_wrap { val.width = Length::Px(19); }
                if _layout.replay_wrap || _layout.replay_long_unit { val.max_lines = 3; }
                const LONG: Output = text_output!([t=crate::view::SettingsInput::Temperature.source()], "{}.{} degrees Celsius",t/10,(t%10).abs());
                ui.output(tk::DASH_TEMP_VAL, val, values, if _layout.replay_long_unit {&LONG} else {&crate::view::TEMPERATURE})""")
    prepare.instrument()
    prepare.replace("crates/core/src/paint.rs", "*rect = next;", "crate::abc_count(5,1); *rect = next;")
    prepare.replace("crates/core/src/paint.rs", "*rect = patch.part_rect;", "crate::abc_count(5,1); *rect = patch.part_rect;")
    prepare.replace("crates/core/src/paint.rs", "*color = new_color;", "crate::abc_count(5,1); *color = new_color;")
    prepare.replace("crates/core/src/paint/palette.rs", "*color = patch.colors[i];", "crate::abc_count(5,1); *color = patch.colors[i];")
    # Evaluate every frame shape with the public planner. Keep the historical
    # board budgets fixed, using the declarations only for the new output pools.
    example = SRC/"checks/local-update/examples/capacity.rs"
    example.parent.mkdir(exist_ok=True)
    shutil.copy2(HERE/"capacity.rs", example)
    env = dict(os.environ, RUSTFLAGS="-Aunexpected_cfgs", LIULI_PLANNED="1",LIULI_MAX_NODES="128",LIULI_MAX_DEPTH="16",LIULI_TEXT_SLOTS_LIMIT="64")
    plan = subprocess.check_output(["cargo","run","--offline","--locked","--release","--quiet",
        "--manifest-path",str(SRC/"checks/local-update/Cargo.toml"),"--features","liuli/scene-planner",
        "--example","capacity"],env=env,text=True)
    (WORK/"output-plan.txt").write_text(plan)
    RESULTS.mkdir(parents=True,exist_ok=True)
    (RESULTS/"output-plan.txt").write_text(plan)
    # Reconstruct A's board readbacks and check each against the original host oracle.
    from collect import decoded
    oracle = WORK / "oracle"
    oracle.mkdir(exist_ok=True)
    hashes = {(r["width"], r["scale"], r["frame"]): r["sha256"]
              for r in csv.DictReader((BASE / "results/host-reference.csv").open())}
    for board,width in [("u545",128),("h743",800)]:
        folder = BASE / "results" / board
        frames = [gzip.decompress((folder/f"a-counts-{i}.frames.gz").read_bytes()) for i in range(3)]
        for r in csv.DictReader((folder/"a-counts.csv").open()):
            if r["run"] != "0": continue
            off, size = int(r["image_offset"]), int(r["image_length"])
            image = decoded(frames[int(r["scale"])][off:off+size], width == 128)
            assert hashlib.sha256(image).hexdigest() == hashes[str(width),r["scale"],r["frame"]]
            (oracle/f"{width}-{r['scale']}-{r['frame']}.bin").write_bytes(image)

if __name__ == "__main__":
    op = sys.argv.pop(1)
    if op == "prepare": export()
    elif op == "build":
        import build
        for token in (WORK/"output-plan.txt").read_text().splitlines()[1].split()[1:]:
            name,value=token.split("=")
            os.environ["LIULI_"+name]=value
        build.main()
    elif op == "collect":
        import collect
        os.environ["LIULI_REPLAY_RESULTS"] = str(RESULTS)
        collect.main()
    elif op == "archive":
        with tarfile.open(RESULTS / "firmware.tar.gz", "w:gz") as bundle:
            for board in ["u545","h743"]:
                for role in ["counts","timing","production"]:
                    elf = WORK / f"{board}-c-{role}"
                    measured = json.loads((RESULTS/board/f"c-{role}.json").read_text())
                    assert hashlib.sha256(elf.read_bytes()).hexdigest() == measured["elf_sha256"]
                    bundle.add(elf, arcname=elf.name)
    else: raise SystemExit("expected prepare, build, collect or archive")
