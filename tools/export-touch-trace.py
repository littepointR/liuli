"""Extract one complete boot's Liuli trace from a serial log or a live port."""
import argparse
import gzip
from pathlib import Path
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]


def find_trace_command(output):
    exe = shutil.which("liuli-trace")
    if exe:
        return [exe, "--out", str(output)]
    manifest = ROOT / "host/sim/Cargo.toml"
    if not manifest.is_file():
        candidates = sorted(ROOT.glob("vendor/liuli-sim-*/Cargo.toml"))
        if not candidates:
            raise FileNotFoundError("cannot locate host/sim or vendor/liuli-sim-*/Cargo.toml")
        manifest = candidates[0]
    return [
        "cargo",
        "run",
        "--quiet",
        "--offline",
        "--locked",
        "--manifest-path",
        str(manifest),
        "--bin",
        "liuli-trace",
        "--",
        "--out",
        str(output),
    ]


def export(lines, output):
    cmd = find_trace_command(output)
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        for line in lines:
            if not line.startswith(b"LIULI_TRACE "):
                continue
            proc.stdin.write(line)
        proc.stdin.close()
    except BrokenPipeError:
        pass
    stdout = proc.stdout.read().decode("utf-8", errors="replace").strip()
    stderr = proc.stderr.read().decode("utf-8", errors="replace").strip()
    code = proc.wait()
    if code != 0:
        raise ValueError(stderr or stdout or f"liuli-trace failed with exit status {code}")
    return stdout


def serial_lines(port, seconds):
    import serial
    # No control-line reset on open. Start the program, then reset the board.
    device = serial.Serial(port=None, baudrate=115200, timeout=0.2)
    device.port = port
    device.dtr = False
    device.rts = False
    with device:
        print("Listening. Reset the board now and perform the gesture.", flush=True)
        end = time.monotonic() + seconds
        pending = bytearray()
        while time.monotonic() < end:
            pending.extend(device.read(device.in_waiting or 1))
            while (newline := pending.find(b"\n")) >= 0:
                yield bytes(pending[:newline + 1])
                del pending[:newline + 1]
        # The local timer can expire in the middle of a line. Finish that line.
        if pending:
            yield bytes(pending) + device.readline()


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    source = cli.add_mutually_exclusive_group(required=True)
    source.add_argument("--log", type=Path)
    source.add_argument("--port", help="115200 baud, requires pyserial")
    cli.add_argument("--seconds", type=int, default=30)
    cli.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    if args.seconds < 1:
        cli.error("--seconds must be positive")
    try:
        if args.log:
            open_log = gzip.open if args.log.suffix == ".gz" else open
            with open_log(args.log, "rb") as lines:
                summary = export(lines, args.out)
        else:
            summary = export(serial_lines(args.port, args.seconds), args.out)
    except (OSError, ValueError, ImportError) as error:
        cli.exit(1, f"{error}\n")
    print(summary)
