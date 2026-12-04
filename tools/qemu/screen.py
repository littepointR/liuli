"""Read the QEMU display only after the guest announces a completed frame."""
import subprocess
import time


def screendump(args, directory):
    with subprocess.Popen(args, cwd=directory, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as proc:
        try:
            deadline = time.monotonic() + 30
            marker = directory / "ready.bin"
            while not marker.exists() or marker.read_bytes() != b"RDY1":
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f"{args[0]}: guest did not present")
                time.sleep(.02)
            proc.communicate(b"screendump display.ppm\nquit\n", timeout=10)
            if proc.returncode:
                raise RuntimeError(f"{args[0]}: QEMU exit {proc.returncode}")
        finally:
            if proc.poll() is None:
                proc.kill()
    return (directory / "display.ppm").read_bytes()
