"""Paired replay of Sol 100/50 and a V1 guest-local movement predictor."""
import argparse
from collections import Counter, defaultdict
import json
import math
from pathlib import Path

MODES = ("sol", "local", "smooth")


def continuous(old, new):
    return (old is not None and not new["base"] and 0 < new["tick"] - old["tick"] <= 4
            and math.dist(old["pos"], new["pos"]) <= 140
            and new["alive"] == old["alive"] and new["dash"] <= old["dash"]
            and new["inv"] <= old["inv"])


class Sol:
    """Same interpolation and capped extrapolation as the Sol replay."""

    def __init__(self):
        self.sample = None

    def at(self, now):
        if self.sample is None:
            return None
        end = self.sample["pos"]
        if self.interval == 0:
            return end
        dt = now - self.received
        alpha = min(dt, 100) / 100 + min(max(dt - 100, 0), 50) / self.interval
        return [a + alpha * (b - a) for a, b in zip(self.start, end)]

    def accept(self, sample, now):
        old = self.sample
        if old and sample["tick"] == old["tick"] and not sample["base"]:
            return
        linked = continuous(old, sample)
        self.start = old["pos"] if linked else sample["pos"]
        self.interval = 50 * (sample["tick"] - old["tick"]) if linked else 0
        self.sample = sample
        self.received = now


class LocalMotion:
    """Only the display position can be advanced between accepted snapshots."""

    def __init__(self, bounds):
        self.bounds = bounds
        self.sample = None
        self.pos = None

    def advance(self, previous, now, direction):
        sample = self.sample
        if sample is None or sample["pause"] or not sample["alive"]:
            return
        dt = max(0, min(now, self.received + 150) - previous) / 1000
        length = math.hypot(*direction)
        if length > 0.1 and dt:
            step = sample["speed"] * dt / length
            self.pos = [max(35, min(limit - 35, x + d * step))
                        for x, d, limit in zip(self.pos, direction, self.bounds)]

    def accept(self, sample, now):
        self.sample = sample
        self.received = now
        self.pos = sample["pos"]


class SmoothedMotion(LocalMotion):
    """Fade small reconciliation offsets over 80 ms, snap at state boundaries."""

    def at(self, now):
        if self.sample is None:
            return None
        weight = max(0, 1 - (now - self.received) / 80)
        return [max(35, min(limit - 35, x + weight * delta))
                for x, delta, limit in zip(self.pos, self.offset, self.bounds)]

    def accept(self, sample, now):
        before = self.at(now)
        blend = (continuous(self.sample, sample) and sample["alive"] and not sample["pause"]
                 and not self.sample["pause"] and math.dist(before, sample["pos"]) <= 32)
        self.offset = [x - y for x, y in zip(before, sample["pos"])] if blend else [0, 0]
        super().accept(sample, now)


def percentile(values, fraction=0.95):
    if values:
        return round(sorted(values)[math.ceil(fraction * len(values)) - 1], 2)
    return None


def along(start, end, direction):
    """Signed displacement along a nonzero input direction, in world units."""
    return sum((b - a) * d for a, b, d in zip(start, end, direction)) / math.hypot(*direction)


def measure_response(frames, metrics):
    for i, (now, direction, *_) in enumerate(frames):
        if not (1500 <= now and now + 600 <= 15_500):
            continue
        if math.hypot(*direction) == 0 or math.hypot(*frames[i - 1][1]) > 0:
            continue
        for column, mode in enumerate((*MODES, "host"), 2):
            # Last displayed frame before the press; first >= 1 unit along that direction.
            origin = frames[i - 1][column]
            assert origin is not None
            for frame in frames[i:i + 60]:
                pos = frame[column]
                if pos is not None and along(origin, pos, direction) >= 1:
                    metrics[mode]["response"].append(frame[0] - now)
                    break
            else:
                metrics[mode]["miss"].append(1)


