"""S01.3 reviewed deltas to the two registries; never modify the approved base.

Consume the actual typed sites (not a previously exported TSV). Require an
ordinary, all-profile World call path from the registered phase to the body,
and match all pending directions and reciprocal owners exactly. This is a
static may-access contract, not execution or proof of dominance.
"""
from collections import defaultdict, deque
from hashlib import sha256
import tomllib

from collect_world import ROOT, SIM, require
from phase_masks import UNMAPPED, directions

DOCS = ROOT / "docs/architecture"


def read_registry():
    rules = tomllib.loads((DOCS / "world-effects.toml").read_text(encoding="utf-8"))
    require(rules["schema"] == "anti-vs-world-effects/1", "unsupported World registry")
    # UTF-8, LF. These attest reviewed code (especially branches around a
    # transfer), not evidence for inferring effects by text search.
    for name, expected in rules["sources"].items():
        path = (ROOT / name).resolve()
        require(path.is_relative_to(ROOT / "src") and path.suffix == ".rs", f"invalid source {name}")
        raw = path.read_text(encoding="utf-8")
        require(sha256(raw.encode()).hexdigest() == expected, f"review changed flow: {name}")
    for stem in ("systems", "data"):
        raw = (DOCS / f"{stem}.toml").read_text(encoding="utf-8")
        require(sha256(raw.encode()).hexdigest() == rules[f"{stem}_sha256"], f"rebase effects on {stem}")
    return rules


def fields(rules, resources, owners, data, world_fields):
    columns = rules["columns"]
    require(set(columns) == set(UNMAPPED), "unreviewed or obsolete physical fields")
    require(set(world_fields) == set(owners), "unexpected World field declarations")
    tables = {"mobs": "MobTable", "bosses": "BossTable", "directors": "DirectorTable"}
    storage = {row["storage_type"]: row["column_root_types"] for row in data["physical_storage"]}
    used = set(resources)
    for name, (short, ty, dataset, decl) in columns.items():
        path, line = decl.split(":")
        root, _, member = name.partition(".")
        require(short not in used and short.isidentifier(), f"duplicate resource {short}")
        require(ty == UNMAPPED[name] and dataset == owners[root], f"wrong physical column {name}")
        require(path in rules["sources"] and int(line) > 0, f"unreviewed declaration {decl}")
        if member:
            # The table registry is cross-checked with the compiler's
            # architecture-audit witnesses by boss_registry --mob/--packed.
            declared = ["".join(v.split()) for v in storage[tables[root]]]
            require(declared.count(f"{member}:{ty}") == 1, f"untyped table field {name}")
            require(path == f"src/ecs/{root}.rs", f"wrong table declaration {name}")
            # Coordinate witness only. Type evidence comes from the
            # compiler-checked storage metadata above, not this line.
            witness = (ROOT / path).read_text(encoding="utf-8").splitlines()[int(line) - 1]
            require("".join(witness.split()) == f"{member}:{ty},", f"moved declaration {name}")
        else:
            require(path == "src/ecs/world.rs" and world_fields[name] == [ty, int(line)],
                    f"World declaration mismatch {name}")
        used.add(short)
    return columns


def ordinary(sites, profiles):
    """Group only closure suffix renumberings, never test-only routes."""
    tags = defaultdict(set)
    for site, keys in sites.items():
        if site.target != SIM:
            continue
        key = site._replace(body=site.body.split("::{closure#")[0])
        tags[key].update(t for t in keys if t.isupper())
    return {s for s, observed in tags.items() if observed == profiles}


def anchor(site):
    return f"{site.file}:{site.line}"


class Routes:
    def __init__(self, normal, sites, rules):
        self.at = defaultdict(list)
        self.edges = defaultdict(list)
        self.called = {s.call for s, keys in sites.items() if any(t.isupper() for t in keys)}
        self.sources = rules["sources"]
        for site in sorted(normal):
            if site.expanded or site.file not in self.sources:
                continue
            self.at[anchor(site)].append(site)
            if site.place == "*" and site.call and site.call != "<indirect>" and site.mode in ("borrow", "borrow-mut"):
                self.edges[site.body].append(site)

    def paths(self, name, rule, base):
        outer = rule.get("at")
        start = outer or rule["within"]
        require(bool(outer) != ("within" in rule), f"ambiguous anchor {name}")
        if name != "-":
            require(rule.get("anchor", start) in base["source_refs"], f"not registered {name}: {start}")
        items = self.at[start]
        if outer:
            items = [s for s in items if s.place == "*" and s.call and s.mode in ("borrow", "borrow-mut")]
        bodies = {s.call if outer else s.body for s in items}
        require(len(bodies) == 1, f"missing or ambiguous World anchor {name}: {start}")
        body = bodies.pop()
        if name == "-":
            require(body == rule["body"] and body not in self.called, "reclassify standalone caller")
        paths = {body: start}
        queue = deque([body])
        while queue:
            caller = queue.popleft()
            for edge in self.edges[caller]:
                if edge.call not in paths:
                    paths[edge.call] = paths[caller] + ">" + anchor(edge)
                    queue.append(edge.call)
        return paths


