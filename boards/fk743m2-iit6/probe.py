"""SEGGER DLL access for paced SWD reads and the optional internal flash writer."""
import ctypes
from pathlib import Path
import platform
import struct
import time


def new_link(commander):
    try:
        import pylink
    except ImportError as error:
        raise RuntimeError("this transport requires pylink-square 2.1.0") from error
    name = {"Windows": "JLink_x64.dll" if ctypes.sizeof(ctypes.c_void_p) == 8 else "JLinkARM.dll",
            "Linux": "libjlinkarm.so", "Darwin": "libjlinkarm.dylib"}[platform.system()]
    path = Path(commander.exe).resolve().with_name(name)
    dll = pylink.library.Library(dllpath=str(path)) if path.is_file() else pylink.library.Library()
    return pylink.JLink(lib=dll)


def attach(commander, link, uid, speed=None):
    import pylink
    for attempt in range(6):
        try:
            link.open(serial_no=int(commander.serial))
            link.set_tif(pylink.enums.JLinkInterfaces.SWD)
            link.connect("STM32H743II", speed=commander.speed if speed is None else speed)
            if (link.memory_read32(0x1ff1e800, 3) == uid and link.memory_read32(0x5c001000, 1)[0] & 0xfff == 0x450
                    and link.memory_read16(0x1ff1e880, 1) == [2048]):
                return
            raise ValueError("target identity changed on the persistent SWD connection")
        except (ValueError, pylink.errors.JLinkException):
            link.close()
            if attempt == 5:
                raise
            time.sleep(1)


def wait_for_ack(link, seq, timeout=8):
    deadline = time.monotonic() + timeout
    state = []
    while time.monotonic() < deadline:
        state = link.memory_read32(0x24000000, 16)
        if len(state) == 16 and state[0] == 0x4c554c49:
            if state[1] & 0xffff0000 == 0xbad00000:
                raise RuntimeError(f"board fault {state[1]:#x}, CFSR {state[15]:#x}")
            if state[1] == 4 and state[2] and state[13] == seq:
                return state
        time.sleep(.025)
    raise RuntimeError(f"no acknowledgement for sequence {seq}: {state}")


def issue(link, seq, action, point=None, *, timeout=8):
    # Publish data before the sequence. Reads and writes are ordered by the SWD connection.
    fields = [(0x2400002c, action)]
    if point is not None:
        fields.append((0x24000030, point))
    fields.append((0x24000028, seq))
    for addr, value in fields:
        for _ in range(4):
            link.memory_write32(addr, [value])
            if link.memory_read32(addr, 1) == [value]:
                break
        else:
            raise RuntimeError(f"mailbox readback mismatch for {addr:#x}")
    return wait_for_ack(link, seq, timeout)


def read_snapshot(link, size):
    from pylink.errors import JLinkReadException
    result = bytearray()
    for offset in range(0, size, 1024):
        count = min(1024, size-offset) // 4
        addr = 0xc0180000 + offset
        for attempt in range(4):
            try:
                data = link.memory_read32(addr, count)
            except JLinkReadException:
                if attempt == 3:
                    raise
                time.sleep(.025 * (attempt + 1))
                continue
            if len(data) == count and link.memory_read32(addr, count) == data:
                result.extend(struct.pack(f"<{count}I", *data))
                break
        else:
            raise RuntimeError(f"unstable snapshot data at {addr:#x}")
    return bytes(result)


