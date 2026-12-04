"""Archive measured artifacts and verify summaries against the unprocessed SRAM reports."""
import argparse
import csv
import hashlib
import json
import math
import statistics
import struct
import tarfile
from run import BUILD, MODES, RESULTS, SCALES, write_csv
from capture import CASES, MAGIC


def records(path):
    with path.open() as f:
        return list(csv.DictReader(f))


def elf_sizes(image):
    if image[:6] != b"\x7fELF\x01\x01":
        raise ValueError("expected a little-endian ELF32")
    offset = struct.unpack_from("<I", image, 32)[0]
    stride, count = struct.unpack_from("<HH", image, 46)
    load, ram = 0, 0
    for i in range(count):
        _, kind, flags, _, _, size = struct.unpack_from("<6I", image, offset+i*stride)
        if flags & 2:
            if kind != 8:  # SHT_NOBITS consumes RAM but no load bytes.
                load += size
            if flags & 1:
                ram += size
    return load, ram


def archive():
    with tarfile.open(RESULTS/"artifacts.tar.gz", "w:gz") as tar:
        for board in ("u545", "h743"):
            for scale in SCALES[board]:
                for mode in MODES:
                    tag = f"{board}-{mode}-{scale}"
                    exe = BUILD/f"{tag}-1-0"/"consumer"
                    tar.add(exe, arcname=f"{tag}/kernel.elf")
                    tar.add(BUILD/f"probe-{board}"/f"{scale}-{mode}.bin",
                            arcname=f"{tag}/report.bin")
                    for slider in (0, 1):
                        dest = BUILD/f"{tag}-{slider}-0"
                        tar.add(dest/"library.d", arcname=f"{tag}/slider-{slider}.d")
                        tar.add(dest/"product", arcname=f"{tag}/slider-{slider}.elf")


def verify():
    summaries = []
    products = {(r["board"],r["scale"],r["mode"],r["slider"]): r
                for r in records(RESULTS/"product-size.csv")}
    with tarfile.open(RESULTS/"artifacts.tar.gz", "r:gz") as tar:
        for board in ("h743", "u545"):
            physical = records(RESULTS/board/"cycles.csv")
            memory = records(RESULTS/board/"memory.csv")
            assert len(physical) == len(MODES)*2*4*31
            assert len(memory) == len(MODES)*2
            flash = json.loads((RESULTS/board/"flash.json").read_text())
            assert flash["before"] == flash["after"]
            for m in memory:
                mode, scale = m["mode"], m["scale"]
                tag = f"{board}-{mode}-{scale}"
                binary = tar.extractfile(f"{tag}/kernel.elf").read()
                assert hashlib.sha256(binary).hexdigest() == m["elf_sha256"]
                words = struct.unpack("<127I", tar.extractfile(f"{tag}/report.bin").read())
                assert words[:3] == (MAGIC, int(m["stack_peak"]), int(m["state_bytes"]))
                for slider in (0, 1):
                    deps = tar.extractfile(f"{tag}/slider-{slider}.d").read()
                    assert (b"/consumer/slider.rs" in deps) == bool(slider)
                    product = tar.extractfile(f"{tag}/slider-{slider}.elf").read()
                    size = products[(board,scale,mode,str(slider))]
                    assert elf_sizes(product) == (int(size["image_bytes"]), int(size["data_bss"]))
                for case_index, case in enumerate(CASES):
                    rows = [r for r in physical if (r["mode"],r["scale"],r["case"]) == (mode,scale,case)]
                    rows.sort(key=lambda r: int(r["run"]))
                    cycles = [int(r["cycles"]) for r in rows]
                    assert list(range(31)) == [int(r["run"]) for r in rows]
                    assert all(r["commits"] == "64" for r in rows)
                    assert cycles == list(words[3+31*case_index:3+31*(case_index+1)])
                    ordered = sorted(x/64 for x in cycles)
                    summaries.append(dict(board=board, scale=scale, mode=mode, case=case,
                                          samples=len(rows), commits_per_sample=64,
                                          p50_cycles=statistics.median(ordered),
                                          p95_cycles=ordered[math.ceil(len(rows)*.95)-1],
                                          worst_cycles=max(ordered)))
    pixels = records(RESULTS/"pixels.csv")
    assert len(pixels) == 2*33*4 and all(r["rgb565_equal"] == "true" for r in pixels)
    assert sum(r["verified_rollback"] == "true" for r in pixels) == 8
    packets = records(RESULTS/"packets.csv")
    assert len(packets) == 264
    for r in packets:
        if r["events"] in ("B0","B100"):
            assert r["path"] == ("patch" if r["reserve"] == "1" else "full")
    with tarfile.open(RESULTS/"rgb565-frames.tar.gz", "r:gz") as tar:
        for r in records(RESULTS/"packet-pixels.csv"):
            for reserve in (0,1):
                name = f"frames-{r['linked_percent']}-{reserve}/{r['width']}x{r['height']}.rgb565"
                with tar.extractfile(name) as f:
                    assert tar.getmember(name).size == int(r["width"])*int(r["height"])*33*2
                    assert hashlib.file_digest(f,"sha256").hexdigest() == r["rgb565_sha256"]
    counts = records(RESULTS/"counts.csv")
    assert len(counts) == 3*len(MODES)*33
    for scale in SCALES["host"]:
        ref = [r["output_fnv64"] for r in counts if r["scale"]==str(scale) and r["mode"]=="scan"]
        for mode in MODES:
            match = [r for r in counts if r["scale"]==str(scale) and r["mode"]==mode]
            assert ref == [r["output_fnv64"] for r in match]
            if mode not in ("index", "scan"):
                hidden = next(r for r in match if r["case"]=="hidden_rows")
                assert (hidden["slot_checks"], hidden["evaluations"]) == ("0","0")
    write_csv("summary.csv", summaries)
    print(f"{len(summaries)} timing distributions, {len(pixels)} RGB565 comparisons, "
          f"{len(counts)} operation-count frames")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--archive", action="store_true")
    if p.parse_args().archive:
        archive()
    verify()
