"""Build independent consumers, replay inputs, time target kernels and audit compiled inputs."""
import argparse
import csv
from io import StringIO
from pathlib import Path
import subprocess
from compile_scene import HERE, generate

ROOT = HERE.parents[1]
BUILD = ROOT / "target" / "incremental-architecture"
RESULTS = HERE / "results"
SCENE = (HERE / "consumer/terminal.ui").read_text()
TARGETS = {"host": None, "u545": "thumbv8m.main-none-eabi", "h743": "thumbv7em-none-eabihf"}
SCALES = {"host": [10, 40, 100], "u545": [10, 40], "h743": [10, 100]}
MODES = ["scan", "index", "group", "shared", "worker", "fixed", "table"]


def run(args):
    return subprocess.check_output(list(map(str, args)), text=True)


def write_csv(name, rows):
    with (RESULTS / name).open("w", newline="") as out:
        w = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def build(board, mode, scale, slider, counts=False, product=False):
    dest = BUILD / f"{board}-{mode}-{scale}-{int(slider)}-{int(counts)}"
    dest.mkdir(parents=True, exist_ok=True)
    source = SCENE if slider else "\n".join(l for l in SCENE.splitlines() if not l.startswith("level ="))
    generate(dest / "lib.rs", source, scale, "worker" if mode == "fixed" else mode)
    opt = "s" if board == "u545" else "3"
    flags = ["rustc", "--edition=2024", "-C", f"opt-level={opt}", "-C", "panic=abort",
             "-C", "codegen-units=1", "-Adead_code"]
    if TARGETS[board]:
        flags += ["--target", TARGETS[board]]
    else:
        flags += ["-C", "debuginfo=0"]
    if counts:
        flags += ["--cfg", "count_work"]
    if mode in ("worker", "fixed", "table"):
        flags += ["--cfg", "worker_schedule"]
    if mode == "fixed":
        flags += ["--cfg", "fixed_header"]
    run([*flags, "--crate-type=rlib", "--crate-name=panel", "-C", "embed-bitcode=yes",
         "--emit", f"link={dest}/libpanel.rlib,dep-info={dest}/library.d", dest/"lib.rs"])
    compiled_slider = "/consumer/slider.rs" in (dest/"library.d").read_text()
    if compiled_slider != slider:
        raise ValueError("compiled source dependency disagrees with the declaration")
    main = "verify" if counts else "bench_host" if board == "host" else "bench_device"
    if board != "host":
        # A RAM-resident SWD benchmark leaves the installed flash image intact.
        base = 0x20000000 if board == "u545" else 0x24000000
        (dest/"kernel.x").write_text(f"""
ENTRY(entry)
SECTIONS {{
  . = {base:#x};
  .text : {{ KEEP(*(.text.entry)) *(.text .text.*) }}
  .rodata : {{ *(.rodata .rodata.*) }}
  .data : {{ *(.data .data.*) }}
  .bss (NOLOAD) : {{ __bss_start = .; *(.bss .bss.*) . = ALIGN(4); __bss_end = .; }}
  .report (NOLOAD) : {{ KEEP(*(.report)) }}
  . = ALIGN(8); __stack_bottom = .; . += 8192; __stack_top = .;
  ASSERT(__stack_top <= {base+65536:#x}, "scratch RAM exceeded")
  /DISCARD/ : {{ *(.ARM.exidx*) *(.ARM.extab*) }}
}}
""")
        flags += ["--cfg", board, "-C", f"link-arg=-T{dest}/kernel.x"]
    if product:
        if board == "host":
            raise ValueError("product probe requires a Cortex target")
        main = "product"
        (dest/"product.x").write_text("""
ENTRY(entry)
MEMORY { FLASH(rx): ORIGIN=0x08000000, LENGTH=256K
         RAM(rw): ORIGIN=0x20000000, LENGTH=64K }
SECTIONS {
 .vectors : { LONG(ORIGIN(RAM)+LENGTH(RAM)); LONG(entry | 1); } > FLASH
 .text : { *(.text.entry) *(.text .text.*) } > FLASH
 .rodata : { *(.rodata .rodata.*) } > FLASH
 .data : { *(.data .data.*) } > RAM AT>FLASH
 .bss (NOLOAD) : { __bss_start = .; *(.bss .bss.*) . = ALIGN(4); __bss_end = .; } > RAM
 ASSERT(SIZEOF(.data) == 0, "minimal probe assumes zero-initialized statics")
 /DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) }
}""".replace("ORIGIN=", "ORIGIN = ").replace("LENGTH=", "LENGTH = "))
        flags[-1] = f"link-arg=-T{dest}/product.x"
    exe = dest / ("product" if product else "consumer")
    run([*flags, "-C", "lto=fat", "--extern", f"panel={dest}/libpanel.rlib",
         HERE/f"consumer/{main}.rs", "-o", exe])
    return exe


def host():
    raw_counts, timing = [], []
    for scale in SCALES["host"]:
        oracle = None
        for mode in MODES:
            exe = build("host", mode, scale, True, True)
            rows = list(csv.DictReader(StringIO(run([exe, ROOT/"checks/local-update/trace.csv"]))))
            digests = [(r["output_fnv64"], r["writes"]) for r in rows]
            if oracle is not None and oracle != digests:
                raise ValueError((scale, mode, "differential replay"))
            oracle = digests
            raw_counts.extend(dict(scale=scale, mode=mode, **r) for r in rows)
            exe = build("host", mode, scale, True)
            timing.extend(dict(scale=scale, mode=mode, **r)
                          for r in csv.DictReader(StringIO(run([exe]))))
    write_csv("counts.csv", raw_counts)
    write_csv("host-timing.csv", timing)
    lib = BUILD / "libmounted_window.rlib"
    run(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=mounted_window",
         "-O", HERE/"runtime/window.rs", "-o", lib])
    exe = BUILD / "window-check"
    run(["rustc", "--edition=2024", "-O", "--extern", f"mounted_window={lib}",
         HERE/"consumer/window_check.rs", "-o", exe])
    (RESULTS/"window.csv").write_text(run([exe]))


def cortex(boards):
    rows = []
    products = []
    for board in boards:
        for scale in SCALES[board]:
            for mode in MODES:
                for slider in [True, False]:
                    exe = build(board, mode, scale, slider)
                    sections = {}
                    for line in run(["arm-none-eabi-size", "-A", exe]).splitlines():
                        words = line.split()
                        if len(words) == 3 and words[0].startswith("."):
                            sections[words[0]] = int(words[1])
                    size = sum(sections.get(k, 0) for k in (".text", ".data", ".rodata"))
                    rows.append(dict(board=board, scale=scale, mode=mode, slider=int(slider),
                                     slider_module=int(slider), image_bytes=size,
                                     data_bss=sections.get(".data", 0) + sections.get(".bss", 0),
                                     capture_bytes=sections.get(".report", 0)))
                    product = build(board, mode, scale, slider, product=True)
                    output = run(["arm-none-eabi-size", product]).splitlines()[-1].split()
                    products.append(dict(board=board, scale=scale, mode=mode, slider=int(slider),
                                         image_bytes=int(output[0])+int(output[1]),
                                         data_bss=int(output[1])+int(output[2])))
    write_csv("cortex-size.csv", rows)
    write_csv("product-size.csv", products)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["all", "host", "cortex"])
    args = parser.parse_args()
    RESULTS.mkdir(exist_ok=True)
    if args.action in ("all", "host"):
        host()
    if args.action in ("all", "cortex"):
        cortex(["u545", "h743"])
    (RESULTS/"toolchain.txt").write_text(run(["rustc", "-Vv"]))
