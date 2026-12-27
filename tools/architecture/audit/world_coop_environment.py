"""Seven exact nonprimary Boss terminals in the scheduled coop environment.

P1.move.env only. Never infer an effect from a borrow or extend the proof
to a test, standalone caller, nested closure, or an asset of P7.
"""
from collections import Counter
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-coop-environment.tsv"
FILE = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
MOVE = "src/ecs/systems/movement.rs"
ARENA = "src/ecs/systems/arena.rs"
TEST = "src/ecs/systems/arena/tests.rs"
WORLD = "src/ecs/world.rs"
BOSS = "src/ecs/bosses.rs"
TABLE = "src/ecs/table.rs"
SEALS = {
    FILE: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    MOVE: "81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    ARENA: "7d83e8c692a25005568a89d286f59ca80c26995b6fe79796bc7292bf0de8df59",
    TEST: "6f840382d09efb6db3c140ead3bb595cf5adc6b54d6e50289d9de6b2bdf31ead",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
}
CP = "ecs::systems::coop::"
BODY = CP + "update_coop_boss_environment"
POST = CP + "update_post_effects_tick_inner"
WRAP = CP + "update_post_effects_tick_with_presentation"
PHASE = "P1.move.env"
OWNER = "kernel.boss.roster"
POISON = "ecs::bosses::BossMut::<'_>::apply_poison_hazard"
WALL = "ecs::systems::arena::separate"
SLOT = "World.bosses=BossTable:443 others_mut -> bosses:82 iter_mut().skip(1) -> table:194,241 BossMut same packed row"
ROUTE = "tick:154>coop:422 movement (498 Age if enabled) returns>423 env>425 optional MovementDone>428 combat gate"
P = "444 alive on entry AND 445 timer>0"
G = "444 alive on entry; poison then optional altar returned; no second HP gate; 462 ordered living wall"
TIMER = "~bosses[].boss_poison_timer"
DPS = "~bosses[].boss_poison_dps"
POS = "~bosses[].boss_pos"
# Semantic evaluation order; column order on 446 is NOT evaluation order.
ROWS = (
    (446, 43, "read", TIMER, "", "f32", "bt", P,
     "current timer after 445 gate; RHS before 446:14; no earlier assignment on this branch"),
    (446, 14, "write", TIMER, "", "f32", "bt", P,
     "commit max(old-dt,0.0) before 447; use through 448 even if hazard result is zero"),
    (447, 77, "read", DPS, POISON, "f32", "bt", P,
     "old DPS after timer commit; argument to first hazard even on expiry; before conditional 448 clear"),
    (448, 17, "read", TIMER, "", "f32", "bt", P + " AND 447 returned",
     "reload timer written 446:14 after 447 +=; <=0 controls 448:52, not the 447 call"),
    (448, 52, "write", DPS, "", "f32", "bt", P + " AND 447 returned AND 448:17 timer<=0",
     "clear to 0.0 after 447:77; altar 459 uses its own 458 scalar, not this column"),
    (463, 61, "read", POS, WALL, "Vec2", "bp", G,
     "current center before this wall; subsequent walls see latest successful 464:18, never a frozen snapshot"),
    (464, 18, "write", POS, "", "Vec2", "bp", G + "; 463 Some iff d2<clearance^2 AND d2>0.001",
     "commit only returned position, not normal or velocity; None retains previous position"),
)


def sources(root):
    src = (root / "src").resolve()
    require(all((root / path).resolve().is_relative_to(src) for path in SEALS), "source escape")
    return {path: (root / path).read_text("utf8") for path in SEALS}


def expected():
    return {(SIM, FILE, BODY, n, c, False, mode, place, call): {(PHASE, OWNER)}
            for n, c, mode, place, call, *_ in ROWS}


def require_binding(site, pairs):
    require(site in expected() and pairs == expected()[site], f"nonterminal or route mismatch {site}")


