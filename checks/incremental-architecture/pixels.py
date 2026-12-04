"""Connect the generated output router to Liuli's actual command journal and RGB565 renderer."""
import csv
import os
import shutil
import subprocess
from compile_scene import HERE, generate, read_scene
from run import BUILD, ROOT, SCENE, RESULTS


def replay(mode, *, prepare=None, flags_extra="", capture=None):
    dst = BUILD / "pixel-workspace"
    dst.mkdir(parents=True, exist_ok=True)
    manifest = (ROOT/"Cargo.toml").read_text()
    start, end = manifest.index("members = ["), manifest.index("]", manifest.index("members = ["))
    names = ["core", "render", "text", "liuli", "enhanced"]
    members = ", ".join(f'"crates/{n}"' for n in names)
    (dst/"Cargo.toml").write_text(manifest[:start]+f"members = [{members}"+manifest[end:])
    for n in names:
        shutil.copytree(ROOT/f"crates/{n}", dst/f"crates/{n}", dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns("target", ".DS_Store"))
    engine = dst/"crates/liuli/src/engine.rs"
    with engine.open("a") as out:
        out.write((HERE/"runtime/pixel_adapter.rs").read_text())
    if prepare:
        prepare(dst)
    app = dst/"probe"
    app.mkdir(exist_ok=True)
    generate(app/"panel.rs", SCENE, 10, "worker" if mode == "fixed" else mode)
    families = ["fn family(i: usize) -> families::Family { match i {"]
    for g in read_scene(SCENE, 10):
        module = g.op.split("::")[0]
        families.append(f"{g.start}..{g.end} => families::{module}::FAMILY,")
    families.append("_ => unreachable!(), } }")
    (app/"presentation.rs").write_text("\n".join(families))
    shutil.copy2(HERE/"runtime/widget_families.rs", app/"families.rs")
    (app/"Cargo.toml").write_text('''[workspace]
[package]
name="pixel-probe"
version="0.0.0"
edition="2024"
[lib]
name="panel"
path="panel.rs"
[[bin]]
name="pixel-probe"
path="main.rs"
[dependencies]
liuli={path="../crates/liuli",default-features=false,features=["host-testing","misc-fixed"]}
embedded-graphics-core="=0.4.1"
''')
    shutil.copy2(HERE/"consumer/pixels.rs", app/"main.rs")
    shutil.copy2(HERE/"consumer/inputs.rs", app/"inputs.rs")
    flags = "--cfg deliver -Aunexpected_cfgs"
    if mode in ("worker", "fixed", "table"):
        flags += " --cfg worker_schedule"
    if mode == "fixed":
        flags += " --cfg fixed_header"
    # The overlay restores the original paint.rs mtime when switching back.
    # Keep different engine sources in different Cargo fingerprint directories.
    engine_id = prepare.__name__ if prepare else "original"
    env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_TARGET_DIR=str(BUILD/f"pixel-build-{engine_id}"),
               RUSTFLAGS=(flags+" "+flags_extra).strip(), LIULI_MAX_PROPERTY_BINDINGS="24")
    if capture:
        capture.mkdir(parents=True, exist_ok=True)
        env["PIXEL_CAPTURE"] = str(capture)
    cmd = ["cargo", "run", "--quiet", "--offline", "--release", "--manifest-path",
           str(app/"Cargo.toml"), "--", str(ROOT/"checks/local-update/trace.csv")]
    data = subprocess.check_output(cmd, env=env, text=True)
    rows = list(csv.DictReader(data.splitlines()))
    assert len(rows) == 2 * 33 and all(r["rgb565_equal"] == "true" for r in rows)
    assert all(r["layout_calls"] == "0" and r["path"] == "patch"
               for r in rows if r["events"] in ("T232", "B70") and r["case"] != "same")
    return [dict(mode=mode, **r) for r in rows]


if __name__ == "__main__":
    from run import write_csv
    rows = replay("shared") + replay("worker") + replay("fixed") + replay("table")
    write_csv("pixels.csv", rows)
