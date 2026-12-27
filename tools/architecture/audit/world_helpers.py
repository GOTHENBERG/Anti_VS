"""Selected delegated effects missing from the first, lexical phase routing.

Follow explicit edges, not an arbitrary path through the call graph. All
coordinates are resolved on rustc sites or on the independent syn trace.
"""
from collections import defaultdict
from collect_world import require
from phase_masks import directions, resource_for
from world_effects import Routes, ordinary, transfer_events

SYS = "src/ecs/systems/"
BOSS = SYS + "boss_ai.rs"
COOP = SYS + "coop.rs"
WORLD = "src/ecs/world.rs"
INVENTORY = "src/ecs/components/inventory.rs"
BONUS = "ecs::systems::coop::apply_level_up_bonus"
PENDING = "ecs::systems::coop::apply_pending_level_ups_with_presentation"
CHOICE = "ecs::systems::boss_ai::apply_perk_choice_with_presentation"
ANNOUNCE = "ecs::systems::boss_ai::record_perk_announcement"
GRANT = "ecs::world::World::grant_shared_boss_xp"


def delegated(paths, normal, phase, rule, entry, proof):
    """Yield (typed or syntax source, line, column, lane, direction, path)."""
    start = entry["at"]

    def step(chain, place="*"):
        body = None
        for loc in chain:
            calls = [s for s in paths.at[loc] if (body is None or s.body == body) and
                     s.place == (place if loc == chain[-1] else "*") and
                     s.mode == "borrow-mut" and s.call and s.call != "<indirect>"]
            require(len(calls) == 1, f"ambiguous delegate {phase} {loc}")
            body = calls[0].call
        return body

    def typed(s, lane, mode, chain):
        return "hir", s.file, s.line, s.column, lane, mode, ">".join(chain)

    def syntax(category, name, file, lane, mode, chain):
        (line, column), = proof[category][name]
        return "syn", file, line, column, lane, mode, ">".join(chain)

    def bonus(chain):
        require(step(chain, "~bosses[]") == BONUS, f"expected BossMut bonus {phase}")
        for label, lane, mode in [("alive", "bh", "R"), ("max", "bh", "RW"),
                                  ("current", "bh", "RW"), ("armor", "br", "RW")]:
            yield syntax("level_bonus", label, COOP, lane, mode, chain)

    for loc in rule.get("alloc", []):
        chain = [start, loc]
        body = step(chain)
        require(body == "ecs::world::World::alloc_id", f"expected allocator {phase}")
        for line, mode in ((777, "read"), (778, "rmw")):
            s, = [s for s in paths.at[f"{WORLD}:{line}"] if s.body == body and
                  s.place == "next_entity_id" and s.mode == mode]
            yield typed(s, "id", directions(s), chain)
    if "reward" in rule:
        chain = [start, *rule["reward"]]
        body = step(chain)
        require(body == "ecs::world::World::assign_drop_ids", f"expected reward counter {phase}")
        for line, mode in ((767, "read"), (768, "rmw"), (770, "read"), (771, "rmw")):
            s, = [s for s in paths.at[f"{WORLD}:{line}"] if s.body == body and
                  s.place == "next_reward_gem_id" and s.mode == mode]
            yield typed(s, "id", directions(s), chain)

    if "shared_xp" in rule:
        chain = [start, rule["shared_xp"]]
        require(step(chain) == GRANT, f"expected shared XP {phase}")
        (line, _), = proof["shared_xp"]["loop"]
        require(any(s.body == GRANT and s.place == "bosses" and s.mode == "borrow-mut" and
                    s.call == "ecs::bosses::BossTable::iter_mut" for s in paths.at[f"{WORLD}:{line}"]),
                "missing XP table borrow")
        # The table borrow is not a store. The syn trace verifies the filter,
        # the nested sum into the pending count and all four inventory stores.
        yield syntax("shared_xp", "pending", WORLD, "bo", "RW", chain)
        for label in ("add", "subtract", "level", "threshold"):
            yield syntax("shared_xp", label, INVENTORY, "bi", "RW", [*chain, f"{WORLD}:582"])

    if "choice_bonus" in rule:
        yield from bonus([start, rule["choice_bonus"]])
    if "pending" not in rule and "relic" not in rule:
        return

    bodies = {}
    if "pending" in rule:
        pending = [start, *rule["pending"]]
        require(step(pending) == PENDING, f"expected pending levels {phase}")
        bodies[PENDING] = pending
        for line, _ in proof["level_bonus"]["pending_calls"]:
            yield from bonus([*pending, f"{COOP}:{line}"])
        choice = [*pending, f"{COOP}:60"]
        # Regular level choices and relic choices have different generators.
        # A level can also select the same stat effect, via the model scorer.
        model = [*pending, f"{COOP}:72"]
        handler = step(model)
        require(step([*model, f"{BOSS}:500"]) == CHOICE, "missing ordinary perk delegation")
        s, = [s for s in paths.at[f"{BOSS}:481"] if s.body == handler and s.place == "boss_model" and
              s.mode == "borrow" and s.call == "std::clone::Clone::clone"]
        yield typed(s, "model", "R", model)
    else:
        choice = [start, *rule["relic"]]
    require(step(choice) == CHOICE, f"expected perk choice {phase}")
    bodies[CHOICE] = choice
    # The relic generator can return UpgradePassive or LimitBreak. Never
    # use EvolveWeapon's announcement at :704 as a relic witness.
    notice = [*choice, f"{BOSS}:821"]
    require(step(notice) == ANNOUNCE, f"missing passive announcement {phase}")
    bodies[ANNOUNCE] = notice
    for s in sorted(normal):
        if s.body in bodies and directions(s):
            require(not s.expanded and s.file in paths.sources, f"unreviewed perk {s}")
            yield typed(s, resource_for(s), directions(s), bodies[s.body])


