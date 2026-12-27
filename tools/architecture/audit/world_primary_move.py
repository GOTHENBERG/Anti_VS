"""S01.3 reviewed primary (slot zero) timer and living-wall *value* sites.

Precondition: caller has verified typed World archives, read_registry() and
validated earlier anchor/registry/phase proofs. Input 'pending' is the exact
unclaimed Site→reason mapping; adding this proof must not count :409/:442/:447.
No credit for a borrowed row, or for the short-circuit closure at :431.
"""
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-primary-move.tsv"
MOV, ARENA, TICK, COOP = [
    "src/ecs/systems/" + path + ".rs" for path in ("movement", "arena", "tick", "coop")]
WORLD, BOSS, STRUCT, TABLE = [
    "src/ecs/" + path + ".rs" for path in ("world", "bosses", "structures", "table")]
SOURCES = {
    MOV: "81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    ARENA: "7d83e8c692a25005568a89d286f59ca80c26995b6fe79796bc7292bf0de8df59",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    STRUCT: "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
}
P1 = "P1.move.primary"
P7 = "P7.movement.primary_hazards"
MOTION = "authority.boss.motion"
MOVE = "ecs::systems::movement::update_movement_with_presentation"
INNER = "ecs::systems::coop::update_post_effects_tick_inner"
SEP = "ecs::systems::arena::separate"
BDS = "kernel.boss.roster"
SDS = "kernel.structures"
WALL = "each dense living wall slot :440"
POS = "last :442 from a prior Some; else current slot0 before walls"
VEL = "last :447 from a prior Some with normal_vel<0; else current slot0 before walls"
POISON = "entry_timer>0"
ENDS = POISON + " & post_409_timer<=0"
# n, column, field, short, type, nearest callee, guard, value provenance.
# Unchanged static fields use P1. The two loop-carried motion reads use P7
# only, not two credits per site or phony immutable pre-move snapshots.
SPEC = (
    (408, 14, "boss_poison_timer", "bt", "f32", "", "primary block", "timer before :409"),
    (410, 25, "boss_poison_dps", "bt", "f32", "", POISON, "DPS before :411; :409 wrote timer only"),
    (413, 18, "boss_poison_timer", "bt", "f32", "", POISON, "immediate read of :409 after :411; not entry_timer"),
    (414, 19, "boss_poison_dps", "bt", "f32", "", ENDS, "clear DPS after hit attempt; conditional output"),
    (417, 51, "boss_pos", "bp", "Vec2", "", POISON, "cue argument before wall loop; not a draw claim"),
    (419, 15, "boss_poison_dps", "bt", "f32", "", "!(entry_timer>0)", "else clear; not the branch :414"),
    (428, 30, "boss_pos", "bp", "Vec2", "", "grade>0", "copy before :429 any; not gated on altar hit"),
    (441, 67, "boss_pos", "bp", "Vec2", SEP, WALL, POS),
    (441, 87, "pos", "st", "Vec2", SEP, WALL, "current wall slot; before Some test"),
    (441,109, "radius", "st", "f32", SEP, WALL, "current wall slot; before Some test"),
    (445, 36, "boss_vel", "bp", "Vec2", "glam::Vec2::dot", WALL+" & separate=Some after :442", VEL),
)


def read_sources(root):
    texts = {}
    for name in SOURCES:
        path = (root / name).resolve()
        require(path.is_relative_to((root / "src").resolve()), "source escaped src")
        texts[name] = path.read_text(encoding="utf8")
    return texts


