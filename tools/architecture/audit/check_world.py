"""S01.3. Compare a fresh rustc pass with the World inventory and both TOMLs."""
from collections import Counter, defaultdict
import difflib
from hashlib import sha256
import json
from pathlib import Path
import sys
import tomllib
from typing import NamedTuple

from collect_world import SIM, ROOT, LINUX, WIN, collect, profiles, relative, require
from phase_masks import compare_masks
from world_effects import read_registry, verify_effects
from world_helpers import verify_helpers
from world_spatial import verify_spatial

DOCS = ROOT / "docs/architecture"
INVENTORY = DOCS / "world-access.txt"
# Primary containers only. Nested columns can have a more specific owner.
CONTAINERS = {
    "kernel.boss.roster": "bosses",
    "kernel.world.identity-and-contributors": (
        "obelisk_contributors structure_contributors used_gem_ids next_reward_gem_id "
        "next_entity_id total_damage_dealt_to_boss"),
    "kernel.core.time-and-random": "simulation_tick game_time match_rules simulation_rng",
    "kernel.spatial-grid": "spatial_grid",
    "kernel.crowd-grid": "crowd_grid",
    "kernel.world.tick-scratch": "scratch",
    "kernel.world.lightning": "lightning_arcs",
    "kernel.mobs": "mobs",
    "kernel.projectiles": "projectiles",
    "kernel.gems": "gems",
    "kernel.structures": "structures",
    "kernel.pools-and-holes": "acid_pools black_holes",
    "kernel.director": "directors",
    "sim.combat.damage_fifo": "damage_queue",
    "kernel.coop.soul-link-and-revive": "soul_link_tension",
    "ai.weights": "boss_model",
    "kernel.world.scope": (
        "boss_altars_destroyed_total boss_obelisks_deactivated_total obelisk_cycle_timer "
        "is_headless is_network_paused pause_initiator"),
}
OWNERS = {f: dataset for dataset, fields in CONTAINERS.items() for f in fields.split()}
TAGS = {name: f"N{i:02}" for i, (name, _) in enumerate(profiles())}
WINDOWS_TEST = (SIM, "src/ai/simulation.rs",
                "ai::simulation::tests::coop_digest_oracle_for_fitness_v12::{closure#1}")


class Site(NamedTuple):
    target: str
    file: str
    body: str
    line: int
    column: int
    expanded: bool
    mode: str
    place: str
    call: str

    def root(self):
        return self.place.removeprefix("~").split(".")[0].removesuffix("[]")


def read_sites(out, units):
    # Keep test and normal instances distinct in the mask. Never double-count
    # a site just because multiple profiles compile it.
    sites = defaultdict(set)
    for unit in units:
        key = unit["key"]
        tag = TAGS[unit["profile"]]
        if key["test"]:
            tag = tag.lower()
        files = set(unit["files"])
        path = out / (unit["ident"] + ".tsv")
        with path.open(encoding="utf-8") as f:
            for line in f:
                src, n, c, body, expanded, mode, place, call = line.rstrip("\n").split("\t")
                src = relative(src)
                require(src in files and expanded in ("true", "false"), f"invalid span {src}:{n}")
                site = Site(key["target"], src, body, int(n), int(c), expanded == "true", mode, place, call)
                require(mode != "pattern-review", f"review destructuring {site}")
                require(site.root() in OWNERS or place == "*", f"unknown World path {site}")
                require(tag not in sites[site], f"ambiguous expanded site {site} in {tag}")
                sites[site].add(tag)
    for mode in ("init", "shape"):
        actual = Counter(s.place for s in sites if s.mode == mode)
        require(actual == Counter(OWNERS.keys()), f"World {mode} mismatch {actual}")
    return sites


def unique(rows, key):
    index = {row[key]: row for row in rows}
    require(len(index) == len(rows), f"duplicate {key} in registry")
    return index


