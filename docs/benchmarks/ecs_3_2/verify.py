"""Replay parity and matched release profiles against the archived ECS-1.1 build."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "scratch/audit-ecs-1.1-20261204"
ENV = {**os.environ, "RAYON_NUM_THREADS": "8", "RUST_LOG": "warn", "ANTI_VS_ECS_PROFILE_RAW": "1"}


def sha(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf8")


def run(out, label, cwd, exe, *args):
    cmd = [str(exe), *map(str, args)]
    started = datetime.now(timezone.utc).isoformat()
    start = time.monotonic()
    with (out / f"{label}.log").open("wb") as log:
        proc = subprocess.run(cmd, cwd=cwd, env=ENV, stdout=log, stderr=subprocess.STDOUT)
    write(out / f"{label}.run.json", dict(command=cmd, cwd=str(cwd), binary_sha256=sha(exe),
          started_utc=started, wall_seconds=time.monotonic()-start, exit_code=proc.returncode,
          env={key: ENV[key] for key in ("RAYON_NUM_THREADS", "RUST_LOG", "ANTI_VS_ECS_PROFILE_RAW")}))
    proc.check_returncode()


def replays(out, window, headless):
    verified = {}
    for name in ("headless", "local", "host", "local-no-vfx", "host-no-vfx"):
        windowed = name != "headless"
        flags = ["--no-vfx"] if name.endswith("-no-vfx") else []
        mode = name.removesuffix("-no-vfx")
        journal = out / f"{name}.json"
        run(out, name, BASE / "source", window if windowed else headless,
            "--audit-replay", mode, journal, *flags)
        base = BASE / "runs" / f"exact-replay-{name}.json"
        expected, actual = read(base), read(journal)
        for field in ("commands", "gameplay", "presentation"):
            for index, (left, right) in enumerate(zip(expected[field], actual[field])):
                if left != right:
                    tick = left[0] if field == "commands" else left["tick"]
                    raise ValueError(f"{name} {field} tick {tick} record {index}: {left!r} vs {right!r}")
            assert len(expected[field]) == len(actual[field]), (name, field)
        assert sha(base) == sha(journal), name
        verified[name] = dict(sha256=sha(journal), digest=actual["gameplay"][-1]["digest"],
                              commands=len(actual["commands"]), ticks=len(actual["gameplay"]))
    write(out / "verified-replays.json", verified)


def matrix(log):
    results = {}
    for line in log.read_text(encoding="utf8").splitlines():
        if line.startswith("MATRIX "):
            scene, state = line.split(" sampled_mobs=", 1)
            entry = results.setdefault(scene.removeprefix("MATRIX "), {"state": state, "raw": []})
        elif line.startswith("MATRIX_RAW,"):
            entry["raw"].append(list(map(int, line.split(",")[1:])))
        elif line.startswith("  TIMING_US tick_unprobed "):
            entry["tick_us"] = [float(value) for value in re.findall(r"=([\d.]+)", line)]
        elif line.startswith("  ALLOC phase=total "):
            metric = line.split("metric=")[1].split()[0]
            entry[metric] = [float(value) for value in re.findall(r"=([\d.]+)", line)]
    for entry in results.values():
        assert len(entry["raw"]) == 64
    assert len(results) == 32
    return results


def training(log):
    rows = [line.split(",")[1:] for line in log.read_text(encoding="utf8").splitlines()
            if line.startswith("TRAIN_BATCH,")]
    assert [row[0] for row in rows] == ["1", "4", "8"]
    match_rows = [line for line in log.read_text(encoding="utf8").splitlines() if line.startswith("TRAIN_MATCH_RAW,")]
    assert len(match_rows) == 36
    return rows, match_rows


def profiles(out, window):
    baseline = BASE / "Anti_VS-measured.exe"
    fixture = BASE / "measured-source"
    snapshot = read(BASE / "snapshot.json")
    previous = read(BASE / "runs/verified.json")
    assert sha(baseline) == previous["build_sha256"]["measured"]
    for name, info in snapshot["models"].items():
        assert sha(fixture / "models" / name) == info["sha256"], name
    for label, exe, attempt in [("aos", baseline, 1), ("soa", window, 1), ("soa", window, 2), ("aos", baseline, 2)]:
        run(out, f"{label}-matrix-{attempt}", fixture, exe, "--audit-perf-matrix")

    historical = matrix(BASE / "runs/measured-matrix-1.log")
    matrices = {f"{label}-{attempt}": matrix(out / f"{label}-matrix-{attempt}.log")
                for label in ("aos", "soa") for attempt in (1, 2)}
    entries = {}
    for version, scenes in matrices.items():
        assert scenes.keys() == historical.keys()
        for key, value in scenes.items():
            assert value["state"] == historical[key]["state"], (version, key, value["state"], historical[key]["state"])
        entries[version] = dict(
            samples=sum(len(value["raw"]) for value in scenes.values()),
            ticks_over_50ms=sum(row[1] > 50_000_000 for value in scenes.values() for row in value["raw"]),
            max_tick_ms=max(row[1] for value in scenes.values() for row in value["raw"]) / 1_000_000,
            scenes={scene: {key: value for key, value in entry.items() if key != "raw"} for scene, entry in scenes.items()})
    write(out / "verified-matrix.json", entries)

    batches = {}
    historical_batches, historical_matches = training(BASE / "runs/measured-training.log")
    for label, exe in [("aos", baseline), ("soa", window)]:
        run(out, f"{label}-training", fixture, exe, "--audit-perf-training")
        rows, matches = training(out / f"{label}-training.log")
        assert matches == historical_matches, label
        for old, new in zip(historical_batches, rows):
            assert (old[2], old[-1]) == (new[2], new[-1]), (label, old, new)
        batches[label] = {row[0]: dict(ticks=int(row[2]), matches_per_min=float(row[4]), digest=row[-1]) for row in rows}
    write(out / "verified-profiles.json", dict(models=snapshot["models"], matrix=entries, training=batches))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("check", choices=("replays", "profiles"))
    parser.add_argument("output", type=Path)
    parser.add_argument("--target", type=Path, default=ROOT / "target")
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    release = args.target.resolve() / "release"
    window = release / "Anti_VS.exe"
    if args.check == "replays":
        replays(out, window, release / "anti_vs_headless.exe")
    else:
        profiles(out, window)


if __name__ == "__main__":
    main()