def verify_helpers(sites, phases, resources, profiles, rules, proof):
    normal = ordinary(sites, profiles)
    routes = Routes(normal, sites, rules)
    rows = []
    needed = set()
    for phase, rule in rules["delegate"].items():
        entry = rules["phase"].get(phase) or {"at": rule["at"]}
        base = phases[phase]
        require(entry.get("anchor", entry["at"]) in base["source_refs"], f"delegate anchor {phase}")
        missing = defaultdict(set)
        for kind, source, line, column, lane, direction, via in delegated(routes, normal, phase, rule, entry, proof):
            ds = resources[lane]["dataset"]
            if ds not in base["resources"] and phase not in rules["join"].get(ds, []):
                needed.add((phase, ds))
            if phase == "P7.command.entryperk":
                version = {"bh": "authority.boss.hp", "br": "authority.boss.status"}[lane]
            else:
                epoch = "after_combat" if phase.startswith("P1.combat.") and lane not in {"bin", "bid", "model"} else "now"
                version = lane + "@" + epoch
            for code, flag in (("R", "reads"), ("W", "writes")):
                if code in direction and version not in base[flag] and version not in entry.get(flag, []):
                    missing[flag].add(version)
            rows.append((phase, kind, source, line, column, version, direction, ds, via))
        for flag in ("reads", "writes"):
            require(sorted(missing[flag]) == sorted(rule.get(flag, [])), f"wrong {flag} delta {phase}: {missing[flag]}")
    expected = [(p, ds) for ds, ids in rules["delegate_join"].items() for p in ids]
    require(sorted(needed) == sorted(expected), f"delegate owners {needed ^ set(expected)}")
    counts = dict(phase_scopes=len(rules["delegate"]), site_routes=len(rows), owner_additions=len(needed))
    for s, period in transfer_events(normal, rules["lease"]).items():
        rows.append(("transfer", "hir", s.file, s.line, s.column, s.place, directions(s), "-", period))
    header = "scope evidence source line column lane direction dataset via_or_lease"
    report = ["\t".join(header.split())] + ["\t".join(map(str, row)) for row in sorted(rows)]
    return "\n".join(report) + "\n", counts