def depth_scroll(commander, uid, trace, demo):
    """Check the fixed 800x480 out-and-back drag against the desktop renderer."""
    import statistics
    import subprocess
    from urllib.parse import parse_qsl
    from jlink import FRONTS, compare_pixels, expand_snapshot, frame_runs

    lines = [
        line.strip()
        for line in trace.read_text().splitlines()[1:]
        if line.strip() and not line.lstrip().startswith("#")
    ]
    events, references = [], {}
    for i, line in enumerate(lines, 1):
        _, query = line.split(" ", 1)
        fields = dict(parse_qsl(query, strict_parsing=True))
        kind, x, y = fields["kind"], int(fields["x"]), int(fields["y"])
        events.append((kind, x, y))
        if kind == "move" and y in (72, 360, 432):
            prefix = commander.temp / "scroll.trace"
            frame = commander.temp / "scroll.rgb565"
            prefix.write_text("liuli-trace 1\n" + "\n".join(lines[:i]) + "\n", encoding="ascii")
            subprocess.run([str(demo.resolve()), "--studio", "--size", "800x480", "--replay", str(prefix),
                            "--scanout", str(frame)], check=True)
            references[i] = frame.read_bytes()
    visible, hidden = [], []
    link = new_link(commander)
    try:
        attach(commander, link, uid)
        link.reset(halt=True)
        link.memory_write32(0x24000000, [0])
        link.restart()
        last_frame = wait_for_ack(link, 0)[2]
        # Clear sticky FIFO and transfer errors once. Leave the reload flag to the BSP.
        link.memory_write32(0x5000103c, [6])
        for i, (kind, x, y) in enumerate(events, 1):
            action = {"down": 1, "up": 2, "move": 3}[kind]
            state = issue(link, 2*i, action, x | y << 16)
            if kind == "move":
                if state[8] != 9 or state[2] <= last_frame:
                    raise RuntimeError(f"move {i} at y={y} did not submit a Depth frame")
                if y >= 384:
                    visible.append(state[5])
                elif y <= 240:
                    hidden.append(state[5])
            last_frame = state[2]
            if i in references:
                snapshot = issue(link, 2*i+1, 6)
                expected = references[i]
                front = link.memory_read32(0x500010ac, 1)[0]
                if front not in FRONTS or front != snapshot[3] or snapshot[14] != frame_runs(expected):
                    raise ValueError(f"unexpected scanout at event {i}, y={y}")
                compare_pixels(f"event {i}, y={y}", expand_snapshot(read_snapshot(link, snapshot[14])), expected)
        flags = link.memory_read32(0x50001038, 1)[0]
        if issue(link, 2*len(events)+2, 5, 757 | 30 << 16)[8] != 0:
            raise RuntimeError("failed to return to the catalog")
        if len(references) != 4 or not visible or not hidden:
            raise ValueError("expected the complete H743 depth-scroll fixture")
        top, away = statistics.median(visible), statistics.median(hidden)
        print(f"near-top median {top:g} us; hidden median {away:g} us; LTDC ISR {flags:#x}")
        # 1081 x 543 total clocks at 33 MHz is one 17.8 ms panel refresh.
        if flags & 6 or top - away > 18000:
            raise RuntimeError("LTDC scanout error or top graphic costs more than one additional refresh")
    finally:
        link.close()


def showcase_trace(commander, uid, trace, reference, page, label, observe=None, *, compare_rows=430):
    """Replay raw touch through the board mailbox and compare the complete settled content pane."""
    from urllib.parse import parse_qsl
    from jlink import expand_snapshot, compare_pixels
    rows = trace.read_text(encoding="ascii").splitlines()
    if rows[:1] != ["liuli-trace 1"]:
        raise ValueError("expected a liuli-trace 1 input")
    steps = [
        line.strip()
        for line in rows[1:]
        if line.strip() and not line.lstrip().startswith("#")
    ]
    for step in steps:
        stamp, _, operation = step.partition(" ")
        if operation.startswith(("composition ", "text ")):
            raise ValueError(f"{stamp} ms: H743 touch mailbox does not support IME text or composition presses")
    expected = reference.read_bytes()
    if len(expected) != 800*480*2:
        raise ValueError("expected an 800x480 RGB565 frame")
    link = new_link(commander)
    try:
        attach(commander, link, uid)
        link.reset(halt=True)
        link.memory_write32(0x24000000, [0])
        link.restart()
        wait_for_ack(link, 0)
        started = time.monotonic()
        for seq, line in enumerate(steps, 1):
            millis, query = line.split(" ", 1)
            time.sleep(max(0, started + int(millis)/1000 - time.monotonic()))
            kind = "tick"
            if query != "tick":
                event = dict(parse_qsl(query, strict_parsing=True))
                kind = event["kind"]
                key_inputs = {"cancel": 4, "next": 7, "prev": 8, "back": 9}
                if kind in key_inputs:
                    issue(link, seq, key_inputs[kind])
                else:
                    action = {"down": 1, "up": 2, "move": 3}[kind]
                    issue(link, seq, action, int(event["x"]) | int(event["y"]) << 16)
            if observe is not None:
                observe(link, kind)
        snap = issue(link, len(steps)+1, 6)
        if snap[8] != page or snap[9] & 6 or not 0 < snap[14] <= 512*1024:
            raise RuntimeError(f"invalid {label} page or scanout: {snap}")
        frame = expand_snapshot(read_snapshot(link, snap[14]))
        # The dashboard contains live telemetry. For focus checks compare the entire tab bar.
        pane = slice(0,compare_rows*800*2)
        compare_pixels(label, frame[pane], expected[pane])
        print(f"{label} matches the desktop replay ({compare_rows*800} RGB565 pixels)")
        link.reset(halt=False)
    finally:
        link.close()


