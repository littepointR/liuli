"""Rebuild the S3 long-press trace from its serial capture and replay the recorded gestures."""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

BOARD = Path(__file__).resolve().parent
ROOT = BOARD.parents[1]


def main():
    alarms = ROOT / "apps/alarms"
    if not alarms.is_dir():
        alarms = ROOT / "liuli-alarms"
    with TemporaryDirectory() as directory:
        exported = Path(directory) / "touch.trace"
        subprocess.run([sys.executable, ROOT / "tools/export-touch-trace.py", "--log",
                        BOARD / "traces/s3-long-press.serial.gz", "--out", exported], check=True)
        expected = (BOARD / "traces/s3-long-press.trace").read_text(encoding="ascii")
        if exported.read_text(encoding="ascii") != expected:
            raise ValueError("serial capture differs from the recorded long-press trace")
        subprocess.run([sys.executable, ROOT / "tools/build-ui.py", "--app", alarms / "Cargo.toml",
                        "--offline", "--locked", "--action", "run", "--", "--release",
                        "--example", "preview", "--", alarms / "assets/body.lf4",
                        "--replay", exported], cwd=ROOT, check=True)
    subprocess.run(["cargo", "test", "--offline", "--locked", "--release", "--manifest-path",
                    BOARD / "rust/Cargo.toml", "--test", "recorded_touch"], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
