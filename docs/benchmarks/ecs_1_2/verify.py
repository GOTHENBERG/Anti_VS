"""Check the stock replay and the AoS oracle. Report the first differing record."""
import argparse
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = HERE.parents[2] / "scratch/audit-ecs-1.1-20261204/runs"


def rows(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def compare(expected, actual, label):
    if len(expected) != len(actual):
        raise ValueError(f"{label}: {len(expected)} vs {len(actual)} records")
    tick = 0
    for i, (left, right) in enumerate(zip(expected, actual)):
        tick = left.get("tick", tick)
        if left != right:
            raise ValueError(f"{label}: tick {tick}, record {i}: {left!r} vs {right!r}")


def audit_stock(out):
    stock = json.loads((out / "stock.json").read_bytes())
    for mode in ("headless", "local", "host"):
        original = json.loads((BASE / f"exact-replay-{mode}.json").read_bytes())
        assert original["commands"] == stock["commands"]
        compare(original["gameplay"], stock["gameplay"], mode)
    assert (out / "stock.json").read_bytes() == (BASE / "exact-replay-headless.json").read_bytes()
    events = rows(out / "stock-trace.jsonl")
    frames = [r for r in events if r["event"] == "checkpoint"]
    assert [r["tick"] for r in frames] == list(range(97))
    initial = frames[0]["mobs"]
    assert len(initial) == 33
    ids = [m["id"] for m in initial]
    assert all([m["id"] for m in frame["mobs"]] == ids and not frame["gems"] for frame in frames)
    assert [r["event"] for r in events if r["event"] != "checkpoint"] == ["spawn"] * 33
    changes = []
    for before, after in zip(frames, frames[1:]):
        for old, new in zip(before["mobs"], after["mobs"]):
            if old["health"] != new["health"]:
                changes.append([after["tick"], new["id"], old["health"]["current"], new["health"]["current"]])
    assert changes == [[5, 1, 200.0, 120.0]]
    assert stock["gameplay"][4]["dashes"] == 1 and any(stock["gameplay"][4]["knockback_velocity_bits"])
    return {"initial_mobs": len(ids), "ticks_checked": 96, "stable_order": ids,
            "health_changes": changes, "drops": 0, "final_digest": stock["gameplay"][-1]["digest"],
            "knockback_ticks": [r["tick"] for r in stock["gameplay"] if any(r["knockback_velocity_bits"])]}


def audit_lifecycle(log):
    frames = [r for r in log if r["event"] == "checkpoint"]
    assert [r["tick"] for r in frames] == list(range(7))
    groups = {}
    for row in log:
        if row["event"] == "begin":
            events = groups.setdefault(row["tick"], [])
        elif row["event"] != "checkpoint":
            events.append(row)
    expected = [["spawn"] * 3, ["fire", "projectile_hit"],
                ["fire", "projectile_hit", "death", "drop_roll", "compacted", "publish_drop"],
                ["spawn"], ["enqueue", "enqueue", "queued_hit"], []]
    assert [[r["event"] for r in groups[t]] for t in range(1, 7)] == expected, groups
    a, b, c = [r["id"] for r in groups[1]]
    d = groups[4][0]["id"]
    assert d > max(a, b, c)
    order = [[m["id"] for m in frame["mobs"]] for frame in frames]
    assert order == [[], [a,b,c], [a,b,c], [a,c], [a,c,d], [a,c,d], [a,c,d]]
    hit, lethal = groups[2][1], groups[3][1]
    assert hit["id"] == lethal["id"] == b and hit["hp"] > 0 and hit["applied"] > 0
    assert frames[2]["mobs"][1]["status"]["slow_timer"] > 0
    assert lethal["hp"] == 0 and lethal["owner"] == groups[3][2]["owner"] == 1
    assert groups[3][4]["ids"] == [a,c]
    gem = groups[3][5]["gem"]
    assert gem["id"] == 3*b and gem["xp"] > 0 and frames[3]["gems"] == [gem]
    assert all([g["id"] for g in f["gems"]] == [3*b] for f in frames[3:])
    dead, displaced, applied = groups[5]
    assert dead["packet"]["target"]["Mob"] == {"index":1, "id":b}
    assert displaced["packet"]["target"]["Mob"] == {"index":2, "id":c}
    assert applied["id"] == c and applied["applied"] == 3
    hp = lambda frame: [m["health"]["current"] for m in frame["mobs"]]
    before = hp(frames[4])
    assert hp(frames[5]) == [before[0], before[1]-3, before[2]]
    assert all(f["pending_damage"] == 0 for f in frames)
    assert len({tuple(f["rng"]) for f in frames}) >= 3
    return {"slot_order_by_tick": order, "hit": hit, "lethal_hit": lethal, "drop": gem,
            "rng_by_tick": [f["rng"] for f in frames], "events_by_tick": expected}


def verify(out):
    stock = audit_stock(out)
    first, second = [out / f"run-{index}.jsonl" for index in (1, 2)]
    trace = rows(first)
    lifecycle = audit_lifecycle(trace)
    compare(trace, rows(second), "repeat")
    assert first.read_bytes() == second.read_bytes()
    compare(rows(HERE / "golden.jsonl"), trace, "AoS golden")
    summary = {"stock": stock, "lifecycle": lifecycle, "trace_sha256": hashlib.sha256(first.read_bytes()).hexdigest(),
               "identical_repeated_bytes": True, "records":len(trace)}
    (out / "verified.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    verify(parser.parse_args().output)

