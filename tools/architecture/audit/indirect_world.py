"""Two bounded S01.3 view contracts. Never treat borrow-mut as a store.

Every edge up to the view constructor comes from rustc. For uses of the
returned value, check the reviewed syn trace rather than inventing typed
World sites or including these effects in the original mask-group counts.
"""
from hashlib import sha256
import json
import re
import tomllib

from collect_world import ROOT, SIM, profiles, require
from world_effects import read_registry

DOCS = ROOT / "docs/architecture"
COOP = "src/ecs/systems/coop.rs"
DISPATCH = "ecs::systems::coop::update_all_boss_effects_with_presentation"
TAGS = {f"{prefix}{i:02}" for prefix in "Nn" for i, _ in enumerate(profiles())}

# Reviewed field reads and conditional writes. Keys below name AST selectors
# in examples/check_indirect.rs; 'hit' is NOT itself evidence of a store.
READS = {
    "attack_columns": {"tiers": ["tiers"], "health": ["alive"], "timers": ["timer"],
                       "positions": ["position"], "targets": ["target"]},
    "health_geometry": {"positions": ["grid", "dense"], "radii": ["radius"],
                        "health": ["alive", "hit"]},
}
STORES = {"attack_columns": ("timers", "cooldown"), "health_geometry": ("health", "write")}


def edge(sites, path, at, body, place, call):
    matches = [s for s in sites if s.target == SIM and s.file == path and s.line == at[0]
               and s.column == at[1] and s.place == place and s.mode == "borrow-mut"
               and s.call == call and s.body == body and not s.expanded]
    require(len(matches) == 1 and sites[matches[0]] == TAGS, f"missing or conditional {call} at {path}:{at}")
    return f"{path}:{at[0]}"


def edges(rows):
    pairs = {(a, b) for a, lst in rows.items() for b in lst}
    require(all(rows.values()) and len(pairs) == sum(map(len, rows.values())), "duplicate/empty indirect delta")
    return pairs


def verify(sites, phases, resources, proof, rules, direct, data):
    witness = json.dumps(proof, sort_keys=True, separators=(",", ":")).encode()
    require(rules["schema"] == "anti-vs-world-indirect/1" and proof["version"] == 1
            and sha256(witness).hexdigest() == rules["proof_sha256"], "review changed view AST or operation")
    require(set(rules["view"]) == set(READS), "incomplete view contracts")
    mob_table, = (t for t in data["physical_storage"] if t["storage_type"] == "MobTable")
    physical = ["".join(t.split()) for t in mob_table["column_root_types"]]
    joins, additions, used, report = set(), set(), set(), []
    for method, route in rules["view"].items():
        trace = proof[method]
        body = route["body"]
        source = "src/ecs/systems/" + body.split("::")[2] + ".rs"
        require({COOP, source, "src/ecs/mobs.rs"} <= direct["sources"].keys(), "unpinned view source")
        caller = edge(sites, COOP, route["caller"], DISPATCH, "*", body)
        borrow = edge(sites, source, route["borrow"], body, "mobs", "ecs::mobs::MobTable::" + method)
        require(trace["uses"]["bind"][0][0] == route["borrow"][0], "AST and compiler disagree on binding")
        p1, p7 = ("P1." + route["phase"], "P7." + route["phase"])
        tick, phase = phases[p1], phases[p7]
        require(caller in tick["source_refs"] and tick["cfg"] == "stock_and_diagnostic"
                and borrow in phase["source_refs"]
                and phase["cfg"] == "ordinary authority shared sim crate, no external/codec branch",
                f"unregistered phase or cfg {method}")
        columns = trace["view"]["columns"]
        require(columns.keys() == READS[method].keys(), f"unclassified column {method}")
        selectors = {**trace["uses"], **trace.get("helper_uses", {}), **trace.get("hp_uses", {})}
        writable, store = STORES[method]
        for field, col in columns.items():
            path = col["path"]
            used.add(path)
            ty, version, read, write = rules["columns"][path]
            short, _, epoch = version.partition("@")
            resource = resources[short]
            dataset = resource["dataset"]
            name = path.split(".")[1]
            require(physical.count(f"{name}:{ty}") == 1, f"unregistered MobTable column {path}")
            token = {"target_boss_id": "target_id", "health": "Health"}.get(name, name)
            require(resource["owner"] == "MobTable" and token in re.findall(r"\w+", resource["type"])
                    and ty == col["type"] and epoch == "now", f"invalid view owner/type {path}")
            require(dataset in tick["resources"] and version in tick["reads"], f"missing P1 read {path}")
            if dataset not in phase["resources"] and p7 not in direct["join"].get(dataset, []):
                joins.add((dataset, p7))
            expected = {"health": "id_hp", "attack_timer": "ranged_timer"}.get(name, name)
            require(read == expected, f"wrong P7 read {path}")
            mask = "authority.mob." + read
            if mask not in phase["reads"] and mask not in direct["phase"].get(p7, {}).get("reads", []):
                additions.add((p7, mask))
            entry = dict(method=method, caller=caller, borrow=borrow, source=source, field=field, path=path,
                         owner=dataset, p1=p1, p7=p7, version=version, read=mask,
                         read_sites={k: selectors[k] for k in READS[method][field]})
            if field == writable:
                write_mask = "authority.mob." + write
                require(col["mutable"] and version in tick["writes"] and write_mask in phase["writes"]
                        and write == ("hp" if name == "health" else "ranged_timer"), f"unbound store {path}")
                # Both link branches forward one borrowed view to the same helper.
                hp = method == "health_geometry"
                entry.update(write=write_mask, conditional_store=selectors[store][0],
                             store_source="src/ecs/components/combat.rs" if hp else source,
                             member="current" if hp else "", via=selectors["forward"] if hp else [])
            report.append(entry)
    require(used == rules["columns"].keys(), "unused physical column")
    require(joins == edges(rules["join"]), "indirect reverse join drift")
    require(additions == edges(rules["reads"]), "indirect mask drift")
    return report


def check_indirect(sites, phases, resources, out, *, data=None):
    rules = tomllib.loads((DOCS / "world-indirect.toml").read_text(encoding="utf-8"))
    health = (ROOT / "src/ecs/components/combat.rs").read_text(encoding="utf-8")
    require(sha256(health.encode()).hexdigest() == rules["health_sha256"], "review Health implementation")
    proof = json.loads((out / "indirect-views.json").read_bytes())
    if data is None:
        data = tomllib.loads((DOCS / "data.toml").read_text(encoding="utf-8"))
    report = verify(sites, phases, resources, proof, rules, read_registry(), data)
    (out / "world-indirect.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n",
                                              encoding="utf-8", newline="\n")
    return dict(views=len(READS), read_columns_by_view=len(report),
                conditional_stores=sum("write" in r for r in report),
                owner_additions=len(edges(rules["join"])), mask_additions=len(edges(rules["reads"])))