def transfer_events(normal, leases):
    """Check both ends of all ordinary systems' mem/Option take operations.

    All-profile typed anchors, plus pinned control flow for the conditional
    returns. Restoring capacity is not a read of the previous logical queue.
    """
    taken = {s for s in normal if s.file.startswith("src/ecs/systems/") and s.mode == "borrow-mut"
             and s.call in ("std::mem::take", "std::option::Option::<T>::take")}
    require(len(taken) == len(leases) and {s.place for s in taken} == set(leases), "review new or lost take")
    events = {}
    for s in taken:
        module, begin, returns, kind = leases[s.place]
        require(not s.expanded and s.file == f"src/ecs/systems/{module}.rs" and s.line == begin,
                f"changed take {s.place}")
        ends = [e for e in normal if e.body == s.body and e.place == s.place and e.file == s.file
                and e.mode == "write" and not e.expanded]
        require(sorted(e.line for e in ends) == returns and all(e.line > begin for e in ends)
                and (not ends) == (kind == "consume"), f"changed return {s.place}")
        for event in [s, *ends]:
            events[event] = f"{kind}:{begin}>" + ("/".join(map(str, returns)) or "consumed")
    return events


def verify_effects(sites, records, phases, resources, owners, editions, profiles, rules, data, world_fields):
    columns = fields(rules, resources, owners, data, world_fields)
    normal = ordinary(sites, profiles)
    paths = Routes(normal, sites, rules)
    leases = transfer_events(normal, rules["lease"])
    extra = {**rules["phase"], "-": rules["standalone"]}
    pending = {k: v for k, v in records.items() if k[5] != "present"}
    require({k[0] for k in pending} == set(extra), "unreviewed or obsolete phase")
    reverse = {(p, ds) for ds, ids in rules["join"].items() for p in ids}
    require(len(reverse) == sum(map(len, rules["join"].values())), "duplicate reverse additions")
    needed = set()
    used = defaultdict(set)
    required = defaultdict(set)
    accessed = set()
    lines = []
    for name, rule in extra.items():
        standalone = name == "-"
        base = {} if standalone else phases[name]
        route = paths.paths(name, rule, base)
        for flag in ("reads", "writes"):
            old = set(base.get(flag, []))
            added = rule.get(flag, [])
            require(len(set(added)) == len(added) and not old.intersection(added), f"duplicate {name} {flag}")
            for token in added:
                if name.startswith("P1."):
                    require(token.rpartition("@")[2] in editions, f"unregistered edition {token}")
                required[name].add((flag, token))
        for key, group in pending.items():
            phase, resource, mask, dataset, direction, status, source = key
            if phase != name:
                continue
            for site in group:
                require(site in normal and not site.expanded and source in rules["sources"] and
                        site.body in route and directions(site) == direction, f"unlinked site {name} {site}")
                accessed.add(site)
                column, field = mask, dataset
                if resource == "?":
                    path = site.place.lstrip("~").replace("[]", "")
                    column, _, field, _ = columns[path]
                else:
                    require(field == resources[resource]["dataset"], f"owner differs {site}")
                if standalone:
                    used[name].add(("resources", field))
                elif field not in base["resources"]:
                    needed.add((name, field))
                selected = []
                for code, flag in (("R", "reads"), ("W", "writes")):
                    if code not in direction:
                        selected.append("-")
                        continue
                    candidates = []
                    for token in [*base.get(flag, []), *rule.get(flag, [])]:
                        if token.split("@")[0] != column:
                            continue
                        candidates.append(token)
                        if token in rule.get(flag, []):
                            used[name].add((flag, token))
                    if flag == "reads" and column in rule.get("carried", ()):
                        require(name == "P1.combat.mob" and
                                candidates == [column + "@after_move", column + "@after_combat"] and
                                candidates[1] in base["writes"] + rule.get("writes", []),
                                f"missing ordered fold {column} {candidates}")
                        selected.append(">".join(candidates))
                    else:
                        require(len(candidates) == 1, f"missing/ambiguous {name} {flag} {column}: {candidates}")
                        selected.append(candidates[0])
                lines.append((name if not standalone else "API.tick_coop_boss_timers", source,
                              site.line, site.column, site.place, site.mode, *selected, field, status,
                              route[site.body], leases.get(site, "-")))
        if standalone:
            required[name].update(("resources", d) for d in rule["resources"])
        require(used[name] == required[name], f"unused/missing deltas {name}: {used[name] ^ required[name]}")
    require(needed == reverse, f"dataset join drift {sorted(needed ^ reverse)}")
    header = "scope source line column place mode reads writes dataset previous_status via transfer"
    report = ["\t".join(header.split())] + ["\t".join(map(str, row)) for row in sorted(lines)]
    lifted = sum(k[0] != "-" for k in pending)
    return "\n".join(report) + "\n", dict(groups=len(pending), phase_groups=lifted,
        standalone_groups=len(pending) - lifted, phase_bindings=len(extra)-1, physical_fields=len(columns),
        distinct_sites=len(accessed), site_routes=len(lines), owner_additions=len(needed), takes=len(rules["lease"]),
        returns=len(leases) - len(rules["lease"]))
