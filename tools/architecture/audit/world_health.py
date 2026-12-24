"""S01.3: typed Combat -> Health may-effects on a reviewed source revision.

Scope is exactly the 27 existing ordinary rustc World borrows, not every Health
method call (e.g. radial hits through a detached table are not in that set).
A syntax pin fixes the meaning of each resolved callee, row producer and branch;
typed call edges and phase/dataset joins are checked separately. No runtime,
dominance, or general alias-analysis claim. This module never writes a registry.
"""
from collections import Counter, defaultdict
from hashlib import sha256
from typing import NamedTuple

from collect_world import SIM, require

COMBAT = "src/ecs/systems/combat.rs"
COOP = "src/ecs/systems/coop.rs"
LEAF = "src/ecs/components/combat.rs"
MOBS = "src/ecs/mobs.rs"
MAIN = "ecs::systems::combat::"
C = "ecs::systems::coop::"
HEALTH = "ecs::components::combat::Health::"
UPDATE = MAIN + "update_combat_with_presentation"
ROUTE = C + "update_all_boss_combat_with_presentation"
P1, P7 = "P1.combat.", "P7.combat."
P7_CFG = "ordinary authority shared sim crate, no external/codec branch"
SOURCES = {
    COMBAT: "549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    LEAF: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    MOBS: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    "src/ecs/structures.rs": "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
    "src/ecs/bosses.rs": "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    "src/ecs/table.rs": "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
}
# Attributions are two distinct rustc borrows at one call, never two hits.
ALIVE, DAMAGE, HIT, HEAL = "is_alive", "take_damage", "take_attributed_damage", "heal"
# P1 label -> World delegate, P7 counterpart, required P7 witness.
# P7 Director projectile drain is separate from the boss-shot branch below.
ENTRY = {
    "mob": (422, 40, "resolve_mob_contacts", "mob_contacts", 422),
    "structures": (423, 46, "resolve_structure_contacts", "structure_contacts", 423),
    "kamikaze": (424, 47, "resolve_kamikaze_explosions", "kamikaze", 424),
    "fifo": (426, 39, "apply_queued_damage", "fifo", 426),
    "projectiles": (427, 47, "resolve_projectile_contacts", "boss_projectiles", 829),
    "chain": (428, 41, "apply_chain_lightning", "chain", 428),
    "mortar": (429, 43, "apply_mortar_explosions", "mortar", 429),
    "mob_deaths": (433, 48, "collect_mob_deaths_and_drops", "mob_death", 433),
    "structure_deaths": (434, 56, "collect_structure_deaths_and_rewards", "structure_death", 434),
    "corpse": (436, 43, "apply_corpse_explosions", "corpse", 1466),
    "phylactery": (438, 44, "apply_phylactery_revives", "phylactery", 1544),
}

