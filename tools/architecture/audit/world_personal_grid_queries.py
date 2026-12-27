"""Exact supplemental P1 Personal Skills shared SpatialGrid receivers, not a general spatial rule."""
import csv
from hashlib import sha256
from io import StringIO
from collect_world import SIM, require

NAME = "world-personal-grid-queries.tsv"
FILE = "src/ecs/systems/skills.rs"
COOP = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
GRID = "src/core/spatial_grid.rs"
HEALTH = "src/ecs/components/combat.rs"
GUARD = "tools/architecture/audit/world_spatial.py"
BODY = "ecs::systems::skills::update_skills_with_presentation"
STEP = "ecs::systems::tick::advance_tick"
LOOP = "ecs::systems::coop::update_all_boss_effects_with_presentation"
CALLEE = "core::spatial_grid::SpatialGrid::query_nearby_into"
P1, OWNER, MASK = "P1.skills.personal", "kernel.spatial-grid", "grid@retained"
P7 = "P7.skills.weapon_scratch"
EPOCH = "previously published derived grid; checks/fallback per caller, not automatically aligned to current HP or rows"
NORM = frozenset(f"N{i:02d}" for i in range(64))
BOTH = NORM | frozenset(t.lower() for t in NORM)
ROUTES_PIN = "02d269c046db3d5e343d7722def308ca0ae32225fb9cf8eb4feccdbd32e08d3f"
PAIRED_KEYS = "2e8a032bc83dc1c1485965a522e59dc94199146798fd49d88c6c962e0498b86d"
SEALS = {
    FILE: "1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64",
    COOP: "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53",
    TICK: "541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18",
    WORLD: "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
    GRID: "2f9abeb0c6d99bb06592e2b49c8efe3b4d4392657812f0bead9d61b1d4803d68",
    HEALTH: "48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4",
    GUARD: "ada86995f402b5482b3afdea015cfdc551e82f39da12161200736b74ca043599",
}
SITES = (
    (254, 27, 252, "FireAura", "boss_pos", "aura_radius", "125 + 5*level :253"),
    (292, 27, 290, "NetherBlaze", "boss_pos", "aura_radius", "175 :291"),
    (405, 27, 403, "BlizzardStorm", "boss_pos", "radius", "220 :404"),
    (628, 31, 620, "ThunderstormWrath", "strike_pos", "120.0", "each of 6 strikes :621-626; boss_pos + random offset"),
    (989, 27, 987, "DivineBell", "boss_pos", "radius", "240 :988"),
    (1013, 27, 1011, "CathedralAura", "boss_pos", "radius", "340 :1012"),
    (1312, 27, 1304, "VampiricAura | WeaponType::SoulFeast", "boss_pos", "aura_radius", "(SoulFeast ? 230 : 140+10*level)*aoe_mult :1305-1311"),
    (1397, 31, 1390, "AbyssalBeam", "target", "beam_rad", "each of 1+bonus_projectiles+extra_proj; tactical or random fallback; 60*aoe_mult :1391-1396"),
    (1434, 31, 1427, "ApocalypseCascade", "strike_pt", "beam_rad", "each of 5+bonus_projectiles+extra_proj; cluster or boss + offset; 85*aoe_mult :1428-1433"),
    (1471, 27, 1464, "ChronoStasis | WeaponType::InfiniteDilation", "boss_pos", "radius", "InfiniteDilation ? 420 : 240*aoe_mult :1465-1470"),
    (1596, 15, 1594, "has_solar_relic", "boss_pos", "solar_rad", "SolarRelic passive, 180 :1591-1595"),
)

def key(file, body, n, c, mode, place, call=""):
    return (SIM, file, body, n, c, False, mode, place, call)

CONTEXT = (
    key(TICK, STEP, 150, 67, "borrow-mut", "*", LOOP),
    key(COOP, LOOP, 320, 27, "borrow", "bosses", "ecs::bosses::BossTable::len"),
    key(COOP, LOOP, 321, 65, "borrow-mut", "*", "ecs::systems::coop::apply_pending_level_ups_with_presentation"),
    key(COOP, LOOP, 329, 18, "borrow", "bosses.boss_health[]", "ecs::components::combat::Health::is_alive"),
    key(COOP, LOOP, 330, 96, "borrow-mut", "*", "ecs::systems::meditation::update_meditation_with_presentation"),
    key(COOP, LOOP, 331, 88, "borrow-mut", "*", BODY),
    key(FILE, BODY, 205, 53, "borrow-mut", "scratch.skills.nearby_mobs", "std::mem::take"),
    key(FILE, BODY, 210, 49, "borrow-mut", "bosses.boss_inventory[].weapons", "std::mem::take"),
    key(FILE, BODY, 1649, 11, "write", "scratch.skills.nearby_mobs"),
)
ROUTE = ("tick:150:67 > coop:320-321 after pending level ups and :323-328 timer > :329 HP.current>0 "
         "> :330 meditation returns > :331:88 > skills:164:81; actor0 before :334 structures, later actors "
         "after it when reached; before tick:154 movement pipeline")