def check_sources(texts, rules):
    for path, stamp in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest() == stamp, "source drift: " + path)
        default = stamp if path in (ARENA, TEST) else None
        require(rules["sources"].get(path, default) == stamp, "stale registry pin: " + path)

    def lines(path, exact):
        code = texts[path].splitlines()
        for n, statement in exact.items():
            require(code[n - 1].strip() == statement, f"flow drift: {path}:{n}")

    lines(TICK, {154: "coop::update_post_effects_tick_inner(presentation, world, dt,"})
    lines(MOVE, {497: "if presentation.enabled() {", 498: "presentation.emit(PresentationEvent::Age(dt));"})
    lines(TEST, {145: "coop::update_coop_boss_environment(&mut w, DT);"})
    lines(WORLD, {344: "pub use super::bosses::BossTable as BossRoster;", 424: "pub bosses: BossRoster,",
                  233: "pub boss_pos: Vec2,", 253: "pub boss_poison_timer: f32,", 254: "pub boss_poison_dps: f32,"})
    lines(BOSS, {8: "BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {", 11: "boss_pos: Vec2,",
                 27: "boss_poison_timer: f32,", 28: "boss_poison_dps: f32,",
                 81: "pub fn others_mut(&mut self) -> impl Iterator<Item = BossMut<'_>> {",
                 82: "self.iter_mut().skip(1)", 155: "self.apply_damage("})
    # Only a noninterference check on this sealed intervening call, no callee effects awarded.
    hazard = "\n".join(texts[BOSS].splitlines()[129:160])
    require(not any(s in hazard for s in ("boss_poison_timer", "boss_poison_dps", "boss_pos")),
            "re-evaluate intervening poison mutation")
    lines(TABLE, {49: "$(pub $copy: &'a mut $copy_ty,)*",
                  194: "$($copy: self.$copy.iter_mut(),)*",
                  236: "type Item = $row_mut<'a>;", 241: "$($copy: self.$copy.next()?,)*"})
    lines(ARENA, {15: "const BOSS_WALL_RADIUS: f32 = 18.; // Not the separate 24-unit damage body.",
                  33: "let clearance = BOSS_WALL_RADIUS + radius;",
                  34: "if d2 < clearance * clearance && d2 > 0.001 {",
                  36: "Some((center + normal * clearance, normal))",
                  45: "structures.structure_type.iter().enumerate().filter_map(|(slot, &kind)| {",
                  46: "(kind == STRUCTURE_WALL && structures.health[slot].is_alive()).then_some(slot)"})
    lines(FILE, {
        422: "crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);",
        423: "update_coop_boss_environment(world, dt);", 424: '#[cfg(feature = "state-observer")]',
        425: "if let Some(obs) = observer.as_deref_mut() { obs.active(world, crate::ecs::observer::Barrier::MovementDone); }",
        428: "update_all_boss_combat_with_presentation(presentation, world, dt);",
        439: "pub fn update_coop_boss_environment(world: &mut World, dt: f32) {",
        443: "for mut player in world.bosses.others_mut() {",
        444: "if !player.boss_health.is_alive() { continue; }",
        445: "if *player.boss_poison_timer > 0.0 {",
        446: "*player.boss_poison_timer = (*player.boss_poison_timer - dt).max(0.0);",
        447: "world.total_damage_dealt_to_boss += player.apply_poison_hazard(*player.boss_poison_dps, dt);",
        448: "if *player.boss_poison_timer <= 0.0 { *player.boss_poison_dps = 0.0; }",
        451: "if pestilence > 0 {", 457: "if in_altar_miasma {",
        458: "let dps = 10.0 + pestilence as f32 * 2.5;",
        459: "world.total_damage_dealt_to_boss += player.apply_poison_hazard(dps, dt);",
        462: "for slot in super::arena::living_wall_slots(structures) {",
        463: "if let Some((pos, _)) = super::arena::separate(*player.boss_pos, structures.pos[slot], structures.radius[slot]) {",
        464: "*player.boss_pos = pos;",
    })


