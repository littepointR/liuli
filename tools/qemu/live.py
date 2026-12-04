"""Loopback browser bridge to a QEMU guest's semihosting console and panel memory."""
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import queue
import re
import struct
import subprocess
import tempfile
import threading
import time
import webbrowser

from runner import TOOLS, DEFAULT_MACHINE, MACHINES, MAX_CAPTURE_PIXELS, check_cpuid, default_trace, png

PROFILE_NAME_CHECKPOINTS = {
    "keyboard": "Elena Smith",
    "preedit": "Elena Smith ni",
    "name-committed": "Elena Smith 你",
}


def encode_event(event):
    if not isinstance(event, dict):
        raise ValueError("expected an input event")
    kind = event.get("kind")
    def number(key, lower, upper):
        v = event.get(key)
        if type(v) is not int or not lower <= v <= upper:
            raise ValueError(f"invalid {key}")
        return v
    if kind == "text":
        action, value = event.get("op"), event.get("value", "")
        if type(event.get("owner")) is not int or not isinstance(value, str):
            raise ValueError("missing text owner or invalid text")
        encoded = value.encode("utf-8")
        if len(encoded) > 1024 or action not in ("commit", "compose", "cancel", "backspace", "left", "right"):
            raise ValueError("unsupported or oversized text edit")
        if action not in ("compose", "commit") and encoded:
            raise ValueError("unexpected text payload")
        return f"text {action} {encoded.hex()}".rstrip()
    if kind == "composition_press":
        if type(event.get("owner")) is not int or type(event.get("cancel_first")) is not bool:
            raise ValueError("invalid composition owner or order")
        order = "cancel-first" if event["cancel_first"] else "press-first"
        return (f"composition {order} {number('id', 0, 255)} "
                f"{number('x', -32768, 32767)} {number('y', -32768, 32767)}")
    if kind == "tick":
        return "tick"
    if kind in ("next", "prev", "nav_up", "nav_down", "nav_left", "nav_right", "back", "cancel_all"):
        return f"kind={kind}"
    if kind in ("down", "up", "move"):
        return (f"kind={kind}&v={number('id', 0, 255)}"
                f"&x={number('x', -32768, 32767)}&y={number('y', -32768, 32767)}")
    if kind == "wheel":
        return (f"kind=wheel&x={number('x', -32768, 32767)}&y={number('y', -32768, 32767)}"
                f"&dx={number('dx', -32768, 32767)}&dy={number('dy', -32768, 32767)}")
    if kind in ("key_down", "key_up") and event.get("key") == "activate":
        return f"kind={kind}&key=activate"
    if kind == "adjust":
        return f"kind=adjust&v={number('v', -32768, 32767)}"
    raise ValueError("unsupported input event")