def check_registry(data, registry):
    datasets = unique(data["datasets"], "id")
    phases = unique(registry["systems"], "id")
    resources = unique(registry["authority_resources"], "id")
    reverse = unique(registry["dataset_system_join"], "dataset")
    require(set(CONTAINERS) <= datasets.keys() == reverse.keys(), "World/registry dataset mismatch")
    forward = defaultdict(set)
    for system, row in phases.items():
        require(row["checkpoint"] == system.split(".")[0], f"checkpoint {system}")
        require(len(row["resources"]) == len(set(row["resources"])), f"duplicate owner {system}")
        for dataset in row["resources"]:
            forward[dataset].add(system)
    require(forward.keys() == datasets.keys(), "unregistered or unused dataset")
    for dataset, ids in forward.items():
        require(sorted(ids) == sorted(reverse[dataset]["systems"]), f"reverse join {dataset}")
    require(all(r["dataset"] in datasets for r in resources.values()), "unknown authority dataset")
    return phases, resources


def check_links(sites, phases, resources, observer_tags):
    """Check exact field, access mode, cfg, owner, mask and phase for named anchors."""
    linked = defaultdict(list)
    system_dir = "src/ecs/systems/"
    ordinary = "ordinary authority shared sim crate, no external/codec branch"

    def link(module, line, place, mode, phase, resource, read="", write="", call="", tags=None):
        file = {"world": "src/ecs/", "authority": "src/"}.get(module, system_dir) + module + ".rs"
        matches = [s for s in sites if s.target == SIM and s.file == file and s.line == line
                   and s.place == place and s.mode == mode and s.call == call and not s.expanded]
        require(len(matches) == 1, f"missing or ambiguous {file}:{line} {mode} {place} {call}")
        site = matches[0]
        expected = set(TAGS.values()) if tags is None else tags
        require(expected == {t for t in sites[site] if t.isupper()}, f"conditional access {site}")
        row = phases[phase]
        cfg = ordinary if phase.startswith("P7.") else (
            "living_combat" if phase.startswith("P1.combat.") else
            "ai_branch" if phase == "P1.dec.ai" else "stock_and_diagnostic")
        require(row["cfg"] == cfg and f"{file}:{line}" in row["source_refs"], f"anchor/cfg {phase}:{line}")
        dataset = resources[resource]["dataset"]
        expected = {"~bosses[].revive_progress": "kernel.coop.soul-link-and-revive",
                    "~bosses[].boss_inventory.astral_cloak_charges": "kernel.boss.inventory",
                    "~bosses[].boss_inventory.has_used_phylactery_revive": "kernel.boss.inventory",
                    "scratch.skills.nearby_mobs": "kernel.skills.scratch",
                    "scratch.combat": "sim.combat.scratch.profiles",
                    "scratch.damage_drains": "sim.combat.queued_damage_heal"}.get(place, OWNERS[site.root()])
        require(dataset == expected and dataset in row["resources"], f"owner {phase}:{place}")
        take = mode == "borrow-mut" and call == "std::mem::take"
        require((bool(read), bool(write)) ==
                (take or mode in ("rmw", "borrow", "read"), take or mode in ("rmw", "write")),
                f"direction {phase}:{place}")
        for field, value in (("reads", read), ("writes", write)):
            if value:
                require(row[field].count(value) == 1, f"{phase} {field} {value}")
                if phase.startswith("P1."):
                    require(value.split("@")[0] == resource, f"wrong resource {value}")
        linked[site].append(phase)

    link("tick", 68, "simulation_tick", "read", "P1.entry.gate", "clock", "clock@prior")
    link("tick", 68, "match_rules", "read", "P1.entry.gate", "rules", "rules@prior",
         call="core::time::MatchRules::cap_ticks")
    link("tick", 87, "is_network_paused", "read", "P1.entry.gate", "pause", "pause@command")
    link("tick", 98, "is_network_paused", "read", "P1.entry.gate", "pause", "pause@command", tags=observer_tags)
    link("tick", 116, "game_time", "write", "P1.dec.clock", "clock", write="clock@now")
    link("world", 648, "simulation_rng", "read", "P1.rng.lease", "pcg", "pcg@entry_stored",
         call="core::random::with_game_rng")
    link("world", 649, "simulation_rng", "write", "P1.rng.commit", "pcg", write="pcg@committed")
    for line, field in ((480, "max"), (481, "current")):
        link("world", line, "~structures[].health." + field, "rmw", "P7.command.join", "st",
             "authority.structure.obelisk_hp", "authority.structure.hp")
    for line, field in ((20, "is_network_paused"), (21, "pause_initiator")):
        link("authority", line, field, "write", "P7.command.pause", "pause", write="authority.pause")
    for field in ("structure_type", "health"):
        link("director", 35, f"structures.{field}", "borrow", "P1.dec.upkeep", "st", "st@command",
             call="core::slice::<impl [T]>::iter")
    link("boss_ai", 39, "bosses.boss_policy_think_ticks[]", "rmw", "P1.dec.ai", "bai", "bai@now", "bai@now")
    link("boss_ai", 41, "bosses.boss_policy_think_ticks[]", "read", "P1.dec.ai", "bai", "bai@now")
    for line, field, resource, mask in ((764, "boss_health[].max", "bh", "authority.boss.hp"),
                                        (768, "boss_resistances[].flat_armor", "br", "authority.boss.status")):
        link("boss_ai", line, "bosses." + field, "rmw", "P7.command.perk_effects", resource, mask, mask)
    link("meditation", 16, "bosses.boss_damage_taken_timer[]", "write", "P1.skills.meditate", "bdt",
         write="bdt@now")
    link("skills", 1649, "scratch.skills.nearby_mobs", "write", "P7.skills.weapon_scratch", "ss",
         write="authority.skill_scratch")
    link("coop", 227, "soul_link_tension", "write", "P7.skills.link", "link", write="authority.link_tension")
    link("movement", 359, "~projectiles.prev_pos[]", "write", "P1.move.projectile", "pr", write="pr@after_move")
    link("movement", 409, "bosses.boss_poison_timer[]", "read", "P1.move.primary", "bt", "bt@now")
    link("movement", 409, "bosses.boss_poison_timer[]", "write", "P1.move.primary", "bt", write="bt@after_move")
    for line in (411, 434):
        link("movement", line, "total_damage_dealt_to_boss", "rmw", "P1.move.primary", "total",
             "total@now", "total@after_move")
    motion = "authority.boss.motion"
    link("movement", 442, "bosses.boss_pos[]", "write", "P7.movement.primary_hazards", "bp", write=motion)
    link("movement", 447, "bosses.boss_vel[]", "rmw", "P7.movement.primary_hazards", "bp", motion, motion)
    link("coop", 444, "~bosses[].boss_health", "borrow", "P1.move.env", "bh", "bh@after_move",
         call="ecs::components::combat::Health::is_alive")
    link("coop", 445, "~bosses[].boss_poison_timer", "read", "P1.move.env", "bt", "bt@after_move")
    for field in ("pos", "radius"):
        link("coop", 463, f"~structures.{field}[]", "read", "P1.move.env", "st", "st@now",
             call="ecs::systems::arena::separate")
    for line in (447, 459):
        for phase, mask in (("P1.move.env", "total@after_move"),
                            ("P7.movement.coop_hazards", "authority.boss.damage_total")):
            link("coop", line, "total_damage_dealt_to_boss", "rmw", phase, "total", mask, mask)
    for line, phase in ((412, "P7.combat.same_count_gate"), (440, "P7.combat.return_scratch")):
        link("combat", line, "spatial_grid", "borrow", phase, "grid", "authority.grid",
             call="core::spatial_grid::SpatialGrid::len")
        link("combat", line, "mobs", "borrow", phase, "mi", "authority.mob.membership",
             call="ecs::mobs::MobTable::len")
    link("combat", 420, "directors", "borrow", "P1.combat.init", "dp", "dp@now",
         call="ecs::directors::DirectorTable::first")
    link("combat", 448, "scratch.combat", "write", "P1.combat.finish", "cs", write="cs@combat")
    link("combat", 737, "scratch.damage_drains", "write", "P1.combat.fifo", "drain", write="drain@after_combat")
    link("combat", 739, "damage_queue", "write", "P7.combat.fifo", "fifo", write="authority.damage_fifo")
    link("combat", 403, "total_damage_dealt_to_boss", "rmw", "P7.combat.fifo", "total",
         "authority.boss.damage_total", "authority.boss.damage_total")
    link("combat", 376, "~bosses[].boss_inventory.astral_cloak_charges", "rmw", "P1.combat.mob",
         "bi", "bi@after_combat", "bi@after_combat")
    for line, field in ((310, "boss_poison_timer"), (311, "boss_poison_dps")):
        link("combat", line, "~bosses[]." + field, "write", "P7.combat.director_projectiles",
             "bt", write="authority.boss.status")
    for line, place, resource in ((677, "damage_queue", "fifo"), (678, "scratch.damage_drains", "drain")):
        link("combat", line, place, "borrow-mut", "P1.combat.fifo", resource,
             resource + "@queued", resource + "@after_combat", "std::mem::take")
    for line, col in ((823, "pierce"), (824, "lifetime"), (846, "owner_boss_id"),
                      (850, "damage"), (853, "source_weapon")):
        link("combat", line, f"~projectiles.{col}[]", "read", "P1.combat.projectiles", "pr", "pr@after_move")
    link("combat", 961, "~mobs[].knockback_vel", "rmw", "P1.combat.projectiles", "mv",
         "mv@after_combat", "mv@after_combat")
    link("combat", 1146, "~mobs[].knockback_vel", "rmw", "P1.combat.chain", "mv",
         "mv@after_combat", "mv@after_combat")
    link("combat", 1549, "~bosses[].boss_inventory.has_used_phylactery_revive", "write",
         "P7.combat.phylactery", "bi", write="authority.boss.inventory")
    # The decrement at :855 has no precise matching read mask. It belongs
    # in the separate review below, not under the broader "mobility" mask.
    for line, col in ((857, "homing_strength"), (1032, "lifetime"), (1033, "pierce")):
        phase = "P7.combat.boss_projectiles" if line < 1000 else "P7.combat.director_projectiles"
        link("combat", line, f"~projectiles.{col}[]", "write", phase, "pr", write="authority.proj.contact_budget")
    for line, mode in ((1193, "rmw"), (1194, "read"), (1195, "write")):
        mask = "authority.proj.lifetime"
        link("combat", line, "~projectiles.lifetime[]", mode, "P7.combat.expiry", "pr",
             mask if mode != "write" else "", mask if mode != "read" else "")
    for line, mode in ((494, "write"), (499, "rmw")):
        link("coop", line, "~bosses[].revive_progress", mode, "P7.revive.revive_progress", "rev",
             "authority.boss.revive" if mode == "rmw" else "", "authority.boss.revive")
    link("coop", 501, "~bosses[].boss_health.max", "read", "P1.rev.commit", "bh", "bh@after_combat")
    link("coop", 501, "~bosses[].boss_health.current", "write", "P1.rev.commit", "bh", write="bh@after_revive")
    return linked


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def inventory(sites, linked, graph, contracts=None):
    # Preserve the active profiles and exact coordinates, including calls in
    # macros. A change to a different cfg with the same site count must fail.
    masks = sorted({tuple(sorted(tags)) for tags in sites.values()})
    codes = {mask: f"C{i:02}" for i, mask in enumerate(masks)}
    lines = [f"# cfg sha256 {digest(graph)}", f"# contracts sha256 {digest(contracts)}",
             "# N=normal n=test ! = expansion ~ = local alias * = whole World",
             "# trailing bits = audit12, allocation-profile, sensor-ablation"]
    lines.extend(f"# {TAGS[name]} {name} {' '.join(flags)}".rstrip() for name, flags in profiles())
    lines.extend(f"# {code} {' '.join(mask)}" for mask, code in codes.items())
    lines.append("# line:column  cfg  mode  place  [callee]  [@registered phases]")
    prev = None
    for s in sorted(sites):
        group = s[:3]
        if group != prev:
            prefix = "windows-msvc " if group == WINDOWS_TEST else ""
            lines.append("\n[" + prefix + " ".join(group) + "]")
            prev = group
        tags = codes[tuple(sorted(sites[s]))]
        row = [f"{s.line}:{s.column}" + ("!" if s.expanded else ""), tags, s.mode, s.place]
        if s.call:
            row.append(s.call)
        row.extend("@" + phase for phase in linked.get(s, []))
        lines.append(" ".join(row))
    return "\n".join(lines) + "\n"