def demo_replays(replays_dir=None):
    if replays_dir is not None:
        return Path(replays_dir)
    import json
    import subprocess
    board_manifest = Path(__file__).resolve().parent / "Cargo.toml"
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version=1", "--offline", "--manifest-path", str(board_manifest)],
        text=True,
    ))
    for pkg in meta["packages"]:
        if pkg["name"] == "liuli-widget-demo":
            rel = pkg.get("metadata", {}).get("liuli", {}).get("replays-dir", "replays")
            return Path(pkg["manifest_path"]).parent / rel
    raise RuntimeError("liuli-widget-demo not found in cargo metadata")


def startup_focus(commander, uid, demo):
    """Compare the complete top bar at each checkpoint, starting from a boot with no input."""
    import subprocess
    fixture = demo_replays() / "startup-focus.trace"
    records = fixture.read_text(encoding="ascii").splitlines()
    prefix = commander.temp / "startup-focus.trace"
    scanout = commander.temp / "startup-focus.rgb565"
    for i, record in enumerate(records[1:], 1):
        prefix.write_text("\n".join(records[:i+1]) + "\n", encoding="ascii")
        subprocess.run([str(demo.resolve()), "--size", "800x480", "--replay", str(prefix),
                        "--scanout", str(scanout)], check=True)
        showcase_trace(commander, uid, prefix, scanout, 0, f"Startup focus ({record})", compare_rows=48)


def strip_fling(commander, uid, trace, reference):
    """Track the leading edge of the purple card on the published layout-page trajectory."""
    from jlink import FRONTS
    dragging = False
    released = False
    edges = []

    def observe(link, kind):
        nonlocal dragging, released
        if kind == "move":
            dragging = True
        elif dragging and kind == "up":
            released = True
        if released:
            front, = link.memory_read32(0x2400000c, 1)
            if front not in FRONTS:
                raise RuntimeError(f"invalid scanout address {front:#x}")
            row = link.memory_read16(front + 2*(274*800 + 70), 660)
            color = (116 >> 3) << 11 | (76 >> 2) << 5 | (176 >> 3)
            edges.append(70 + row.index(color))

    showcase_trace(commander, uid, trace, reference, 3, "Layout fling", observe)
    if len(set(edges)) < 3 or edges != sorted(edges, reverse=True):
        raise RuntimeError(f"card did not continue scrolling left after release: {edges}")
    print(f"Card edge after release (pixels): {edges}")


def motion_gallery(commander, uid, reference):
    from jlink import expand_snapshot

    from urllib.parse import parse_qs
    trace = demo_replays() / "landscape-motion.trace"
    taps = []
    for line in trace.read_text(encoding="ascii").splitlines()[1:]:
        fields = parse_qs(line.split(" ", 1)[1])
        if fields.get("kind") == ["down"]:
            taps.append(int(fields["x"][0]) | int(fields["y"][0]) << 16)
    select_layout, select_flip, replay = taps

    def stage(frame):
        if len(frame) != 800 * 480 * 2:
            raise ValueError("expected an 800x480 RGB565 scanout")
        return frame[:430 * 800 * 2]

    expected = stage(reference.read_bytes())
    link = new_link(commander)
    try:
        attach(commander, link, uid)
        link.reset(halt=True)
        link.memory_write32(0x24000000, [0])
        link.restart()
        wait_for_ack(link, 0)

        def snapshot(seq):
            state = issue(link, seq, 6)
            if state[8] != 5 or not 0 < state[14] <= 512*1024 or state[9] & 6:
                raise RuntimeError(f"unexpected showcase page, snapshot size or LTDC status: {state}")
            return stage(expand_snapshot(read_snapshot(link, state[14])))

        issue(link, 1, 5, select_layout)
        time.sleep(.35)
        issue(link, 2, 5, select_flip)
        time.sleep(.85)
        if snapshot(3) != expected:
            raise ValueError("settled Flip preset differs from the desktop trace")
        issue(link, 4, 5, replay)
        time.sleep(.12)
        moving = snapshot(5)
        time.sleep(.85)
        settled = snapshot(6)
        changed = sum(moving[i:i+2] != settled[i:i+2] for i in range(0, len(moving), 2))
        if not changed or settled != expected:
            raise ValueError(f"Flip replay: {changed} moving pixels, endpoint matches={settled == expected}")
        print(f"Flip replay: {changed} moving pixels; all {len(expected)//2} settled stage pixels match desktop")
    finally:
        link.close()


