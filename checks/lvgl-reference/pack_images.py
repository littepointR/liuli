"""Convert the pinned demo artwork to the RGB565 + alpha4 format used by the native consumer."""
import argparse
from pathlib import Path
import re
import struct

from PIL import Image


def write_image(path, image):
    image = image.convert("RGBA")
    colors = bytearray()
    alpha = bytearray((image.width * image.height + 1) // 2)
    for i, (r, g, b, a) in enumerate(struct.iter_unpack("4B", image.tobytes())):
        colors.extend(struct.pack("<H", (r >> 3) << 11 | (g >> 2) << 5 | b >> 3))
        alpha[i // 2] |= (a >> 4) << (4 * (i % 2))
    path.write_bytes(struct.pack("<4sBBHHH", b"L565", 2, 2, image.width, image.height, 0) + colors + alpha)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    args = parser.parse_args()
    directory = args.upstream / "demos/widgets/assets"
    out = Path(__file__).resolve().parents[2] / "apps/lvgl-widgets/assets"
    for name, bound in [("avatar", 96), ("clothes", 48)]:
        image = Image.open(directory / f"{name}.png").convert("RGBA")
        image.thumbnail((bound, bound), Image.Resampling.LANCZOS)
        write_image(out / f"{name}.l565", image)
    source = (directory / "img_demo_widgets_needle.c").read_text().split("needle_map[] = {", 1)[1].split("};", 1)[0]
    bgra = bytes(int(value, 16) for value in re.findall(r"0x([a-fA-F0-9]{2})", source))
    write_image(out / "needle.l565", Image.frombytes("RGBA", (100, 9), bgra, "raw", "BGRA"))