def source_contract(texts):
    for name, digest in SOURCES.items():
        require(sha256(texts[name].encode()).hexdigest() == digest, "source changed: " + name)
    # Line checks below also protect the reviewed semantic ordering against
    # casually updating a source seal. No arbitrary parsing of line substrings.
    def check(path, lines):
        src = texts[path].splitlines()
        for n, value in lines.items():
            require(src[n-1].strip() == value, f"wrong control/layout at {path}:{n}")
    check(WORLD, {344: "pub use super::bosses::BossTable as BossRoster;",
                  424: "pub bosses: BossRoster,",
                  446: "pub structures: super::structures::StructureTable,"})
    check(BOSS, {11: "boss_pos: Vec2,", 12: "boss_vel: Vec2,",
                 27: "boss_poison_timer: f32,", 28: "boss_poison_dps: f32,",
                 144: "*self.boss_damage_taken_timer = 3.0;", 145: "*self.boss_still_time = 0.0;"})
    check(STRUCT, {9: "pos: Vec2,", 11: "radius: f32,"})
    check(ARENA, {34: "if d2 < clearance * clearance && d2 > 0.001 {",
                  45: "structures.structure_type.iter().enumerate().filter_map(|(slot, &kind)| {",
                  46: "(kind == STRUCTURE_WALL && structures.health[slot].is_alive()).then_some(slot)"})
    check(MOV, {
        408: "if world.bosses.boss_poison_timer[0] > 0.0 {",
        409: "world.bosses.boss_poison_timer[0] = (world.bosses.boss_poison_timer[0] - dt).max(0.0);",
        410: "let dps = world.bosses.boss_poison_dps[0];",
        411: "world.total_damage_dealt_to_boss += world.bosses.row_mut(0).apply_poison_hazard(dps, dt);",
        413: "if world.bosses.boss_poison_timer[0] <= 0.0 {",
        414: "world.bosses.boss_poison_dps[0] = 0.0;",
        417: "presentation.cue(Cue::Miasma { pos: world.bosses.boss_pos[0] });",
        418: "} else {", 419: "world.bosses.boss_poison_dps[0] = 0.0;",
        424: "if pestilence_lvl > 0 {", 428: "let boss_pos = world.bosses.boss_pos[0];",
        439: "let structures = &world.structures;",
        440: "for slot in super::arena::living_wall_slots(structures) {",
        441: "if let Some((pos, normal)) = super::arena::separate(world.bosses.boss_pos[0], structures.pos[slot], structures.radius[slot]) {",
        442: "world.bosses.boss_pos[0] = pos;",
        445: "let normal_vel = world.bosses.boss_vel[0].dot(normal);",
        446: "if normal_vel < 0.0 {",
        447: "world.bosses.boss_vel[0] -= normal * normal_vel;",
    })


