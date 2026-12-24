"""S01.3: verified current-epoch effects for eight exact phase entries.

Only direct, typed ordinary World call edges from the existing reviewed rules
and primitive/Vec2/PlayerId columns. It never labels a mutable borrow as a
write, never uses coincident source lines at the terminal site, never infers
an edition, and never closes transitive/closure receivers. No registry edits.
"""
from collections import Counter, defaultdict
import csv
from io import StringIO
import re

from collect_world import ROOT, SIM, require
from phase_masks import directions, resource_for

# Explicit physical resources. Nested fields (Health/Inventory), Bool proxy
# structures and arbitrary pointer/view results are not a fallback category.
FAMILIES = {
    "bid": ("bosses", "BossTable", "id"),
    "bp": ("bosses", "BossTable", "boss_pos boss_vel boss_facing boss_still_time"),
    "bt": ("bosses", "BossTable", "boss_dash_cooldown boss_invulnerable_timer boss_poison_timer boss_poison_dps"),
    "bdt": ("bosses", "BossTable", "boss_damage_taken_timer"),
    "bai": ("bosses", "BossTable",
            "boss_policy_think_ticks boss_policy_has_cached_action boss_policy_move_dir "
            "boss_policy_move_mag boss_policy_rest boss_policy_dash boss_policy_dash_dir"),
    "mi": ("mobs", "MobTable", "id tier is_hero owner_hero_id"),
    "mv": ("mobs", "MobTable", "pos knockback_vel speed radius"),
    "st": ("structures", "StructureTable", "id pos radius structure_type pulse_timer spawn_timer "
            "lifetime max_lifetime is_active state_timer"),
    "pools": ("black_holes", "BlackHoleTable", "duration is_active center_pos radius "
              "orbit_angle orbit_speed orbit_dist spin_angle"),
    "g": ("gems", "GemTable", "pos xp_value is_magnet"),
}
VALUE_TYPES = {"bool", "u8", "u32", "usize", "f32", "Vec2", "PlayerId", "Option<usize>"}
PLACE = re.compile(r"^~?(?P<root>[a-z_]+)(?P<row>\[\])?\.(?P<field>[a-z_][a-z_0-9]*)(?P<slot>\[\])?$")
ENTRY_CFG = {
    "P1.dec.ai": "ai_branch", "P1.dec.player": "player_branch",
    "P1.skills.heroes": "stock_and_diagnostic", "P1.skills.holes": "stock_and_diagnostic",
    "P1.skills.meditate": "stock_and_diagnostic", "P1.skills.personal": "stock_and_diagnostic",
    "P1.skills.ranged": "stock_and_diagnostic", "P1.skills.structures": "stock_and_diagnostic",
}
# Fields of named generated rows are valid evidence only when their
# accessor implementation and the owner's reviewed declarations agree.
ALIAS_SOURCES = {
    "src/ecs/table.rs", "src/ecs/black_holes.rs", "src/ecs/structures.rs",
    "src/ecs/bosses.rs", "src/ecs/mobs.rs",
}
CURRENT = "now"
NAME = "world-phase-now.tsv"
DOCS = ROOT / "docs/architecture"


def physical(data, resources):
    by_table = {r["storage_type"]: r for r in data["physical_storage"]}
    approved = {}
    for short,(root, table, cols) in FAMILIES.items():
        spec = resources[short]
        row = by_table[table]
        require(spec["dataset"]==row["current_family"], f"owner drift {short}")
        require(spec["owner"] == table or (short, spec["owner"]) == ("pools", "World.pool_and_hole_tables"),
                f"storage drift {short}")
        parsed = dict(tuple("".join(v.split()).split(":",1)) for v in row["column_root_types"])
        for col in cols.split():
            require(parsed[col] in VALUE_TYPES, f"review compound column {table}::{col}")
            require((root,col) not in approved, f"ambiguous column {root}.{col}")
            approved[root,col]=(short, parsed[col])
    return approved


