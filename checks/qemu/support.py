"""Shared QEMU runner interfaces used by the qualification scripts."""
from pathlib import Path
import sys

CHECKS = Path(__file__).resolve().parent
sys.path.insert(0, str(CHECKS.parents[1] / "tools/qemu"))
from profiles import CONFIGS, FIRMWARE_BOARDS, fixtures
from runner import (
    DEFAULT_MACHINE,
    DEMOS,
    MACHINES,
    ROOT,
    TOOLS,
    build,
    build_env,
    check_cpuid,
    compare_checkpoints,
    default_trace,
    demo_plan_args,
    png_rows,
    read_frames,
    run_demo,
)
from screen import screendump