def capture(commander, uid, checkpoints, lengths):
    from jlink import FRONTS, compare_pixels, expand_snapshot
    link = new_link(commander)
    reports = []
    try:
        attach(commander, link, uid)
        # A warm reset retains the NOLOAD report. Invalidate the signature while
        # halted so the host cannot publish input against the previous boot.
        link.reset(halt=True)
        link.memory_write32(0x24000000, [0])
        if link.memory_read32(0x24000000, 1) != [0]:
            raise RuntimeError("could not invalidate the previous boot report")
        link.restart()
        wait_for_ack(link, 0)
        for i, ((x, y, page, expected), size) in enumerate(zip(checkpoints, lengths)):
            if i:
                issue(link, 2*i, 5, (y << 16) | x)
            state = issue(link, 2*i+1, 6)
            gcr, layer, front = (link.memory_read32(addr, 1)[0] for addr in (0x50001018, 0x50001084, 0x500010ac))
            if state[8] != page or state[3] != front or front not in FRONTS or not (gcr & 1 and layer & 1):
                raise RuntimeError(f"{expected.name}: unexpected board state {state}, active front={front:#x}")
            if state[14] != size:
                raise ValueError(f"{expected.name}: expected {size} snapshot bytes, board reported {state[14]}")
            data = read_snapshot(link, size)
            (commander.temp / f"snapshot-{i}.bin").write_bytes(data)
            compare_pixels(expected.name, expand_snapshot(data), expected.read_bytes())
            reports.append(dict(state=state, front=front, gcr=gcr, layer=layer))
        print(f"Goodix ID {struct.pack('<I', state[6])!r}, I2C errors {state[7]}, LTDC ISR {state[9]:#x}")
        return reports
    finally:
        link.close()


