"""Read fixed entry frames and direct calls from the linked production Thumb image."""
import re
import subprocess


def rendering_chain(elf, objdump):
    assembly = subprocess.check_output([objdump, "-d", "--demangle", "--no-show-raw-insn", elf], text=True)
    functions = {}
    current = None
    for line in assembly.splitlines():
        label = re.fullmatch(r"([0-9a-fA-F]+) <(.+)>:", line)
        if label:
            current = {"name": label[2], "entry_bytes": 0, "calls": [], "indirect": []}
            functions[int(label[1], 16)] = current
            prologue = True
            continue
        insn = re.match(r"\s*([0-9a-f]+):\s+(\S+)\s*(.*?)\s*(?:@.*)?$", line)
        if not insn or current is None:
            continue
        pc, op, operands = insn.groups()
        op = op.removesuffix(".w").removesuffix(".n")
        if prologue:
            regs = re.fullmatch(r"\{([^}]+)\}", operands)
            adjustment = re.fullmatch(r"sp, (?:sp, )?#(0x[\da-f]+|\d+)", operands)
            if op == "push" and regs:
                current["entry_bytes"] += 4 * len(regs[1].split(","))
            elif op == "sub" and adjustment:
                current["entry_bytes"] += int(adjustment[1], 0)
            elif op not in ("mov", "movs", "add"):
                prologue = False
        if op in ("bl", "blx", "b"):
            address = re.match(r"0x([a-f0-9]+)\s", operands)
            if address:
                current["calls"].append((int(address[1], 16), op == "b"))
            elif op == "blx":
                current["indirect"].append(pc)

    root = next(k for k, f in functions.items() if f["name"].endswith("::__cortex_m_rt_main"))
    queue = [(root, [])]
    visited = set()
    longest = []
    targets = ("MonoMenuDemo", "PageState", "MonoPage", "MenuPainter")
    while queue:
        address, path = queue.pop(0)
        if address in visited:
            continue
        visited.add(address)
        f = functions[address]
        path = [*path, {"function": f["name"], "entry_bytes": f["entry_bytes"],
                        "indirect_call_sites": f["indirect"]}]
        if any(op in f["name"] for op in ("::draw_values", "::paint::", "::paint_region")) and any(n in f["name"] for n in targets):
            if len(path) > len(longest):
                longest = path
        for dest, tail in f["calls"]:
            if dest != address and dest in functions and dest not in visited:
                queue.append((dest, [*path[:-1], {**path[-1], "next": "branch" if tail else "call"}]))
    if not longest:
        raise ValueError(f"no direct rendering call chain in {elf}")
    return longest