NO_ESCAPE = ("Receiver 0 is &SpatialGrid, return (); values 1/2 are Vec2/f32; argument 3 is the local mutable Vec "
             "taken at :205 and restored at :1649 on normal return. :604 clears output; only copied usize crosses it. "
             "No grid reference is returned, stored or captured. No credit for output writes, grid writes or NLL.")
TERMINALS = ("grid:601-608 clear out first; :291 invalid position/radius returns before any receiver member read; "
             ":271 empty grid reads only entities.len; otherwise short-circuit cols/rows; :274-286 conditionally "
             "offset/inv_cell_size/cols/rows for clipped bounds; Some(bounds) -> :637 backend discriminator. "
             "HashedLinked :641-645 heads[b_idx], entities[curr], next[curr]; DenseLinked :652-657 "
             "cols/heads[row_base+cx]/entities[curr]/next[curr]; linked payload when curr!=-1. "
             "DenseCsr :664-670 cols and csr_offsets[ci], [ci+1], copies entities[start..end] only when start<end.")
HOLD = "P7.skills.weapon_scratch has authority.grid read but no reciprocal kernel.spatial-grid owner; no credit"

def expected():
    return {key(FILE, BODY, n, c, "borrow", "spatial_grid", CALLEE): {(P1, OWNER)}
            for n, c, *_ in SITES}


def require_binding(site, pairs, tags):
    require(expected().get(site) == pairs and pairs == {(P1, OWNER)} and tags == BOTH,
            f"wrong personal grid query receiver, cfg or phase: {site}")


def sources(root):
    return {p: (root / p).read_bytes() for p in SEALS}


def sources_ok(blobs):
    # Source-level (not MIR) interpretation of exact pinned implementation and ordinary call route.
    require(set(blobs) == set(SEALS) and all(sha256(blobs[p]).hexdigest() == d for p,d in SEALS.items()),
            "personal grid query source/old guard drift")
    lines = {p: b.decode("utf-8").splitlines() for p,b in blobs.items()}
    required = {
        WORLD: {433: "pub spatial_grid: SpatialGrid,"},
        TICK: {150: "coop::update_all_boss_effects_with_presentation(presentation, world, dt);",
               154: "coop::update_post_effects_tick_inner(presentation, world, dt,"},
        COOP: {329: "if world.bosses.boss_health[actor].is_alive() {",
               330: "meditation::update_meditation_with_presentation",
               331: "skills::update_skills_with_presentation",
               334: "skills::update_world_structures_with_presentation",
               422: "update_movement_with_presentation("},
        HEALTH: {32: "self.current > 0.0"},
        FILE: {205: "let mut nearby_mobs = std::mem::take(&mut world.scratch.skills.nearby_mobs);",
               213: "for weapon in &mut weapons",
               214: "weapon.cooldown_timer -= dt;",
               215: "if weapon.cooldown_timer <= 0.0",
               222: "match weapon.kind",
               1518: "world.bosses.boss_inventory[actor].weapons = weapons;",
               1594: "if has_solar_relic {",
               1649: "world.scratch.skills.nearby_mobs = nearby_mobs;"},
        GRID: {271: "self.entities.is_empty() || self.cols == 0 || self.rows == 0",
               291: "!pos.is_finite() || !radius.is_finite() || radius < 0.0",
               295: "self.clipped_cell_bounds(pos - pad, pos + pad)",
               601: "pub fn query_nearby_into(&self, pos: Vec2, radius: f32, out: &mut Vec<usize>) {",
               604: "out.clear();", 605: "if let Some(bounds) = self.nearby_cell_bounds(pos, radius)",
               606: "self.extend_nearby_in_bounds(bounds, out);",
               637: "match self.backend", 644: "out.push(self.entities[curr as usize]);",
               656: "out.push(self.entities[curr as usize]);", 669: "if start < end {",
               670: "out.extend_from_slice(&self.entities[start..end]);"},
        GUARD: {89: 'phase.startswith(("P1.move.", "P1.combat."))'},
    }
    require(all(s in lines[p][n-1] for p,gates in required.items() for n,s in gates.items()),
            "personal grid query guard/argument source mismatch")
    for n,c,arm,branch,pos,radius,_ in SITES:
        method = f"spatial_grid.query_nearby_into({pos}, {radius}, &mut nearby_mobs);"
        gate = "WeaponType::"+branch+" => {" if n<1518 else "if has_solar_relic {"
        require(lines[FILE][n-1][c-1:] == method and lines[FILE][arm-1].strip()==gate,
                f"personal grid query source position {n}:{c}")
    return lines


