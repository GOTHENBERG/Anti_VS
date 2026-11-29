"""Analyze the exact f32 observations exported by the sensor audit."""

import argparse
import csv
from dataclasses import dataclass
import hashlib
import json
import math
from pathlib import Path
import struct


DIMENSIONS = {"boss": 260, "director": 177}
F32 = struct.Struct("<f")
FEATURE_FIELDS = (
    "scope", "group", "role", "index", "key", "member", "n",
    "zero_n", "zero_pct", "minimum", "maximum", "mean", "std_population", "constant",
    "saturation_kind", "lower_bound", "upper_bound",
    "lower_n", "lower_pct", "upper_n", "upper_pct",
    "missing_value", "missing_value_n", "missing_value_pct",
    "range_min", "range_max", "outside_range_n",
)
CORRELATION_FIELDS = (
    "scope", "group", "role", "n", "left_index", "right_index", "pearson_r",
)


def to_f32(value):
    if type(value) not in (int, float):
        raise ValueError("expected a numeric observation or bound")
    try:
        result = F32.unpack(F32.pack(value))[0]
    except (OverflowError, struct.error) as error:
        raise ValueError("value is outside the f32 range") from error
    if not math.isfinite(result):
        raise ValueError("expected a finite f32 observation or bound")
    return result


def dot(left, right):
    if hasattr(math, "sumprod"):
        return math.sumprod(left, right)
    return math.fsum(a * b for a, b in zip(left, right))


@dataclass(frozen=True)
class Feature:
    index: int
    key: str
    member: int
    saturation_kind: str
    lower: float | None
    upper: float | None
    missing: float | None
    range_min: float | None
    range_max: float | None

    @classmethod
    def from_slot(cls, slot):
        def optional(value):
            return None if value is None else to_f32(value)

        range_min, range_max = slot["range"] or (None, None)
        saturation = slot.get("saturation", {
            "kind": "declared_range",
            "lower": range_min,
            "upper": range_max,
        })
        missing = slot["missing"]
        return cls(
            slot["index"], slot["key"], slot["member"], saturation["kind"],
            optional(saturation["lower"]), optional(saturation["upper"]),
            optional(missing["value"]) if missing["kind"] == "constant" else None,
            optional(range_min), optional(range_max),
        )


class Group:
    """One role's vectors for an aggregate, scene, or sampling phase."""

    def __init__(self, width):
        self.columns = [[] for _ in range(width)]
        self.seeds = set()
        self.intervals_ms = set()
        self.tick_min = None
        self.tick_max = None

    def append(self, row, values):
        for column, value in zip(self.columns, values):
            column.append(value)
        if "seed" in row:
            self.seeds.add(row["seed"])
        if "boss_decision_ms" in row:
            self.intervals_ms.add(row["boss_decision_ms"])
        if "tick" in row:
            tick = row["tick"]
            self.tick_min = tick if self.tick_min is None else min(self.tick_min, tick)
            self.tick_max = tick if self.tick_max is None else max(self.tick_max, tick)

    def coverage(self):
        return {
            "n": len(self.columns[0]),
            "seeds": sorted(self.seeds),
            "boss_decision_ms": sorted(self.intervals_ms),
            "tick_min": self.tick_min,
            "tick_max": self.tick_max,
        }


def load_corpus(path, schema_version):
    groups = {}
    digest = hashlib.sha256()
    with path.open("rb") as corpus:
        for line_number, line in enumerate(corpus, start=1):
            digest.update(line)
            try:
                row = json.loads(line)
                if row.get("schema_version", schema_version) != schema_version:
                    raise ValueError(f"observation does not match schema version {schema_version}")
                role, scene, phase = (row[key] for key in ("role", "scene", "sample_phase"))
                width = DIMENSIONS[role]
                if not isinstance(scene, str) or not scene or not isinstance(phase, str) or not phase:
                    raise ValueError("expected nonempty scene and sample_phase")
                if not isinstance(row["values"], list) or len(row["values"]) != width:
                    raise ValueError(f"{role} must have {width} observations")
                values = [to_f32(value) for value in row["values"]]
                for scope, group_name in (("all", "all"), ("scene", scene), ("phase", phase)):
                    key = (scope, group_name, role)
                    if key not in groups:
                        groups[key] = Group(width)
                    groups[key].append(row, values)
            except (AttributeError, KeyError, TypeError, ValueError) as error:
                raise ValueError(f"{path}:{line_number}: {error}") from error
    if any(("all", "all", role) not in groups for role in DIMENSIONS):
        raise ValueError("the corpus must contain observations for both roles")
    return groups, digest.hexdigest()


