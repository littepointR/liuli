"""Compile the board's ST low-layer peripheral adapter with the ARM EABI."""
import os
from pathlib import Path
import subprocess
import sys
import zipfile

st = Path(__file__).resolve().parent
out = Path(sys.argv[1])
if "LIULI_OLED_REPLAY_MEMORY" in os.environ:
    source = st.parent / "tests/qemu/board.c"
    flags = ["-DREPLAY_STEPS"] if "CARGO_FEATURE_DIAGNOSTICS" in os.environ else []
else:
    source = st / "board.c"
    with zipfile.ZipFile(st / "stm32u545-ll.zip") as headers:
        headers.extractall(out / "st")
    flags = ["-DSTM32U545xx", "-I", str(out / "st/inc")]
subprocess.run([os.environ.get("CLANG", "clang"), "--target=arm-none-eabi",
                "-mcpu=cortex-m33", "-mthumb", "-mfloat-abi=soft", "-std=c11", "-Os",
                "-ffreestanding", "-ffunction-sections", "-fdata-sections", *flags, "-c", str(source),
                "-o", str(out / "board.o")], check=True)