# line -> (receiver col, method, physical resource, entry, branch gate).
# Shared helpers have their own exact intermediate edge(s), below.
CASES = {
    297: (6, ALIVE, "bh", "fifo", "boss target; resolved slot or fallback"),
    368: (55, ALIVE, "bh", "shared", "finite positive amount and selected boss"),
    494: (21, DAMAGE, "mh", "mob", "touching; tier 5"),
    516: (21, ALIVE, "mh", "mob", "aura lane; current HP after any contact hit"),
    532: (31, HIT, "mh", "mob", "live aura target inside enabled radius"),
    605: (21, ALIVE, "st", "structures", "eligible structure; current aura lane"),
    615: (31, DAMAGE, "st", "structures", "live structure inside enabled aura radius"),
    669: (17, DAMAGE, "mh", "kamikaze", "staged blast; in range; not fire immune"),
    705: (35, HIT, "mh", "fifo", "DamageTarget::Mob; exact index+id resolution"),
    718: (35, DAMAGE, "st", "fifo", "first matching active damageable structure ID"),
    876: (43, HIT, "mh", "projectiles", "Boss projectile; accepted Mob contact"),
    1003: (43, DAMAGE, "st", "projectiles", "Boss projectile; accepted Structure contact"),
    1143: (21, HIT, "mh", "chain", "selected next target; successful get_mut"),
    1184: (17, HIT, "mh", "mortar", "selected live target inside queued blast"),
    1270: (40, ALIVE, "bh", "mob_deaths", "retirement callback; martyr level > 0"),
    1271: (21, HEAL, "bh", "mob_deaths", "retirement callback; level > 0 and alive"),
    1412: (24, ALIVE, "bh", "structure_deaths", "obelisk reward arm; selected actor"),
    1413: (25, HEAL, "bh", "structure_deaths", "obelisk arm; living actor"),
    1473: (17, HIT, "mh", "corpse", "surviving slot inside secondary blast"),
    1545: (13, ALIVE, "bh", "phylactery", "alive predicate before any passive test"),
    1647: (9, HEAL, "bh", "structure_deaths", "nonhuman; fallback when no relic choice"),
}
# Exact second argument binding to the same row, and exact owner expression.
PAIR = {
    532: (70, "mob", "dmg", "Some(profile.boss_id)"),
    705: (81, "mob", "actual_dmg", "packet.owner_boss_id"),
    876: (89, "mob", "actual_dmg", "owner_id"),
    1143: (67, "target_mob", "dmg", "event.owner_id"),
    1184: (56, "mob", "dmg", "owner_id"),
    1473: (56, "mob", "dmg", "owner_boss_id"),
}
# Delegate path after the common living gate. Each edge is a typed transfer
# of the same World; no blanket credit is awarded to the transfer itself.
HOPS = {
    (297, "fifo"): (689, 47, "boss_slot_is_invulnerable", "borrow"),
    (368, "mob"): (550, 49, "apply_damage_to_boss_slot", "borrow-mut"),
    (368, "kamikaze"): (650, 21, "apply_damage_to_boss_slot", "borrow-mut"),
    (368, "fifo"): (697, 61, "apply_damage_to_boss_slot", "borrow-mut"),
    (368, "projectiles"): (1073, 63, "apply_damage_to_boss_slot", "borrow-mut"),
    (1647, "structure_deaths"): (1424, 83, "grant_boss_relic_reward", "borrow-mut"),
}
RESOURCE = {
    "mh": ("mobs", "MobTable", "kernel.mobs", "kernel.mob.health-status-resistance", "health"),
    "bh": ("bosses", "BossTable", "kernel.boss.roster", "kernel.boss.roster", "boss_health"),
    "st": ("structures", "StructureTable", "kernel.structures", "kernel.structures", "health"),
}
ROWS = {297: (296, 24, "row"), 494: (490, 29, "row_mut"),
        516: (490, 29, "row_mut"), 532: (490, 29, "row_mut"),
        605: (603, 22, "row_mut"), 615: (603, 22, "row_mut"),
        669: (669, 23, "row_mut"), 705: (703, 37, "row_mut"),
        718: (716, 30, "row_mut"), 876: (861, 39, "row_mut"),
        1003: (993, 38, "row_mut"), 1143: (1130, 49, "get_mut"),
        1184: (1173, 33, "row_mut"), 1270: (1268, 27, "iter_mut"),
        1271: (1268, 27, "iter_mut"), 1412: (1410, 40, "row_mut"),
        1413: (1410, 40, "row_mut"), 1473: (1472, 33, "row_mut"),
        1545: (1544, 25, "iter_mut"), 1647: (1635, 24, "row_mut")}
ALIASES = {603: (590, 37), 716: (712, 45), 861: (817, 31),
           993: (818, 37), 1268: (1212, 33)}
# The cause of each HOLD is specific. One broader ingress mask (or a write
# to a different dataset) cannot be substituted for an unavailable epoch.
BLOCK = {
    494: "no mh write in P1.mob; no authority.mob.hp write in P7.mob_contacts",
    532: "no mh write in P1.mob; neither HP nor last-hit write in P7.mob_contacts",
    615: "no st write in P1.structures; P7 selected_state not explicit HP read",
    718: "both st@now and st@after_combat read masks; P7 selected_state not explicit HP read",
    1270: "closure#1 has no verified World transfer edge; no bh in P1.mob_deaths",
    1271: "closure#1 has no verified World transfer edge; no bh in P1.mob_deaths",
    1413: "P1.structure_deaths lacks bh write; P7 reward effect out of prefix scope",
    1647: "P1.structure_deaths lacks bh write; P7 reward effect out of prefix scope",
}

