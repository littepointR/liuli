"""Build application firmware, replay raw input and compare every captured pixel."""
import argparse
import atexit
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parents[1]
CHECKS = ROOT / "checks/qemu"
from profiles import CONFIGS, DEFAULT_MACHINE, FIRMWARE_BOARDS, MACHINES

BINARY = "liuli-qemu"
MAX_CAPTURE_PIXELS = 1024 * 600
# A menu-demo consumer lives in the Widget Demo's Views > Menu page.
DEMOS = {
    "mono": ("mono-demo", "mono", []),
    "widget": ("widget-demo", "widget", ["showcase", "800", "480"]),
    "menu": ("widget-demo", "widget", ["showcase", "800", "480"]),
    "studio": ("widget-demo", "widget", ["studio", "800", "480"]),
    "settings": ("settings", "settings", ["settings"]),
    "terminal": ("settings", "settings", ["terminal"]),
    "alarms": ("alarms", "alarms", []),
    "lvgl": ("lvgl-widgets", "lvgl", []),
}


# These controls establish which screen the raw input actually reached.
LANDMARKS = {
    ("mono", "month"): 407,
    ("widget", "overview"): 120,
    ("widget", "overview-en"): 120,
    ("widget", "controls"): 302,
    ("menu", "menu"): 10000,
    ("menu", "submenu"): 10000,
    ("settings", "dark"): 53,
    ("terminal", "settings"): 2023,
    ("alarms", "detail"): 20,
    ("lvgl", "profile"): 25,
    ("lvgl", "birthday"): 93,
    ("lvgl", "analytics"): 220,
    ("lvgl", "revenue"): 220,
    ("lvgl", "speed"): 232,
    ("lvgl", "shop"): 281,
    ("lvgl", "keyboard"): 70,
    ("lvgl", "preedit"): 70,
    ("lvgl", "name-committed"): 50,
}


def app_directory(name):
    candidates = (ROOT / "apps" / name, ROOT / ("liuli-" + name))
    for directory in candidates:
        if (directory / "Cargo.toml").is_file():
            return directory
    raise FileNotFoundError(f"application manifest missing in checkout or SDK: {candidates}")