def touch_wakeup(commander, uid, elf):
    """Observe idle I2C and an EXTI3 software edge with hardware breakpoints."""
    import re
    import subprocess
    from build import FLASH, binary

    image = binary(elf.read_bytes())
    symbols = subprocess.check_output(["llvm-nm", str(elf)], text=True)
    def address(name):
        match = re.search(r"(?m)^([0-9a-fA-F]+) T " + name + r"$", symbols)
        if match is None:
            raise ValueError(f"{elf} lacks {name}; build with --touch-irq")
        return int(match[1], 16)
    handler, pin_write = address("EXTI3"), address("fk_pin_write")
    link = new_link(commander)
    handles = []
    verified = False
    try:
        attach(commander, link, uid)
        for offset in range(0, len(image), 1024):
            block = image[offset:offset+1024]
            for attempt in range(3):
                words = link.memory_read32(FLASH + offset, (len(block)+3)//4)
                if struct.pack(f"<{len(words)}I", *words)[:len(block)] == block:
                    break
                time.sleep(0.025 * (attempt+1))
            else:
                raise ValueError(f"installed flash differs from {elf} at block {offset:#x}")
        verified = True
        link.reset(halt=False)
        time.sleep(3)
        link.halt()
        handles.append(link.hardware_breakpoint_set(pin_write))
        handles.append(link.hardware_breakpoint_set(handler))
        link.restart()
        time.sleep(0.5)
        if link.halted():
            raise RuntimeError("touch interrupt or I2C activity during the idle sample")
        # STM32H743 EXTI SWIER1 line 3. The GT911 remains in its normal electrical state.
        swier = 0x58000008
        link.memory_write32(swier, [link.memory_read32(swier, 1)[0] | (1 << 3)])
        for name, expected in (("EXTI3", handler), ("GT911 bus", pin_write)):
            deadline = time.monotonic() + 2
            while not link.halted() and time.monotonic() < deadline:
                time.sleep(0.005)
            if not link.halted() or link.register_read(15) & ~1 != expected:
                raise RuntimeError(f"software interrupt did not reach {name}")
            link.breakpoint_clear(handles.pop())
            link.restart()
        print("500 ms idle with no GT911 I2C activity; EXTI3 woke the touch reader")
    finally:
        for handle in handles:
            link.breakpoint_clear(handle)
        if verified:
            link.reset(halt=False)
        link.close()


def read_verified(link, address, size):
    if size % 4:
        raise ValueError("unaligned debug payload")
    result = bytearray()
    for offset in range(0, size, 1024):
        words = min(1024, size - offset) // 4
        for attempt in range(4):
            a = link.memory_read32(address + offset, words)
            if len(a) == words and a == link.memory_read32(address + offset, words):
                result.extend(struct.pack(f"<{words}I", *a))
                break
        else:
            raise ValueError(f"unstable SWD read at {address + offset:#x}")
    return bytes(result)


def wait_abc(link, seq):
    until = time.monotonic() + 12
    s = []
    while time.monotonic() < until:
        s = link.memory_read32(0x24000000, 16)
        if s[0] & 0xffff0000 == 0xbad00000 or s[1] & 0xffff0000 == 0xbad00000:
            raise RuntimeError(f"firmware fault {s}")
        if s[0] == 0x41424331 and s[9] == seq:
            return s
        time.sleep(.012)
    raise TimeoutError(f"replay {seq} did not finish: {s}")


def capture_abc(commander, uid, directory, tag, runs, low, top, length):
    link = new_link(commander)
    try:
        attach(commander, link, uid)
        link.reset(halt=True)
        # .report is NOLOAD, shared with previously installed applications.
        link.memory_write32(0x24000000, [0] * 16)
        link.restart()
        s = wait_abc(link, 0)
        if s[5] != length:
            raise ValueError(f"sample ABI differs: {s}")
        seq = 0
        for scale in range(3):
            for rep in range(1 + runs):
                seq += 1
                link.memory_write32(0x24000008, [scale, int(rep == 0)])
                link.memory_write32(0x24000004, [seq])
                s = wait_abc(link, seq)
                if s[1:4] != [seq, scale, int(rep == 0)] or s[5] != length or s[7] > 8 * 1024 * 1024:
                    raise ValueError(f"invalid replay header: {s}")
                data = read_verified(link, s[4], s[5])
                (directory / f"{tag}-{scale}-{rep}.rows").write_bytes(data)
                if rep == 0:
                    if s[7] == 0:
                        raise ValueError("empty capture")
                    img = read_verified(link, s[6], s[7])
                    (directory / f"{tag}-{scale}.img").write_bytes(img)
                    print(f"scale={scale} acknowledged={seq} snapshot={len(img)} bytes", flush=True)
            print(f"scale={scale} acknowledged={seq} runs={runs}", flush=True)
        stack = read_verified(link, low, top - low)
        (directory / f"{tag}-stack.bin").write_bytes(stack)
    finally:
        link.close()


def main():
    import argparse
    import shutil
    from jlink import Commander

    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    abc = subparsers.add_parser("capture-abc", help="capture A/B/C benchmark rows, snapshots and stack")
    abc.add_argument("--dir", type=Path, required=True)
    abc.add_argument("--tag", required=True)
    abc.add_argument("--runs", type=int, required=True)
    abc.add_argument("--low", type=int, required=True)
    abc.add_argument("--top", type=int, required=True)
    abc.add_argument("--length", type=int, required=True)
    abc.add_argument("--serial", required=True)
    abc.add_argument("--speed", type=int, default=4000)
    abc.add_argument("--jlink", default=shutil.which("JLinkExe") or shutil.which("JLink") or "JLink.exe")
    args = parser.parse_args()
    if args.command == "capture-abc":
        commander = Commander(args.jlink, args.speed, args.dir)
        uid = commander.identify(args.serial)
        capture_abc(commander, uid, args.dir, args.tag, args.runs, args.low, args.top, args.length)


if __name__ == "__main__":
    main()