def registry_contract(phases, resources, owners, registry, data, rules):
    for path, digest in SOURCES.items():
        # The additional arena implementation is locally sealed above.
        if path != ARENA:
            require(rules["sources"].get(path) == digest, "unapproved source: " + path)
    editions = registry["editions"]
    require(editions["now"] == "current same tick, honoring earlier writer order" and
            editions["after_move"] == "current post-movement columns; co-op environment updates later before MovementDone",
            "wrong current edition")
    p, q = phases[P1], phases[P7]
    require(p["cfg"] == "stock_and_diagnostic" and p["parallelism"] == "serial" and
            p["order"] == "after pools before gem movement" and
            p["apply"] == "immediate timer, attributed HP and pos/velocity" and
            p["query"] == "primary slot0 hazards and wall clip; not extra-Boss live-altar selector",
            "wrong primary stage")
    require(q["cfg"] == "ordinary authority shared sim crate, no external/codec branch" and
            q["order"] == "damage and wall response source order, not same as extra-role pos-only correction." and
            q["source_epoch"] == "current primary after earlier Movement/projectile/pools; separate from other actors later" and
            q["parallelism"] == "same World ordered source stage, except qualified same-slot MotionRow partition" and
            all(q[side].count(MOTION) == 1 for side in ("reads", "writes")), "missing ordered P7 motion")
    require(phases["P1.move.route"]["source_refs"] == [COOP+":422"] and
            COOP+":422" in p["source_refs"] and COOP+":423" in phases["P1.move.env"]["source_refs"],
            "detached movement entry")
    for row, refs in ((p, (408,409,411,423,429,434,440)), (q, (440,442,447))):
        require(all(row["source_refs"].count(f"{MOV}:{n}") == 1 for n in refs),
                "missing exact anchor")
    for name, root, table, number, dataset, line in (
            ("bt", "bosses", "BossTable", 38, BDS, 424),
            ("bp", "bosses", "BossTable", 38, BDS, 424),
            ("st", "structures", "StructureTable", 13, SDS, 446)):
        require(resources[name]["owner"] == table and
                owners[root] == resources[name]["dataset"] == dataset, "wrong resource owner")
        reverse, = [v for v in registry["dataset_system_join"] if v["dataset"] == dataset]
        for phase in (p, q):
            require(phase["resources"].count(dataset) == reverse["systems"].count(phase["id"]) == 1,
                    "missing reciprocal owner")
        storage, = [v for v in data["physical_storage"] if v["storage_type"] == table]
        ds, = [v for v in data["datasets"] if v["id"] == dataset]
        require(storage["owner_authority"] == f"{WORLD}:{line}" and storage["current_family"] == dataset
                and storage["physical_columns"] == number and len(storage["column_root_types"]) == number
                and ds["related_physical_storage_ids"].count("storage."+table) == 1 and storage["id"] == "storage."+table,
                "physical storage mismatch")
        for _, _, field, short, ty, *_ in SPEC:
            if short == name:
                require(storage["column_root_types"].count(f"{field}: {ty}") == 1, "wrong physical column")
        for side, expected in (("reads", [name+"@now"]),
                               ("writes", [] if name == "st" else [name+"@after_move"])):
            masks = p[side] + rules["phase"].get(P1, {}).get(side, [])
            require([m for m in masks if m.partition("@")[0] == name] == expected, "wrong P1 edition "+name)


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules,
            records, linked):
    """Return TSV and one (phase, dataset) per previously pending typed Site."""
    source_contract(texts)
    registry_contract(phases, resources, owners, registry, data, rules)
    require(tags == {f"N{i:02}" for i in range(64)}, "wrong matrix tags")
    expected_tags = tags | {tag.lower() for tag in tags}
    locations = {}
    for site in sites:
        if site.target == SIM and site.file in (MOV, TICK, COOP):
            locations.setdefault((site.file, site.line, site.column), []).append(site)

    def exact(n, col, mode, place, call="", path=MOV, body=MOVE):
        matches = locations.get((path, n, col), ())
        require(len(matches) == 1, f"missing or ambiguous HIR {path}:{n}:{col}")
        site = matches[0]
        require(not site.expanded and sites[site] == expected_tags and
                (site.body, site.mode, site.place, site.call) == (body, mode, place, call),
                f"wrong receiver, profile, target, mode or callee {site}")
        return site

    exact(154,56,"borrow-mut","*",INNER,TICK,"ecs::systems::tick::advance_tick")
    exact(422,84,"borrow-mut","*",MOVE,COOP,INNER)
    exact(423,34,"borrow-mut","*","ecs::systems::coop::update_coop_boss_environment",COOP,INNER)
    exact(411,51,"borrow-mut","bosses","ecs::bosses::BossTable::row_mut")
    exact(423,32,"borrow","directors","ecs::directors::DirectorTable::first")
    exact(434,55,"borrow-mut","bosses","ecs::bosses::BossTable::row_mut")
    exact(439,29,"borrow","structures")
    exact(440,49,"borrow","~structures","ecs::systems::arena::living_wall_slots")
    # Anchor effects only establish the predecessor and value edition.
    # They are not new evidence sites.
    for n, col, mode, field, scope in (
            (409,52,"read","boss_poison_timer",P1),
            (409,15,"write","boss_poison_timer",P1),
            (442,19,"write","boss_pos",P7),
            (447,23,"rmw","boss_vel",P7)):
        prior = exact(n, col, mode, "bosses."+field+"[]")
        require(prior not in pending and linked.get(prior, []).count(scope) == 1,
                "missing established predecessor")
    seen = {}
    lines = ["target\tfile\tbody\tline\tcolumn\tmode\tplace\tcallee\tphase\tdataset\tphysical_type\treads\twrites\tcondition\tordered_value"]
    for n, col, field, short, ty, call, guard, order in SPEC:
        place = ("~structures." if short == "st" else "bosses.") + field + "[]"
        mode = "write" if n in (414, 419) else "read"
        site = exact(n, col, mode, place, call)
        direction = directions(site)
        dataset = SDS if short == "st" else BDS
        # P1 describes a same-tick access, not a frozen entry value. :413
        # sees the stored decrement even on the first and final active tick.
        # Carry precise recurrence through both wall R sites under P7.
        motion = short == "bp" and n in (441,445)
        phase = P7 if motion else P1
        record = (P1, short, short, dataset, direction, "present", MOV)
        require(site not in seen and pending.get(site) == "mask-only" and
                resource_for(site) == short and records.get(record, []).count(site) == 1,
                f"not a unique unclaimed typed mask {site}")
        reads = (MOTION if motion else short + "@now") if mode == "read" else "-"
        writes = "bt@after_move" if mode == "write" else "-"
        require((reads == "-" or reads in phases[phase]["reads"]) and
                (writes == "-" or writes in phases[phase]["writes"]),
                "unregistered direction")
        lines.append("\t".join(map(str, (SIM, MOV, MOVE, n, col, mode, place, call or "-", phase,
                                         dataset, ty, reads, writes, guard, order))))
        seen[site] = (phase, dataset)
    expected = {s for s in sites if s.target == SIM and s.file == MOV and s.body == MOVE
                and 408 <= s.line <= 447 and s.root() in ("bosses","structures")
                and directions(s) and s.line not in (409,442,447)}
    require(set(seen) == expected, "primary terminal set drift")
    return "\n".join(lines)+"\n", seen