@contextmanager
def image_build_lock(directory):
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / ".board-build.lock").open("a+b") as lock:
        if os.name == "nt":
            import msvcrt
            import time
            if not lock.tell():
                lock.write(b"0")
                lock.flush()
            lock.seek(0)
            while True:
                try:
                    msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                    break
                except PermissionError:
                    time.sleep(.1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def build(app, feature, plan_args, target_dir, offline, machine=DEFAULT_MACHINE):
    # Cargo publishes different feature/link plans at the same final pathname.
    # Keep immutable process-local copies so another replay can build immediately.
    with image_build_lock(target_dir):
        images = build_images(app, feature, plan_args, target_dir, offline, machine)
        temp = tempfile.TemporaryDirectory(dir=target_dir)
        atexit.register(temp.cleanup)
        captured = []
        for kind, source in zip(("reference", "guest"), images, strict=True):
            path = Path(temp.name) / (kind + source.suffix)
            shutil.copy2(source, path)
            captured.append(path.resolve())
        return tuple(captured)


def build_env(machine):
    return dict(os.environ, LIULI_QEMU_BOARD=machine)


def build_images(app, feature, plan_args, target_dir, offline, machine=DEFAULT_MACHINE):
    profile = FIRMWARE_BOARDS[machine]
    target = profile.target
    plan = [sys.executable, str(ROOT / "tools/build-ui.py"),
            "--app", str(app_directory(app) / "Cargo.toml"),
            "--firmware", str(CHECKS / "Cargo.toml"), "--locked"]
    if offline:
        plan.append("--offline")
    for arg in plan_args:
        plan.extend(["--plan-arg", arg])
    flags = ["--", "--release", "--features", feature, "--target-dir", str(target_dir)]
    subprocess.run([*plan, *flags], check=True)
    env = build_env(machine)
    if profile.mono_only:
        flags[3] += ",small-input"
    subprocess.run([*plan, *flags, "--target", target], check=True, env=env)
    return (target_dir / "release" / (BINARY + (".exe" if os.name == "nt" else "")),
            target_dir / target / "release" / BINARY)


def read_frames(data):
    if len(data) < 13 or data[:4] != b"LQF2":
        raise ValueError("missing or truncated board frame stream")
    w, h, mono = struct.unpack_from("<IIB", data, 4)
    size = w * h // 8 if mono else 2 * w * h
    if not w or not h or w * h > MAX_CAPTURE_PIXELS or mono not in (0, 1) or (mono and h % 8):
        raise ValueError("invalid panel dimensions or format")
    offset = 13
    seen = set()
    while offset < len(data):
        n = data[offset]
        offset += 1
        name = data[offset:offset+n].decode("ascii")
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", name) or name in seen:
            raise ValueError(f"duplicate or invalid shot name {name!r}")
        seen.add(name)
        offset += n
        ms, = struct.unpack_from("<Q", data, offset)
        offset += 8
        key_count, = struct.unpack_from("<H", data, offset)
        offset += 2
        keys = struct.unpack_from(f"<{key_count}I", data, offset)
        offset += 4 * key_count
        frame = data[offset:offset+size]
        if len(frame) != size:
            raise ValueError(f"truncated frame {name}")
        offset += size
        yield name, ms, w, h, mono, keys, frame
    if not seen:
        raise ValueError("empty capture")


def png_rows(w, h, color_type, rows):
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, color_type, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


def png(w, h, mono, frame):
    if mono:
        rows = [b"\0" + bytes(255 if frame[y // 8 * w + x] & (1 << (y % 8)) else 0
                              for x in range(w)) for y in range(h)]
        color_type = 0
    else:
        colors = {word: bytes(((word >> 11) * 255 // 31, ((word >> 5) & 63) * 255 // 63,
                               (word & 31) * 255 // 31)) for (word,) in set(struct.iter_unpack("<H", frame))}
        rows = [b"\0" + b"".join(colors[word] for (word,) in struct.iter_unpack("<H", frame[i:i+2*w]))
                for i in range(0, len(frame), 2*w)]
        color_type = 2
    return png_rows(w, h, color_type, rows)


def firmware_info(elf, machine=DEFAULT_MACHINE):
    # PT_LOAD sizes exclude symbols and DWARF. A .data load image can occupy
    # SSRAM1 while its run-time address and .bss reserve SSRAM2/3.
    board = FIRMWARE_BOARDS[machine]
    wide = board.riscv and board.part == 64
    elf_class = 2 if wide else 1
    if elf[:7] != b"\x7fELF" + bytes((elf_class, 1, 1)) or struct.unpack_from("<H", elf, 18)[0] != (243 if board.riscv else 40):
        raise ValueError(f"unexpected ELF architecture for {machine}")
    word = "<Q" if wide else "<I"
    entry, = struct.unpack_from(word, elf, 24)
    phoff, = struct.unpack_from(word, elf, 32 if wide else 28)
    step, count = struct.unpack_from("<HH", elf, 54 if wide else 42)
    image = ram = 0
    stack = reset = boot = None
    for i in range(count):
        pos = phoff + i * step
        if wide:
            kind, _, offset, vaddr, paddr, filesz, memsz, _ = struct.unpack_from("<II6Q", elf, pos)
        else:
            kind, offset, vaddr, paddr, filesz, memsz, _, _ = struct.unpack_from("<8I", elf, pos)
        if kind != 1 or memsz == 0:
            continue
        limit = board.code_bytes
        if board.code <= paddr < board.code + limit:
            if paddr + filesz > board.code + limit:
                raise ValueError(f"{machine}: code exceeds bank")
            image += filesz
            if paddr == board.code and filesz >= 8 and not board.riscv:
                stack, reset = struct.unpack_from("<II", elf, offset)
        elif board.boot_vector_bytes and paddr == 0 and filesz == 8:
            boot = struct.unpack_from("<II", elf, offset)
            image += filesz
        elif not board.ram <= paddr < board.ram + board.ram_bytes:
            raise ValueError(f"{machine}: unexpected load segment at {paddr:#x}")
        else:
            image += filesz
        if board.ram <= vaddr < board.ram + board.ram_bytes:
            if vaddr + memsz > board.ram + board.ram_bytes:
                raise ValueError(f"{machine}: data exceeds bank")
            ram += memsz
    info = dict(firmware_sha256=hashlib.sha256(elf).hexdigest(), code_load_bytes=image, static_ram_bytes=ram)
    if board.riscv:
        if entry != board.code or not image or not ram:
            raise ValueError(f"{machine}: invalid RISC-V entry or segments")
        info["entry"] = hex(entry)
    else:
        if (stack != board.ram + board.ram_bytes or reset is None or not reset & 1
                or not board.code <= reset < board.code + limit
                or (board.boot_vector_bytes and boot != (stack, reset))):
            raise ValueError(f"invalid {machine} reset vectors")
        info.update(initial_sp=hex(stack), reset_vector=hex(reset))
    if machine == DEFAULT_MACHINE:
        info.update(ssram1_load_bytes=image, ssram23_static_bytes=ram)
    return info


def check_cpuid(work, machine):
    board = FIRMWARE_BOARDS[machine]
    data = (work / "cpuid.bin").read_bytes()
    if board.riscv:
        misa, vendor, hart = struct.unpack("<QII", data)
        xlen = board.part
        required = sum(1 << (ord(ch) - ord("A")) for ch in "IMAC")
        if (misa >> (xlen-2) != (1 if xlen == 32 else 2) or misa & required != required
                or hart != board.hart or (board.dma == "PDMA" and vendor not in (0, 0x489))):
            raise RuntimeError(f"{machine}: unexpected misa/vendor/hart {misa:#x}/{vendor:#x}/{hart}")
        return dict(misa=hex(misa), vendor=hex(vendor), hart=hart, xlen=xlen)
    cpuid, = struct.unpack("<I", data)
    if cpuid >> 24 != 0x41 or (cpuid >> 4) & 0xfff != board.part:
        raise RuntimeError(f"{machine}: unexpected guest CPUID {cpuid:#x}")
    return dict(cpuid=hex(cpuid))


def run_demo(qemu, demo, trace, binaries, out_dir, expected_changes, machine=DEFAULT_MACHINE,
             *, raw=False, devices=(), sensor_reference=None, setup_qmp=(), performance=False, full_rebuild=False):
    reference, firmware = binaries
    payload = demo.encode() + b"\n" + trace.read_bytes()
    if full_rebuild:
        payload += b"\n# qemu full-rebuild\n"
    if len(payload) > (4096 if FIRMWARE_BOARDS[machine].mono_only else 65536):
        raise ValueError("trace exceeds board input capacity")
    out_dir.mkdir(parents=True, exist_ok=True)
    out = []
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "input.txt").write_bytes(payload)
        if sensor_reference is not None:
            (work / "sensor-reference.txt").write_text(sensor_reference)
        subprocess.run([reference], cwd=work, check=True, timeout=90)
        native_frames = list(read_frames((work / "frames.bin").read_bytes()))
        (work / "frames.bin").unlink()
        command = [qemu, *FIRMWARE_BOARDS[machine].boot(machine, firmware), "-display", "none",
                        "-monitor", "none", *devices, "-serial", "none", "-semihosting-config",
                        "enable=on,target=native"]
        if performance:
            command.extend(["-icount", "shift=2,sleep=off"])
        if setup_qmp:
            # Model reset initializes sensor registers. Set environmental inputs
            # after reset, with the CPU stopped, then release it to boot.
            commands = [{"execute": "qmp_capabilities"}, *setup_qmp, {"execute": "cont"}]
            replies = subprocess.run([*command, "-S", "-qmp", "stdio"], cwd=work,
                                     input="".join(json.dumps(c) + "\n" for c in commands),
                                     stdout=subprocess.PIPE, text=True, check=True, timeout=90)
            messages = [json.loads(line) for line in replies.stdout.splitlines()]
            if sum("return" in msg for msg in messages) != len(commands):
                raise RuntimeError(f"QMP setup failed: {messages}")
        else:
            subprocess.run(command, cwd=work, check=True, timeout=90)
        timings = {}
        if (work / "flash.bin").exists():
            capture = (work / "flash.bin").read_bytes()
            (out_dir / "flash.bin").write_bytes(capture)
            timings["spi_readback"] = capture.hex()
        if (work / "mve.bin").exists():
            timings["vector_fill_blocks"] = [v for v, in struct.iter_unpack("<I", (work / "mve.bin").read_bytes())]
        if performance:
            records = ["first present", *(line for line in trace.read_text().splitlines()
                                          if line.strip() and not line.startswith(("#", "liuli-trace")))]
            counts = struct.iter_unpack("<II", (work / "perf.bin").read_bytes())
            timings["samples"] = [dict(record=line, dispatch=d, present=p)
                                  for line, (d, p) in zip(records, counts, strict=True)]
        cpuid = check_cpuid(work, machine)
        frames = list(read_frames((work / "frames.bin").read_bytes()))
        if FIRMWARE_BOARDS[machine].dma:
            dma = list(struct.iter_unpack("<II", (work / "dma.bin").read_bytes()))
            if len(dma) != len(frames) or (not frames[0][4] and not dma[0][0]):
                raise RuntimeError(f"{demo}: missing DMA completions")
    if len(native_frames) != len(frames):
        raise RuntimeError("host/board checkpoint counts differ")
    for record, ref in zip(frames, native_frames):
        name, ms, w, h, mono, keys, pixels = record
        if record[:6] != ref[:6]:
            raise RuntimeError(f"{demo}: host and board checkpoint headers differ")
        if pixels != ref[6]:
            bad = next(i for i, (a, b) in enumerate(zip(pixels, ref[6])) if a != b)
            raise RuntimeError(f"{demo}/{name}: first host/board mismatch at framebuffer byte {bad}")
        key = LANDMARKS.get((demo, name)) if expected_changes else None
        if key is not None and key not in keys:
            raise RuntimeError(f"{demo}/{name}: expected visible key {key}, saw {keys}")
        if expected_changes and (demo, name) == ("lvgl", "name-committed") and 70 in keys:
            raise RuntimeError("lvgl/name-committed: Done left the soft keyboard open")
        if (mono and pixels.count(pixels[:1]) == len(pixels) and pixels[0] in (0, 255)
                or not mono and pixels == pixels[:2] * (w*h)):
            raise RuntimeError(f"{demo}/{name}: blank framebuffer")
        (out_dir / (name + ".png")).write_bytes(png(w, h, mono, pixels))
        if raw:
            (out_dir / (name + ".raw")).write_bytes(pixels)
        out.append(dict(name=name, ms=ms, size=[w, h], format="ssd1306-pages" if mono else "rgb565le",
                        pixels=w*h, visible_keys=keys, sha256=hashlib.sha256(pixels).hexdigest()))
        if FIRMWARE_BOARDS[machine].dma:
            transfers, copied = dma[len(out) - 1]
            out[-1].update(dma_transfers=transfers, dma_pixels=copied)
    if expected_changes and len({s["sha256"] for s in out}) < 2:
        raise RuntimeError(f"{demo}: bundled raw input did not change a single pixel")
    print(f"{demo}: {len(out)} {machine} frames match the full-render reference; {out_dir}", flush=True)
    return dict(demo=demo, **cpuid, **timings, **firmware_info(firmware.read_bytes(), machine),
                trace_sha256=hashlib.sha256(trace.read_bytes()).hexdigest(), frames=out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", choices=tuple(DEMOS), action="append", help="run one or more demos (default: all)")
    parser.add_argument("--trace", type=Path, help="liuli-trace 1 file with shot records, for a single --demo")
    parser.add_argument("--size", choices=("96x16", "320x240","240x536","800x480","480x480","1024x600"), help="panel dimensions for Mono or LVGL")
    parser.add_argument("--offline", action="store_true", help="use Cargo's local dependency cache")
    parser.add_argument("--check-live", action="store_true", help="compare a persistent board session with batch captures")
    parser.add_argument("--live", action="store_true", help="serve one persistent interactive QEMU display on loopback")
    parser.add_argument("--port", type=int, default=0, help="live HTTP port (default: automatically assigned)")
    parser.add_argument("--open", action="store_true", help="open the live display in the default browser")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu/frames")
    parser.add_argument("--qemu", help="override the board emulator executable")
    parser.add_argument("--machine", choices=MACHINES, default=DEFAULT_MACHINE)
    parser.add_argument("--raw", action="store_true", help="also export the guest panel bytes for controller replay")
    parser.add_argument("--helium", action="store_true", help="use M55 vector instructions for opaque RGB565 fills")
    args = parser.parse_args()
    if args.helium and not CONFIGS[args.machine]["peripherals"].get("helium"):
        parser.error("--helium requires mps3-an547")
    profile = MACHINES[args.machine]
    modes = CONFIGS[args.machine]["screen"]["modes"]
    demos = args.demo or (["lvgl"] if args.live and "lvgl" in modes else list(modes))
    if any(demo not in modes for demo in demos):
        parser.error(f"{args.machine} supports the workloads {list(modes)}")
    if args.live and (len(demos) != 1 or args.trace or args.check_live):
        parser.error("--live accepts one demo and live input")
    if not args.live and (args.port or args.open):
        parser.error("--port and --open apply to --live")
    if not 0 <= args.port <= 65535:
        parser.error("invalid TCP port")
    if args.trace and len(demos) != 1:
        parser.error("--trace requires one --demo")
    if args.size and (demos != (["mono"] if args.size == "96x16" else ["lvgl"])
                      or (args.size != "320x240" and not (args.trace or args.live))):
        parser.error("--size requires a matching demo and trace or live mode")
    qemu = shutil.which(args.qemu or MACHINES[args.machine].emulator)
    if not qemu:
        parser.error("install the selected board emulator or pass --qemu")
    version = subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]
    target = ROOT / "target/qemu/cargo"
    report = []
    for demo in dict.fromkeys(demos):
        app, feature, plan = DEMOS[demo]
        size = args.size or modes[demo]
        if demo == "mono" and size == "96x16":
            feature = "mono-strip"
        elif demo == "lvgl" and size == "480x480":
            feature = "lvgl-square"
        elif demo == "lvgl" and size == "1024x600":
            feature = "lvgl-wide"
        elif demo == "lvgl" and size == "240x536":
            feature = "lvgl-portrait"
        elif demo == "lvgl" and size == "800x480":
            feature = "lvgl-landscape"
        # Each application plan produces a distinct executable, including the two
        # views sharing the settings dependency. Concurrent runs can use different plans.
        build_dir = target / ("widget" if demo == "menu" else demo)
        if args.size and args.size != "320x240":
            build_dir = target / feature
        if args.helium:
            feature += ",helium"
        binaries = build(app, feature, plan, build_dir, args.offline, args.machine)
        if args.live:
            from live import serve
            return serve(qemu, binaries[1], demo, args.port, args.open, args.machine)
        trace = args.trace or (app_directory("lvgl-widgets") / "traces/qemu.trace" if demo == "lvgl"
                               else TOOLS / "traces" / (demo + ".trace"))
        out_dir = args.out / demo if args.machine == DEFAULT_MACHINE else args.out / args.machine / demo
        result = run_demo(qemu, demo, trace, binaries, out_dir, not args.trace, args.machine, raw=args.raw)
        if any(frame["size"] != list(map(int, size.split("x"))) for frame in result["frames"]):
            raise ValueError(f"{args.machine}/{demo}: captured size differs from configured {size}")
        if args.check_live:
            from live import verify
            verify(qemu, binaries[1], demo, trace, out_dir, not args.trace, args.machine)
        report.append(result)
        (out_dir / "result.json").write_text(json.dumps(
            {"machine": args.machine, "qemu": version, **result}, indent=2) + "\n")
    print(f"PASSED {len(report)} demos, {sum(len(r['frames']) for r in report)} pixel-exact {args.machine} captures")


if __name__ == "__main__":
    main()
