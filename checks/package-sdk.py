"""Build an offline SDK from Cargo publication archives and verify its clean-room template."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import re
import shlex
import tempfile
import tomllib
import zipfile
import urllib.request
from urllib.parse import quote, unquote, urlsplit, urlunsplit

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]

def cargo(*args, cwd=ROOT, env=None):
    subprocess.run(["cargo", *args], cwd=cwd, env=env, check=True)

def stage_nucleo_board(stage):
    board = stage / "boards/nucleo-u545re-q"
    shutil.copytree(ROOT / "boards/nucleo-u545re-q", board,
                    ignore=shutil.ignore_patterns("target", "__pycache__", "Cargo.lock"))
    manifest = board / "Cargo.toml"
    contents = manifest.read_text()
    for path in ("../../crates/liuli", "../../crates/widgets", "../../apps/menu-demo"):
        contents = contents.replace(f'path = "{path}", ', "")
    manifest.write_text(contents)
    return board

def stage_qemu_boards(stage):
    boards = ROOT / "boards"
    tools = stage / "tools/qemu"
    checks = stage / "checks/qemu"
    ignore = shutil.ignore_patterns("target", "__pycache__", "Cargo.lock")
    shutil.copytree(ROOT / "tools/qemu", tools, ignore=ignore)
    shutil.copytree(ROOT / "checks/qemu", checks, ignore=ignore)
    manifest = checks / "Cargo.toml"
    contents = re.sub(r'path = "\.\./\.\./(?:crates|apps)/[^"]+"', f'version = "={VERSION}"', manifest.read_text())
    manifest.write_text(contents)
    bsp = stage / "boards/qemu-bsp"
    shutil.copytree(boards / "qemu-bsp", bsp, ignore=ignore)
    bsp_manifest = bsp / "Cargo.toml"
    bsp_manifest.write_text(bsp_manifest.read_text().replace('path = "../../crates/liuli", ', ""))
    for manifest in sorted(boards.glob("*/board.toml")):
        if tomllib.loads(manifest.read_text(encoding="utf8")).get("simulator") == "qemu":
            shutil.copytree(manifest.parent, stage / "boards" / manifest.parent.name, ignore=ignore)
    cmd = [sys.executable, "tools/qemu/board.py", "list"]
    source = subprocess.check_output(cmd, cwd=ROOT)
    if not source.strip() or subprocess.check_output(cmd, cwd=stage) != source:
        raise ValueError("SDK QEMU board catalog differs from the checkout")
    return checks


def unpack_crate(archive, destination, expected=None):
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if expected is not None and digest != expected:
        raise ValueError(f"checksum mismatch for {archive.name}")
    with tarfile.open(archive) as source:
        source.extractall(destination, filter="data")
    directory = destination / archive.stem
    files = {p.relative_to(directory).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in directory.rglob("*") if p.is_file()}
    (directory / ".cargo-checksum.json").write_text(json.dumps({"files": files, "package": digest}), encoding="utf8")

def bundle_xtensa_inputs(vendor, fetch):
    registry = Path(os.environ.get("CARGO_HOME", Path.home()/".cargo"))/"registry/cache"
    cache = ROOT/"target/sdk-sysroot-cache"
    cache.mkdir(exist_ok=True, parents=True)
    for pkg in json.loads((ROOT/"checks/xtensa-sysroot.json").read_text())["packages"]:
        name, version = pkg["name"], pkg["version"]
        directory = f"{name}-{version}"
        if (vendor/directory).is_dir():
            continue
        archive = next(registry.glob("*/"+directory+".crate"), cache/(directory+".crate"))
        if not archive.exists():
            if not fetch:
                raise RuntimeError(f"missing {archive.name}; prepare the SDK with --fetch-toolchain-inputs")
            url = f"https://static.crates.io/crates/{name}/{directory}.crate"
            with urllib.request.urlopen(url, timeout=30) as response:
                data = response.read()
            if hashlib.sha256(data).hexdigest() != pkg["checksum"]:
                raise ValueError(f"checksum mismatch for {directory}")
            archive.write_bytes(data)
        unpack_crate(archive,vendor,pkg["checksum"])

def bundle_probe_wheels(board, fetch):
    cache = ROOT / "target/sdk-probe-cache"
    cache.mkdir(exist_ok=True)
    requirements = board / "probe-requirements.txt"
    pip = [sys.executable, "-m", "pip", "--disable-pip-version-check", "download",
           "--only-binary=:all:", "--no-deps", "--require-hashes", "-r", str(requirements)]
    if fetch:
        subprocess.run([*pip, "--dest", str(cache)], check=True)
    subprocess.run([*pip, "--no-index", "--find-links", str(cache), "--dest", str(board / "wheels")], check=True)


def check_panel_traces(stage, env):
    panel_trace = stage / "boards/panel-trace"
    cargo("generate-lockfile", "--offline", cwd=panel_trace, env=env)
    cargo("test", "--manifest-path", str(panel_trace / "Cargo.toml"), "--offline", "--lib", cwd=stage, env=env)


def prepare_sdk_markdown(stage):
    # Cargo's archived sources keep their checksums. Prefer a top-level editable
    # example when the SDK ships one, otherwise link to the actual vendored crate.
    stage = stage.resolve()
    origins = {
        stage / "docs": ROOT / "docs",
        stage / "boards": ROOT / "boards",
        stage / "device-ui": ROOT / "templates/device-ui",
        stage / "device-ui/board": ROOT / "boards/waveshare-s3-amoled",
        stage / "web-alarms": ROOT / "checks/web-host/consumer",
        stage / "checks/lvgl-reference": ROOT / "checks/lvgl-reference",
        stage / "checks/qemu": ROOT / "checks/qemu",
        stage / "tools/qemu": ROOT / "tools/qemu",
        stage / "capacity-consumer": ROOT / "checks/capacity-consumer",
    }
    published = []
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf8"))["workspace"]
    for member in workspace["members"]:
        source = ROOT / member
        package = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf8"))["package"]
        crate = stage / "vendor" / f"{package['name']}-{VERSION}"
        origins[crate] = source
        published.append(crate)
        for editable in (stage / member, stage / package["name"]):
            if editable.is_dir():
                origins[editable] = source
    documents = {doc for folder in stage.iterdir() if folder.name not in ("vendor", "api")
                 for doc in ([folder] if folder.is_file() else folder.rglob("*.md"))
                 if doc.suffix.lower() == ".md"}
    documents.update(doc for crate in published for doc in crate.rglob("*.md"))
    by_destination = sorted(origins, key=lambda p: len(p.parts), reverse=True)
    by_source = sorted(origins, key=lambda p: (-len(origins[p].parts), p.is_relative_to(stage / "vendor")))

    for document in sorted(documents):
        owner = next((p for p in by_destination if document.is_relative_to(p)), stage)
        original = origins.get(owner, ROOT) / document.relative_to(owner)

        def resolve_link(match):
            group = match.lastgroup
            if group not in ("url", "html", "reference"):  # Code sample or inline code.
                return match[0]
            target = match[group]
            url = urlsplit(target.strip("<>"))
            if url.scheme or url.netloc or not url.path:
                return match[0]
            path = unquote(url.path)
            dest = (document.parent / path).resolve()
            if dest.is_relative_to(stage) and dest.exists():
                return match[0]
            source = (original.parent / path).resolve()
            if document == stage / "README.md" or not source.is_relative_to(ROOT) or not source.exists():
                raise ValueError(f"{document.relative_to(stage)}: broken local link {target}")
            candidates = [folder / source.relative_to(origins[folder]) for folder in by_source
                          if source.is_relative_to(origins[folder])]
            dest = next((p for p in candidates if p.exists()), None)
            if dest:
                relative = Path(os.path.relpath(dest, document.parent)).as_posix()
                url = urlunsplit(("", "", quote(relative), url.query, url.fragment))
                start, end = match.span(group)
                return match[0][:start - match.start()] + url + match[0][end - match.start():]
            if candidates:
                raise ValueError(f"{document.relative_to(stage)}: missing SDK file {candidates[0].relative_to(stage)}")
            # Historical measurements and CI scripts belong to the source checkout.
            # Keep their exact location readable offline without bundling test archives.
            if match["label"] and not match["image"] and source.relative_to(ROOT).parts[0] in ("checks", ".github"):
                return f"{match['label']}（源码检出中的 `{source.relative_to(ROOT).as_posix()}`）"
            raise ValueError(f"{document.relative_to(stage)}: no packaged destination for {target}")

        contents = document.read_text(encoding="utf8")
        updated = SDK_MARKDOWN_LINK.sub(resolve_link, contents)
        if updated != contents:
            if document.is_relative_to(stage / "vendor"):
                raise ValueError(f"published crate document requires rewriting: {document.relative_to(stage)}")
            document.write_text(updated, encoding="utf8")


# Preserve fenced examples and inline code. Resolve Markdown links, images,
# reference definitions and the HTML image/link attributes used by the manuals.
SDK_MARKDOWN_LINK = re.compile(
    r"^ {0,3}(?P<fence>`{3,}|~{3,})[^\n]*\n[\s\S]*?^ {0,3}(?P=fence)[ \t]*$"
    r"|(?P<ticks>`+)[^\n]*?(?P=ticks)"
    r"|(?P<image>!?)\[(?P<label>(?:[^\[\]\n]|\[[^\]\n]*\])*)\]\("
    r"(?P<url><[^>\n]+>|[^\s)]+)(?:[ \t]+[\"'][^)\n]*[\"'])?\)"
    r"|<(?:a|img)\b[^>\n]*?\b(?:href|src)=[\"'](?P<html>[^\"']+)[\"']"
    r"|^ {0,3}\[[^\]\n]+\]:[ \t]+(?P<reference><[^>\n]+>|[^\s]+)", re.MULTILINE)


def check_sdk_readme(stage, env):
    readme = (stage / "README.md").read_text(encoding="utf8")
    # Keep the printed quick start and both mandatory clean-room checks in sync.
    commands = [
        "python tools/build-ui.py --offline --app device-ui/Cargo.toml "
        "--action run -- --example preview -- --headless",
        "python tools/test-figma.py",
    ]
    blocks = re.findall(r"^```sh\n(.*?)^```$", readme, re.MULTILINE | re.DOTALL)
    examples = [line.strip() for block in blocks for line in block.splitlines() if line.strip()]
    if set(examples) != set(commands):
        raise ValueError("SDK README commands differ from the clean-room checks")
    for example in examples:
        subprocess.run([sys.executable, "-B", *shlex.split(example)[1:]], cwd=stage, env=env, check=True)


def check_previous_consumer(archive, stage, env):
    # Preserve the previous application's exact source, manifest and artwork.
    # Building inside the new SDK resolves registry dependencies through its vendor configuration.
    consumer = stage / "previous-device-ui"
    with zipfile.ZipFile(archive) as old:
        for entry in old.infolist():
            parts = Path(entry.filename).parts
            if not parts or parts[0] != "device-ui" or ".." in parts or entry.is_dir():
                continue
            if len(parts) == 2 and parts[1] == "Cargo.toml" or (
                len(parts) > 2 and parts[1] in {"assets", "src", "examples"}
            ):
                dest = consumer.joinpath(*parts[1:])
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(old.read(entry))
    try:
        cargo("generate-lockfile", "--offline", cwd=consumer, env=env)
        subprocess.run([sys.executable, str(stage/"tools/build-ui.py"), "--offline", "--locked",
                        "--app", str(consumer/"Cargo.toml"), "--action", "run", "--",
                        "--release", "--example", "preview", "--", "--headless"],
                       cwd=stage, env=env, check=True)
    finally:
        shutil.rmtree(consumer)
    print(f"Previous SDK device-ui preview passed: {archive.name}", flush=True)


def package(output, fetch=False, previous=None):
    output.mkdir(exist_ok=True, parents=True)
    cargo("package", "--workspace", "--no-verify", "--allow-dirty", "--locked", "--offline")
    with tempfile.TemporaryDirectory(prefix="liuli-sdk-") as scratch:
        stage = Path(scratch) / "liuli-sdk"
        stage.mkdir()
        if (ROOT / ".git").exists() and shutil.which("git"):
            source = dict(revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                          dirty=bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT).strip()))
            (stage / "sdk-source.json").write_text(json.dumps(source, indent=2) + "\n")
        vendor = stage / "vendor"
        cargo("vendor", "--locked", "--offline", "--sync", str(ROOT/"boards/fk743m2-iit6/Cargo.toml"),
              "--sync", str(ROOT/"boards/nucleo-u545re-q/Cargo.toml"),
              "--sync", str(ROOT/"checks/qemu/Cargo.toml"),
              "--sync", str(ROOT/"boards/waveshare-s3-amoled/rust/Cargo.toml"),
              "--versioned-dirs", str(vendor))
        lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
        for pkg in (p for p in lock["package"] if "source" not in p):
            name = f"{pkg['name']}-{pkg['version']}"
            archive = ROOT / "target/package" / (name + ".crate")
            unpack_crate(archive, vendor)
        bundle_xtensa_inputs(vendor,fetch)
        config = stage / ".cargo"
        config.mkdir()
        (config / "config.toml").write_text('[source.crates-io]\nreplace-with="sdk"\n[source.sdk]\ndirectory="vendor"\n')
        app = stage / "device-ui"
        shutil.copytree(ROOT / "templates/device-ui", app, ignore=shutil.ignore_patterns("target", "Cargo.lock"))
        app_manifest = app / "Cargo.toml"
        app_manifest.write_text(
            re.sub(r'\s*path\s*=\s*"\.\./\.\./(?:crates|host)/[^"]+",?', "", app_manifest.read_text())
        )
        shutil.copytree(ROOT / "apps/alarms/assets", app / "assets", dirs_exist_ok=True)
        shutil.copytree(ROOT / "docs", stage / "docs")
        shutil.copyfile(ROOT / "LICENSE", stage / "LICENSE")
        shutil.copyfile(ROOT / "templates/sdk/README.md", stage / "README.md")
        shutil.copyfile(ROOT / "checks/package-firmware.py", stage / "package-firmware.py")
        (stage/"tools").mkdir()
        shutil.copyfile(vendor / f"liuli-web-{VERSION}" / "canvas.mjs", stage / "tools/liuli-web.mjs")
        shutil.copyfile(vendor / f"liuli-web-{VERSION}" / "liuli-web.js", stage / "tools/liuli-web.js")
        web_app = stage / "web-alarms"
        shutil.copytree(ROOT / "checks/web-host/consumer", web_app, ignore=shutil.ignore_patterns("target"))
        for script in (
            "check-ui.py",
            "export-touch-trace.py",
            "build-ui.py",
            "liuli-i18n.py",
            "liuli-figma.py",
            "test-figma.py",
        ):
            shutil.copyfile(ROOT/"tools"/script, stage/"tools"/script)
        nucleo = stage_nucleo_board(stage)
        panel_trace = stage / "boards/panel-trace"
        shutil.copytree(ROOT / "boards/panel-trace", panel_trace,
                        ignore=shutil.ignore_patterns("target", "__pycache__", "Cargo.lock"))
        pt_manifest = panel_trace / "Cargo.toml"
        pt_manifest.write_text(pt_manifest.read_text().replace('path = "../../crates/core", ', ""))
        fk743 = stage / "boards/fk743m2-iit6"
        shutil.copytree(ROOT / "boards/fk743m2-iit6", fk743,
                        ignore=shutil.ignore_patterns("target", "__pycache__"))
        bundle_probe_wheels(fk743, fetch)
        fk_manifest = fk743 / "Cargo.toml"
        contents = fk_manifest.read_text()
        for path in ("../../crates/core", "../../crates/liuli", "../../apps/widget-demo", "../../apps/lvgl-widgets", "../../host/sim"):
            contents = contents.replace(f'path = "{path}", ', "")
        fk_manifest.write_text(contents)
        hal_manifest = fk743 / "hal/Cargo.toml"
        hal_manifest.write_text(hal_manifest.read_text().replace('path = "../../../crates/liuli", ', ""))
        (fk743 / "Cargo.lock").unlink()
        board = stage / "boards/waveshare-s3-amoled"
        shutil.copytree(ROOT / "boards/waveshare-s3-amoled", board, ignore=shutil.ignore_patterns("target", "build", "sdkconfig"))
        manifest = board / "rust/Cargo.toml"
        text = manifest.read_text()
        for path in ("../../../crates/core", "../../../crates/liuli", "../../../apps/alarms", "../../../host/sim"):
            text = text.replace(f'path = "{path}", ', "")
        for path in ("../../../crates/liuli", "../../../apps/alarms", "../../../apps/widget-demo", "../../../apps/lvgl-widgets"):
            text = text.replace(f'path="{path}"', f'version="={VERSION}"')
        manifest.write_text(text)
        # The BSP lock in the checkout describes workspace path dependencies.
        (board / "rust/Cargo.lock").unlink()
        # The starter links the same application crate used by its desktop preview.
        shutil.copytree(panel_trace, app / "panel-trace")
        starter_board = app / "board"
        shutil.copytree(board, starter_board)
        starter_tool = starter_board / "build.py"
        starter_tool.write_text(starter_tool.read_text().replace('("basic", "enhanced", "benchmark", "sleep-benchmark", "widget-demo")','("basic", "enhanced")'))
        starter_manifest = starter_board / "rust/Cargo.toml"
        starter_manifest.write_text(starter_manifest.read_text().replace(f'liuli-alarms={{version="={VERSION}"}}', 'device-ui={path="../.."}'))
        (starter_board / "rust/src/application.rs").write_text(
            "pub use device_ui::Device as BoardApp;\npub fn model(_: u16) -> device_ui::DeviceModel { Default::default() }\n"
        )
        product = stage / "liuli-alarms"
        shutil.copytree(vendor / f"liuli-alarms-{VERSION}", product)
        widgets = stage / "liuli-widgets"
        shutil.copytree(vendor / f"liuli-widgets-{VERSION}", widgets)
        catalog = stage / "liuli-widget-demo"
        shutil.copytree(vendor / f"liuli-widget-demo-{VERSION}", catalog)
        settings = stage/"liuli-settings"
        shutil.copytree(vendor / f"liuli-settings-{VERSION}", settings)
        mono_demo = stage / "apps/mono-demo"
        shutil.copytree(vendor / f"liuli-mono-demo-{VERSION}", mono_demo)
        comparison = stage / "apps/lvgl-widgets"
        shutil.copytree(vendor / f"liuli-lvgl-widgets-{VERSION}", comparison)
        qemu = stage_qemu_boards(stage)
        shutil.copytree(ROOT / "checks/lvgl-reference", stage / "checks/lvgl-reference",
                        ignore=shutil.ignore_patterns("__pycache__"))
        for consumer in (product, widgets, catalog, settings, mono_demo, comparison):
            with (consumer/"Cargo.toml").open("a") as manifest:
                manifest.write("\n[workspace]\n")
        # Exercise the packaged product and template without the workspace, registry cache or network.
        env = dict(os.environ, CARGO_HOME=str(Path(scratch)/"cargo-home"), CARGO_NET_OFFLINE="true",
                   CARGO_TARGET_DIR=str(Path(scratch)/"build"))
        check_sdk_readme(stage, env)
        if previous:
            check_previous_consumer(previous, stage, env)
        check_panel_traces(stage, env)
        engine_tests = Path(scratch) / "engine-consumer"
        shutil.copytree(vendor / f"liuli-{VERSION}", engine_tests)
        cargo("test", "--release", "--offline", "--manifest-path", str(engine_tests / "Cargo.toml"),
              "--features", "responsive-grid", "--test", "grid_tracks", "--test", "editor_viewport",
              cwd=stage, env=env)
        render_tests = Path(scratch) / "render-consumer"
        shutil.copytree(vendor / f"liuli-render-{VERSION}", render_tests)
        cargo("test", "--release", "--offline", "--manifest-path", str(render_tests / "Cargo.toml"),
              "--lib", "--test", "band_equivalence", cwd=stage, env=env)
        minimal = subprocess.check_output(
            ["cargo", "tree", "--offline", "--manifest-path", str(engine_tests / "Cargo.toml"),
             "--no-default-features", "--edges", "normal,features"], cwd=stage, env=env, text=True)
        if 'liuli-render feature "drivers"' in minimal:
            raise ValueError("liuli without default features enabled display drivers")
        cargo("generate-lockfile", "--offline", cwd=comparison, env=env)
        cargo("generate-lockfile", "--offline", cwd=qemu, env=env)
        cargo("test", "--release", "--locked", "--offline", "--tests", cwd=comparison, env=env)
        cargo("test", "--release", "--locked", "--offline", "--features", "international", "--test", "international", cwd=comparison, env=env)
        subprocess.run([sys.executable, str(stage/"tools/build-ui.py"), "--offline", "--locked", "--plan-only",
                        "--plan-aux", "--app", str(comparison/"Cargo.toml"), "--app-features", "international"],
                       cwd=stage, env=env, check=True)
        cargo("generate-lockfile", "--offline", cwd=product, env=env)
        cargo("generate-lockfile", "--offline", cwd=catalog, env=env)
        cargo("generate-lockfile", "--offline", cwd=board / "rust", env=env)
        cargo("generate-lockfile", "--offline", cwd=starter_board/"rust", env=env)
        cargo("generate-lockfile", "--offline", cwd=fk743, env=env)
        cargo("run", "--locked", "--offline", "--release", "--example", "panel-frames", "--",
              str(Path(scratch)/"fk743-panel-frames"), cwd=fk743, env=env)
        cargo("generate-lockfile", "--offline", cwd=mono_demo, env=env)
        cargo("generate-lockfile", "--offline", cwd=nucleo, env=env)
        cargo("test", "--workspace", "--lib", "--locked", "--offline", cwd=nucleo, env=env)
        fixed_fonts = vendor / f"liuli-text-{VERSION}" / "fonts/misc-fixed"
        subprocess.run([sys.executable, str(fixed_fonts/"generate.py"),
                        str(vendor/"embedded-graphics-0.8.2/fonts/src"), "--check"], check=True)
        cargo("run", "--locked", "--offline", "--example", "reference", "--release", "--",
              str(Path(scratch)/"oled-frames"), cwd=nucleo, env=env)
        cargo("run", "--locked", "--offline", "--features", "showcase", "--example", "showcase_reference",
              "--release", "--", str(Path(scratch)/"mono-showcase-frames"), cwd=nucleo, env=env)
        m33 = "thumbv8m.main-none-eabi"
        m33_lib = Path(subprocess.check_output(["rustc", "--print", "target-libdir", "--target", m33], text=True).strip())
        if any(m33_lib.glob("libcore-*.rlib")):
            cargo("build", "--locked", "--offline", "--bin", "oled", "--release", "--target", m33,
                  cwd=nucleo, env=env)
            (nucleo/"firmware").mkdir()
            shutil.copyfile(Path(env["CARGO_TARGET_DIR"])/m33/"release/oled", nucleo/"firmware/oled.elf")
            for features in ("showcase", "showcase,diagnostics"):
                subprocess.run([
                    sys.executable, str(stage/"tools/build-ui.py"), "--offline", "--locked",
                    "--app", str(mono_demo/"Cargo.toml"), "--firmware", str(nucleo/"Cargo.toml"),
                    "--", "--target", m33, "--release", "--features", features, "--bin", "mono-showcase",
                ], cwd=stage, env=env, check=True)
                image_name = "mono-showcase-diagnostics" if "diagnostics" in features else "mono-showcase"
                shutil.copyfile(Path(env["CARGO_TARGET_DIR"])/m33/"release/mono-showcase", nucleo/"firmware"/(image_name + ".elf"))
        # Cross-build the extracted MCU consumer when the target is installed.
        installed = subprocess.check_output(["rustc", "--print", "target-libdir", "--target",
                                             "thumbv7em-none-eabihf"], text=True).strip()
        if any(Path(installed).glob("libcore-*.rlib")):
            cargo("check", "--release", "--locked", "--offline", "--no-default-features",
                  "--target", "thumbv7em-none-eabihf", cwd=comparison, env=env)
            subprocess.run([sys.executable, str(stage / "tools/build-ui.py"), "--offline", "--locked",
                            "--app", str(comparison / "Cargo.toml"), "--firmware", str(qemu / "Cargo.toml"),
                            "--", "--release", "--features", "lvgl", "--target", "thumbv7em-none-eabihf"],
                           cwd=stage, env=env, check=True)
            # MSVC needs short paths for the Embassy host proc-macro import libraries.
            with tempfile.TemporaryDirectory(prefix="fk-", dir=ROOT / "target") as cross:
                firmware = fk743 / "firmware"
                firmware.mkdir()
                digests = []
                for backend in ("st-hal", "embassy"):
                    for profile in ("basic", "enhanced"):
                        subprocess.run([sys.executable, str(fk743/"build.py"), "--diagnostics", "--backend", backend,
                                        "--profile", profile, "--offline", "--out",
                                        str(Path(cross)/"build")], cwd=fk743,env=env,check=True)
                        name = f"{backend}-{profile}.bin"
                        image = (Path(cross)/"build/widget-demo.bin").read_bytes()
                        (firmware / name).write_bytes(image)
                        digests.append(f"{hashlib.sha256(image).hexdigest()}  {name}")
                subprocess.run([sys.executable, str(fk743/"build.py"), "--lvgl-widgets", "--backend", "st-hal",
                                "--profile", "basic", "--offline", "--out", str(Path(cross)/"build")],
                               cwd=fk743, env=env, check=True)
                image = (Path(cross)/"build/lvgl-widgets.bin").read_bytes()
                (firmware/"lvgl-widgets-basic.bin").write_bytes(image)
                digests.append(f"{hashlib.sha256(image).hexdigest()}  lvgl-widgets-basic.bin")
                subprocess.run([sys.executable, str(fk743/"hal/st/compile.py"), cross, "--writer"], check=True)
                helper = (Path(cross)/"flash-writer.bin").read_bytes()
                (firmware/"flash-writer.bin").write_bytes(helper)
                digests.append(f"{hashlib.sha256(helper).hexdigest()}  flash-writer.bin")
                (firmware/"SHA256SUMS").write_text("\n".join(digests) + "\n", encoding="ascii")
        planner = [sys.executable, str(stage/"tools/build-ui.py"), "--offline"]
        def planned_env(manifest, features=()):
            output = subprocess.check_output([*planner, "--app", str(manifest), "--plan-only", "--plan-aux", *features], cwd=stage, env=env, text=True)
            lines = output.splitlines()
            _, nodes, depth, slots = lines[0].split()
            planned_vars = dict(env, LIULI_PLANNED="1", LIULI_MAX_NODES=nodes, LIULI_MAX_DEPTH=depth, LIULI_TEXT_SLOTS_LIMIT=slots)
            for extra in lines[1:]:
                parts = extra.strip().split()
                if parts and parts[0] == "liuli-aux-v1":
                    for item in parts[1:]:
                        if "=" in item:
                            k, v = item.split("=", 1)
                            planned_vars[f"LIULI_{k.upper()}"] = v
            return planned_vars
        subprocess.run([*planner, "--action", "run", "--app", str(widgets/"Cargo.toml"), "--app-features", "output-routing", "--plan-example", "catalog",
                        "--", "--example", "catalog", "--", str(app/"assets/body.lf4"), "--headless"], cwd=stage, env=env, check=True)
        for name, binary in (("liuli-fontpack", "liuli-fontpack"), ("liuli-sim", "liuli-image"), ("liuli-settings-sim", "liuli-sim")):
            cargo("install","--offline","--root",str(stage/"tools"),"--path",str(vendor/f"{name}-{VERSION}"),
                  "--bin",binary,cwd=stage,env=planned_env(settings/"Cargo.toml") if name == "liuli-settings-sim" else env)
        cargo("install", "--offline", "--root", str(stage/"tools"), "--path", str(catalog),
              "--features", "desktop,enhanced", "--bin", "liuli-widget-demo", cwd=stage, env=planned_env(catalog/"Cargo.toml", ["--app-features", "enhanced"]))
        (stage/"tools/.crates2.json").unlink(missing_ok=True)
        (stage/"tools/.crates.toml").unlink(missing_ok=True)
        exe_suffix = ".exe" if os.name == "nt" else ""
        subprocess.run([sys.executable, str(stage/"tools/check-ui.py")],
                       cwd=stage, env=env, check=True)
        subprocess.run([str(stage/"tools"/"bin"/("liuli-fontpack"+exe_suffix)),
                        "verify","--project",str(app/"assets/fonts.toml")],cwd=stage,env=env,check=True)
        packaged_sim = vendor / f"liuli-settings-sim-{VERSION}"
        replay_output = Path(scratch) / "migrated-app-screenshots"
        for scenario in ("settings", "terminal"):
            subprocess.run([str(stage/"tools/bin"/("liuli-sim"+exe_suffix)), "replay",
                            str(packaged_sim/f"tests/fixtures/{scenario}.events"), "--format", "ppm",
                            "--out", str(replay_output)], cwd=stage, env=env, check=True)
        expected = sorted((packaged_sim/"tests/golden").glob("*.ppm"))
        if not expected or any((replay_output/p.name).read_bytes()!=p.read_bytes() for p in expected):
            raise ValueError("packaged v0.2 sample diverged from the reference screenshots")
        digits = Path(scratch)/"numeric-font"
        digits.mkdir()
        shutil.copyfile(app/"assets/example.ttf",digits/"source.ttf")
        (digits/"digits.txt").write_text("0123456789",encoding="utf8")
        (digits/"fonts.toml").write_text(
            'budget=4096\n[[font]]\nsource="source.ttf"\ncharset="digits.txt"\n'
            'output="digits.lf4"\npx=19\nfallback="0"\n',encoding="utf8")
        fontpack = str(stage/"tools/bin"/("liuli-fontpack"+exe_suffix))
        for op in ("pack","verify"):
            subprocess.run([fontpack,op,"--project","fonts.toml"],cwd=digits,env=env,check=True)
        (digits/"digits.txt").write_text("0"+chr(0x10ffff),encoding="utf8")
        missing = subprocess.run([fontpack,"pack","--project","fonts.toml"],cwd=digits,env=env,capture_output=True)
        if missing.returncode==0 or b"U+10FFFF" not in missing.stderr:
            raise ValueError("missing-glyph diagnostic for numeric project")
        subprocess.run([sys.executable, str(stage/"tools/build-ui.py"), "--app", str(app/"Cargo.toml"),
                        "--offline", "--", "--release"], cwd=app, env=env, check=True)
        consumer = stage/"capacity-consumer"
        shutil.copytree(ROOT/"checks/capacity-consumer", consumer,
                        ignore=shutil.ignore_patterns("target", "Cargo.lock"))
        for manifest in consumer.rglob("Cargo.toml"):
            manifest.write_text(re.sub(r', path = "(?:\.\./)+crates/(?:liuli|widgets)"', "", manifest.read_text()))
        subprocess.run([sys.executable, str(stage/"tools/build-ui.py"), "--app", str(consumer/"Cargo.toml"),
                        "--offline", "--", "--release"], cwd=consumer, env=env, check=True)
        cargo("test", "--offline", "--release", "--features", "liuli/host-testing,liuli/scene-planner",
              "--test", "property_scene", "--test", "complex_outputs", "--test", "projection_keys",
              "--test", "fixed_page", "--test", "range_storage", "--test", "widget_bindings",
              "--test", "range_planning", "--test", "icon_planning", "--test", "binding_recovery", "--test", "page_sources",
              cwd=consumer, env=env)
        for capability in ({"LIULI_USED_CONTENT_ICON_KINDS": "0"}, {"LIULI_ICONS": "0"}):
            cargo("test", "--offline", "--release", "--features", "liuli/host-testing,liuli/scene-planner",
                  "--test", "icon_planning", cwd=consumer, env={**env, **capability})
        sparse = consumer / "sparse-ranges"
        # A previously built product used only root and label. The host planner
        # must discover new slider kinds even with that Cargo configuration.
        (sparse / ".cargo").mkdir(exist_ok=True)
        config = sparse / ".cargo/config.toml"
        config.write_text('[env]\nLIULI_USED_NODE_KINDS={value="3",force=true}\n'
                          'LIULI_FIXED_RANGES={value="1",force=true}\n'
                          'LIULI_DIRECT_RANGES={value="1",force=true}\n')
        sparse_build = [sys.executable, str(stage/"tools/build-ui.py"), "--offline",
                        "--app", str(sparse/"Cargo.toml")]
        report = subprocess.check_output([*sparse_build, "--plan-only", "--plan-aux"],
                                         cwd=sparse, env=env, text=True)
        if not {"FONT_SLOTS=7", "FIXED_RANGES=1", "DIRECT_RANGES=0", "RANGE_COUNT=2"}.issubset(report.split()):
            raise ValueError("board plan lost the sparse product's font limit or dictionary")
        config.write_text('[env]\nLIULI_USED_NODE_KINDS="3"\n')
        with tempfile.TemporaryDirectory() as caller:
            subprocess.run([*sparse_build, "--action", "run", "--", "--release"],
                           cwd=caller, env=env, check=True)
            wide_build = [*sparse_build, "--app-features", "many-ranges"]
            wide = subprocess.check_output([*wide_build, "--plan-only", "--plan-aux"],
                                           cwd=caller, env=env, text=True).split()
            if not {"FIXED_RANGES=1", "DIRECT_RANGES=1", "RANGE_COUNT=0"}.issubset(wide):
                raise ValueError("large fixed range set lost page-local storage")
            subprocess.run([*wide_build, "--action", "run", "--", "--release"],
                           cwd=caller, env=env, check=True)
        config.unlink()
        subprocess.run([str(Path(env["CARGO_TARGET_DIR"])/"release"/("planned-product"+exe_suffix)),
                        str(app/"assets/body.lf4")], cwd=consumer, env=env, check=True)
        cargo("test", "--offline", "--features", "menu", cwd=widgets, env=env)
        cargo("test", "--offline", "--features", "design-system", cwd=widgets, env=env)
        cargo("test", "--offline", "--release", "--features", "desktop,enhanced,part-painters,layer-pool",
              "--test", "showcase", "--test", "theme_showcase", "--test", "composition", "--test", "effects",
              "--test", "frame_profile", "--test", "layer_allocations", cwd=catalog, env=env)
        def third_party_lock(file):
            return {(p["name"], p["version"], p["checksum"]) for p in tomllib.loads(file.read_text())["package"]
                    if "checksum" in p and p["name"] != "liuli" and not p["name"].startswith("liuli-")}
        board_lock = third_party_lock(ROOT / "boards/waveshare-s3-amoled/rust/Cargo.lock")
        sdk_lock = third_party_lock(board / "rust/Cargo.lock")
        if board_lock != sdk_lock:
            raise ValueError(f"ESP32-S3 checkout and SDK dependencies differ: {sorted(board_lock ^ sdk_lock)}")
        cargo("doc", "--offline", "--no-deps", "--features", "enhanced,liuli-widgets/menu-motion", "-p", "liuli-alarms",
              "-p", "liuli","-p","liuli-core","-p","liuli-text","-p","liuli-render",
              "-p","liuli-enhanced","-p","liuli-widgets",cwd=product,env=env)
        cargo("doc", "--offline", "--no-deps", "--lib", cwd=vendor/f"liuli-sim-{VERSION}", env=env)
        shutil.copytree(Path(env["CARGO_TARGET_DIR"]) / "doc", stage / "api")
        prepare_sdk_markdown(stage)
        filename = f"liuli-sdk-{VERSION}-{platform.system().lower()}-{platform.machine().lower()}.zip"
        temporary = Path(scratch)/filename
        with zipfile.ZipFile(temporary, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as bundle:
            for entry in sorted(stage.rglob("*")):
                if entry.is_file() and (entry.name != ".DS_Store" or entry.is_relative_to(vendor)):
                    bundle.write(entry, entry.relative_to(stage))
        shutil.copyfile(temporary,output/filename)
        print(output/filename)

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=ROOT/"target"/"dist")
    parser.add_argument("--fetch-toolchain-inputs",action="store_true",help="download pinned Rust sysroot crates and host probe wheels")
    parser.add_argument("--previous-sdk", type=Path, help="rebuild an unchanged device-ui consumer from a previous SDK")
    args=parser.parse_args()
    package(args.out.resolve(), args.fetch_toolchain_inputs, args.previous_sdk)