def analyze_feature(values, feature):
    n = len(values)
    minimum = min(values)
    maximum = max(values)
    constant = minimum == maximum
    mean = minimum if constant else math.fsum(values) / n
    units = None
    if constant:
        std = 0.0
    else:
        centered = [value - mean for value in values]
        norm = math.sqrt(dot(centered, centered))
        std = norm / math.sqrt(n)
        units = [value / norm for value in centered]

    def hits(bound):
        return None if bound is None else values.count(bound)

    def pct(count):
        return None if count is None else 100.0 * count / n

    zero = hits(0.0)
    lower = hits(feature.lower)
    upper = hits(feature.upper)
    missing = hits(feature.missing)
    outside = None
    if feature.range_min is not None and feature.range_max is not None:
        outside = sum(value < feature.range_min or value > feature.range_max for value in values)
    return {
        "n": n, "zero_n": zero, "zero_pct": pct(zero),
        "minimum": minimum, "maximum": maximum, "mean": mean,
        "std_population": std, "constant": int(constant),
        "saturation_kind": feature.saturation_kind,
        "lower_bound": feature.lower, "upper_bound": feature.upper,
        "lower_n": lower, "lower_pct": pct(lower),
        "upper_n": upper, "upper_pct": pct(upper),
        "missing_value": feature.missing, "missing_value_n": missing, "missing_value_pct": pct(missing),
        "range_min": feature.range_min, "range_max": feature.range_max, "outside_range_n": outside,
    }, units


def correlation(left, right):
    if left is None or right is None:
        return None
    if left is right:
        return 1.0
    return max(-1.0, min(1.0, dot(left, right)))


def analyze_group(identity, group, features, feature_writer, correlation_writer):
    scope, name, role = identity
    common = {"scope": scope, "group": name, "role": role}
    details = []
    units = []
    for column, feature in zip(group.columns, features):
        stats, unit = analyze_feature(column, feature)
        details.append(stats)
        units.append(unit)
        feature_writer.writerow({
            **common, "index": feature.index, "key": feature.key, "member": feature.member,
            **stats,
        })

    coverage = group.coverage()
    strong_pairs = []
    for left, left_unit in enumerate(units):
        for right in range(left, len(units)):
            coefficient = correlation(left_unit, units[right])
            correlation_writer.writerow({
                **common, "n": coverage["n"], "left_index": left, "right_index": right,
                "pearson_r": coefficient,
            })
            if left != right and coefficient is not None and abs(coefficient) >= 0.95:
                strong_pairs.append((left, right, coefficient))
    strong_pairs.sort(key=lambda pair: (-abs(pair[2]), pair[0], pair[1]))
    return {
        **common, **coverage, "feature_count": len(features),
        "constant_indices": [feature.index for feature, stats in zip(features, details) if stats["constant"]],
        "all_zero_indices": [feature.index for feature, stats in zip(features, details) if stats["zero_n"] == stats["n"]],
        "outside_range_indices": [feature.index for feature, stats in zip(features, details) if stats["outside_range_n"]],
        "unbounded_indices": [feature.index for feature in features if feature.lower is None or feature.upper is None],
        "abs_pearson_at_least_0_95": len(strong_pairs),
        "strongest_pairs": [
            {"left": left, "right": right, "pearson_r": coefficient}
            for left, right, coefficient in strong_pairs[:20]
        ],
    }


