"""Link the SDK's two brightness declarations with direct and field-based mounting."""
import csv
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "target/scoped-template-cost"
RESULTS = HERE / "results"
TEMPLATE = ROOT / "templates/device-ui"
DIRECT = {
    'bind!(Input::Brightness, "{:>3}%")':
        '&const { text_output!([v = Input::Brightness.source()], "{:>3}%", v) }',
    'bind!(Input::Brightness)': '&const { Output::slider(Input::Brightness.source()) }',
}


def prepare():
    for path in ["src", "examples"]:
        (WORK / path).mkdir(parents=True, exist_ok=True)
    for name in ["build.rs", "link.x", "memory.x"]:
        shutil.copy2(ROOT / "checks/cost-probe" / name, WORK / name)
    shutil.copy2(TEMPLATE / "examples/capacity.rs", WORK / "examples/capacity.rs")
    manifest = (TEMPLATE / "Cargo.toml").read_text()
    manifest = "\n".join(line for line in manifest.splitlines() if not line.startswith("liuli-sim="))
    for package, directory in [("liuli", "liuli"), ("liuli-widgets", "widgets")]:
        prefix = package + "={version="
        assert manifest.count(prefix) == 1
        path = (ROOT / "crates" / directory).as_posix()
        manifest = manifest.replace(prefix, f'{package}={{path="{path}",version=')
    (WORK / 'Cargo.toml').write_text(manifest + '\n[profile.release]\nopt-level="s"\nlto=true\npanic="abort"\ncodegen-units=1\n')
    source = (ROOT / "checks/cost-probe/src/main.rs").read_text()
    probe = source[source.index("struct Sink;"):]
    shutil.copytree(ROOT / "checks/cost-probe/assets", WORK / "assets", dirs_exist_ok=True)
    probe = probe.replace("Engine::<Label>", "Engine::<Device>").replace("64, 32", "128, 64")
    probe = probe.replace('    #[cfg(feature = "dict")]\n    black_box(&liuli_widgets::ime::DEFAULT_PINYIN_DICT);',
                          '    let _ = black_box(e.try_message(Message::Brightness(black_box(70)), InstantMs(8), false));')
    (WORK / "src/main.rs").write_text(
        '#![no_std]\n#![no_main]\nuse core::hint::black_box;\nuse liuli::prelude::*;\nuse device_ui::{Device, Message};\n'
        'static mut STORAGE: Storage = Storage::ZERO;\nstatic mut BAND: [u16; 128*8] = [0; 128*8];\n'+probe)
    return (TEMPLATE / "src/lib.rs").read_text()


def main():
    RESULTS.mkdir(parents=True, exist_ok=True)
    application = prepare()
    env = {k: v for k, v in os.environ.items() if not k.startswith("LIULI_")}
    env.update(CARGO_TARGET_DIR=str(WORK / "cargo"), LIULI_METRICS="0", LIULI_DMA="0")
    command = [sys.executable, ROOT / "tools/build-ui.py", "--offline", "--app", WORK / "Cargo.toml"]
    rows = []
    with tarfile.open(RESULTS / "template-bindings-elfs.tar.gz", "w:gz") as archive:
        for mode in ["direct", "field"]:
            source = application
            if mode == "direct":
                for new, old in DIRECT.items():
                    assert source.count(new) == 1
                    source = source.replace(new, old)
                source = source.replace("use liuli_widgets::{ButtonVariant, Theme, bind};", "use liuli_widgets::{ButtonVariant, Theme};")
            (WORK / "src/lib.rs").write_text(source)
            for target in ["thumbv8m.main-none-eabi", "thumbv7em-none-eabihf"]:
                subprocess.run([*command, "--", "--release", "--bin", "device-ui", "--target", target], env=env, check=True)
                elf = WORK / "cargo" / target / "release/device-ui"
                image = WORK / (f"{mode}-{target}.bin")
                subprocess.run(["arm-none-eabi-objcopy", "-O", "binary", elf, image], check=True)
                size = subprocess.check_output(["arm-none-eabi-size", elf], text=True).splitlines()[-1].split()
                rows.append(dict(target=target, variant=mode, flash_bytes=image.stat().st_size,
                                 static_ram=int(size[1])+int(size[2]), sha256=hashlib.sha256(elf.read_bytes()).hexdigest()))
                archive.add(elf, arcname=f"{mode}/{target}.elf")
    for target in {row["target"] for row in rows}:
        direct, field = [row for row in rows if row["target"] == target]
        assert field["static_ram"] == direct["static_ram"], (target, direct, field)
    with (RESULTS / "template-bindings.csv").open("w", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