def evaluate(run, metrics, events):
    bounds = run["bounds"]
    sol, local, smooth = Sol(), LocalMotion(bounds), SmoothedMotion(bounds)
    previous, last_input = 0, (0, 0)
    frames = []
    transition = Counter()
    for now, direction, active, sample, truth in run["rows"]:
        if not active:
            sol, local, smooth = Sol(), LocalMotion(bounds), SmoothedMotion(bounds)
        old = local.sample
        old_pos = local.pos
        local.advance(previous, now, last_input)
        smooth.advance(previous, now, last_input)
        before = [sol.at(now), local.pos, smooth.at(now)]
        if active and old:
            assert math.dist(old_pos, local.pos) <= old["speed"] * (now - previous) / 1000 + 1e-6
            if old["pause"] or not old["alive"] or previous >= local.received + 150:
                assert local.pos == old_pos
                if previous >= local.received + 150 and last_input != [0, 0]:
                    transition["stale_held_frames"] += 1
        if sample:
            assert active
            sol.accept(sample, now)
            local.accept(sample, now)
            smooth.accept(sample, now)
            assert local.pos == sample["pos"]
            if not continuous(old, sample) or (old and sample["pause"] != old["pause"]):
                assert smooth.at(now) == sample["pos"]
            if sample["base"]:
                assert sol.at(now) == local.pos
                transition["base"] += 1
            if old and not sample["base"]:
                for flag in ("pause", "alive"):
                    if sample[flag] != old[flag]:
                        transition[f"{flag}_{int(sample[flag])}"] += 1
                if sample["dash"] > old["dash"] and 16_000 <= now < 17_000:
                    transition["dash"] += 1
        after = [sol.at(now), local.pos, smooth.at(now)]
        if not active:
            assert all(pos is None for pos in after)
        if active and old and (old["pause"] or not old["alive"]) and not sample:
            assert smooth.at(now) == local.pos == old["pos"]
        frames.append((now, direction, *after, truth))
        # Fixed windows are used for scoring only; neither renderer sees fault times or host truth.
        if 1500 <= now < 15_500:
            scene = "steering"
        elif 15_500 <= now < 21_900:
            scene = "events"
        elif 21_900 <= now < 23_000:
            scene = "input_loss"
        elif 23_000 <= now < 35_500:
            scene = "outage_visible"
        elif 35_500 <= now < 41_000:
            scene = "recovery"
        elif now >= 41_000:
            scene = "wall"
        else:
            scene = None
        if scene and after[0] is not None:
            for i, (mode, pos, pre) in enumerate(zip(MODES, after, before), 2):
                metrics[mode][scene + "_error"].append(math.dist(pos, truth))
                if scene == "steering" and math.hypot(*direction) and len(frames) >= 2:
                    prior = frames[-2][i]
                    if prior is not None:
                        metrics[mode]["reverse_frames"].append(along(prior, pos, direction) < -0.2)
                if sample and pre is not None and not sample["base"]:
                    metrics[mode][scene + "_correction"].append(math.dist(pos, pre))
                    if scene == "steering" and math.hypot(*direction):
                        metrics[mode]["backwards"].append(along(pre, pos, direction) < -1)
            if scene == "wall":
                for pos in (local.pos, smooth.at(now)):
                    assert all(35 <= x <= limit - 35 for x, limit in zip(pos, bounds))
        previous, last_input = now, direction
    for key in ("pause_1", "pause_0", "alive_0", "alive_1", "dash"):
        assert transition[key] == 1, (run["profile"], run["seed"], key, transition)
    assert transition["stale_held_frames"] > 0
    assert local.pos[0] == smooth.at(previous)[0] == frames[-1][-1][0] == 35
    assert len(run["baselines"]) >= 3
    pulse = [frame for frame in frames if 22_000 <= frame[0] < 22_700]
    assert all(frame[-1] == pulse[0][-1] for frame in pulse), "blocked input moved the host"
    for i, mode in enumerate(MODES, 2):
        metrics[mode]["false_motion"].append(max(pulse[0][i][0] - frame[i][0] for frame in pulse))
    transition["blocked_inputs"] = run["blocked_inputs"]
    events.update(transition)
    measure_response(frames, metrics)


def main(path):
    runs = []
    passed = False
    with path.open(encoding="utf-8-sig") as log:
        for line in log:
            if "astra12=" in line:
                runs.append(json.loads(line.split("astra12=", 1)[1]))
            passed |= "test result: ok. 1 passed" in line
    assert passed, "capture must complete successfully"
    assert {r["profile"] for r in runs} == {"jitter", "loss3", "loss5", "burst"}
    seeds = {r["seed"] for r in runs}
    assert len(seeds) == 3 and len({(r["profile"], r["seed"]) for r in runs}) == len(runs) == 12
    results = {}
    for profile in sorted({r["profile"] for r in runs}):
        metrics = defaultdict(lambda: defaultdict(list))
        events = Counter()
        for run in runs:
            if run["profile"] == profile:
                evaluate(run, metrics, events)
        summary = {"events": dict(events)}
        for mode, data in metrics.items():
            response = data["response"]
            summary[mode] = {"response_ms": {
                "n": len(response),
                "missed": len(data["miss"]),
                "p50": percentile(response, 0.5),
                "p95": percentile(response),
            }}
            if mode in MODES:
                backwards = data["backwards"]
                reverse_frames = data["reverse_frames"]
                summary[mode]["backwards"] = {"n": len(backwards), "count": sum(backwards)}
                summary[mode]["reverse_frame_pct"] = round(100 * sum(reverse_frames) / len(reverse_frames), 2)
                summary[mode]["false_motion_max"] = round(max(data["false_motion"]), 2)
            for key, values in data.items():
                if key.endswith(("_error", "_correction")):
                    summary[mode][key] = {"n": len(values), "p95": percentile(values), "max": round(max(values), 2)}
        results[profile] = summary
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    print(json.dumps(main(args.log), indent=2))
