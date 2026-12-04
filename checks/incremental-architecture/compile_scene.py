"""Lower one consumer declaration into three interchangeable routing implementations."""
from dataclasses import dataclass
from pathlib import Path
import json
import re

HERE = Path(__file__).resolve().parent
RULE = re.compile(r"(\w+) = (\w+::\w+)\(([\w, ]+)\)(?: when (!?\w+))?(?: repeat (scale))?")


@dataclass
class Group:
    name: str
    op: str
    args: list
    guard: str
    start: int
    end: int


def read_scene(source, scale):
    groups = []
    slot = 0
    for line in source.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        match = RULE.fullmatch(line)
        if not match:
            raise ValueError(line)
        name, op, args, guard, repeat = match.groups()
        size = scale if repeat else 1
        groups.append(Group(name, op, [a.strip() for a in args.split(",")],
                            guard or "", slot, slot + size))
        slot += size
    return groups


def generate(dest, source, scale, mode):
    groups = read_scene(source, scale)
    names = sorted({arg for g in groups for arg in g.args}
                   | {g.guard.lstrip("!") for g in groups if g.guard})
    if len(names) > 16 or groups[-1].end > 65535:
        raise ValueError("experiment supports 16 scalar sources and 65535 slots")
    fields = {name: i for i, name in enumerate(names)}
    def deps(g):
        return sorted({fields[a] for a in g.args}
                      | ({fields[g.guard.lstrip("!")]} if g.guard else set()))
    def mask(g):
        return sum(1 << i for i in deps(g))
    def active(g):
        if not g.guard:
            return "true"
        op = "==" if g.guard.startswith("!") else "!="
        return f"self.values[{fields[g.guard.lstrip('!')]}] {op} 0"
    def pat(g):
        return str(g.start) if g.end == g.start + 1 else f"{g.start}..={g.end-1}"
    def include(path):
        return json.dumps(str(path))
    n = groups[-1].end
    lines = ["#![no_std]", "#![forbid(unsafe_code)]",
             f"pub const SLOT_COUNT: usize = {n};", f"const FIELD_COUNT: usize = {len(names)};",
             "pub mod field {"]
    lines += [f"pub const {name.upper()}: usize = {i};" for name, i in fields.items()]
    lines += ["}", "pub mod slot {"]
    lines += [f"pub const {g.name.upper()}: usize = {g.start};" for g in groups]
    lines += ["}", f"include!({include(HERE / 'runtime/kernel.rs')});"]
    for module in sorted({g.op.split("::")[0] for g in groups}):
        lines += [f"#[path = {include(HERE / 'consumer' / (module + '.rs'))}] mod {module};"]
    if mode == "table":
        lines += ["struct Range { start: u16, end: u16, deps: u16, guard: u8,",
                  "when_nonzero: bool, eval: fn(&Runtime, usize) -> Value }",
                  f"static RANGES: [Range; {len(groups)}] = ["]
        for g in groups:
            guard = fields[g.guard.lstrip("!")] if g.guard else 255
            nonzero = str(not g.guard.startswith("!")).lower()
            args = ", ".join(f"m.values[{fields[a]}]" for a in g.args)
            lines += [f"Range {{ start: {g.start}, end: {g.end}, deps: {mask(g)},",
                      f"guard: {guard}, when_nonzero: {nonzero}, eval: |m,i| {g.op}(i, {args}) }},"]
        lines += ["];"]
    lines += ["impl Runtime {", "pub fn expected(&self, slot: usize) -> Option<Value> { match slot {"]
    for g in groups:
        args = ", ".join(f"self.values[{fields[a]}]" for a in g.args)
        lines += [f"{pat(g)} if {active(g)} => Some({g.op}(slot - {g.start}, {args})),"]
    lines += ["_ => None, } }"]
    if mode in ("scan", "index"):
        lines += ["fn deps(slot: usize) -> u16 { match slot {"]
        lines += [f"{pat(g)} => {mask(g)}," for g in groups]
        lines += ["_ => unreachable!(), } }"]
    if mode == "worker":
        # A group has one implementation for mounting and for all incoming
        # source edges. It knows the operation and argument types at compile time.
        for g in groups:
            args = ", ".join(f"self.values[{fields[a]}]" for a in g.args)
            lines += [f"#[inline(never)] fn refresh_{g.name}(&mut self) {{",
                      f"let active = {active(g)};",
                      f"for slot in {g.start}..{g.end} {{ count!(self, candidates);",
                      "let value = if active { count!(self, evaluations);",
                      f"Some({g.op}(slot - {g.start}, {args})) }} else {{ None }};",
                      "self.write(slot, value); } }"]
        lines += ["fn mount_workers(&mut self) {"]
        lines += [f"self.refresh_{g.name}();" for g in groups]
        lines += ["}"]
    if mode == "table":
        lines += ["#[inline(never)] fn apply_range(&mut self, r: &Range, dirty: u16) {",
                  "let active = r.guard == 255 || (self.values[r.guard as usize] != 0) == r.when_nonzero;",
                  "if !active && (dirty & (1 << r.guard) == 0) { return; }",
                  "for offset in 0..r.end-r.start { count!(self, candidates);",
                  "let value = if active { count!(self, evaluations); Some((r.eval)(self, offset as usize)) } else {None};",
                  "self.write(usize::from(r.start + offset), value); } }",
                  "fn mount_workers(&mut self) { for r in &RANGES { self.apply_range(r, u16::MAX); } }"]
    if mode == "shared":
        lines += ["#[inline(never)] fn visit_range(&mut self, start: usize, end: usize) {",
                  "for slot in start..end { count!(self, candidates); self.visit(slot); } }"]
    lines += ["fn route(&mut self, dirty: u16) {"]
    if mode == "scan":
        lines += ["for slot in 0..SLOT_COUNT { count!(self, candidates);",
                  "if Self::deps(slot) & dirty != 0 { self.visit(slot); } }"]
    else:
        if mode in ("index", "table"):
            edges = []
            starts = [0]
            for i in range(len(names)):
                if mode == "index":
                    edges.extend(s for g in groups if i in deps(g) for s in range(g.start, g.end))
                else:
                    edges.extend(j for j,g in enumerate(groups) if i in deps(g))
                starts.append(len(edges))
            lines += [f"const OFFSETS: [usize; {len(starts)}] = {starts};",
                      f"const EDGES: [u16; {len(edges)}] = {edges};"]
        lines += ["let mut remaining = dirty; while remaining != 0 {",
                  "let field = remaining.trailing_zeros() as usize;",
                  "remaining &= remaining - 1;"]
        if mode == "index":
            lines += ["for &target in &EDGES[OFFSETS[field]..OFFSETS[field+1]] {",
                      "let slot = usize::from(target); count!(self, candidates);",
                      "if Self::deps(slot) & dirty & ((1 << field)-1) == 0 { self.visit(slot); } }"]
        elif mode == "table":
            lines += ["for &id in &EDGES[OFFSETS[field]..OFFSETS[field+1]] { count!(self, groups);",
                      "let range = &RANGES[id as usize];",
                      "if range.deps & dirty & ((1 << field) - 1) == 0 { self.apply_range(range, dirty); } }"]
        elif mode in ("group", "shared", "worker"):
            lines += ["match field {"]
            for i in range(len(names)):
                lines += [f"{i} => {{"]
                for g in groups:
                    if i not in deps(g):
                        continue
                    previous = mask(g) & ((1 << i) - 1)
                    condition = [f"dirty & {previous} == 0"] if previous else []
                    if g.guard:
                        guard_bit = 1 << fields[g.guard.lstrip("!")]
                        guard = f"{active(g)} || dirty & {guard_bit} != 0"
                        condition.append(f"({guard})" if previous else guard)
                    lines += ["count!(self, groups);"]
                    if condition:
                        lines += ["if " + " && ".join(condition) + " {"]
                    if mode == "worker":
                        lines += [f"self.refresh_{g.name}();"]
                    elif mode == "shared":
                        lines += [f"self.visit_range({g.start}, {g.end});"]
                    else:
                        lines += [f"for slot in {g.start}..{g.end} {{ count!(self, candidates); self.visit(slot); }}"]
                    if condition:
                        lines += ["}"]
                lines += ["},"]
            lines += ["_ => unreachable!(), }"]
        else:
            raise ValueError(mode)
        lines += ["}"]
    lines += ["} }"]
    dest.write_text("\n".join(lines) + "\n")