def analyze(corpus_path, schema_path, output):
    schema_bytes = schema_path.read_bytes()
    schema = json.loads(schema_bytes)
    if schema["total"] != sum(DIMENSIONS.values()):
        raise ValueError("the schema must describe all 437 observations")
    features = {role: [Feature.from_slot(slot) for slot in schema[role]] for role in DIMENSIONS}
    for role, count in DIMENSIONS.items():
        if [feature.index for feature in features[role]] != list(range(count)):
            raise ValueError(f"invalid schema index sequence for {role}")
    groups, corpus_sha256 = load_corpus(corpus_path, schema["version"])
    output.mkdir(parents=True, exist_ok=True)
    with (output / "features.csv").open("w", encoding="utf-8", newline="") as feature_file, \
            (output / "correlations.csv").open("w", encoding="utf-8", newline="") as correlation_file:
        feature_writer = csv.DictWriter(feature_file, FEATURE_FIELDS)
        correlation_writer = csv.DictWriter(correlation_file, CORRELATION_FIELDS)
        feature_writer.writeheader()
        correlation_writer.writeheader()
        results = [
            analyze_group(key, group, features[key[2]], feature_writer, correlation_writer)
            for key, group in sorted(groups.items())
        ]

    summary = {
        "schema_version": schema["version"],
        "corpus_sha256": corpus_sha256,
        "schema_sha256": hashlib.sha256(schema_bytes).hexdigest(),
        "methods": {
            "numeric_input": "parsed back to IEEE-754 binary32 before analysis",
            "percentages": "100 times count divided by rows in this role and group",
            "saturation": "Exact equality with a declared endpoint. Counting clipping requires pre-clamp values.",
            "missing_value": "Exact equality with a constant default. Genuine observations can equal the default.",
            "outside_range": "strictly outside a declared closed range, blank if no range is declared",
            "std_population": "population standard deviation across sampled rows",
            "pearson": "Upper triangle within a role, including the diagonal. Blank for constant inputs.",
            "scopes": "Scope all includes every row in a role. Phase separates sampling paths. Scene identifies fixture or match scenarios.",
            "sampling": "Frequencies describe the exported rows. Adjacent ticks can be dependent.",
        },
        "corpus_metadata": {
            key: schema[key] for key in ("cadence", "sampling") if key in schema
        },
        "groups": results,
    }
    (output / "summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, allow_nan=False, indent=2) + "\n", encoding="utf-8",
    )
    for result in results:
        if result["scope"] == "all":
            print(f"{result['role']}: {result['n']} rows, {result['feature_count']} features")


def self_test():
    spec = Feature.from_slot({
        "index": 0, "key": "test", "member": 0, "range": [0.0, 0.05000000074505806],
        "saturation": {"kind": "clamp", "lower": 0, "upper": 0.05000000074505806},
        "missing": {"kind": "constant", "value": 0.05000000074505806},
    })
    values = list(map(to_f32, [0, 0.05, 0.05, 0.1]))
    stats, normalized = analyze_feature(values, spec)
    assert stats["zero_pct"] == 25.0
    assert stats["upper_pct"] == stats["missing_value_pct"] == 50.0
    assert stats["outside_range_n"] == 1
    assert math.isclose(stats["std_population"], 0.05 / math.sqrt(2), rel_tol=1e-7)
    _, inverse = analyze_feature([-value for value in values], spec)
    assert math.isclose(correlation(normalized, inverse), -1.0, rel_tol=1e-14)
    assert correlation(normalized, normalized) == 1.0
    constant, undefined = analyze_feature([0.0, 0.0], spec)
    assert constant["constant"] and not constant["std_population"]
    assert correlation(undefined, normalized) is None
    print("Sensor statistics self-test passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", nargs="?", type=Path, help="observation JSONL export")
    parser.add_argument("schema", nargs="?", type=Path, help="JSON sensor schema export")
    parser.add_argument("output", nargs="?", type=Path, help="directory for CSV and JSON results")
    parser.add_argument("--self-test", action="store_true", help="run numerical checks on a small fixture")
    args = parser.parse_args()
    if args.self_test:
        self_test()
    elif None in (args.corpus, args.schema, args.output):
        parser.error("corpus, schema, and output are required")
    else:
        try:
            analyze(args.corpus, args.schema, args.output)
        except (OSError, KeyError, TypeError, ValueError) as error:
            parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
