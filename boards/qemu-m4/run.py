"""Build application-sized Cortex-M4 firmware, replay raw input and compare every captured pixel."""
import argparse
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

BOARD = Path(__file__).resolve().parent
ROOT = BOARD.parents[1]
TARGET = "thumbv7em-none-eabihf"
BINARY = "liuli-qemu-m4"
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


def build(app, feature, plan_args, target_dir, offline):
    plan = [sys.executable, str(ROOT / "tools/build-ui.py"),
            "--app", str(app_directory(app) / "Cargo.toml"),
            "--firmware", str(BOARD / "Cargo.toml"), "--locked"]
    if offline:
        plan.append("--offline")
    for arg in plan_args:
        plan.extend(["--plan-arg", arg])
    flags = ["--", "--release", "--features", feature, "--target-dir", str(target_dir)]
    subprocess.run([*plan, *flags], check=True)
    subprocess.run([*plan, *flags, "--target", TARGET], check=True)
    return (target_dir / "release" / (BINARY + (".exe" if os.name == "nt" else "")),
            target_dir / TARGET / "release" / BINARY)


def read_frames(data):
    if len(data) < 13 or data[:4] != b"LQF2":
        raise ValueError("missing or truncated board frame stream")
    w, h, mono = struct.unpack_from("<IIB", data, 4)
    size = w * h // 8 if mono else 2 * w * h
    if not w or not h or w * h > 800 * 480 or mono not in (0, 1) or (mono and h % 8):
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


def firmware_info(elf):
    # PT_LOAD sizes exclude symbols and DWARF. A .data load image can occupy
    # SSRAM1 while its run-time address and .bss reserve SSRAM2/3.
    if elf[:7] != b"\x7fELF\x01\x01\x01" or struct.unpack_from("<H", elf, 18)[0] != 40:
        raise ValueError("expected an ARM ELF32 little-endian executable")
    phoff, = struct.unpack_from("<I", elf, 28)
    step, count = struct.unpack_from("<HH", elf, 42)
    image = ram = 0
    stack = reset = None
    for i in range(count):
        kind, offset, vaddr, paddr, filesz, memsz, _, _ = struct.unpack_from("<8I", elf, phoff + i*step)
        if kind != 1:
            continue
        if paddr < 0x400000:
            if paddr + filesz > 0x400000:
                raise ValueError("firmware exceeds AN386 SSRAM1")
            image += filesz
        if 0x20000000 <= vaddr < 0x20400000:
            if vaddr + memsz > 0x20400000:
                raise ValueError("data exceeds AN386 SSRAM2/3")
            ram += memsz
        if paddr == 0 and filesz >= 8:
            stack, reset = struct.unpack_from("<II", elf, offset)
    if stack != 0x20400000 or reset is None or not (reset & 1 and reset < 0x400000):
        raise ValueError("invalid AN386 initial SP or Thumb reset vector")
    return dict(firmware_sha256=hashlib.sha256(elf).hexdigest(),
                ssram1_load_bytes=image, ssram23_static_bytes=ram,
                initial_sp=hex(stack), reset_vector=hex(reset))


