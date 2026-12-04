"""Archive the final linked board products, capacity plans and build logs."""
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PRODUCTS = ROOT / "target/demo-migration-products"
RESULTS = Path(os.environ.get("LIULI_REPLAY_RESULTS", Path(__file__).resolve().parent / "results")).resolve()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sections(elf):
    output = subprocess.check_output(["arm-none-eabi-size", "-A", elf], text=True)
    return {name: int(size) for name, size in re.findall(r"^(\.\S+)\s+(\d+)\s+\d+$", output, re.M)}


def planned_firmware(archive, name, scratch):
    mono = name == "u545-mono"
    directory = PRODUCTS / name
    triple = "thumbv8m.main-none-eabi" if mono else "thumbv7em-none-eabihf"
    release = directory / "cargo" / triple / "release"
    elf = release / ("mono-showcase" if mono else "liuli-fk743m2")
    image = scratch / f"{name}.bin"
    subprocess.run(["arm-none-eabi-objcopy", "--remove-section", ".gnu.sgstubs", "--gap-fill", "0xff",
                    "-O", "binary", elf, image], check=True)
    if not mono:
        product = directory / ("lvgl-widgets" if name == "h743-lvgl" else "widget-demo")
        assert digest(product.with_suffix(".bin")) == digest(image)
        assert digest(product.with_suffix(".elf")) == digest(elf)
    assert image.stat().st_size <= (512 * 1024 if mono else 2 * 1024 * 1024)
    capacity, = (release / "build").rglob("capacity.rs")
    fields = dict(re.findall(r"pub const (\w+): \w+ = (\w+);", capacity.read_text()))
    assert fields["PLANNED"] == "true"
    assert int(fields["MAX_OUTPUT_SOURCES"]) == int(fields["USED_OUTPUT_SOURCES"]).bit_count()
    sizes = sections(elf)
    core = capacity.parent.parent / "run/stdout"
    engine, = (release / "build/liuli").glob("*/run/stdout")
    cfg = lambda p: sorted(re.findall(r"^cargo::rustc-cfg=(liuli_output_\w+)$", p.read_text(), re.M))
    assert cfg(core) == cfg(engine)
    for p, filename in [(elf, "firmware.elf"), (capacity, "capacity.rs"), (core, "core.cfg"),
                        (engine, "liuli.cfg"), (directory / "build.log", "build.log")]:
        archive.add(p, arcname=f"{name}/{filename}")
    return dict(product=name, target=triple, flash_span=image.stat().st_size,
                static_ram=sizes.get(".data", 0) + sizes.get(".bss", 0),
                max_bindings=fields["MAX_PROPERTY_BINDINGS"], max_sources=fields["MAX_OUTPUT_SOURCES"],
                widget_kinds=fields["USED_WIDGET_KINDS"], output_cfg=" ".join(cfg(core)),
                elf_sha256=digest(elf), image_sha256=digest(image))


def main():
    with tarfile.open(RESULTS / "production-elfs.tar.gz", "w:gz") as archive, tempfile.TemporaryDirectory() as tmp:
        rows = [planned_firmware(archive, p, Path(tmp))
                for p in ["u545-mono", "h743-showcase", "h743-studio", "h743-lvgl"]]
    s3_rows = []
    with tarfile.open(RESULTS / "s3-products.tar.gz", "w:gz") as archive:
        for name in ["s3-showcase", "s3-alarms", "s3-lvgl"]:
            directory = PRODUCTS / name
            elf = directory / "liuli_amoled.elf"
            image = directory / "liuli_amoled.bin"
            data = image.read_bytes()
            # ESP-IDF app descriptor embeds the digest of the linked ELF.
            assert data[0] == 0xe9 and data[176:208].hex() == digest(elf)
            assert data[-32:] == hashlib.sha256(data[:-32]).digest()
            log = next(directory.glob("*.log"))
            for source in [image, elf, log]:
                archive.add(source, arcname=f"{name}/{source.name}")
            s3_rows.append(dict(product=name, image_bytes=len(data), elf_sha256=digest(elf),
                                image_sha256=digest(image)))
    with (RESULTS / "s3-products.csv").open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=s3_rows[0].keys())
        writer.writeheader()
        writer.writerows(s3_rows)
    with (RESULTS / "production-plans.csv").open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0].keys())
        writer.writeheader()
        writer.writerows(rows)
    qemu = []
    for path in sorted((PRODUCTS / "qemu").glob("*/result.json")):
        qemu.append(json.loads(path.read_text()))
    assert len(qemu) == 8 and sum(len(r["frames"]) for r in qemu) == 24
    (RESULTS / "qemu.json").write_text(json.dumps(qemu, indent=2) + "\n")


if __name__ == "__main__":
    main()
