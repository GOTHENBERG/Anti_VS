"""Validate complete 11.2 JSONL runs independently of the runner's passed flag."""
import argparse
import json
from pathlib import Path


def validate(path):
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    environment = rows[0]
    assert environment["kind"] == "environment" and environment["host_render"]
    assert environment["transport"] == "LAN/localhost"
    cases = rows[1:]
    expected = {(boss, guests, mobs, spread)
                for boss in (False, True)
                for guests in ((1, 4, 7) if boss else (1, 4, 8))
                for mobs in (0, 600, 20000) for spread in (False, True)}
    keys = [(r["boss_host"], r["guests"], r["initial_mobs"], r["spread"]) for r in cases]
    assert len(keys) == len(set(keys)) == 36 and set(keys) == expected, "incomplete matrix"
    for row in cases:
        assert row["passed"] and row["ticks"] >= 60 and row["seconds"] >= 6
        assert row["frames"] > 0 and row["max_projectiles"] > 0 and row["max_gems"] > 0
        assert 0 <= row["min_mobs"] <= row["initial_mobs"] <= row["max_mobs"]
        assert 0 <= row["tick_p95_ms"] <= row["tick_p99_ms"]
        peers = row["peers"]
        assert len(peers) == row["guests"]
        offset = int(row["boss_host"])
        assert sorted(p["id"] for p in peers) == list(range(1 + offset, row["guests"] + offset + 1))
        for peer in peers:
            assert row["ticks"] - 20 <= peer["tick"] <= row["ticks"]
            assert peer["updates"] >= 10 and peer["projectiles"] and peer["gems"]
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", type=Path, nargs="+")
    args = parser.parse_args()
    try:
        runs = [validate(path) for path in args.reports]
    except (AssertionError, KeyError, ValueError, OSError) as error:
        parser.exit(1, f"Live acceptance failed: {error}\n")
    summary = []
    for boss in (False, True):
        for guests in ((1, 4, 7) if boss else (1, 4, 8)):
            rows = [r for run in runs for r in run if r["boss_host"] == boss and r["guests"] == guests]
            summary.append({"boss_host": boss, "guests": guests, "cases": len(rows),
                "max_case_tick_p95_ms": max(r["tick_p95_ms"] for r in rows),
                "max_case_tick_p99_ms": max(r["tick_p99_ms"] for r in rows),
                "max_case_frame_p95_ms": max(r["frame_p95_ms"] for r in rows),
                "min_guest_updates": min(p["updates"] for r in rows for p in r["peers"])})
    print(json.dumps({"runs": len(runs), "passed_cases": sum(map(len, runs)), "summary": summary}, indent=2))


if __name__ == "__main__":
    main()