def compare_review(name, expected, actual, out):
    if expected != actual:
        diff = difflib.unified_diff(expected.splitlines(), actual.splitlines(), lineterm="")
        from itertools import islice
        print("\n".join(islice(diff, 60)), file=sys.stderr)
        raise ValueError(f"World, mask or cfg drift, review {out / name}")


def reconcile(out):
    from indirect_world import check_indirect
    from world_functions import verify_functions
    from world_structural import verify_structural
    from world_types import verify_types

    units = json.loads((out / "units.json").read_bytes())
    graph = json.loads((out / "cfg.json").read_bytes())
    require({u["profile"] for u in units} == set(TAGS), "incomplete profile matrix")
    sites = read_sites(out, units)
    data, registry = [tomllib.loads((DOCS / name).read_text(encoding="utf-8"))
                      for name in ("data.toml", "systems.toml")]
    phases, resources = check_registry(data, registry)
    require(sha256((DOCS / "data.toml").read_bytes()).hexdigest() == registry["data_catalog_sha256"],
            "data.toml differs from the systems registry")
    counts = registry["coverage_counts"]
    require(len(phases) == counts["systems"] and len(data["datasets"]) == counts["datasets_linked"] and
            sum(len(row["source_refs"]) for row in phases.values()) == counts["anchored_references"],
            "stale registry counts")
    observer_tags = {TAGS[u["profile"]] for u in units if u["key"]["target"] == SIM and
                     not u["key"]["test"] and "state-observer" in u["key"]["features"]}
    linked = check_links(sites, phases, resources, observer_tags)
    records = defaultdict(list)
    masks, compared = compare_masks(sites, phases, resources, OWNERS,
                                    record_site=lambda key, site: records[key].append(site))
    (out / "world-masks.tsv").write_text(masks, encoding="utf-8", newline="\n")
    statuses = Counter(line.split("\t")[5] for line in masks.splitlines()[1:])
    views = json.loads((out / "indirect-views.json").read_bytes())
    rules = read_registry()
    effects, reviewed = verify_effects(sites, records, phases, resources, OWNERS, registry["editions"],
                                       set(TAGS.values()), rules, data, views["world_fields"])
    (out / "world-effects.tsv").write_text(effects, encoding="utf-8", newline="\n")
    require(reviewed["groups"] == statuses.total() - statuses["present"], "unreviewed mask groups")
    indirect = check_indirect(sites, phases, resources, out, data=data)
    helpers, delegated = verify_helpers(sites, phases, resources, set(TAGS.values()), rules, views)
    (out / "world-helpers.tsv").write_text(helpers, encoding="utf-8", newline="\n")
    structural, writers = verify_structural(sites, phases, OWNERS, data, out, units, TAGS, registry=registry, rules=rules)
    spatial = verify_spatial(sites, phases, resources, OWNERS, set(TAGS.values()), out, registry["editions"])
    functions, phase_now, supplemental = verify_functions(
        sites, phases, resources, OWNERS, data, linked, records, out, WINDOWS_TEST, writers, spatial,
        rules=rules, tags=TAGS, registry=registry)
    types = verify_types(data, graph, out)
    contracts = {k: {field: r[field] for field in ("cfg", "reads", "writes", "resources", "source_refs")}
                 for k, r in phases.items()}
    text = inventory(sites, linked, graph, [OWNERS, resources, contracts])
    (out / "world-access.txt").write_text(text, encoding="utf-8", newline="\n")
    refs = defaultdict(set)
    for phase, row in phases.items():
        for ref in row["source_refs"]:
            refs[ref].add(phase)
    # Same-line candidates are discovery only. A line can belong to several
    # phases and a phase can delegate work to another function.
    with (out / "phase-review.tsv").open("w", encoding="utf-8", newline="\n") as f:
        print(*Site._fields, "profiles", "linked", "candidate_phases", sep="\t", file=f)
        for site in sorted(sites):
            ids = refs[f"{site.file}:{site.line}"]
            print(*site, ",".join(sorted(sites[site])), ",".join(linked.get(site, [])),
                  ",".join(sorted(ids)), sep="\t", file=f)
    summary = dict(units=len(units), sites=len(sites), bodies=len({s[:3] for s in sites}),
                   unique_cfg=len({digest(u["key"]) for u in units}),
                   test_only=sum(all(t.islower() for t in ts) for ts in sites.values()),
                   files=len({s.file for s in sites}), expanded=sum(s.expanded for s in sites),
                   mask_sites=compared, mask_groups=statuses, effects=reviewed, indirect=indirect,
                    delegated=delegated, functions=functions, structural=structural,
                   phase_now=phase_now, supplemental=supplemental, types=types, complete=False,
                   fields=len(OWNERS), aliases=sum(s.place.startswith("~") for s in sites),
                   modes=Counter(s.mode for s in sites), linked_sites=len(linked),
                   phase_links=sum(map(len, linked.values())), phases=len(phases),
                   dataset_links=sum(len(r["resources"]) for r in phases.values()))
    (out / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, sort_keys=True))
    expected = INVENTORY.read_text(encoding="utf-8")
    triple, = {u["key"]["triple"] for u in units}
    if triple == LINUX:
        sections = expected.split("\n\n")
        prefix = "[windows-msvc " + " ".join(WINDOWS_TEST) + "]\n"
        require(sum(group.startswith(prefix) for group in sections) == 1, "Windows oracle section")
        expected = "\n\n".join(group for group in sections if not group.startswith(prefix))
    compare_review(INVENTORY.name, expected, text, out)
    compare_review("world-masks.tsv", (DOCS / "world-masks.tsv").read_text(encoding="utf-8"), masks, out)
    compare_review("world-effects.tsv", (DOCS / "world-effects.tsv").read_text(encoding="utf-8"), effects, out)
    compare_review("world-helpers.tsv", (DOCS / "world-helpers.tsv").read_text(encoding="utf-8"), helpers, out)
    print(f"Matched snapshots. Verified {reviewed['phase_groups']} supplemental phase groups and "
          f"{reviewed['standalone_groups']} standalone API groups. Not whole-program acceptance.")


if __name__ == "__main__":
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", required=True, type=Path)
    cli.add_argument("--target-dir", required=True, type=Path)
    cli.add_argument("--target", choices=[WIN, LINUX])
    cli.add_argument("-j", type=int, default=3)
    args = cli.parse_args()
    require(Path.cwd().resolve() == ROOT, "run from checkout root")
    collect(args.out, args.target_dir, args.target, args.j)
    reconcile(args.out)
