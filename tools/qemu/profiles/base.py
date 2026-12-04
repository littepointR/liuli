"""Board profiles used for guest linking, CPU identity checks and QEMU boot."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Board:
    cpu: str
    target: str
    part: int
    code: int
    ram: int
    code_bytes: int
    ram_bytes: int
    machine: str
    dma: str = ""
    hart: int = 0
    boot_vector_bytes: int = 0
    mono_only: bool = False
    boot_via: str = "kernel"

    @property
    def riscv(self):
        return self.target.startswith("riscv")

    @property
    def emulator(self):
        return "qemu-system-" + (self.target[:7] if self.riscv else "arm")

    def boot(self, name, firmware):
        machine = ["-M", self.machine or name]
        if self.boot_via == "bios":
            return [*machine, "-bios", firmware]
        if self.riscv:
            machine.extend(["-bios", "none"])
        if self.boot_via == "loader":
            return [*machine, "-device", f"loader,file={firmware},cpu-num=0"]
        return [*machine, "-kernel", firmware]
