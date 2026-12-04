"""Emit the AN386 C reference linker regions from the board's replay memory map."""
from pathlib import Path
import sys
import tomllib

with Path(sys.argv[1]).open("rb") as source:
    memory = tomllib.load(source)["memory"]
Path(sys.argv[2]).write_text(
    "MEMORY {\n"
    f"  FLASH : ORIGIN = {memory['code']:#x}, LENGTH = {memory['code_bytes']}\n"
    f"  RAM : ORIGIN = {memory['ram']:#x}, LENGTH = {memory['ram_bytes']}\n"
    "}\n"
)
