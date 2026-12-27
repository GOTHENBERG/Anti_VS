"""Living tick's two direct contact readers. No generic rule for World aliases.

Exact ordinary Sim keys only. A P1 witness is not complete route coverage.
The six Mob and five Structure terminals have exact reciprocal P1/P7
bindings on the named living route, not on standalone API calls.
"""
from collections import Counter
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-secondary-contacts.tsv"
FILE = "src/ecs/systems/combat.rs"
TICK = "src/ecs/systems/tick.rs"
COOP = "src/ecs/systems/coop.rs"
MOVE = "src/ecs/systems/movement.rs"
WORLD = "src/ecs/world.rs"
MOBS = "src/ecs/mobs.rs"
STRUCTURES = "src/ecs/structures.rs"
TABLE = "src/ecs/table.rs"
PACKET = "src/ecs/components/combat.rs"
GRID = "src/core/spatial_grid.rs"
SEALS = {
    FILE: "549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    MOVE: "81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    MOBS: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    STRUCTURES: "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    PACKET: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    GRID: "14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092",
}
CB = "ecs::systems::combat::"
CP = "ecs::systems::coop::"
MB = CB + "resolve_mob_contacts"
SB = CB + "resolve_structure_contacts"
MP, SP = "P1.combat.mob", "P1.combat.structures"
MQ, SQ = "P7.combat.mob_contacts", "P7.combat.structure_contacts"
MO, SO = "kernel.mobs", "kernel.structures"
DAMAGE = "ecs::components::combat::DamagePacket::"
P7_ROUTE = "P7.active_tick_living_combat"
P7_MOB_FIELDS = {
    "~mobs[].tier": ("authority.mob.tier", "mob.tier"),
    "~mobs[].id": ("authority.mob.id_hp", "mob.id"),
    "~mobs[].pos": ("authority.mob.pos", "mob.pos"),
}
# (HIR point, place, HIR callee, physical leaf type, P1 read mask,
#  guard in the pinned source, use and local order relative to mutations).
READS = {
    MB: (
        (492, 20, "~mobs[].tier", "", "u8", "mi@now", "491 touches",
         "compare with 5; before contact branch and 494"),
        (493, 47, "~mobs[].pos", "", "Vec2", "mv@after_move", "491 touches & 492 tier=5",
         "stage blast origin; before 494, not an aura push or a live reload"),
        (498, 30, "~mobs[].id", "std::prelude::v1::Some", "usize", "mi@now",
         "491 touches & 492 tier!=5 & 496 !profile.is_invulnerable",
         "boss packet source_id; before 505 staging and 549 drain"),
        (509, 24, "~mobs[].tier", "", "u8", "mi@now",
         "491 touches & 492 tier!=5 & 496 !profile.is_invulnerable",
         "after 505 staging; compare with 1 before 510 Boss velocity; not Mob velocity"),
        (525, 21, "~mobs[].id", DAMAGE + "mob", "usize", "mi@now",
         "515 ordered lane; 516 alive; 519 enabled and !(dist_sq>=rad*rad)",
         "Mob target (524 idx,525 id); before this lane 532; earlier lanes may have changed state"),
        (535, 37, "~mobs[].pos", "", "Vec2", "mv@after_move",
         "233 BladeSquall lane only; 516 alive; 519 accepted; 534 kb>0 & !immune (no new HP or applied>0 gate)",
         "after this lane 532; push uses 490 pos copy, before 536 knockback velocity RMW"),
    ),
    SB: (
        (595, 27, "~structures.pos[]", "glam::Vec2::distance_squared", "Vec2", "st@now",
         "587 enabled outer; 592 selected", "table slot vs copied profile pos before 600/603"),
        (596, 26, "~structures.radius[]", "", "f32", "st@now",
         "587 enabled outer; 592 selected", "slot radius copied before 600/603; reused at 608"),
        (612, 64, "~structures[].id", DAMAGE + "structure", "usize", "st@now",
         "600 accepted; 605 alive; 609 enabled and !(dist_sq>=threshold*threshold)",
         "target Structure id, before this lane 615; earlier lanes may have changed state"),
        (617, 41, "~structures[].structure_type", CB + "is_reward_structure", "u8", "st@now",
         "609 accepted; 615 returned", "reward predicate before && applied>0; no second alive gate"),
        (618, 69, "~structures[].id", "", "usize", "st@now",
         "617 reward & applied>0", "after 615; stage (boss_id,id) before 620; drain 631 outside slot"),
    ),
}
ROUTE = "advance_tick:154>coop:422>423>428>374(alive)>375>combat:412/415? >418>419>420>422"
M_SLOT = "473 query>474 idx>476 current bounds>477 alive>486 accepted>490 MobMut[idx] copy"
S_SLOT = "583 profile>587 enabled>590 World.structures>591 dense slot>592 live+kind/active"


