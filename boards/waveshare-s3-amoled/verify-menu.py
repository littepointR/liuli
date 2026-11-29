"""Compare full RGB565 menu frames submitted on the S3 with the desktop replay."""
import argparse
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", required=True, type=Path)
    parser.add_argument("--demo", required=True, type=Path)
    parser.add_argument("--trace", required=True, type=Path)
    parser.add_argument("--check-moves", action="store_true", help="verify incremental replay-scanout checksums")
    parser.add_argument("--require-blend",choices=["software","simd"],help="require a per-move kernel counter in the device log")
    args = parser.parse_args()
    log=args.log.read_text(errors="replace")
    pattern = r"menu_replay ms=(\d+) depth=(\d+) value=(\d+) fnv=([0-9a-f]{8}) update_present_us=(\d+)"
    frames = {int(t): (int(d), int(v), int(h, 16), int(us)) for t, d, v, h, us in
              re.findall(pattern, log)}
    lines = args.trace.read_text().splitlines()
    checks = [(i, int(line.split()[0])) for i, line in enumerate(lines) if line.endswith(" tick") or
              (args.check_moves and " kind=move&" in line)]
    if not checks or set(frames) != {t for _, t in checks}:
        raise ValueError(f"incomplete board replay, received {sorted(frames)}")
    if args.require_blend:
        counters={int(t):int(n) for t,n in re.findall(r"layer_ms=(\d+) [^\r\n]*simd_blocks=(\d+)",log)}
        moves={int(line.split()[0]) for line in lines if " kind=move&" in line}
        if not counters or not moves.issubset(counters) or (max(counters.values())>0)!=(args.require_blend=="simd"):
            raise ValueError(f"unexpected {args.require_blend} blend counters: {counters}")
    with TemporaryDirectory() as tmp:
        prefix = Path(tmp) / "prefix.trace"
        scanout = Path(tmp) / "screen.rgb565"
        for i, ms in checks:
            prefix.write_text("\n".join(lines[:i + 1]) + "\n")
            subprocess.run([args.demo.resolve(), "--showcase", "--size", "240x536",
                            "--replay", prefix, "--scanout", scanout], check=True)
            data = scanout.read_bytes()
            if len(data) != 240 * 536 * 2:
                raise ValueError("short desktop scanout")
            digest = 2166136261
            for byte in data:
                digest = ((digest ^ byte) * 16777619) & 0xffffffff
            depth, value, actual, us = frames[ms]
            if digest != actual:
                raise ValueError(f"{ms} ms: desktop {digest:08x}, board {actual:08x}")
            print(f"{ms} ms depth={depth} value={value} FNV={digest:08x} update+present={us} us")


if __name__ == "__main__":
    main()
