"""Summarize the release Action/Result comparison for audit item 12.3."""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
from statistics import median


def latency(values):
    ordered = sorted(values)
    return {"p50": median(ordered), "p95": ordered[math.ceil(0.95 * len(ordered)) - 1]}


def summarize(path):
    log = path.read_text(encoding="utf-8-sig")
    assert "test result: ok. 3 passed; 0 failed" in log, "incomplete audit run"
    groups = defaultdict(list)
    reconnect = defaultdict(list)
    dash = []
    for line in log.splitlines():
        for tag in ("action12=", "action12_reconnect=", "action12_dash="):
            _, sep, body = line.partition(tag)
            if not sep:
                continue
            row = json.loads(body)
            mode = "stream" if row["ordered"] else "datagram"
            if tag == "action12=":
                groups[mode, row["scene"]].append(row)
            elif tag == "action12_reconnect=":
                reconnect[mode].append(row)
            else:
                dash.append(row)
            break

    summary = {}
    for mode in ("datagram", "stream"):
        summary[mode] = {}
        for scene in ("plain", "action", "result", "burst"):
            rows = groups[mode, scene]
            assert len(rows) == 12
            summary[mode][scene] = {
                "batches": len(rows),
                "apply_first_ms": latency([row["apply_ms"][0] for row in rows]),
                "confirm_first_ms": latency([row["confirm_ms"][0] for row in rows]),
                "confirm_batch_ms": latency([row["confirm_ms"][-1] for row in rows]),
            }
        cuts = reconnect[mode]
        assert len(cuts) == len({(r["cut"], r["accepted"]) for r in cuts}) == 6
        times = [r["recovered_ms"] for r in cuts]
        summary[mode]["reconnect"] = {"cuts": len(cuts), "min_ms": min(times), "max_ms": max(times)}
    assert len(dash) == len({(r["ordered"], r["blocked_input"]) for r in dash}) == 4
    summary["dash"] = dash
    return summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    print(json.dumps(summarize(args.log), indent=2))
