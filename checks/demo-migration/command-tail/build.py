"""Freeze one checkout and link each U545 Mono variant with the same compiler and paths."""
import csv
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / "target/command-tail"
RESULT = HERE.parent / "results"
TRIPLE = "thumbv8m.main-none-eabi"


def build(source, name, gate, animations=8, pointer=False):
    env = {k: v for k,v in os.environ.items() if not k.startswith("LIULI_")}
    cargo = WORK / "final-cargo"
    env.update(CARGO_TARGET_DIR=str(cargo), LIULI_MAX_ANIMATIONS=str(animations),
               LIULI_OUTPUT_ANIMATION_TAIL=str(gate))
    if pointer:
        env["LIULI_POINTER"] = "1"
    cmd = [sys.executable, source/"tools/build-ui.py", "--offline", "--locked",
           "--app", source/"apps/mono-demo/Cargo.toml",
           "--firmware", source/"boards/nucleo-u545re-q/Cargo.toml", "--", "--target", TRIPLE,
           "--release", "--features", "showcase", "--bin", "mono-showcase"]
    with (WORK / (name+".log")).open("w") as out:
        subprocess.run(cmd, env=env, cwd=source, stdout=out, stderr=subprocess.STDOUT, check=True)
    elf = WORK / (name+".elf")
    shutil.copyfile(cargo / TRIPLE / "release/mono-showcase", elf)
    return image_stats(name, elf)


def image_stats(name, elf):
    binary = elf.with_suffix(".bin")
    subprocess.run(["arm-none-eabi-objcopy", "--remove-section", ".gnu.sgstubs",
                    "-O","binary", elf, binary], check=True)
    assert 0 < binary.stat().st_size <= 512*1024, binary
    sizes = subprocess.check_output(["arm-none-eabi-size","-A",elf], text=True)
    sections = dict(re.findall(r"^(\.\w+)\s+(\d+)\s+\d+$",sizes,re.M))
    return dict(variant=name, flash=binary.stat().st_size, ram=int(sections[".data"])+int(sections[".bss"]),
                elf_sha256=hashlib.sha256(elf.read_bytes()).hexdigest(),
                image_sha256=hashlib.sha256(binary.read_bytes()).hexdigest())


def main():
    WORK.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as temp:
        source = Path(temp)
        for path in ["Cargo.toml","Cargo.lock","README.md","LICENSE"]:
            shutil.copyfile(ROOT/path, source/path)
        for path in ["crates", "boards/nucleo-u545re-q", "host", "tools", "apps"]:
            shutil.copytree(ROOT/path, source/path, ignore=shutil.ignore_patterns("target",".DS_Store","__pycache__"))
        rows = [build(source, "product-old", 0), build(source, "product-new", 1),
                build(source, "noanim-old", 0, 0), build(source, "noanim-new", 1, 0)]
        assert rows[2]["image_sha256"] == rows[3]["image_sha256"], rows[2:]
        shutil.copyfile(HERE/"u545.rs", source/"boards/nucleo-u545re-q/src/bin/mono_showcase.rs")
        rows.extend([build(source, "probe-old", 0, pointer=True), build(source, "probe-new", 1, pointer=True)])
    archive_products(rows)


def archive_products(rows):
    with tarfile.open(RESULT / "command-tail-products.tar.gz", "w:gz") as archive:
        for row in rows:
            name = row["variant"]
            if not name.startswith("probe-"):
                archive.add(WORK / (name+".elf"), arcname=name+".elf")
    with (RESULT/"command-tail-images.csv").open("w",newline="") as out:
        w=csv.DictWriter(out,fieldnames=rows[0])
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
