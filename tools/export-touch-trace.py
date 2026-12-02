"""Extract one complete boot's Liuli trace from a serial log or a live port."""
import argparse
import gzip
import os
from pathlib import Path
import re
from tempfile import NamedTemporaryFile
import time


def export(lines, output):
    expected = 0
    last_ms = 0
    contacts = 0
    pattern = re.compile(
        r"(?:#.*|(\d+) (?:"
        r"tick|"
        r"text (?:compose(?: [0-9a-fA-F]*)?|commit [0-9a-fA-F]+|cancel|backspace|left|right)|"
        r"shot [A-Za-z0-9_-]+|"
        r"kind=(?:"
        r"(?:down|move|hover|up)&v=(\d+)&x=-?\d+&y=-?\d+|"
        r"cancel&v=(\d+)|"
        r"wheel&x=-?\d+&y=-?\d+(?:&dx=-?\d+)?(?:&dy=-?\d+)?|"
        r"next|prev|nav_up|nav_down|nav_left|nav_right|activate|back|"
        r"adjust&v=-?\d+|"
        r"cancel_all|(?:key_down|key_up|key_cancel)&key=(?:activate|adjust_prev|adjust_next)|"
        r"focused_pressed&v=[01]|"
        r"resize&x=\d+&y=\d+|"
        r"profile&v=\d+)"
        r"|composition (?:cancel-first|press-first) (?P<composition_id>\d+) "
        r"(?P<composition_x>-?\d+) (?P<composition_y>-?\d+)"
        r"))"
    )
    with NamedTemporaryFile("w", dir=output.parent, encoding="ascii", newline="\n",
                            delete=False) as stream:
        temporary = Path(stream.name)
        try:
            for line in lines:
                # miniterm on Windows may add a second CR before the newline.
                if not line.startswith(b"LIULI_TRACE "):
                    continue
                if not line.endswith(b"\n"):
                    raise ValueError("truncated trace record")
                _, seq, body = line.rstrip(b"\r\n").decode("ascii").split(" ", 2)
                if int(seq) != expected:
                    raise ValueError(f"missing record or new boot: expected {expected}, got {seq}")
                if expected == 0:
                    if body != "liuli-trace 1":
                        raise ValueError("missing boot header; start capture before reset")
                else:
                    match = pattern.fullmatch(body)
                    if not match:
                        raise ValueError(f"invalid trace record at {seq}: {body}")
                    if match[1] is not None:
                        if int(match[1]) < last_ms:
                            raise ValueError(f"invalid timestamp at {seq}")
                        last_ms = int(match[1])
                        if body.split(" ", 1)[1] != "tick":
                            pid = match[2] or match[3] or match["composition_id"]
                            if pid is not None and int(pid) > 255:
                                raise ValueError(f"invalid pointer id at {seq}")
                            if match["composition_id"] is not None and any(
                                not -(1 << 31) <= int(match[field]) < (1 << 31)
                                for field in ("composition_x", "composition_y")
                            ):
                                raise ValueError(f"invalid composition pointer coordinate at {seq}")
                            contacts += 1
                stream.write(body + "\n")
                expected += 1
            if not contacts:
                raise ValueError("no input events; capture from boot and interact with the screen")
            stream.close()
            os.replace(temporary, output)
        finally:
            if not stream.closed:
                stream.close()
            temporary.unlink(missing_ok=True)
    return expected - 1, contacts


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
                count, contacts = export(lines, args.out)
        else:
            count, contacts = export(serial_lines(args.port, args.seconds), args.out)
    except (OSError, ValueError, ImportError) as error:
        cli.exit(1, f"{error}\n")
    print(f"{count} records, {contacts} pointer events -> {args.out}")
