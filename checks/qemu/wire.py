"""Configurable clocked-transfer lower bounds for verified driver update records."""
import argparse
import json
from pathlib import Path


def estimate(panels, spi_hz, i2c_hz, parallel_hz, quad_hz):
    rows = []
    for name, records in panels.items():
        # Windows checked independently by check-drivers.py. Exclude initialization.
        paged = name in ("Ssd1306", "Sh1106", "St7565")
        patch = records[-(4 if paged else 8 if name == "Ssd1680" else 5):]
        commands = [(cmd, bytes.fromhex(data)) for tag, cmd, data in patch if tag == "C"]
        pixels = sum(len(bytes.fromhex(data)) for tag, _, data in patch if tag == "P")
        size = pixels + sum(1 + len(data) for _, data in commands)
        def record(bus, clocks, rate):
            rows.append(dict(panel=name, bus=bus, hz=rate, clocks=clocks, payload_bytes=pixels,
                             command_bytes=size-pixels, min_wire_us=clocks * 1_000_000 / rate))
        record("SPI 4-wire", size*8, spi_hz)
        if name in ("Ssd1306", "Sh1106"):
            # One address + command/data control byte per transaction, ACK on every byte.
            record("I2C", (size + len(patch)*2)*9, i2c_hz)
        if name in ("St7789", "Ili9341", "Ili9488"):
            record("8080 8-bit", size, parallel_hz)
        if name == "Rm67162":
            # Waveshare board.c combines the two pixel spans into one queued transfer.
            # CASET and RASET use 8-bit opcode + 24-bit address + 32-bit parameter.
            # RAMWR uses one 32-bit single-lane header and four data lanes.
            clocks = sum(32 + 8*len(data) for _, data in commands) + pixels*2
            record("QSPI 1-1-4", clocks, quad_hz)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--commands", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    for flag, default in (("spi",40_000_000),("i2c",400_000),("parallel",10_000_000),("quad",40_000_000)):
        parser.add_argument(f"--{flag}-hz", type=int, default=default)
    args = parser.parse_args()
    rates = (args.spi_hz, args.i2c_hz, args.parallel_hz, args.quad_hz)
    if min(rates) <= 0:
        parser.error("clocks must be positive")
    rows = estimate(json.loads(args.commands.read_text()), *rates)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(rows, indent=2)+"\n")


if __name__ == "__main__":
    main()
