"""Record linked ELF32 sections, static memory and frame-strip costs for the Widgets targets."""
import argparse
import hashlib
import json
from pathlib import Path
import struct


def describe(elf, image, board, profile, band):
    data = elf.read_bytes()
    machine = {"h743": 40, "u545": 40, "s3": 94}[board]
    if data[:7] != b"\x7fELF\x01\x01\x01" or struct.unpack_from("<H", data, 18)[0] != machine:
        raise ValueError(f"{elf}: expected a linked little-endian ELF32 for {board}")
    if struct.unpack_from("<H", data, 16)[0] != 2:
        raise ValueError(f"{elf}: executable required")
    offset, = struct.unpack_from("<I", data, 32)
    stride, count, names = struct.unpack_from("<HHH", data, 46)
    headers = [struct.unpack_from("<10I", data, offset + n * stride) for n in range(count)]
    start, size = headers[names][4:6]
    strings = data[start:start + size]
    sections = {}
    ram = 0
    for name_offset, _, flags, address, _, size, *_ in headers:
        if not flags & 2 or not size:  # SHF_ALLOC
            continue
        name = strings[name_offset:strings.index(0, name_offset)].decode()
        if board == "s3":
            # RAM sections include the code copied to IRAM, and RTC and PSRAM reservations.
            in_ram = name.startswith((".iram", ".dram", ".rtc", ".ext_ram", ".noinit"))
        else:
            in_ram = 0x20000000 <= address < 0x40000000 or 0xc0000000 <= address < 0xe0000000
        ram += size if in_ram else 0
        sections[name] = dict(address=hex(address), bytes=size, ram=in_ram)
    width = {"h743": 800, "s3": 240, "u545": 128}[board]
    report = dict(board=board, profile=profile, band_height=band,
                  strip_scratch_bytes=width * band * 2,
                  strip_dma_buffers_bytes=width * band * 4 if board == "s3" else 0,
                  allocated_static_ram_sections_bytes=ram, sections=sections,
                  elf_sha256=hashlib.sha256(data).hexdigest())
    if image:
        blob = image.read_bytes()
        report.update(image_bytes=len(blob), image_sha256=hashlib.sha256(blob).hexdigest())
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("board", choices=["h743", "s3", "u545"])
    parser.add_argument("profile")
    parser.add_argument("band", type=int, choices=range(1, 33), metavar="BAND")
    parser.add_argument("elf", type=Path)
    parser.add_argument("--image", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    result = describe(args.elf, args.image, args.board, args.profile, args.band)
    args.out.write_text(json.dumps(result, indent=2) + "\n")
    print(f"{args.elf.name}: {result['allocated_static_ram_sections_bytes']} bytes in static RAM sections")
