"""Boot the Settings terminal against two QEMU I²C devices and read back the EEPROM."""
import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from support import DEMOS, FIRMWARE_BOARDS, ROOT, build, default_trace, fixtures, run_demo


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    boards = fixtures("sensor")
    parser.add_argument("--board", choices=boards, default=next(iter(boards)))
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "target/qemu-matrix/sensors")
    args = parser.parse_args()
    config = boards[args.board]
    bus = config["peripherals"]
    profile = FIRMWARE_BOARDS[args.board]
    app, _, plan = DEMOS["terminal"]
    binaries = build(app, "shield", plan, ROOT / "target/qemu/cargo/shield", args.offline, args.board)
    trace = default_trace("terminal")
    reports = []
    for temp, brightness in [(23500, 75), (-5500, 10)]:
        with TemporaryDirectory() as tmp:
            disk = Path(tmp) / "eeprom.bin"
            initial = bytes([brightness]) + bytes([0xff]) * (bus["eeprom_bytes"] - 1)
            disk.write_bytes(initial)
            devices = ["-drive", f"if=none,format=raw,file={disk},id=nv",
                       "-device", f"at24c-eeprom,address={bus['eeprom_address']},rom-size={bus['eeprom_bytes']},drive=nv",
                       "-device", f"tmp105,address={bus['sensor_address']},id=probe"]
            setup = [{"execute": "qom-set", "arguments": {"path": "/machine/peripheral/probe",
                      "property": "temperature", "value": temp}}]
            try:
                report = run_demo(profile.emulator, "terminal-io", trace, binaries,
                                  args.out / str(temp), True, args.board, devices=devices, setup_qmp=setup,
                                  sensor_reference=f"{temp // 100} {brightness}")
            except (ValueError, RuntimeError) as err:
                raise RuntimeError(f"{err}; EEPROM reads {disk.read_bytes()[:3].hex()}") from err
            actual = disk.read_bytes()
            expected = initial[:1] + (temp * 256 // 1000).to_bytes(2, "big", signed=True) + initial[3:]
            if actual != expected:
                raise ValueError(f"EEPROM mismatch, first three bytes {actual[:3].hex()}")
            report.update(millidegrees=temp, brightness=brightness, eeprom_prefix=actual[:3].hex())
            reports.append(report)
    if any(a["sha256"] == b["sha256"] for a, b in zip(reports[0]["frames"], reports[1]["frames"], strict=True)):
        raise RuntimeError("changing external inputs did not change both pages")
    (args.out / "result.json").write_text(json.dumps(reports, indent=2) + "\n")
    print("I2C sensor and persistent EEPROM matched both native pages in both runs.")


if __name__ == "__main__":
    main()