class LiveBoard:
    def __init__(self, qemu, firmware, demo, directory, open_menu=True, machine=DEFAULT_MACHINE):
        self.directory = Path(directory)
        (self.directory / "input.txt").write_text(f"{demo}\nliuli-live 1\n")
        self.lock = threading.Lock()
        self.acks = queue.Queue()
        self.sequence = 0
        self.last_time = 0
        self.started = time.monotonic()
        self.process = subprocess.Popen(
            [qemu, *MACHINES[machine].boot(machine, firmware), "-display", "none", "-monitor", "none",
             "-serial", "none", "-chardev", "stdio,id=panel,signal=off", "-semihosting-config",
             "enable=on,target=native,chardev=panel"],
            cwd=directory, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        threading.Thread(target=self.read_console, daemon=True).start()
        try:
            self.receive_frame()
            check_cpuid(self.directory, machine)
            if demo == "menu" and open_menu:
                # Reach the shared menu with the first section of its bundled raw trace.
                for line in default_trace("menu").read_text().splitlines():
                    fields = line.split(" ", 1)
                    if len(fields) != 2 or not fields[0].isdigit():
                        continue
                    stamp, op = int(fields[0]), fields[1]
                    self.step("tick" if op.startswith("shot ") else op, stamp)
                    if op.startswith("shot "):
                        break
            self.started = time.monotonic() - self.last_time / 1000
        except BaseException:
            self.close()
            raise

    def read_console(self):
        for line in self.process.stdout:
            self.acks.put(line.decode(errors="replace").strip())
        self.acks.put("QEMU console closed")

    def receive_frame(self):
        try:
            line = self.acks.get(timeout=15)
        except queue.Empty as e:
            raise RuntimeError("Guest did not acknowledge the event in 15 seconds") from e
        fields = line.split()
        if len(fields) != 13 or fields[0] != "FRAME":
            raise RuntimeError(line)
        changed, delay, self.page, self.focus, key, version, x, y, w, h, length, fingerprint = map(int, fields[1:])
        self.editor = (None if key == 0xffffffff else
                       dict(key=key, token=version, rect=[x, y, w, h],
                            display_bytes=length, display_hash=fingerprint))
        self.delay = -1 if delay == 0xffffffff else delay
        if changed:
            data = (self.directory / "frames.bin").read_bytes()
            if len(data) < 13 or data[:4] != b"LQL1":
                raise RuntimeError("invalid live framebuffer header")
            self.width, self.height, mono = struct.unpack_from("<IIB", data, 4)
            size = self.width * self.height
            if size > MAX_CAPTURE_PIXELS or len(data) != 13 + (size // 8 if mono else 2 * size):
                raise RuntimeError("invalid live framebuffer size")
            self.image = png(self.width, self.height, mono, data[13:])
            self.sequence += 1
        return changed

    def step(self, command, stamp=None, owner=None):
        with self.lock:
            if owner is not None and (self.editor is None or owner != self.editor["token"]):
                # Late IME edits belong to the old editor. A simultaneous press still reaches its target.
                if command.startswith("composition "):
                    _, _, pointer, x, y = command.split()
                    command = f"kind=down&v={pointer}&x={x}&y={y}"
                else:
                    return None, self.delay, self.sequence, self.editor
            now = int((time.monotonic() - self.started) * 1000)
            self.last_time = max(self.last_time, now if stamp is None else stamp)
            self.process.stdin.write(f"{self.last_time} {command}\n".encode("ascii"))
            self.process.stdin.flush()
            changed = self.receive_frame()
            return self.image if changed else None, self.delay, self.sequence, self.editor

    def close(self):
        if self.process.poll() is None:
            try:
                self.process.stdin.write(b"quit\n")
                self.process.stdin.flush()
                self.process.wait(timeout=2)
            except (OSError, subprocess.TimeoutExpired):
                self.process.kill()
                self.process.wait()
        self.process.stdin.close()
        self.process.stdout.close()


def verify_editor(board, key, expected):
    encoded = expected.encode("utf-8")
    digest = 2166136261
    for byte in encoded:
        digest = (digest ^ byte) * 16777619 & 0xffffffff
    editor = board.editor or {}
    observed = (editor.get("key"), editor.get("display_bytes"), editor.get("display_hash"))
    if observed != (key, len(encoded), digest):
        raise RuntimeError(f"expected editor {key} displaying {expected!r}, got {editor}")


def verify(qemu, firmware, demo, trace, out_dir, bundled, machine=DEFAULT_MACHINE):
    """Exercise the live console with the same clock and input as the batch framebuffer check."""
    with tempfile.TemporaryDirectory() as scratch:
        board = LiveBoard(qemu, firmware, demo, scratch, open_menu=False, machine=machine)
        try:
            for line in trace.read_text().splitlines()[1:]:
                if not line.strip() or line.lstrip().startswith("#"):
                    continue
                ms, command = line.split(" ", 1)
                if command.startswith("shot "):
                    board.step("tick", int(ms))
                    name = command[5:]
                    if board.image != (out_dir / (name + ".png")).read_bytes():
                        raise RuntimeError(f"{demo}/{name}: live board and batch board differ")
                    if bundled and demo == "lvgl" and name in PROFILE_NAME_CHECKPOINTS:
                        verify_editor(board, 50, PROFILE_NAME_CHECKPOINTS[name])
                else:
                    board.step(command, int(ms))
            print(f"{demo}: all live console captures match the batch board", flush=True)
        finally:
            board.close()


def serve(qemu, firmware, demo, port, open_browser, machine=DEFAULT_MACHINE):
    with tempfile.TemporaryDirectory() as scratch:
        board = LiveBoard(qemu, firmware, demo, scratch, machine=machine)
        cpu = MACHINES[machine].cpu
        html = (TOOLS / "live.html").read_bytes().replace(b"DEMO_NAME", demo.encode()).replace(b"CPU_NAME", cpu.encode())
        ime_script = (TOOLS / "live-ime.js").read_bytes()
        class Handler(BaseHTTPRequestHandler):
            def reply(self, status, body=b"", kind="text/plain", delay=-1, seq=0, editor=None):
                self.send_response(status)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.send_header("X-Editor", json.dumps(editor, separators=(",", ":")))
                self.send_header("X-Frame", str(seq))
                self.send_header("X-Next-Ms", str(delay))
                self.end_headers()
                if body:
                    self.wfile.write(body)

            def do_GET(self):
                if self.headers.get("Host") != address:
                    return self.reply(403)
                if self.path == "/":
                    return self.reply(200, html, "text/html; charset=utf-8")
                if self.path == "/ime.js":
                    return self.reply(200, ime_script, "text/javascript")
                if self.path == "/state":
                    with board.lock:
                        state = dict(demo=demo, machine=machine, cpu=cpu, pid=board.process.pid,
                                     size=[board.width, board.height], time_ms=board.last_time,
                                     page=board.page, focus=None if board.focus == 0xffffffff else board.focus,
                                     frame=board.sequence, next_ms=board.delay, editor=board.editor)
                    return self.reply(200, json.dumps(state).encode(), "application/json")
                if self.path == "/frame.png":
                    with board.lock:
                        frame, delay, seq, editor = board.image, board.delay, board.sequence, board.editor
                    return self.reply(200, frame, "image/png", delay, seq, editor)
                self.reply(404)

            def do_POST(self):
                if self.headers.get("Host") != address or self.headers.get("Origin", origin) != origin:
                    return self.reply(403)
                if self.path != "/input":
                    return self.reply(404)
                try:
                    size = int(self.headers.get("Content-Length", -1))
                    if not 0 < size <= 8192 or self.headers.get_content_type() != "application/json":
                        raise ValueError("expected a small JSON input event")
                    event = json.loads(self.rfile.read(size))
                    command = encode_event(event)
                except (ValueError, TypeError) as exc:
                    return self.reply(400, str(exc).encode())
                try:
                    frame, delay, seq, editor = board.step(command, owner=event.get("owner"))
                except (RuntimeError, OSError) as exc:
                    return self.reply(502, str(exc).encode())
                self.reply(200 if frame else 204, frame or b"", "image/png", delay, seq, editor)

            def log_message(self, fmt, *args):
                pass

        try:
            with ThreadingHTTPServer(("127.0.0.1", port), Handler) as server:
                address = f"127.0.0.1:{server.server_port}"
                origin = f"http://{address}"
                print(f"QEMU {cpu} {demo} live at {origin}/ (guest PID {board.process.pid})", flush=True)
                if open_browser:
                    webbrowser.open(origin + "/")
                try:
                    server.serve_forever()
                except KeyboardInterrupt:
                    pass
        finally:
            board.close()