def run_demo(qemu, demo, trace, binaries, out_dir, expected_changes):
    reference, firmware = binaries
    payload = demo.encode() + b"\n" + trace.read_bytes()
    if len(payload) > 65536:
        raise ValueError("trace exceeds board input capacity")
    out_dir.mkdir(parents=True, exist_ok=True)
    out = []
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "input.txt").write_bytes(payload)
        subprocess.run([reference], cwd=work, check=True, timeout=90)
        native_frames = list(read_frames((work / "frames.bin").read_bytes()))
        (work / "frames.bin").unlink()
        subprocess.run([qemu, "-M", "mps2-an386", "-cpu", "cortex-m4", "-display", "none",
                        "-monitor", "none", "-serial", "none", "-semihosting-config",
                        "enable=on,target=native", "-kernel", firmware], cwd=work, check=True, timeout=90)
        frames = list(read_frames((work / "frames.bin").read_bytes()))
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
        out.append(dict(name=name, ms=ms, size=[w, h], format="ssd1306-pages" if mono else "rgb565le",
                        pixels=w*h, visible_keys=keys, sha256=hashlib.sha256(pixels).hexdigest()))
    if expected_changes and len({s["sha256"] for s in out}) < 2:
        raise RuntimeError(f"{demo}: bundled raw input did not change a single pixel")
    print(f"{demo}: {len(out)} Cortex-M4 frames match the full-render reference; {out_dir}", flush=True)
    return dict(demo=demo, **firmware_info(firmware.read_bytes()),
                trace_sha256=hashlib.sha256(trace.read_bytes()).hexdigest(), frames=out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", choices=tuple(DEMOS), action="append", help="run one or more demos (default: all)")
    parser.add_argument("--trace", type=Path, help="liuli-trace 1 file with shot records, for a single --demo")
    parser.add_argument("--size", choices=("320x240","240x536","800x480"), help="three-page demo panel dimensions")
    parser.add_argument("--offline", action="store_true", help="use Cargo's local dependency cache")
    parser.add_argument("--check-live", action="store_true", help="compare a persistent board session with batch captures")
    parser.add_argument("--live", action="store_true", help="serve one persistent interactive QEMU display on loopback")
    parser.add_argument("--port", type=int, default=0, help="live HTTP port (default: automatically assigned)")
    parser.add_argument("--open", action="store_true", help="open the live display in the default browser")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-m4/frames")
    parser.add_argument("--qemu", default="qemu-system-arm")
    args = parser.parse_args()
    demos = args.demo or (["lvgl"] if args.live else list(DEMOS))
    if args.live and (len(demos) != 1 or args.trace or args.check_live):
        parser.error("--live accepts one demo and live input")
    if not args.live and (args.port or args.open):
        parser.error("--port and --open apply to --live")
    if not 0 <= args.port <= 65535:
        parser.error("invalid TCP port")
    if args.trace and len(demos) != 1:
        parser.error("--trace requires one --demo")
    if args.size and (demos != ["lvgl"] or (args.size != "320x240" and not (args.trace or args.live))):
        parser.error("--size requires --demo lvgl and a matching --trace or --live")
    qemu = shutil.which(args.qemu)
    if not qemu:
        parser.error("install qemu-system-arm or pass --qemu")
    version = subprocess.check_output([qemu, "--version"], text=True).splitlines()[0]
    target = ROOT / "target/qemu-m4/cargo"
    report = []
    for demo in dict.fromkeys(demos):
        app, feature, plan = DEMOS[demo]
        if args.size == "240x536":
            feature = "lvgl-portrait"
        elif args.size == "800x480":
            feature = "lvgl-landscape"
        # Each application plan produces a distinct executable, including the two
        # views sharing the settings dependency. Concurrent runs can use different plans.
        build_dir = target / ("widget" if demo == "menu" else demo)
        if args.size and args.size != "320x240":
            build_dir = target / feature
        binaries = build(app, feature, plan, build_dir, args.offline)
        if args.live:
            from live import serve
            return serve(qemu, binaries[1], demo, args.port, args.open)
        trace = args.trace or (app_directory("lvgl-widgets") / "traces/qemu.trace" if demo == "lvgl"
                               else BOARD / "traces" / (demo + ".trace"))
        result = run_demo(qemu, demo, trace, binaries, args.out / demo, not args.trace)
        if args.check_live:
            from live import verify
            verify(qemu, binaries[1], demo, trace, args.out / demo, not args.trace)
        report.append(result)
        (args.out / demo / "result.json").write_text(json.dumps(
            {"machine": "mps2-an386", "qemu": version, **result}, indent=2) + "\n")
    print(f"PASSED {len(report)} demos, {sum(len(r['frames']) for r in report)} pixel-exact Cortex-M4 captures")


if __name__ == "__main__":
    main()
