"""Rebuild or verify the native RGB565 + alpha4 artwork from the pinned LVGL source."""
import argparse
from pathlib import Path
import re
import struct

from PIL import Image


def encode(image):
    image = image.convert("RGBA")
    colors = bytearray()
    alpha = bytearray((image.width * image.height + 1) // 2)
    for i, (r, g, b, a) in enumerate(struct.iter_unpack("4B", image.tobytes())):
        colors.extend(struct.pack("<H", (r >> 3) << 11 | (g >> 2) << 5 | b >> 3))
        alpha[i // 2] |= (a >> 4) << (4 * (i % 2))
    return struct.pack("<4sBBHHH", b"L565", 2, 2, image.width, image.height, 0) + colors + alpha


def pack(directory):
    images = {}
    for name, bound in [("avatar", 96), ("clothes", 48)]:
        with Image.open(directory / f"{name}.png") as source:
            image = source.convert("RGBA")
        image.thumbnail((bound, bound), Image.Resampling.LANCZOS)
        images[name] = encode(image)
    needle = directory / "img_demo_widgets_needle.c"
    match = re.search(r"needle_map\[\] = \{(.*?)\};", needle.read_text(), re.S)
    if not match:
        raise ValueError(f"{needle}: missing needle_map pixel data")
    bgra = bytes(int(value, 16) for value in re.findall(r"0x([a-fA-F0-9]{2})", match[1]))
    if len(bgra) != 100 * 9 * 4:
        raise ValueError(f"{needle}: expected 3600 BGRA bytes, got {len(bgra)}")
    images["needle"] = encode(Image.frombytes("RGBA", (100, 9), bgra, "raw", "BGRA"))
    return images


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("--check", action="store_true", help="verify all distributed bytes without writing them")
    parser.add_argument("--budget", type=int, default=32 * 1024, metavar="BYTES")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parents[2] / "apps/lvgl-widgets/assets")
    args = parser.parse_args()
    try:
        images = pack(args.upstream / "demos/widgets/assets")
        total = sum(map(len, images.values()))
        if total > args.budget:
            raise ValueError(f"RGB565 artwork needs {total} bytes, budget {args.budget}, excess {total - args.budget}")
        if not args.check:
            args.out.mkdir(parents=True, exist_ok=True)
        for name, data in images.items():
            path = args.out / f"{name}.l565"
            if args.check:
                if path.read_bytes() != data:
                    raise ValueError(f"{path}: RGB565 artwork differs from the pinned source")
            else:
                path.write_bytes(data)
        print(f"{len(images)} RGB565 assets, {total}/{args.budget} bytes")
    except (OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