class Binding(NamedTuple):
    phase: str
    dataset: str
    effect: str
    read: str
    write: str
    path: str


def _check_source(src):
    for file, expected in SOURCES.items():
        require(sha256(src[file].encode("utf8")).hexdigest() == expected,
                f"Health implementation needs review: {file}")
    # Guards are also explicitly enumerated for human review of the pins.
    for file, checks in {
        LEAF: {32: "self.current > 0.0", 38: "if !self.is_alive() || !amount.is_finite() || amount <= 0.0 {",
               42: "self.current = (before - amount).max(0.0);", 53: "let applied = self.take_damage(amount);",
               54: "if applied > 0.0 && owner_boss_id.is_some() {", 55: "*last_hit_boss_id = owner_boss_id;",
               61: "self.current = (self.current + amount).min(self.max);"},
        MOBS: {499: "(slot < self.len()).then(|| self.row_mut(slot))",
               510: "health: &mut self.visible.health[slot],",
               527: "last_hit_boss_id: &mut self.simulation.last_hit_boss_id[slot],"},
        COOP: {374: "if world.any_boss_alive() {"},
        COMBAT: {702: "if let Some(slot) = world.mobs.resolve(index, id) {",
                 829: "if faction == Faction::Boss {", 860: "ProjectileTarget::Mob(idx) => {",
                 992: "ProjectileTarget::Structure(idx) => {",
                 1130: "if let Some(target_mob) = world.mobs.get_mut(idx) {",
                 1171: "&& visible.health()[idx].is_alive()",
                 1402: "crate::content::structures::STRUCTURE_OBELISK => {"}
    }.items():
        lines = src[file].splitlines()
        for n, value in checks.items():
            require(lines[n - 1].strip() == value, f"Health guard drift {file}:{n}")
    lines = src[COMBAT].splitlines()
    for n,(col,row,dmg,owner) in PAIR.items():
        suffix = lines[n-1][CASES[n][0]-1:]
        require(suffix == f"{row}.health.take_attributed_damage({dmg}, {row}.last_hit_boss_id, {owner});"
                and lines[n-1][col-1:].startswith(row+".last_hit_boss_id, "),
                f"Health same-row attribution changed {n}")

def _validate_contracts(data, registry, phases, resources):
    by_id = {d["id"]: d for d in data["datasets"]}
    physical = {t["storage_type"]: t for t in data["physical_storage"]}
    for short,(root,table,container,dataset,col) in RESOURCE.items():
        row = physical[table]
        res = resources[short]
        require(row["current_family"] == container and res["owner"] == table
                and res["dataset"] == dataset and dataset in by_id, f"Health owner drift: {short}")
        if short == "mh":
            require(by_id[dataset]["classification"] == "authoritative", "mob HP status domain drift")
        parsed = [v.replace(" ", "") for v in row["column_root_types"]]
        require(parsed.count(col + ":Health") == 1, f"missing Health column in {table}")
        if short == "mh":
            require(parsed.count("last_hit_boss_id:Option<u8>") == 1, "mob credit column drift")
    # Accepted source epochs are specific to the ordinary living branch.
    epochs = registry["editions"]
    require(epochs["now"] == "current same tick, honoring earlier writer order"
            and epochs["after_combat"] == ("same Combat barrier epoch, serial TTL/HP/compaction changes; "
                                            "committed information may differ after each ordered pass"),
            "Health edition terms changed")
    gate = phases[P1+"route"]
    require(gate["cfg"] == "stock_and_diagnostic" and gate["order"] == "once after MovementDone"
            and all(f"{COOP}:{n}" in gate["source_refs"] for n in (374,375,428)),
            "missing living-Combat branch")
    for label, (n,*_) in ENTRY.items():
        phase = phases[P1+label]
        require(phase["cfg"] == "living_combat" and f"{COMBAT}:{n}" in phase["source_refs"],
                f"unregistered Combat entry {label}")
    # If an old blocker might now be resolvable, require a new check instead
    # of treating yesterday's queue as current evidence.
    require("mh" not in {m.partition("@")[0] for m in phases[P1+"mob"]["writes"]}
            and not {"authority.mob.hp","authority.mob.kill_credit"} & set(phases[P7+"mob_contacts"]["writes"])
            and not any(m.startswith("st@") for m in phases[P1+"structures"]["writes"])
            and {m for m in phases[P1+"fifo"]["reads"] if m.startswith("st@")} == {"st@now", "st@after_combat"}
            and all("authority.structure.hp" not in phases[P7+p]["reads"] for p in ("structure_contacts","fifo"))
            and all("bh@after_combat" not in phases[P1+p]["writes"] for p in ("mob_deaths","structure_deaths"))
            and "kernel.boss.roster" not in phases[P1+"mob_deaths"]["resources"],
            "revisit deferred contact/death/structure effects")


