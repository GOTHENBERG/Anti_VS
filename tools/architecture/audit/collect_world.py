"""Collect typed World places, matching each compiler unit to the static cfg graph."""
import argparse
from collections import Counter
from functools import cache
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SIM = "anti_vs_sim"
APP = "Anti_VS"
LINUX = "x86_64-unknown-linux-gnu"
WIN = "x86_64-pc-windows-msvc"
EXE = ".exe" if os.name == "nt" else ""


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def profiles(rejected=False):
    # Cover every local Cargo feature closure on each target, not the
    # Cartesian product of feature sets of different packages. Two sim-only
    # flags are independent of the client. Exercise all four pairs under audit12.
    for release, (route, network), audit, alloc, sensor in product(
        (False, True), (("stock", []), ("lan", []), ("net", ["iroh-net"]), ("qa", ["qa-panel"])),
        (False, True), (False, True), (False, True)
    ):
        if rejected and route not in ("stock", "net"):
            continue
        features = list(network)
        if rejected:
            features.append("qa-panel")
        if audit:
            features.append("audit12")
            if not rejected and route in ("stock", "qa"):
                features.append(SIM + "/state-observer")
            if not rejected and route in ("net", "stock"):
                features.append(SIM + "/architecture-audit")
        if alloc:
            features.append("allocation-profile")
        if sensor:
            features.append("sensor-ablation")
        flags = ["--release"] if release else []
        if route != "stock":
            flags.append("--no-default-features")
        if features:
            flags.extend(["--features", ",".join(features)])
        name = ("release" if release else "dev") + "-" + route
        if rejected:
            name = "reject-" + name
        yield name + f"-{int(audit)}{int(alloc)}{int(sensor)}", flags


@cache
def relative(raw):
    return (ROOT / raw).resolve().relative_to(ROOT).as_posix()


def dep_paths(meta):
    """Only read Cargo's .d. Check both rules and their phony entries."""
    stem = meta.stem.removeprefix("lib")
    dep = meta.with_name(stem + ".d")
    rules, phony = {}, []
    for line in dep.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("# env-dep:"):
            continue
        if line.endswith(":"):
            phony.append(relative(line[:-1].replace("\\ ", " ")))
            continue
        key, sep, rhs = line.partition(": ")
        key = Path(key.replace("\\ ", " "))
        require(sep and key in (dep, meta) and key not in rules, f"unexpected .d rule in {dep}")
        rules[key] = [relative(x.replace("\\ ", " ")) for x in re.split(r"(?<!\\) +", rhs)]
    require(rules.get(dep) == rules.get(meta) == phony and len(set(phony)) == len(phony),
            f"inconsistent rustc dep-info {dep}")
    return set(phony)


def identify(graph, triple, artifact):
    target = artifact["target"]
    profile = artifact["profile"]
    package = {ROOT / "Cargo.toml": APP, ROOT / "sim/Cargo.toml": SIM}[Path(artifact["manifest_path"])]
    key = dict(triple=triple, package=package, target=target["name"], kind=target["kind"][0],
               features=sorted(artifact["features"]), test=profile["test"],
               debug_assertions=profile["debug_assertions"])
    case, = (case for case in graph["cases"] if all(case[k] == v for k, v in key.items()))
    require(not case["rejected"], f"compiled prohibited cfg {key}")
    meta, = map(Path, artifact["filenames"])
    require(meta.suffix == ".rmeta" and meta.exists(), f"missing check result {meta}")
    paths = dep_paths(meta)
    expected = set(case["files"])
    if key["kind"] == "lib":
        expected.update(("assets/flow/v_raw.bin", "data/blue_noise_256.bin"))
    if package == APP and key["test"]:
        expected.add("src/network/fixtures/n1_v1_populated.hex")
    require(expected == paths, f"{key}: missing={expected - paths}, extra={paths - expected}")
    return key, meta.stem.removeprefix("lib"), case["files"]


