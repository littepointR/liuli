"""Boot with two independent SPI NOR images and check both terminal screens."""
import argparse
import json
from pathlib import Path
import struct
import tempfile

from support import DEMOS, FIRMWARE_BOARDS, ROOT, build, default_trace, fixtures, run_demo


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    boards = fixtures("flash")
    parser.add_argument("--board", choices=boards, default=next(iter(boards)))
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/spi-flash")
    args = parser.parse_args()
    config = boards[args.board]
    devices = config["peripherals"]
    profile = FIRMWARE_BOARDS[args.board]
    app, _, plan = DEMOS["terminal"]
    binaries = build(app, "spi-flash", plan, ROOT / "target/qemu/cargo/terminal", args.offline, args.board)
    reports = []
    for index, (temp, brightness) in enumerate([(235,75),(-55,10)]):
        with tempfile.TemporaryDirectory() as tmp:
            image = Path(tmp) / "nor.img"
            with image.open("wb") as f:
                f.truncate(devices["flash_bytes"])
                f.seek(devices["settings_offset"])
                f.write(struct.pack("<hB", temp, brightness))
            result = run_demo(profile.emulator, "terminal-io", default_trace("terminal"), binaries,
                              args.out / str(index), False, args.board,
                              devices=["-drive", f"if=mtd,format=raw,file={image},snapshot=on"],
                              sensor_reference=f"{temp} {brightness}")
            if bytes.fromhex(result["spi_readback"]) != bytes.fromhex(devices["jedec_id"]) + struct.pack("<hB", temp, brightness):
                raise ValueError("guest SPI readback differs from NOR image")
            reports.append(dict(machine=config["platform"], jedec=devices["jedec_id"], temperature_tenths=temp, brightness=brightness, **result))
    if any(a["sha256"] == b["sha256"] for a,b in zip(reports[0]["frames"], reports[1]["frames"], strict=True)):
        raise ValueError("SPI settings did not change both displayed pages")
    (args.out / "result.json").write_text(json.dumps(reports, indent=2) + "\n")


if __name__ == "__main__":
    main()