def sources(root):
    base = (root / "src").resolve()
    require(all((root / f).resolve().is_relative_to(base) for f in SEALS), "source escape")
    return {f: (root / f).read_text(encoding="utf8") for f in SEALS}


def expected():
    return {(SIM, FILE, body, n, col, False, "read", place, call):
            ({(MP, MO), (MQ, MO)} if body == MB else {(SP, SO), (SQ, SO)})
            for body, rows in READS.items() for n, col, place, call, *_ in rows}


def require_binding(site, pairs):
    require(site in expected() and pairs == expected()[site], f"nonterminal/route mismatch: {site}")


def check_sources(texts, rules):
    for path, seal in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest() == seal, "source drift: " + path)
        default = seal if path in (PACKET, GRID) else None
        require(rules["sources"].get(path, default) == seal, "registry source drift: " + path)

    def lines(path, entries):
        src = texts[path].splitlines()
        for n, text in entries.items():
            require(src[n - 1].strip() == text, f"contact flow drift: {path}:{n}")

    lines(TICK, {154: "coop::update_post_effects_tick_inner(presentation, world, dt,"})
    lines(COOP, {374: "if world.any_boss_alive() {",
                 375: "crate::ecs::systems::combat::update_combat_with_presentation(presentation, world, dt);",
                 422: "crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);",
                 423: "update_coop_boss_environment(world, dt);",
                 428: "update_all_boss_combat_with_presentation(presentation, world, dt);"})
    lines(MOVE, {200: "world.mobs.for_each_motion(!is_headless, |idx, mob| {",
                 214: "world.rebuild_spatial_grid();"})
    lines(WORLD, {441: "pub mobs: MobTable,", 446: "pub structures: super::structures::StructureTable,",
                  786: "self.spatial_grid.rebuild_from_positions(self.mobs.visible().positions());"})
    lines(GRID, {604: "out.clear();", 606: "self.extend_nearby_in_bounds(bounds, out);"})
    lines(MOBS, {42: "id: usize,", 44: "pos: Vec2,", 48: "tier: u8,",
                 218: "visible: VisibleMobs,", 250: "pub id: usize,", 252: "pub pos: Vec2,", 259: "pub tier: u8,",
                 503: "pub fn row_mut(&mut self, slot: usize) -> MobMut<'_> {",
                 505: "id: self.visible.id[slot],", 507: "pos: self.visible.pos[slot],",
                 514: "tier: self.visible.tier[slot],"})
    lines(STRUCTURES, {8: "id: usize,", 9: "pos: Vec2,", 11: "radius: f32,", 12: "structure_type: u8,"})
    lines(TABLE, {9: "type Target = [T];", 48: "pub $first: &'a mut $first_ty,",
                  49: "$(pub $copy: &'a mut $copy_ty,)*",
                  166: "$first: &mut self.$first[index],", 167: "$($copy: &mut self.$copy[index],)*"})
    lines(PACKET, {112: "source_id: Option<usize>,", 118: "source_id,",
                   140: "target: DamageTarget::Mob { index, id },",
                   158: "target: DamageTarget::Structure { id },"})
    lines(FILE, {
        233: "(self.has_blade_squall, 85.0, 65.0, DamageType::Physical, 0.35, 180.0, false),",
        234: "(self.has_holy_hammer, 88.0, 60.0, DamageType::Holy, 0.25, 0.0, false),",
        235: "(self.has_light_bastion, 98.0, 80.0, DamageType::Holy, 0.20, 0.0, true),",
        236: "(self.has_aegis_orbiters, 106.0, 70.0, DamageType::Physical, 0.35, 0.0, false),",
        237: "(self.has_invincible_bastion, 125.0, 115.0, DamageType::Holy, 0.50, 0.0, false),",
        238: "(self.has_sacred_scriptures, 92.0, 55.0, DamageType::Holy, 0.30, 0.0, false),",
        239: "(self.has_infernal_liturgy, 115.0, 110.0, DamageType::Fire, 0.50, 0.0, false),",
        412: "if world.spatial_grid.len() != world.mobs.len() {",
        415: "world.rebuild_spatial_grid();",
        418: "let mut scratch = std::mem::take(&mut world.scratch.combat);",
        419: "collect_live_boss_profiles(world, &mut scratch.profiles);",
        422: "resolve_mob_contacts(presentation, world, &mut scratch, dt, pestilence_lvl);",
        423: "resolve_structure_contacts(presentation, world, &mut scratch, dt);",
        424: "resolve_kamikaze_explosions(presentation, world, &mut scratch);",
        462: "for profile in profiles.iter() {",
        473: "world.spatial_grid.query_nearby_into(profile.pos, contact_reach(17, 160.), nearby);",
        474: "for &idx in nearby.iter() {",
        476: "let Some(&pos) = visible.positions().get(idx) else { continue };",
        477: "if !visible.health()[idx].is_alive() {",
        482: "let touches = dist_sq < collision_dist * collision_dist;",
        486: "if !touches && !reaches_orbit {", 490: "let mob = world.mobs.row_mut(idx);",
        491: "if touches {",
        492: "if mob.tier == 5 {", 493: "kamikaze_explosions.push((mob.pos, 220.0, 95.0));",
        494: "mob.health.take_damage(9999.0);",
        496: "} else if !profile.is_invulnerable {",
        498: "Some(mob.id),", 509: "if mob.tier == 1 {",
        515: "for (lane, (enabled, rad, dps, dmg_type, pen, kb, lifesteal)) in auras.into_iter().enumerate() {",
        516: "if !mob.health.is_alive() {", 519: "if !enabled || dist_sq >= rad * rad {",
        524: "idx,", 525: "mob.id,",
        532: "let applied = mob.health.take_attributed_damage(dmg, mob.last_hit_boss_id, Some(profile.boss_id));",
        534: "if kb > 0.0 && !mob.knockback_immune {",
        535: "let push_dir = (mob.pos - profile.pos).normalize_or_zero();",
        536: "*mob.knockback_vel += push_dir * kb;",
        583: "for profile in profiles.iter() {", 590: "let structures = &mut world.structures;",
        591: "for slot in 0..structures.len() {", 592: "if !structure_accepts_boss_damage(structures, slot) {",
        595: "let dist_sq = structures.pos[slot].distance_squared(profile.pos);",
        596: "let radius = structures.radius[slot];",
        600: "if radius >= 0.0 && dist_sq >= extent * extent {",
        603: "let st = structures.row_mut(slot);", 608: "let threshold = rad + radius;",
        612: "let packet = DamagePacket::structure(Some(0), *st.id, dps * dt, dmg_type, pen)",
        617: "if is_reward_structure(*st.structure_type) && applied > 0.0 {",
        618: "structure_contributions.push((profile.boss_id, *st.id));",
        631: "for (boss_id, st_id) in structure_contributions.drain(..) {",
    })


