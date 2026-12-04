"""Read each H743 replay only after a fresh board acknowledgement."""
import argparse
from pathlib import Path
import subprocess
import sys

from prepare import ROOT


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    parser.add_argument("runs", type=int)
    parser.add_argument("low", type=int)
    parser.add_argument("top", type=int)
    parser.add_argument("length", type=int)
    parser.add_argument("serial")
    args = parser.parse_args()
    subprocess.run(
        [
            sys.executable,
            str(ROOT / "boards/fk743m2-iit6/probe.py"),
            "capture-abc",
            "--dir",
            str(args.directory),
            "--tag",
            args.tag,
            "--runs",
            str(args.runs),
            "--low",
            str(args.low),
            "--top",
            str(args.top),
            "--length",
            str(args.length),
            "--serial",
            args.serial,
        ],
        check=True,
    )


if __name__ == "__main__":
    main()