def _join(n, label, short, direction, is_credit, path, phases):
    """A P1 and a P7 witness can refer to the same borrow. Never count twice."""
    if n in BLOCK:
        return ()
    dataset = RESOURCE[short][3]
    result = []
    def add(phase, read, write, anchor):
        node = phases[phase]
        cfg = P7_CFG if phase.startswith(P7) else "living_combat"
        require(node["cfg"] == cfg and dataset in node["resources"]
                and f"{COMBAT}:{anchor}" in node["source_refs"], f"Health detached anchor/owner {phase} {n}")
        masks = []
        for tag, lane, mask in (("R","reads",read),("W","writes",write)):
            if tag not in direction:
                masks.append("-")
                continue
            require(mask and node[lane].count(mask) == 1, f"Health {phase} {lane} {mask}")
            if phase.startswith(P1):
                require([m for m in node[lane] if m.partition("@")[0] == short] == [mask],
                        f"ambiguous Health edition {phase} {short}")
            masks.append(mask)
        result.append(Binding(phase, dataset, direction, *masks, path))

    # 516 and 669 read live HP after possible earlier damage. P1's
    # after_move reads alone do not prove that, so use current P7 only.
    # The shared boss predicate at :368 also uses the per-pass P7 contract,
    # never inferring four caller paths from a helper's source location.
    if n not in (368, 516, 669):
        mask = short + ("@now" if n == 605 else "@after_combat")
        add(P1 + label, mask, mask, ENTRY[label][0])
    if n in (297, 368, 516, 669, 705, 876, 1143, 1184):
        _, _, _, p7, anchor = ENTRY[label]
        if n == 368 and label == "projectiles":
            p7, anchor = "director_projectiles", 1073
        if short == "bh":
            add(P7 + p7, "authority.boss.hp", None, anchor)
        else:
            if n in (705, 876, 1143, 1184):
                require(f"{COMBAT}:{n}" in phases[P7+p7]["source_refs"]
                        and f"{COMBAT}:{n}" in phases[P1+label]["source_refs"],
                        f"missing attributed HP anchor {n}")
            write = "authority.mob.kill_credit" if is_credit else "authority.mob.hp"
            add(P7 + p7, "authority.mob.id_hp", write, anchor)
    require(result, f"missing explicit Health witness {n}")
    return result