def check_registry(phases, resources, owners, data, registry, rules):
    require(registry["data_catalog_sha256"] == rules["data_sha256"], "stale data epoch")
    require(owners["mobs"] == MO and owners["structures"] == SO, "wrong physical owner")

    def one(collection, key, field="id"):
        rows = [x for x in collection if x[field] == key]
        require(len(rows) == 1, "missing or duplicate: " + key)
        return rows[0]

    for dataset, table, leaves in (
        (MO, "MobTable", {"id: usize", "tier: u8", "pos: Vec2"}),
        (SO, "StructureTable", {"id: usize", "pos: Vec2", "radius: f32", "structure_type: u8"}),
    ):
        record = one(data["datasets"], dataset)
        storage = one(data["physical_storage"], "storage." + table)
        require(record["related_physical_storage_ids"] == [storage["id"]] and
                storage["storage_type"] == table and
                all(storage["column_root_types"].count(col) == 1 for col in leaves),
                "wrong physical storage or column type: " + table)

    for short, owner, table, fields in (
        ("mi", MO, "MobTable", ("id:usize", "tier:u8")),
        ("mv", MO, "MobTable", ("Vec2", "pos")),
        ("st", SO, "StructureTable", ("id:usize", "pos:Vec2", "radius:f32", "kind:u8")),
    ):
        rec = resources[short]
        require(rec == one(registry["authority_resources"], short) and rec["id"] == short
                and rec["dataset"] == owner and rec["owner"] == table
                and all(v in rec["type"] for v in fields), "wrong P1 field: " + short)

    for phase, number, dataset, masks in (
        (MP, 422, MO, ("cs@combat", "grid@after_move", "mi@now", "mv@after_move")),
        (SP, 423, SO, ("cs@combat", "st@now")),
        (MQ, 422, MO, ("combat.profiles", "authority.grid", "authority.mob.id_hp", "authority.mob.pos",
                       "authority.mob.tier")),
        (SQ, 423, SO, ("combat.profiles", "authority.structure.selected_state")),
    ):
        node = phases[phase]
        reverse = one(registry["dataset_system_join"], dataset, "dataset")["systems"]
        cfg = ("living_combat" if phase.startswith("P1.") else
               "ordinary authority shared sim crate, no external/codec branch")
        require(node == one(registry["systems"], phase) and node["checkpoint"] == phase[:2] and
                node["cfg"] == cfg and node["source_refs"].count(f"{FILE}:{number}") == 1 and
                all(node["reads"].count(m) == 1 for m in masks), "wrong phase: " + phase)
        require(node["resources"].count(dataset) == reverse.count(phase) == 1,
                "non-reciprocal phase: " + phase)

    require(phases[MP]["order"] == "before structure contacts" and
            phases[SP]["order"] == "after mob contacts before kamikaze" and
            phases["P1.move.mob"]["writes"].count("mv@after_move") == 1 and
            MO in phases["P1.move.mob"]["resources"] and
            registry["editions"]["now"] == "current same tick, honoring earlier writer order" and
            registry["editions"]["after_move"] ==
            "current post-movement columns; co-op environment updates later before MovementDone",
            "wrong epoch/order")
    check_p7_route(phases, registry, rules)


