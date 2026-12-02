"""Build a version-only consumer of the offline SDK and replay it in headless Chromium."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Thread
import zipfile

HERE = Path(__file__).resolve().parent


def unpack_sdk(source, dest):
    if (source / "vendor").is_dir():
        return source
    if source.is_dir():
        archives = list(source.glob("liuli-sdk-*.zip"))
        if len(archives) != 1:
            raise ValueError("expected one SDK archive")
        source = archives[0]
    with zipfile.ZipFile(source) as bundle:
        for name in bundle.namelist():
            if name.startswith(("vendor/", "liuli-alarms/", "web-alarms/", ".cargo/")) or name in (
                "tools/build-ui.py", "tools/liuli-web.mjs"
            ):
                bundle.extract(name, dest)
    return dest


def build(sdk, work, site):
    app = work / "consumer"
    shutil.copytree(sdk / "web-alarms", app)
    product = sdk / "liuli-alarms"
    shutil.copyfile(HERE / "reference.rs", app / "examples/reference.rs")
    shutil.copyfile(HERE / "editor.rs", app / "examples/editor.rs")
    shutil.copyfile(HERE / "owner.rs", app / "examples/owner.rs")
    with (app / "Cargo.toml").open("a") as manifest:
        manifest.write('\n[target.\'cfg(not(target_arch = "wasm32"))\'.dev-dependencies]\n'
                       'liuli-sim = {version="=1.0.0", default-features=false}\n'
                       '[[example]]\nname="editor"\ncrate-type=["cdylib"]\n'
                       '[[example]]\nname="owner"\ncrate-type=["cdylib"]\n')
    config = app / ".cargo"
    config.mkdir()
    vendor = json.dumps((sdk / "vendor").as_posix())
    (config / "config.toml").write_text(
        '[source.crates-io]\nreplace-with="sdk"\n[source.sdk]\ndirectory=' + vendor + '\n'
    )
    target = work / "build"
    env = dict(os.environ, CARGO_HOME=str(work / "empty-cargo-home"), CARGO_TARGET_DIR=str(target))
    plan = subprocess.check_output([sys.executable, sdk / "tools/build-ui.py", "--app",
                                    app / "Cargo.toml", "--offline", "--plan-only"],
                                   cwd=sdk, env=env, text=True)
    header, nodes, depth, text = plan.splitlines()[0].split()
    if header != "liuli-capacity-v1":
        raise ValueError("invalid scene plan")
    env.update(LIULI_PLANNED="1", LIULI_MAX_NODES=nodes, LIULI_MAX_DEPTH=depth,
               LIULI_TEXT_SLOTS_LIMIT=text)
    trace = (product / "tests/fixtures/touch-workflow.trace").read_text().rstrip()
    extra = (HERE / "input.trace").read_text().splitlines()
    assert extra[0] == "liuli-trace 1"
    events = site / "events.trace"
    events.write_text("\n".join([trace, *extra[1:], ""]), encoding="ascii")
    subprocess.run(["cargo", "run", "--release", "--offline", "--example", "reference", "--",
                    events, site / "frames.rgba"], cwd=app, env=env, check=True)
    subprocess.run([sys.executable, sdk / "tools/build-ui.py", "--app", app / "Cargo.toml",
                    "--offline", "--locked", "--", "--lib", "--example", "editor", "--example", "owner", "--release",
                    "--target", "wasm32-unknown-unknown"], cwd=sdk, env=env, check=True)
    wasm = Path("wasm32-unknown-unknown/release/web_alarms.wasm")
    sample = site / "web-alarms"
    (sample / "build" / wasm.parent).mkdir(parents=True)
    shutil.copyfile(app / "index.html", sample / "index.html")
    shutil.copyfile(target / wasm, sample / "build" / wasm)
    shutil.copyfile(target / "wasm32-unknown-unknown/release/examples/editor.wasm", site / "editor.wasm")
    shutil.copyfile(target / "wasm32-unknown-unknown/release/examples/owner.wasm", site / "owner.wasm")
    (site / "tools").mkdir()
    shutil.copyfile(sdk / "tools/liuli-web.mjs", site / "tools/liuli-web.mjs")
    shutil.copyfile(HERE / "browser.mjs", site / "browser.mjs")
    (site / "index.html").write_text(
        '<!doctype html><meta charset=utf-8><style>canvas{width:360px;height:804px;'
        'border:3px solid;padding:4px;transform:scale(.8);transform-origin:top left}</style>'
        '<canvas width=240 height=536></canvas><script type=module src="./browser.mjs"></script>'
    )


def replay(browser, site, work):
    done = Event()
    result = {}

    class Handler(SimpleHTTPRequestHandler):
        extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm",
                          ".mjs": "text/javascript"}

        def log_message(self, *_):
            pass

        def do_POST(self):
            if self.path != "/result":
                self.send_error(404)
                return
            result.update(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            self.send_response(204)
            self.end_headers()
            done.set()

    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=str(site))) as http:
        thread = Thread(target=http.serve_forever, daemon=True)
        thread.start()
        cmd = [browser, "--headless=new", "--disable-gpu", "--no-first-run",
               "--disable-background-networking", "--user-data-dir=" + str(work / "chromium"),
               f"http://127.0.0.1:{http.server_port}/"]
        with (work / "browser.log").open("wb") as log:
            process = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
            try:
                if not done.wait(60):
                    raise RuntimeError("browser timed out: " + (work / "browser.log").read_text(errors="replace")[-1000:])
                if not result.get("ok"):
                    raise RuntimeError(result.get("message", "missing browser result"))
                print(result["message"])
            finally:
                process.terminate()
                try:
                    process.wait(8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
                http.shutdown()
                thread.join()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", required=True, type=Path, help="SDK zip, dist directory or extracted SDK")
    parser.add_argument("--browser", help="Chrome, Chromium or Edge executable")
    args = parser.parse_args()
    browser = args.browser or next((p for name in ("google-chrome", "chromium", "msedge")
                                    if (p := shutil.which(name))), None)
    if not browser:
        parser.error("specify --browser")
    with TemporaryDirectory(prefix="liuli-web-") as tmp:
        work = Path(tmp)
        site = work / "site"
        site.mkdir()
        build(unpack_sdk(args.sdk.resolve(), work / "sdk"), work, site)
        replay(browser, site, work)


if __name__ == "__main__":
    main()

