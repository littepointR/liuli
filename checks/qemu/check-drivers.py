"""Decode the public panel drivers' command streams from Arm and RISC-V guests."""
import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile

from support import CHECKS, FIRMWARE_BOARDS, ROOT, build_env, check_cpuid, fixtures


DRIVER_BOARDS = fixtures("drivers")


def decode(data):
    panels = {}
    offset = 0
    while offset < len(data):
        tag, arg, size = struct.unpack_from("<cBH", data, offset)
        payload = data[offset + 4:offset + 4 + size]
        if len(payload) != size:
            raise ValueError("truncated device command")
        offset += 4 + size
        if tag == b"B":
            name = payload.decode("ascii")
            if name in panels:
                raise ValueError(f"duplicate device {name}")
            records = panels[name] = []
        else:
            records.append((tag.decode(), arg, payload.hex()))
    return panels


def cmd(reg, data=""):
    return ("C", reg, data)


def check(panels):
    # Physical start column/row, COLMOD and MADCTL expected on these configurations.
    dcs = {"St7789": (277, 185, 0x55, 0x60), "Ili9341": (237, 318, 0x55, 0x48),
           "Ili9488": (317, 478, 0x66, 0x40), "Gc9a01": (237, 238, 0x05, 0x00),
           "Rm67162": (237, 534, 0x55, 0x00)}
    paged = {"Ssd1306": 126, "Sh1106": 128, "St7565": 126}
    if panels.keys() != dcs.keys() | paged.keys() | {"Ssd1680"}:
        raise ValueError("incomplete panel driver coverage")
    for name, (x, y, colmod, madctl) in dcs.items():
        records = panels[name]
        prefix, window = records[:-5], records[-5:]
        for item in (cmd(0x11), cmd(0x29), cmd(0x3a, f"{colmod:02x}"), cmd(0x36, f"{madctl:02x}"),
                     cmd(0x21 if name == "Gc9a01" else 0x20)):
            if item not in prefix:
                raise ValueError(f"{name}: missing initialization {item}")
        expected = [cmd(0x2a, struct.pack(">HH", x, x+2).hex()),
                    cmd(0x2b, struct.pack(">HH", y, y+1).hex()), cmd(0x2c)]
        colors = ("fc000000fc000000fc", "fcfcfc000000787c78") if colmod == 0x66 else (
            "f80007e0001f", "ffff00007bef")
        if window != [*expected, *(("P", 0, row) for row in colors)]:
            raise ValueError(f"{name}: incorrect window or pixels {window}")
    for name, column in paged.items():
        expected = [cmd(0xb7), cmd(column & 15), cmd(0x10 | (column >> 4)), ("P", 0, "a581")]
        if panels[name][-4:] != expected or sum(t == "P" for t, _, _ in panels[name]) != 1:
            raise ValueError(f"{name}: wrong dirty span or duplicate idle update")
    epd = []
    for waveform in ("f7", "ff", "c7"):
        epd.extend([cmd(0x44, "2324"), cmd(0x45, "7e007f00"), cmd(0x4e, "23"),
                    cmd(0x4f, "7e00"), cmd(0x24), ("P", 0, "800155aa"), cmd(0x22, waveform), cmd(0x20)])
    if panels["Ssd1680"][-len(epd):] != epd:
        raise ValueError("SSD1680: RAM window, BW plane or refresh activation differs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--machine", choices=[c["platform"] for c in DRIVER_BOARDS.values()], help="run one guest (default: compare all three)")
    parser.add_argument("--board", choices=DRIVER_BOARDS)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/drivers")
    args = parser.parse_args()
    if args.board and args.machine:
        parser.error("select either --board or --machine")
    target = ROOT / "target/qemu-matrix-build"
    args.out.mkdir(parents=True, exist_ok=True)
    reference = None
    for board, config in DRIVER_BOARDS.items():
        name = config["platform"]
        if (args.board and args.board != board) or (args.machine and args.machine != name):
            continue
        profile = FIRMWARE_BOARDS[board]
        cmdline = ["cargo", "build", "--release", "--locked", "--manifest-path", CHECKS/"Cargo.toml",
                   "--target-dir", target, "--target", profile.target, "--example", "panel_commands"]
        subprocess.run(cmdline + (["--offline"] if args.offline else []), check=True, env=build_env(board))
        elf = target / profile.target / "release/examples/panel_commands"
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            subprocess.run([profile.emulator, *profile.boot(name, elf), "-display", "none", "-monitor", "none",
                            "-serial", "none", "-semihosting-config", "enable=on,target=native"],
                           cwd=work, check=True, timeout=20)
            if profile.riscv:
                check_cpuid(work, board)
            data = (work / "frames.bin").read_bytes()
        panels = decode(data)
        check(panels)
        if panels.keys() != config["screen"]["modes"].keys():
            raise ValueError(f"{board}: driver list differs from board.toml")
        (args.out / f"{name}.bin").write_bytes(data)
        if reference is not None and reference != data:
            raise ValueError(f"{name}: panel command streams differ from Cortex-M3")
        reference = data
    (args.out / "commands.bin").write_bytes(data)
    (args.out / "commands.json").write_text(json.dumps(panels, indent=2) + "\n")
    print(f"{len(panels)} panel drivers passed command, address and pixel checks.")


if __name__ == "__main__":
    main()