def build_driver(out):
    rustc = subprocess.check_output(["rustc", "-Vv"], text=True)
    (out / "rustc.txt").write_text(rustc, encoding="utf-8")
    require("release: 1.99.0\n" in rustc, "review rustc_private API before changing compiler")
    host, = (l[6:] for l in rustc.splitlines() if l.startswith("host: "))
    root = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    driver = out / ("world_driver" + EXE)
    # Only the standalone wrapper is compiled with rustc_private.
    env = os.environ.copy()
    for key in ("RUSTC_BOOTSTRAP", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC",
                "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_TARGET"):
        env.pop(key, None)
    subprocess.run(["rustc", "--edition=2024", "--crate-name", "world_driver",
                    HERE / "world_driver.rs", "-o", driver], check=True,
                   env=dict(env, RUSTC_BOOTSTRAP="world_driver"))
    env.update(WORLD_SYSROOT=str(root), WORLD_AUDIT_DIR=str(out),
               RUSTC_WORKSPACE_WRAPPER=str(driver), CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0")
    env["PATH"] = str(root / "bin") + os.pathsep + env["PATH"]
    if os.name != "nt":
        env["LD_LIBRARY_PATH"] = str(root / "lib") + os.pathsep + env.get("LD_LIBRARY_PATH", "")
    return host, env


def check_rejections(out, graph, host, triple, env, jobs):
    """The only allowed build failure is the client's explicit QA guard."""
    wanted = Counter((tuple(c["features"]), c["debug_assertions"], tuple(c["compile_error_sites"]))
                     for c in graph["cases"] if c["triple"] == triple and c["rejected"])
    seen = Counter()
    for name, extra in profiles(rejected=True):
        cmd = ["cargo", "check", "--locked", "--offline", "-j", str(jobs), "--keep-going",
               "--message-format=json", "-p", APP, "--all-targets", *extra]
        if triple != host:
            cmd.extend(["--target", triple])
        print(name, *cmd, flush=True)
        log = out / (name + ".jsonl")
        with log.open("wb") as f:
            result = subprocess.run(cmd, env=env, stdout=f)
        events = [json.loads(line) for line in log.read_bytes().splitlines()]
        errors = [e for e in events if e["reason"] == "compiler-message" and e["message"]["level"] == "error"]
        require(result.returncode == 101 and len(errors) == 2 and
                events[-1] == {"reason": "build-finished", "success": False}, f"unexpected build result {log}")
        features = extra[extra.index("--features") + 1].split(",")
        if "--no-default-features" not in extra:
            features.extend(["default", "iroh-net"])
        for event in errors:
            msg = event["message"]
            require(event["target"]["name"] == APP and msg["message"] ==
                    "Build the standalone QA room with --no-default-features --features qa-panel.",
                    f"unexpected error in {log}: {msg['message']}")
            locations = [f"{relative(s['file_name'])}:{s['line_start']}" for s in msg["spans"] if s["is_primary"]]
            # Cargo's compiler-message has no test/profile field. The command
            # requests both targets and must produce two identical diagnostics.
            seen[tuple(sorted(features)), "--release" not in extra, tuple(locations)] += 1
    require(wanted == seen, "incomplete or unexpected rejected cfg matrix")
    print(f"{seen.total()} expected QA + Iroh diagnostics")


def collect(out, target_dir, triple, jobs):
    out, target_dir = out.resolve(), target_dir.resolve()
    require(not out.is_relative_to(ROOT) and not target_dir.is_relative_to(ROOT),
            "use an external output directory and Cargo target")
    out.mkdir(parents=True, exist_ok=False)
    host, game_env = build_driver(out)
    triple = triple or host
    game_env["CARGO_TARGET_DIR"] = str(target_dir)
    env = dict(game_env)
    for key in ("RUSTC_WORKSPACE_WRAPPER", "CARGO_PROFILE_DEV_DEBUG", "CARGO_INCREMENTAL"):
        env.pop(key)
    flags = ["--locked", "--offline", "-j", str(jobs)]
    subprocess.run(["cargo", "build", *flags, "--manifest-path", HERE / "Cargo.toml",
                    "--example", "check_cfg", "--example", "check_macros", "--example", "boss_registry",
                    "--example", "check_indirect", "--example", "check_types"],
                   check=True, env=env)
    examples = target_dir / "debug/examples"
    with (out / "indirect-views.json").open("wb") as f:
        subprocess.run([examples / ("check_indirect" + EXE), ROOT], stdout=f, check=True, env=env)
    for option in ("--packed", "--mob"):
        subprocess.run([examples / ("boss_registry" + EXE), ROOT, option], check=True, env=env)
    with (out / "macros.json").open("wb") as f:
        result = subprocess.run([examples / ("check_macros" + EXE), ROOT], stdout=f, env=env)
    require(result.returncode == 0, f"review unknown or changed macros in {out / 'macros.json'}")
    cfg = examples / ("check_cfg" + EXE)
    raw = subprocess.check_output([cfg, ROOT], env=env)
    (out / "cfg.json").write_bytes(raw)
    graph = json.loads(raw)
    with (out / "types.json").open("wb") as f:
        subprocess.run([examples / ("check_types" + EXE), ROOT, out / "cfg.json"],
                       stdout=f, check=True, env=env)
    index = []
    for name, extra in profiles():
        selection = ["--workspace", "--all-targets"]
        cmd = ["cargo", "check", *flags, "--message-format=json", *selection, *extra]
        if triple != host:
            cmd.extend(["--target", triple])
        print(name, *cmd, flush=True)
        log = out / (name + ".jsonl")
        with log.open("wb") as f:
            p = subprocess.run(cmd, env=game_env, stdout=f)
        events = [json.loads(l) for l in log.read_bytes().splitlines()]
        if p.returncode:
            for event in events:
                if event["reason"] == "compiler-message":
                    print(event["message"]["rendered"], file=sys.stderr)
            p.check_returncode()
        require(events[-1] == {"reason": "build-finished", "success": True}, "incomplete Cargo log")
        units = set()
        for event in events:
            if event["reason"] != "compiler-artifact" or not event["package_id"].startswith("path+"):
                continue
            key, ident, files = identify(graph, triple, event)
            require(key["debug_assertions"] == ("--release" not in extra),
                    f"unexpected debug_assertions in {name}")
            require((out / (ident + ".tsv")).is_file(), f"missing compiler witness {ident}")
            unit = key["target"], key["test"]
            require(unit not in units, f"duplicate unit {unit}")
            units.add(unit)
            index.append(dict(profile=name, key=key, ident=ident, files=files))
        expected = {(c["target"], c["test"]) for c in graph["cases"]
                    if c["triple"] == triple and not c["rejected"]}
        require(units == expected, f"{name}: missing or unexpected units {units ^ expected}")
    (out / "units.json").write_text(json.dumps(index, indent=2), encoding="utf-8")
    dimensions = ("package", "target", "kind", "features", "test", "debug_assertions", "triple")
    expected = {json.dumps({k: c[k] for k in dimensions}, sort_keys=True)
                for c in graph["cases"] if c["triple"] == triple and not c["rejected"]}
    observed = {json.dumps(u["key"], sort_keys=True) for u in index}
    require(expected == observed, f"uncovered compiler cfg cases: {sorted(expected ^ observed)[:3]}")
    print(f"{len(index)} cfg / dep-info matches in {out}")
    check_rejections(out, graph, host, triple, game_env, jobs)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", required=True, type=Path)
    cli.add_argument("--target-dir", required=True, type=Path)
    cli.add_argument("--target", choices=[WIN, LINUX])
    cli.add_argument("-j", type=int, default=3)
    args = cli.parse_args()
    require(Path.cwd().resolve() == ROOT, "run from checkout root")
    collect(args.out, args.target_dir, args.target, args.j)
