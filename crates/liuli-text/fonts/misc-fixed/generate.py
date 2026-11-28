"""Repack the two pinned X11 BDF strikes, preserving their native pixels and metrics."""
import argparse
import hashlib
from pathlib import Path
import struct


SOURCES = {
    "6x10": "99abf27fa2ca5a5171cad3df13aed2d4c55e73698cb141981b3e2268c733f64c",
    "8x13B": "fbdf12fb3fa41a2cee4b94e0d4b9a7380053d18d986fbfd8a21ea4acfce1ab4c",
}
CHARS = [*range(0x20, 0x7f), 0xfffd]


def pack(source):
    header, *blocks = source.decode("ascii").split("STARTCHAR ")
    props = dict(line.split(" ", 1) for line in header.splitlines() if " " in line)
    index = bytearray()
    pixels = bytearray()
    glyphs = {}
    for block in blocks:
        metrics, bitmap = block.split("\nBITMAP\n", 1)
        fields = dict(line.split(" ", 1) for line in metrics.splitlines()[1:])
        code = int(fields["ENCODING"])
        if code in CHARS:
            width, height, left, bottom = map(int, fields["BBX"].split())
            advance = int(fields["DWIDTH"].split()[0])
            rows = bytes.fromhex(bitmap.split("ENDCHAR", 1)[0])
            if len(rows) != height * ((width + 7) // 8):
                raise ValueError(f"Invalid bitmap for U+{code:04X}")
            glyphs[code] = (advance, left, height + bottom, width, height, rows)
    for code in CHARS:
        advance, left, top, width, height, rows = glyphs[code]
        index.extend(struct.pack("<IBbbBB", code, advance, left, top, width, height))
        index.extend(len(pixels).to_bytes(3, "little"))
        pixels.extend(rows)
    # LF4 v2, raw A1 glyphs, compact index, one phase, replacement character last.
    header = struct.pack("<4s6H2I4BI", b"LLF4", 2, len(CHARS),
                         int(props["FONT_ASCENT"]), int(props["FONT_DESCENT"]), 0,
                         CHARS.index(0xfffd), 32, 32 + len(index), 1, 0, 1, 0, 0)
    return header + index + pixels


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_dir", type=Path, help="embedded-graphics 0.8.2 fonts/src directory")
    parser.add_argument("--check", action="store_true", help="compare with the distributed LF4 assets")
    args = parser.parse_args()
    for name, digest in SOURCES.items():
        source = (args.source_dir / f"{name}.bdf").read_bytes().replace(b"\r\n", b"\n")
        if hashlib.sha256(source).hexdigest() != digest:
            raise ValueError(f"unexpected upstream source for {name}")
        output = Path(__file__).with_name(f"{name}.lf4")
        data = pack(source)
        if args.check:
            if data != output.read_bytes():
                raise ValueError(f"{output} differs from the upstream bitmap")
        else:
            output.write_bytes(data)


if __name__ == "__main__":
    main()