def check_p7_route(phases, registry, rules):
    # Independent of the P1 mask match. The living dispatch must follow the
    # authored movement/join and precede both subsequent contact subpasses.
    route, = [r for r in registry["route_examples"] if r["id"] == P7_ROUTE]
    movement = ["P7.movement." + n for n in (
        "pre_snapshot", "mob_motion", "spatial_join", "projectile", "arcs_acid",
        "primary_hazards", "gem_pull", "visual_age", "coop_hazards",
    )]
    sequence = movement + ["P7.combat.same_count_gate", MQ, SQ, "P7.combat.kamikaze"]
    require(route["guard"] == "scoped source-order route, not a runtime execution" and
            all(route["nodes"].count(x) == 1 for x in sequence), "P7 route node drift")
    first = route["nodes"].index(sequence[0])
    require(route["nodes"][first:first + len(sequence)] == sequence and all(
            route["order_edges"].count(f"{a} -> {b}") == 1 for a, b in zip(sequence, sequence[1:])),
            "wrong P7 contact order")
    require(all(phases[MQ]["source_refs"].count(f"{FILE}:{n}") == 1 for n in (422, 456, 473, 493, 549))
            and phases[MQ]["source_epoch"] ==
            "current live mob/actor cols and derived indexed candidates, shared ordered working profile from combat entry"
            and phases[movement[1]]["writes"].count("authority.mob.pos") == 1
            and phases[movement[2]]["reads"].count("authority.mob.pos") == 1,
            "wrong P7 Mob copy epoch")
    aliases = {row["resource"]: row["canonical_fields"] for row in registry["alias_sets"]}
    require(len(aliases) == len(registry["alias_sets"]) and
            aliases["authority.mob.id_hp"] == ["mob.hp", "mob.id"] and
            not {"authority.mob.pos", "authority.mob.tier"} & aliases.keys(), "P7 Mob column alias drift")

    def leaves(mask):
        return aliases.get(mask, [mask.removeprefix("authority.")])

    for mask, leaf in P7_MOB_FIELDS.values():
        require(phases[MQ]["reads"].count(mask) == 1 and leaf in leaves(mask),
                "wrong P7 Mob leaf: " + leaf)

    for pos, name in enumerate(sequence[:sequence.index(MQ) + 1]):
        protected = {"mob.id", "mob.tier"}
        if pos > 1:
            protected.add("mob.pos")
        writes = phases[name]["writes"] + rules["phase"].get(name, {}).get("writes", [])
        require(all(protected.isdisjoint(leaves(mask)) for mask in writes),
                "P7 Mob copy has intervening field writer: " + name)


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    check_sources(texts, rules)
    check_registry(phases, resources, owners, data, registry, rules)
    require(set(tags) == {f"N{i:02d}" for i in range(64)}, "unexpected profile family")
    universe = set(tags) | {t.lower() for t in tags}
    index = {tuple(s): s for s in sites}

    def point(path, body, n, c, mode, place, call="", anchor=None):
        key = (SIM, path, body, n, c, False, mode, place, call)
        keypos = [s for s in sites if s.target == SIM and s.file == path and s.line == n and
                  s.column == c and sites[s] & tags]
        require(key in index and sites[key] == universe and keypos == [key], f"typed site drift {key}")
        if anchor:
            require(linked.get(key, []).count(anchor) == 1, f"missing linked phase {anchor}")
        return index[key]

    tick = "ecs::systems::tick::advance_tick"
    post = CP + "update_post_effects_tick_inner"
    gate = CP + "update_all_boss_combat_with_presentation"
    entry = CB + "update_combat_with_presentation"
    movement = "ecs::systems::movement::update_movement_with_presentation"
    point(TICK, tick, 116, 11, "write", "game_time", anchor="P1.dec.clock")
    point(COOP, gate, 374, 8, "borrow", "*", "ecs::world::World::any_boss_alive")
    point(MOVE, movement, 200, 11, "borrow-mut", "mobs", "ecs::mobs::MobTable::for_each_motion")
    point(MOVE, movement, 214, 9, "borrow-mut", "*", "ecs::world::World::rebuild_spatial_grid")
    point(FILE, entry, 412, 14, "borrow", "spatial_grid", "core::spatial_grid::SpatialGrid::len",
          "P7.combat.same_count_gate")
    point(FILE, entry, 412, 42, "borrow", "mobs", "ecs::mobs::MobTable::len")
    point(FILE, entry, 415, 9, "borrow-mut", "*", "ecs::world::World::rebuild_spatial_grid")
    point(FILE, entry, 418, 49, "borrow-mut", "scratch.combat", "std::mem::take")
    point(FILE, entry, 419, 32, "borrow", "*", CB + "collect_live_boss_profiles")
    point(FILE, entry, 420, 32, "borrow", "directors", "ecs::directors::DirectorTable::first",
          "P1.combat.init")
    point(FILE, MB, 473, 15, "borrow", "spatial_grid", "core::spatial_grid::SpatialGrid::query_nearby_into")
    point(FILE, MB, 475, 33, "borrow", "mobs", "ecs::mobs::MobTable::visible")
    point(FILE, MB, 490, 29, "borrow-mut", "mobs", "ecs::mobs::MobTable::row_mut")
    point(FILE, SB, 590, 37, "borrow-mut", "structures")
    point(FILE, SB, 592, 47, "borrow", "~structures", CB + "structure_accepts_boss_damage")
    point(FILE, SB, 603, 22, "borrow-mut", "~structures", "ecs::structures::StructureTable::row_mut")

    def edge(f, b, n, c, callee):
        return point(f, b, n, c, "borrow-mut", "*", callee)

    # Public wrappers can enter without the full scheduled tick; identify
    # them exactly, but never use them to justify an after-Movement claim.
    edges = {
        edge(TICK, tick, 154, 56, post),
        edge(COOP, CP + "update_post_effects_tick_with_presentation", 409, 50, post),
        edge(COOP, post, 428, 60, gate),
        edge(COOP, CP + "update_all_boss_combat", 370, 67, gate),
        edge(COOP, gate, 375, 84, entry),
        edge(FILE, CB + "update_combat", 408, 58, entry),
        edge(FILE, entry, 422, 40, MB),
        edge(FILE, entry, 423, 46, SB),
    }
    require({s for s in sites if s.target == SIM and s.call in {post, gate, entry, MB, SB}
             and sites[s] & tags} == edges, "unreviewed ordinary contact caller")
    edge(COOP, post, 422, 84, movement)
    edge(COOP, post, 423, 34, CP + "update_coop_boss_environment")
    edge(FILE, entry, 424, 47, CB + "resolve_kamikaze_explosions")

    links = {}
    header = ("target source body line column expanded mode place call type owner slot route guard local_effect"
              " p1 p1_read p7 p7_read p7_status").split()
    output = ["\t".join(header)]
    for body, rows in READS.items():
        for n, col, place, call, ty, read, guard, effect in rows:
            site = point(FILE, body, n, col, "read", place, call)
            if body == MB:
                phase, dataset, p7 = MP, MO, MQ
                slot, path, p7mask, status = M_SLOT, ROUTE, P7_MOB_FIELDS[place][0], "witness"
            else:
                phase, dataset, p7 = SP, SO, SQ
                slot = S_SLOT + (">603 StructureMut[slot] deref" if n > 603 else " direct column")
                path, p7mask, status = ROUTE + "(returned)>423", "authority.structure.selected_state", "witness"
            short = read.split("@", 1)[0]
            mask = (phase, short, short, dataset, "R", "present", FILE)
            require(pending.get(site) == "mask-only" and not linked.get(site) and
                    directions(site) == "R" and resource_for(site) == short and
                    phases[phase]["reads"].count(read) == 1 and
                    [k for k, members in records.items() for s in members if s == site] == [mask],
                    f"not one fresh exact mask: {site}")
            links[site] = {(phase, dataset), (p7, dataset)}
            require_binding(site, links[site])
            output.append("\t".join(map(str, (*site, ty, dataset, slot, path, guard, effect, phase,
                                               read, p7, p7mask, status))))
    scope = {s for s in sites if s.target == SIM and s.body in READS}
    require(Counter(s.body for s in scope) == {MB: 25, SB: 15} and
            {s for s in scope if pending.get(s) == "mask-only"} == links.keys() and
            links == expected() and sum(map(len, links.values())) == 22, "contact scope drift")
    return "\n".join(output) + "\n", links