def registry_ok(phases, resources, owners, data, registry):
    p1 = phases[P1]
    p7 = phases[P7]
    grid = resources["grid"]
    inverse = [q["systems"] for q in registry["dataset_system_join"] if q["dataset"] == OWNER]
    require(phases == {q["id"]: q for q in registry["systems"]} and
            resources == {q["id"]: q for q in registry["authority_resources"]},
            "personal grid registry caller mismatch")
    require(p1["checkpoint"] == "P1" and p1["cfg"] == "stock_and_diagnostic" and p1["parallelism"] == "serial" and
            p1["source_refs"].count(COOP+":331")==1 and
            [m for m in p1["reads"] if m.startswith("grid@")] == [MASK] and
            not any(m.startswith("grid@") for m in p1["writes"]) and
            registry["editions"]["retained"] == EPOCH, "personal grid query route/read epoch")
    require(p1["resources"].count(OWNER) == 1 and len(inverse)==1 and inverse[0].count(P1)==1 and
            owners.get("spatial_grid") == OWNER and
            (grid["dataset"],grid["owner"],grid["source"],grid["line"],grid["type"]) ==
            (OWNER,"World.derived",WORLD,433,"SpatialGrid_index_versioned_by_producing_phase") and
            any(q["id"] == OWNER and "World.spatial_grid" in q["owner_key_lifetime"] for q in data["datasets"]),
            "personal grid query reciprocal storage owner")
    require("authority.grid" in p7["reads"] and OWNER not in p7["resources"] and P7 not in inverse[0],
            "personal grid query P7 HOLD drift")


def report(lines):
    stream = StringIO()
    w = csv.writer(stream, delimiter="\t", lineterminator="\n")
    w.writerow("target file body line column expanded mode place callee phase dataset read_mask effect route site_guard arguments branch_input grid_epoch terminals boundary separate_hold pair_sha256 detail_sha256 receiver_line_sha256".split())
    for n,c,_,branch,pos,radius,input_note in SITES:
        site = key(FILE,BODY,n,c,"borrow","spatial_grid",CALLEE)
        guard = ":213-215 due weapon, :222 "+branch if n<1518 else "independent :1591/:1594 SolarRelic after weapons restored"
        w.writerow([*site,P1,OWNER,MASK,"conditional R",ROUTE,guard,
                    f"0 &SpatialGrid; 1 {pos}; 2 {radius}; 3 &mut nearby_mobs",input_note,EPOCH,TERMINALS,
                    NO_ESCAPE,HOLD,PAIRED_KEYS,ROUTES_PIN,sha256(lines[FILE][n-1].encode()).hexdigest()])
    return stream.getvalue()


def resolve(*, sites, pending, tags, blobs, phases, resources, owners, data, registry, linked, used):
    lines = sources_ok(blobs)
    registry_ok(phases, resources, owners, data, registry)
    require(tags == NORM, "personal grid query normal cfg drift")
    want = expected()
    points = {}
    for s in sites:
        if s[:5] in {k[:5] for k in (*CONTEXT, *want)}:
            points.setdefault(s[:5], []).append(s)
    for k in (*CONTEXT, *want):
        require(points.get(k[:5]) == [k] and sites[k] == BOTH,
                f"missing or ambiguous personal grid typed route or cfg: {k}")
    result = {}
    for k, pairs in want.items():
        s = points[k[:5]][0]
        require(pending.get(s) == "borrow" and not linked.get(s) and s not in used,
                f"not a fresh personal grid query receiver: {s}")
        require_binding(s,pairs,sites[s])
        result[s] = pairs
    require(len(result) == 11, "personal grid query receiver count drift")
    return report(lines), result