def check_registry(phases, resources, owners, data, registry, rules):
    def one(collection, value, key="id"):
        rows = [r for r in collection if r[key] == value]
        require(len(rows) == 1, "absent or duplicate " + value)
        return rows[0]

    require(registry["data_catalog_sha256"] == rules["data_sha256"], "different data epoch")
    require(owners["bosses"] == OWNER, "not the physical roster owner")
    ds = one(data["datasets"], OWNER)
    st = one(data["physical_storage"], "storage.BossTable")
    require(ds["related_physical_storage_ids"] == [st["id"]] and st["storage_type"] == "BossTable"
            and all(st["column_root_types"].count(v) == 1 for v in
                    ("boss_poison_timer: f32", "boss_poison_dps: f32", "boss_pos: Vec2")), "physical column drift")
    for short, ty in (("bt", "dash_cd+invulnerable_timer+poison_timer+poison_dps:f32"),
                      ("bp", "boss_pos+vel+facing:Vec2/still_time:f32")):
        res = one(registry["authority_resources"], short)
        require(res == resources[short] and res["dataset"] == OWNER and res["owner"] == "BossTable"
                and res["type"] == ty, "wrong field group: " + short)
    node = phases[PHASE]
    require(node == one(registry["systems"], PHASE) and node["checkpoint"] == "P1" and
            node["cfg"] == "stock_and_diagnostic" and node["parallelism"] == "serial" and
            node["order"] == "after Movement incl Age, before barrier" and
            node["apply"] == "poison/miasma and position-only wall separation" and
            node["query"] == "live other slots excluding primary, typed live altar/kind/HP/pos and walls Pos/Radius"
            and all(node["source_refs"].count(f"{FILE}:{n}") == 1 for n in (423,443,444,445,447,451,452,457,459,462,463)),
            "unexpected P1 context")
    require(node["resources"].count(OWNER) == 1 and
            one(registry["dataset_system_join"], OWNER, "dataset")["systems"].count(PHASE) == 1,
            "missing reciprocal roster owner")
    require(registry["editions"]["after_move"] ==
            "current post-movement columns; co-op environment updates later before MovementDone" and
            all(sorted(m for m in node[side] if m.split("@")[0] in ("bt", "bp"))
                == ["bp@after_move", "bt@after_move"] for side in ("reads", "writes")), "wrong epoch or direction")
    for phase, path, n, order, cfg in (
        ("P1.move.route", FILE, 422, "before additional environment", "stock_and_diagnostic"),
        ("P1.move.age", MOVE, 498, "after ordinary Movement gameplay passes", "stock_and_diagnostic"),
        ("P1.move.mark", FILE, 425, "after extra environment", "observed"),
        ("P1.combat.route", FILE, 428, "once after MovementDone", "stock_and_diagnostic"),
    ):
        rec = one(registry["systems"], phase)
        require(rec == phases[phase] and rec["source_refs"].count(f"{path}:{n}") == 1 and
                rec["order"] == order and rec["cfg"] == cfg, "call order drift: " + phase)
    require(one(registry["fences"], PHASE, "from") == {
        "from": PHASE, "to": "P1.combat.route",
        "contract": "after full Movement including coop env before living/terminal combat branch"},
        "movement fence absent")


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    check_sources(texts, rules)
    check_registry(phases, resources, owners, data, registry, rules)
    require(set(tags) == {f"N{i:02d}" for i in range(64)}, "profile family mismatch")
    tests = {t.lower() for t in tags}
    all_cfg = tags | tests
    obs = {t for t in all_cfg if int(t[1:]) in (*range(4, 8), *range(28, 32), *range(36, 40), *range(60, 64))}
    by_coord = {}
    for s in sites:
        if s.target == SIM:
            by_coord.setdefault((s.file, s.line, s.column), []).append(s)

    def point(f, b, n, c, mode, place, call="", cfg=all_cfg, anchor=None):
        key = SIM, f, b, n, c, False, mode, place, call
        matches = by_coord.get((f, n, c), [])
        require(matches == [key] and sites[key] == cfg, f"typed signature/cfg drift: {key}")
        if anchor:
            require(linked.get(key, []).count(anchor) == 1, f"lost anchor {key}")
        return matches[0]

    tick = "ecs::systems::tick::advance_tick"
    point(TICK, tick, 116, 11, "write", "game_time", anchor="P1.dec.clock")
    point(FILE, POST, 422, 84, "borrow-mut", "*", "ecs::systems::movement::update_movement_with_presentation")
    point(FILE, POST, 425, 61, "borrow", "*", "ecs::observer::Observer::<W>::active", obs)
    point(FILE, POST, 428, 60, "borrow-mut", "*", CP + "update_all_boss_combat_with_presentation")
    # Observe every direct edge, but accept only tick:154 -> coop:423 as an ordinary P1 route.
    calls = {
        point(TICK, tick, 154, 56, "borrow-mut", "*", POST),
        point(FILE, WRAP, 409, 50, "borrow-mut", "*", POST),
        point(FILE, CP + "update_post_effects_tick", 405, 69, "borrow-mut", "*", WRAP),
        point(FILE, POST, 423, 34, "borrow-mut", "*", BODY),
        point(TEST, "ecs::systems::arena::tests::slide_and_expiry_match_authority_for_primary_and_guest",
              145, 61, "borrow-mut", "*", BODY, tests),
    }
    require(calls == {s for s in sites if s.call in (POST, BODY, WRAP)}, "unreviewed entry")
    point(FILE, BODY, 439, 37, "param-mut", "*")
    point(FILE, BODY, 443, 29, "borrow-mut", "bosses", "ecs::bosses::BossTable::others_mut")
    point(FILE, BODY, 444, 13, "borrow", "~bosses[].boss_health", "ecs::components::combat::Health::is_alive",
          anchor=PHASE)
    point(FILE, BODY, 445, 13, "read", TIMER, anchor=PHASE)
    for n, col, borrow in ((447, 19, 49), (459, 23, 53)):
        point(FILE, BODY, n, col, "rmw", "total_damage_dealt_to_boss", anchor=PHASE)
        point(FILE, BODY, n, borrow, "borrow-mut", "~bosses[]", POISON)
    point(FILE, BODY, 462, 53, "borrow", "~structures", "ecs::systems::arena::living_wall_slots")
    point(FILE, BODY, 463, 78, "read", "~structures.pos[]", WALL, anchor=PHASE)
    point(FILE, BODY, 463, 100, "read", "~structures.radius[]", WALL, anchor=PHASE)
    links = {}
    head = "target source body line column expanded mode place call leaf owner phase mask direction cfg slot route guard local_order"
    out = ["\t".join(head.split())]
    for n, c, mode, place, call, ty, short, guard, order in ROWS:
        s = point(FILE, BODY, n, c, mode, place, call)
        direction = {"read": "R", "write": "W"}[mode]
        mask = (PHASE, short, short, OWNER, direction, "present", FILE)
        require(pending.get(s) == "mask-only" and not linked.get(s) and resource_for(s) == short and
                directions(s) == direction and [k for k, rows in records.items() for row in rows if row == s] == [mask],
                f"not one fresh exact mask: {s}")
        links[s] = {(PHASE, OWNER)}
        require_binding(s, links[s])
        out.append("\t".join(map(str, (*s, ty, OWNER, PHASE, short + "@after_move", direction,
                                      "N00-63;n00-63", SLOT, ROUTE, guard, order))))
    body = {s for s in sites if s.target == SIM and s.body == BODY}
    require(len(body) == 21 and {s for s in body if pending.get(s) == "mask-only"} == links.keys()
            and links == expected() and Counter(s.mode for s in links) == {"read": 4, "write": 3},
            "wrong scope")
    return "\n".join(out) + "\n", links