def verify_health(sites, phases, resources, owners, data, registry, normal_tags, src):
    """Produce a deterministic open/witnessed report and an exact Site→Binding map.

    Caller passes the full verified registry including dataset_system_join.
    Nested owner mh is not the root owner mi. Blocked cases are reported
    without emitting a binding. No whole-World or alias source receives one.
    """
    _check_source(src)
    from check_world import check_registry
    require(check_registry(data,registry) == (phases,resources), "Health registry arguments are stale")
    _validate_contracts(data,registry,phases,resources)
    require(normal_tags == {f"N{i:02}" for i in range(64)}, "Health expected 64 ordinary profiles")
    at = defaultdict(list)
    terminals = set()
    for s,tags in sites.items():
        if s.target != SIM or s.file not in (COMBAT,COOP) or not any(t.isupper() for t in tags):
            continue
        at[s.file,s.line,s.column].append(s)
        if s.file == COMBAT and s.call.startswith(HEALTH):
            terminals.add(s)

    def exact(file,n,col,body,place,mode,call):
        candidates = at[file,n,col]
        require(len(candidates) == 1, f"Health missing/ambiguous {file}:{n}:{col}")
        s = candidates[0]
        require(not s.expanded and (s.body,s.place,s.mode,s.call) == (body,place,mode,call)
                and {t for t in sites[s] if t.isupper()} == normal_tags, f"Health callee/place/profile mismatch {s}")
        return s

    exact(COOP,428,60,C+"update_post_effects_tick_inner","*","borrow-mut",ROUTE)
    exact(COOP,374,8,ROUTE,"*","borrow","ecs::world::World::any_boss_alive")
    exact(COOP,375,84,ROUTE,"*","borrow-mut",UPDATE)
    checked, rows, bindings = set(), [], defaultdict(set)
    for n, (column, method, short, origin, guard) in CASES.items():
        root, table, container, dataset, field = RESOURCE[short]
        require(owners[root] == container, f"Health physical owner changed {short}")
        paths = {}
        for label in (("mob","kamikaze","fifo","projectiles") if origin=="shared" else (origin,)):
            i, j, callee, _, _ = ENTRY[label]
            body = MAIN + callee
            exact(COMBAT,i,j,UPDATE,"*","borrow-mut",body)
            path = f"coop:428:60>374:8?alive>375:84>combat:{i}:{j}"
            if (n,label) in HOPS:
                a,b,f,mode = HOPS[n,label]
                exact(COMBAT,a,b,body,"*",mode,MAIN+f)
                body = MAIN+f
                path += f">{a}:{b}"
            if n in (1270,1271):
                body += "::{closure#1}"
                path += ">closure#1-unverified"
            paths[label] = (body,path)
        require(len({v[0] for v in paths.values()}) == 1, "ambiguous Health method body")
        if n == 368:
            row_at = "direct-index"
        else:
            a,b,f = ROWS[n]
            prefix = ""
            if a in ALIASES:
                i,j = ALIASES[a]
                exact(COMBAT,i,j,body.split("::{closure#")[0],root,"borrow-mut","")
                prefix = "~"
            exact(COMBAT,a,b,body,prefix+root,"borrow" if f=="row" else "borrow-mut",
                  f"ecs::{root}::{table}::{f}")
            row_at = f"{a}:{b}/{f}"
        args = [(column, False)]
        if method == HIT:
            args.append((PAIR[n][0], True))
        for col, credit in args:
            place = "~"+root+"[]."+("last_hit_boss_id" if credit else field)
            if n == 368:
                place = "bosses.boss_health[]"
            mode = "borrow" if method == ALIVE else "borrow-mut"
            site = exact(COMBAT,n,col,body,place,mode,HEALTH+method)
            require(site not in checked, f"duplicate Health terminal {site}")
            checked.add(site)
            if credit:
                direction,leaf,op,condition = "W","simulation.last_hit_boss_id","54/55","applied>0 && owner.is_some()"
            elif method == ALIVE:
                direction,leaf,op,condition = "R","health.current","32","on call"
            elif method == HEAL:
                direction,leaf,op,condition = "RW","health.current+read(max)","61","on call"
            else:
                direction,leaf,op,condition = "RW","health.current","32/38/41-43","read; W iff alive && finite && amount>0"
            if not credit:
                leaf = ({"mh":"visible.health","bh":"boss_health","st":"health"}[short]+leaf[6:])
            for label,(_,path) in paths.items():
                for binding in _join(n,label,short,direction,credit,path,phases):
                    bindings[site].add(binding)
            labels = ";".join(f"{b.phase}:R={b.read},W={b.write} via {b.path}" for b in sorted(bindings.get(site,())))
            rows.append((n,col,body,method,place,mode,row_at,table,leaf,direction,op,
                         guard,condition,PAIR[n][3] if n in PAIR else "-",
                         "witnessed" if labels else "review",labels or "-",
                         BLOCK.get(n,"-"),";".join(p[1] for p in paths.values())))
    require(checked == terminals, "extra or missing ordinary Combat Health sites")
    require(Counter(s.call.split("::")[-1] for s in checked)==Counter(
            {ALIVE:7,DAMAGE:5,HIT:12,HEAL:3}), "Health population drift")
    header = "line column body method place borrow row table leaf effect component_lines branch condition owner status bindings blocker routes"
    report = "\t".join(header.split())+"\n"+"".join(
        "\t".join(map(str,r))+"\n" for r in sorted(rows))
    return report, dict(bindings)
