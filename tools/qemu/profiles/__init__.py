"""Discover QEMU boards from boards/<id>/board.toml."""
from pathlib import Path
import tomllib

from .base import Board

DEFAULT_MACHINE = "mps2-an386"
BOARDS_DIR = Path(__file__).resolve().parents[3] / "boards"


def discover(directory):
    configs = {}
    for path in sorted(directory.glob("*/board.toml")):
        with path.open("rb") as stream:
            config = tomllib.load(stream)
        if config.get("simulator") != "qemu":
            continue
        for section in ("chip", "memory", "screen", "peripherals"):
            if not config.get(section):
                raise ValueError(f"{path}: missing [{section}]")
        configs[path.parent.name] = config
    return configs


def firmware_board(config):
    chip, memory = config["chip"], config["memory"]
    return Board(cpu=chip["cpu"], machine=chip["machine"], target=chip["target"],
                 part=chip["xlen"] if "xlen" in chip else chip["part"], hart=chip.get("hart", 0),
                 boot_via=chip["boot_via"], code=memory["code"], ram=memory["ram"],
                 code_bytes=memory["code_bytes"], ram_bytes=memory["ram_bytes"],
                 boot_vector_bytes=memory.get("boot_vector_bytes", 0),
                 mono_only=set(config["screen"].get("modes", {})) == {"mono"},
                 dma=config["peripherals"].get("dma", ""))


def fixtures(runner):
    return {name: config for name, config in CONFIGS.items() if config["runner"] == runner}


CONFIGS = discover(BOARDS_DIR)
FIRMWARE_BOARDS = {name: firmware_board(config) for name, config in CONFIGS.items()
                   if "target" in config["chip"]}
MACHINES = {name: FIRMWARE_BOARDS[name] for name in fixtures("application")}
