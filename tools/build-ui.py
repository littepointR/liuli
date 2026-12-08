"""Build a product with storage sized by its own component declaration."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tomllib


def run_configs(project, cwd):
    """Let Cargo see product configuration while the application runs in cwd."""
    already_read = {cwd, *cwd.parents}
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    flags = []
    # Later --config files override earlier files, as nested Cargo configs do.
    for directory in reversed((project, *project.parents)):
        config = directory / ".cargo"
        if directory in already_read or config == cargo_home:
            continue
        for name in ("config", "config.toml"):
            if (config / name).is_file():
                flags.extend(("--config", str(config / name)))
                break
    return flags


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, default=Path("Cargo.toml"),
                        help="application manifest containing the capacity example")
    parser.add_argument("--firmware", type=Path, help="target manifest (defaults to --app)")
    parser.add_argument("--plan-example", help="host example publishing the scene plan")
    parser.add_argument("--plan-arg", action="append", default=[], help="argument to the application capacity example")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--locked", action="store_true")
    parser.add_argument("--action", choices=("build","run","test"), default="build", help="target Cargo action")
    parser.add_argument("--plan-only", action="store_true", help="emit the evaluated plan for a board toolchain")
    parser.add_argument("--plan-aux", action="store_true", help="also emit derived auxiliary table budgets when available")
    parser.add_argument("--app-features", help="application features for the host declaration")
    parser.add_argument("build_args", nargs=argparse.REMAINDER, help="target cargo build arguments after --")
    args = parser.parse_args()
    app = args.app.resolve()
    firmware = (args.firmware or app).resolve()
    common = [flag for flag, enabled in (("--offline", args.offline), ("--locked", args.locked)) if enabled]
    host = next(line.split()[1] for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
                if line.startswith("host:"))
    features = ["--features", args.app_features] if args.app_features else []
    target_args = args.build_args
    if target_args[:1] == ["--"]:
        target_args = target_args[1:]
    host_features = list(features)
    if firmware == app:
        cargo_flags = iter(target_args)
        for flag in cargo_flags:
            if flag == "--": break
            if flag in ("--features", "-F"):
                host_features.extend([flag, next(cargo_flags)])
            elif flag in ("--all-features","--no-default-features") or flag.startswith(("--features=", "-F")):
                host_features.append(flag)
    # Cargo uses the example name as the executable filename. Independent app plans
    # must not overwrite another running capacity.exe on Windows.
    with app.open("rb") as manifest:
        metadata = tomllib.load(manifest).get("package", {}).get("metadata", {}).get("liuli", {})
    if firmware == app:
        fw_metadata = metadata
    else:
        with firmware.open("rb") as manifest:
            fw_metadata = tomllib.load(manifest).get("package", {}).get("metadata", {}).get("liuli", {})
    example = args.plan_example or metadata.get("capacity-example", "capacity")
    merged_limits = {**metadata.get("limits", {}), **fw_metadata.get("limits", {})}
    cache = Path(os.environ.get("CARGO_TARGET_DIR", app.parent / "target"))
    identity = hashlib.sha256(str((str(app), example, host_features)).encode()).hexdigest()[:12]
    plan_dir = cache.resolve() / "scene-plans" / identity
    probe = ["cargo", "run", "--quiet", "--target-dir", str(plan_dir), "--target", host, "--manifest-path", str(app),
             "--example", example, "--features", ("scene-planner" if args.plan_example else "liuli/scene-planner"), *host_features, *common, "--", *args.plan_arg]
    host_env = os.environ.copy()
    # Keep the board ceilings separate from the larger host scratch arena. The
    # planner checks each page before taking the maximum across the product.
    limits = {f"LIULI_{name.upper()}": str(value) for name, value in merged_limits.items()}
    limits.update({key: value for key, value in os.environ.items()
                   if key.startswith("LIULI_MAX_") or key == "LIULI_TEXT_SLOTS_LIMIT"})
    host_env["LIULI_PAGE_LIMITS"] = " ".join(f"{key[6:]}={int(value)}" for key, value in limits.items())
    host_env["LIULI_PRINT_CAPACITY"] = "1"
    host_env["LIULI_PRINT_AUX_CAPACITY"] = "1"
    for key in [k for k in host_env if k.startswith("LIULI_MAX_")]:
        host_env.pop(key, None)
    # Scratch space for analysing any supported tree, independent of the target.
    scratch_nodes = os.environ.get("LIULI_PLAN_MAX_NODES", "4096")
    scratch = dict(
        LIULI_PLANNED="1",
        LIULI_OUTPUT_ROUTE_MODES="3",
        LIULI_FIXED_RANGES="0",
        LIULI_DIRECT_RANGES="0",
        LIULI_RANGE_COUNT="0",
        LIULI_MAX_NODES=scratch_nodes,
        LIULI_MAX_DEPTH="250",
        LIULI_TEXT_SLOTS_LIMIT=scratch_nodes,
        LIULI_MAX_MODALS="16",
        LIULI_MAX_PART_STATES="54",
        LIULI_MAX_THEME_OVERRIDES="13",
        LIULI_MAX_PART_STYLES="254",
        LIULI_MAX_LAYOUT_EXTRAS="254",
        LIULI_MAX_EFFECTS="254",
        LIULI_MAX_SPARKLINES="254",
        LIULI_MAX_TEXT_BYTES="65535",
        LIULI_MAX_COMMANDS="65534",
        LIULI_MAX_PROPERTY_BINDINGS="254",
        LIULI_MAX_OUTPUT_SOURCES="32",
        # Cargo also reads the application's .cargo/config.toml. Set the host
        # masks explicitly so a target-only mask cannot hide a reachable node.
        LIULI_USED_NODE_KINDS="4294967295",
        LIULI_USED_CONTENT_ICON_KINDS="4294967295",
        LIULI_USED_OUTPUT_SOURCES="4294967295",
        LIULI_USED_OUTPUT_KINDS="4294967295",
        LIULI_USED_PALETTE_KINDS="4294967295",
        LIULI_OUTPUT_PALETTE="1",
        LIULI_FONT_SLOTS="256",
        LIULI_OUTPUT_SELECTORS="1",
        LIULI_OUTPUT_ANIMATION_TAIL="1",
        LIULI_USED_BEHAVIOR_KINDS="4294967295",
        LIULI_USED_WIDGET_KINDS="4294967295",
    )
    host_env.update(scratch)
    # Cargo [env] can force a firmware setting even over subprocess.env. The
    # core build script reads these explicit host scratch values only for a probe.
    host_env["LIULI_HOST_PLAN"] = " ".join(f"{k}={v}" for k, v in scratch.items())
    lines = subprocess.check_output(probe, cwd=app.parent, env=host_env, text=True).splitlines()
    output = lines[0].strip().split()
    if len(output) != 4 or output[0] != "liuli-capacity-v1":
        parser.error("capacity example must print liuli-capacity-v1 NODES DEPTH TEXT_SLOTS")
    nodes, depth, text_slots = map(int, output[1:])
    if not (1 <= depth <= 250 and depth <= nodes <= 4096 and 0 <= text_slots <= nodes):
        parser.error(f"tree requires {nodes} nodes and {depth} levels (supported 1..4096 nodes, depth<=250)")
    aux_env = {}
    for line in lines[1:]:
        parts = line.strip().split()
        if parts and parts[0] == "liuli-aux-v1":
            for item in parts[1:]:
                if "=" not in item:
                    parser.error(f"invalid aux capacity token: {item}")
                k, v = item.split("=", 1)
                aux_env[f"LIULI_{k.upper()}"] = str(int(v))
    meta_env = {}
    merged_caps = {**metadata.get("capabilities", {}), **fw_metadata.get("capabilities", {})}
    for cap_name, enabled in merged_caps.items():
        if isinstance(enabled, bool):
            meta_env[f"LIULI_{cap_name.upper()}"] = "1" if enabled else "0"
        else:
            meta_env[f"LIULI_{cap_name.upper()}"] = str(enabled)
    for lim_name, val in merged_limits.items():
        meta_env[f"LIULI_{lim_name.upper()}"] = str(val)
    env = dict(os.environ)
    for key, val in {**aux_env, **meta_env}.items():
        env.setdefault(key, val)
    env.update(LIULI_MAX_NODES=str(nodes), LIULI_MAX_DEPTH=str(depth),
               LIULI_TEXT_SLOTS_LIMIT=str(text_slots), LIULI_PLANNED='1')
    effective = {key[6:]: env[key] for key in (*aux_env, *meta_env)}
    if args.plan_only or args.plan_aux:
        print(*output)
        if args.plan_aux:
            # Board builds consume the same values as a direct product build,
            # including capabilities specified only in product metadata.
            if effective:
                print("liuli-aux-v1", *(f"{key}={value}" for key, value in effective.items()))
            for extra in lines[1:]:
                if extra.split()[:1] != ["liuli-aux-v1"]:
                    print(extra)
        return
    aux_note = ""
    if effective:
        aux_note = " (aux: " + ", ".join(f"{k}={v}" for k, v in effective.items()) + ")"
    print(f"liuli capacity: {nodes} nodes, {depth} levels, {text_slots} text slots{aux_note}", flush=True)
    cwd = Path.cwd() if args.action == "run" else firmware.parent
    configs = run_configs(firmware.parent, cwd) if args.action == "run" else []
    subprocess.run(["cargo", *configs, args.action, "--manifest-path", str(firmware), *common,
                    *(features if firmware == app else []), *target_args],
                   cwd=cwd, env=env, check=True)


if __name__ == "__main__":
    main()