def seed_entries(sites, phases, rules, all_profiles):
    """Select the *one* resolved typed World call at each verified phase entry."""
    seeds={}
    for phase, spec in rules["phase"].items():
        if phase not in ENTRY_CFG:
            continue
        loc = spec["at"]
        path, raw=loc.rsplit(":",1)
        require(path in rules["sources"], f"unpinned phase entry {phase}")
        base=phases[phase]
        require(base["cfg"] == ENTRY_CFG[phase], f"phase entry cfg changed: {phase}")
        require(spec.get("anchor",loc) in base["source_refs"], f"detached phase entry {phase}")
        calls=[s for s,t in sites.items() if s.file==path and s.line==int(raw) and s.target==SIM and
               s.place=="*" and s.mode=="borrow-mut" and s.call and s.call!="<indirect>" and not s.expanded and
               {tag for tag in t if tag.isupper()}==all_profiles]
        require(len(calls)==1, f"ambiguous phase entry {phase}: {loc}")
        seeds[phase]=calls[0]
    return seeds


def exact_masks(node, short, direction):
    """Require the only declared era for this resource+direction to be @now."""
    masks=[]
    for code,k in (("R","reads"),("W","writes")):
        if code in direction:
            choices=[m for m in node[k] if m.partition("@")[0]==short]
            if choices!=[f"{short}@{CURRENT}"]:
                return None
            masks.append(choices[0])
        else:
            masks.append("-")
    return tuple(masks)


def promote(sites, pending, phases, resources, data, records, rules, all_profiles, *, complete_entries=False):
    columns=physical(data,resources)
    seed = seed_entries(sites, phases, rules, all_profiles)
    if complete_entries:
        require(set(seed) == set(ENTRY_CFG), "missing reviewed current-epoch phase entry")
    # This R5c ledger may merge differently numbered closures. We never
    # promote from its normalized identity into a different HIR body.
    allowed=defaultdict(set)
    for mask, group in records.items():
        phase,short,_,dataset,direction,status,source=mask
        if phase in seed and status=="present" and short in resources:
            require(dataset==resources[short]["dataset"], f"candidate owner drift {mask}")
            for s in group:
                allowed[s].add((phase,short,dataset,direction))
    results = []
    for s, note in sorted(pending.items()):
        if note!="mask-only" or s.target!=SIM or s.expanded or "::{closure#" in s.body or s.file not in rules["sources"]:
            continue
        if {t for t in sites[s] if t.isupper()}!=all_profiles or s.mode not in {"read","write","rmw"}:
            continue
        m=PLACE.fullmatch(s.place)
        if not m or bool(m["row"])==bool(m["slot"]):
            continue
        exact=columns.get((m["root"],m["field"]))
        if exact is None:
            continue
        column, ty=exact
        if resource_for(s)!=column:
            continue
        for phase, short, dataset, direction in sorted(allowed[s]):
            if short!=column or direction!=directions(s) or seed[phase].call!=s.body:
                continue
            if dataset not in phases[phase]["resources"]:
                continue
            masks=exact_masks(phases[phase],short,direction)
            if masks is None:
                continue
            call=seed[phase]
            results.append((s,phase, dataset,direction, masks, (call.file,call.line,call.column),ty))
    return results


def render(rows):
    output = StringIO(newline="")
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow([*rows[0][0]._fields, "phase", "dataset", "direction",
                     "read_mask", "write_mask", "typed_via", "column_type"])
    writer.writerows([*site, phase, dataset, direction, *masks,
                      ":".join(map(str, call)), ty]
                     for site, phase, dataset, direction, masks, call, ty in rows)
    return output.getvalue()


def verify_phase_now(sites, pending, phases, resources, data, records, rules, all_profiles, out):
    # rules must be the return value of read_registry() for this checkout.
    # A typed row alias cannot attest that the macro mapped same-type fields correctly.
    require(ALIAS_SOURCES <= rules["sources"].keys(), "missing reviewed row-alias implementation")
    rows = promote(sites, pending, phases, resources, data, records, rules, all_profiles,
                   complete_entries=True)
    sites_with_credit = {row[0] for row in rows}
    require(rows and len(sites_with_credit) == len(rows), "empty or ambiguous current-epoch effects")
    expected, dest = DOCS / NAME, out / NAME
    approved = expected.read_text(encoding="utf-8")
    require(not dest.is_symlink() and (not dest.exists() or not dest.samefile(expected)),
            "approved current-epoch report cannot be an output")
    text = render(rows)
    dest.write_text(text, encoding="utf-8", newline="\n")
    require(text == approved, f"current-epoch effect drift: review {dest}")
    stats = dict(sites=len(rows), phases=len({row[1] for row in rows}),
                 directions=Counter(row[3] for row in rows),
                 aliased=sum(row[0].place.startswith("~") for row in rows))
    return rows, stats
