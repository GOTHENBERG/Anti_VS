"""Three reviewed GemTable.pos terminals. No credit for the iterator loans.
Requires sealed typed HIR, existing successful registry + mask verification,
and exact unresolved queue after loading all previously approved proofs."""
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-gem-motion.tsv"
MOV, TICK, COOP = ["src/ecs/systems/" + n + ".rs" for n in ("movement","tick","coop")]
WORLD, BOSS, TABLE, GEMS = ["src/ecs/" + n + ".rs" for n in ("world","bosses","table","gems")]
SOURCES = {
    MOV: "81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    GEMS: "604f554bca3128a7fd6c30be3fa24aa081ea6ddb74b4ae7cee8c8f059e8ee336",
}
P1 = "P1.move.gems"
P7 = "P7.movement.gem_pull"
MOVE = "ecs::systems::movement::update_movement_with_presentation"
INNER = "ecs::systems::coop::update_post_effects_tick_inner"
DATASET = "kernel.gems"
POS = "authority.gem.pos"
CAPS = (
    (455,33,"borrow","bosses","ecs::bosses::BossTable::iter",(P7,)),
    (462,14,"borrow","gems.is_magnet","core::slice::<impl [T]>::iter",()),
    (465,24,"borrow","gems.pos","core::slice::<impl [T]>::iter",(P7,)),
    (474,30,"borrow-mut","gems.pos","core::slice::<impl [T]>::iter_mut",(P1,P7)),
)
# Note the :480 read precedes radius, lower bound and nearest checks.
SPEC = (
    (480,55,"read","glam::Vec2::distance_squared","R",
     "per gem, per living candidate passing !global || holder; before radius/nearest tests"),
    (490,42,"read","","R","Some(best_target); same slot before update, no intervening write"),
    (492,18,"rmw","","RW","Some(best_target); one += per selected slot; preserves dt grouping"),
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
                  443: "pub gems: super::gems::GemTable,"})
    check(GEMS, {
        4: 'super::table::packed_table! {',
        5: 'GemTable, SoulGemEntity, GemRef, GemMut, GemIterMut {',
        6: 'copy {',
        8: 'pos: Vec2,',
        10: 'is_magnet: bool, // Спец-предмет "Магнит",',
    })
    check(BOSS, {
        7: 'super::table::packed_table! {',
        8: 'BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {',
        9: 'copy {',
        11: 'boss_pos: Vec2,',
    })
    check(TABLE, {
        6: 'pub struct Column<T>(pub(super) Vec<T>);',
        9: 'type Target = [T];',
        16: 'impl<T> DerefMut for Column<T> {',
        17: 'fn deref_mut(&mut self) -> &mut [T] {',
        18: '&mut self.0',
        34: '$(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*',
        187: "pub fn iter(&self) -> impl DoubleEndedIterator<Item = $row<'_>> + ExactSizeIterator + Clone {",
        188: '(0..self.len()).map(|i| self.row(i))',
    })
    check(TICK, {
        154: 'coop::update_post_effects_tick_inner(presentation, world, dt,',
    })
    check(COOP, {
        422: 'crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);',
        423: 'update_coop_boss_environment(world, dt);',
    })
    check(MOV, {
        160: 'pub fn update_movement_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {',
        163: 'let boss_pos = world.bosses.boss_pos[0];',
        165: 'let primary_boss_alive = world.bosses.boss_health[0].is_alive();',
        424: 'if pestilence_lvl > 0 {',
        428: 'let boss_pos = world.bosses.boss_pos[0];',
        436: '}',
        440: 'for slot in super::arena::living_wall_slots(structures) {',
        441: 'if let Some((pos, normal)) = super::arena::separate(world.bosses.boss_pos[0], structures.pos[slot], structures.radius[slot]) {',
        442: 'world.bosses.boss_pos[0] = pos;',
        453: 'let mut magnet_bosses = [(Vec2::ZERO, 0.0, false); MAX_BOSSES];',
        454: 'let mut magnet_count = 0;',
        455: 'for (slot, player) in world.bosses.iter().enumerate() {',
        457: 'let (pos, alive) = if slot == 0 { (boss_pos, primary_boss_alive) } else { (player.boss_pos, player.boss_health.is_alive()) };',
        458: 'if !alive { continue; }',
        459: 'let r = player.boss_inventory.get_effective_magnet_radius();',
        460: 'let r_sq = r * r;',
        461: 'let picked_magnet = world',
        462: '.gems',
        463: '.is_magnet',
        464: '.iter()',
        465: '.zip(world.gems.pos.iter())',
        466: '.any(|(&is_magnet, gem_pos)| is_magnet && gem_pos.distance_squared(pos) < r_sq);',
        467: 'magnet_bosses[magnet_count] = (pos, r_sq, picked_magnet);',
        468: 'magnet_count += 1;',
        469: '}',
        471: 'let magnet_bosses = &magnet_bosses[..magnet_count];',
        472: 'if !magnet_bosses.is_empty() {',
        473: 'let any_magnet_active = magnet_bosses.iter().any(|&(_, _, m)| m);',
        474: 'for gem_pos in world.gems.pos.iter_mut() {',
        475: 'let mut best_target: Option<(Vec2, f32, bool)> = None;',
        476: 'for &(b_pos, r_sq, b_magnet) in magnet_bosses {',
        477: 'if any_magnet_active && !b_magnet {',
        478: 'continue;',
        479: '}',
        480: 'let dist_sq = b_pos.distance_squared(*gem_pos);',
        481: 'if (any_magnet_active || dist_sq < r_sq)',
        482: '&& dist_sq > 1.0',
        483: '&& best_target.map_or(true, |(_, best_sq, _)| dist_sq < best_sq)',
        484: '{',
        485: 'best_target = Some((b_pos, dist_sq, any_magnet_active));',
        486: '}',
        487: '}',
        488: 'if let Some((target_pos, dist_sq, is_global_magnet)) = best_target {',
        489: 'let dist = dist_sq.sqrt().max(1.0);',
        490: 'let dir = (target_pos - *gem_pos) / dist;',
        491: 'let pull_speed = if is_global_magnet { 550.0 } else { 280.0 };',
        492: '*gem_pos += dir * (pull_speed * dt);',
        493: '}',
        494: '}',
        495: '}',
    })

    lines = texts[MOV].splitlines()
    require([n for n in range(160,458) if "let boss_pos =" in lines[n-1]] == [163,428] and
            [n for n in range(160,458) if "let primary_boss_alive =" in lines[n-1]] == [165],
            "changed primary capture")
    require([n for n in range(160,496) if "world.gems" in lines[n-1]] == [465,474],
            "unexpected direct gem access")


def registry_contract(phases, resources, owners, registry, data, rules):
    for path, digest in SOURCES.items():
        # GemTable macro declaration has its own seal; no invented effects source.
        if path != GEMS:
            require(rules["sources"].get(path) == digest, "wrong rules source " + path)
    editions = registry["editions"]
    require(editions["now"] == "current same tick, honoring earlier writer order" and
            editions["after_move"] == "current post-movement columns; co-op environment updates later before MovementDone",
            "wrong epoch")
    p, q = phases[P1], phases[P7]
    require(p["id"] == P1 and p["checkpoint"] == "P1" and
            p["cfg"] == "stock_and_diagnostic" and p["parallelism"] == "serial" and
            p["reduction"] == "strict tie visit order" and p["apply"] == "gem pos updates" and
            p["order"] == "late Movement after primary hazards, before other-Boss environment; earlier slot0 sample vs current remaining roles" and
            p["query"] == "primary copied before-hazard position/alive only; current other Boss positions/alive and current inventory magnet radius reread in gem loop",
            "unexpected P1 order")
    require(q["id"] == P7 and q["checkpoint"] == "P7" and
            q["cfg"] == "ordinary authority shared sim crate, no external/codec branch" and
            q["parallelism"] == "same World ordered source stage, except qualified same-slot MotionRow partition" and
            q["order"] == q["reduction"] == "gather eligible role samples then stable gem order, strict tie rule preserves first candidate." and
            q["source_epoch"] == "primary copied pos/alive at Movement entry; other current applicable roles reread in this pass after primary hazards, before co-op environment" and
            q["apply"] == "only position update before later Gem merge/pickup." and
            q["reads"] == ["motion.boss_targets", "authority.boss.hp", "authority.boss.motion",
                           "authority.boss.inventory", POS, "authority.gem.magnet"] and q["writes"] == [POS],
            "unexpected P7 flow")
    require(phases["P1.move.route"]["source_refs"] == [COOP+":422"] and
            COOP+":423" in phases["P1.move.env"]["source_refs"] and
            p["source_refs"] == [MOV+":474"] and
            q["source_refs"] == [f"{MOV}:{i}" for i in (453,455,457,465,474,488)], "missing route")
    require(resources["g"]["owner"] == "GemTable" and resources["g"]["type"] == "id:usize/pos:Vec2/xp:f32/magnet:bool" and
            owners["gems"] == resources["g"]["dataset"] == DATASET, "wrong GemTable owner")
    rev, = [j for j in registry["dataset_system_join"] if j["dataset"] == DATASET]
    for phase in (p,q):
        require(phase["resources"].count(DATASET) == rev["systems"].count(phase["id"]) == 1,
                "broken dataset backlink")
    storage, = [s for s in data["physical_storage"] if s["storage_type"] == "GemTable"]
    ds, = [s for s in data["datasets"] if s["id"] == DATASET]
    require(storage["id"] == "storage.GemTable" and storage["current_family"] == DATASET and
            storage["owner_authority"] == WORLD+":443" and storage["physical_columns"] == 4 and
            storage["column_root_types"] == ["id: usize", "pos: Vec2", "xp_value: f32", "is_magnet: bool"] and
            ds["related_physical_storage_ids"].count(storage["id"]) == 1,"wrong physical storage")
    for side, expected in (("reads", ["g@now","bid@now","bp@before_move","bh@before_move",
                                       "bp@after_move","bh@after_move","bi@now"]), ("writes",["g@after_move"])):
        require(p[side] + rules["phase"].get(P1,{}).get(side,[]) == expected, "wrong actual P1 mask")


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

    # Witnesses of the capture and later write only. No promotion for these sites.
    exact(163,26,"read","bosses.boss_pos[]")
    exact(165,36,"borrow","bosses.boss_health[]","ecs::components::combat::Health::is_alive")
    wall = exact(442,19,"write","bosses.boss_pos[]")
    require(wall not in pending and linked.get(wall, []).count("P7.movement.primary_hazards")==1,
            "lost wall-response predecessor")
    caps = set()
    for n, col, mode, place, callee, anchors in CAPS:
        site = exact(n,col,mode,place,callee)
        # Source refs are coordinates, not accepted typed value-effect links.
        coords = tuple(k for k in (P1,P7) if f"{MOV}:{n}" in phases[k]["source_refs"])
        require(not linked.get(site) and coords == anchors
                and pending.get(site) == mode, "capability is not a value")
        caps.add(site)
    claims = {}
    lines = ["target\tfile\tbody\tline\tcolumn\tmode\tplace\tcallee\tphase\tdataset\ttype\treads\twrites\trefinement\tcondition"]
    for n,col,mode,callee,direction,guard in SPEC:
        site = exact(n,col,mode,"~gems.pos[]",callee)
        key = (P1, "g", "g", DATASET, direction, "present", MOV)
        require(site not in claims and pending.get(site) == "mask-only" and
                directions(site) == direction and resource_for(site) == "g" and
                records.get(key,[]).count(site)==1 and not linked.get(site),
                "not a unique unclaimed terminal or wrong mask")
        claims[site] = (P1, DATASET)
        lines.append("\t".join(map(str,(SIM,MOV,MOVE,n,col,mode,site.place,callee or "-",P1,DATASET,"Vec2",
                     "g@now","g@after_move" if direction=="RW" else "-",P7+":"+POS,guard))))
    scope = {s for s in sites if s.target==SIM and s.file==MOV and s.body==MOVE and 453<=s.line<=495}
    for site in claims:
        require(sum(group.count(site) for group in records.values()) == 1, "unexpected second mask")
    require(scope == caps.union(claims) and not caps.intersection(claims), "unreviewed HIR within loop")
    return "\n".join(lines)+"\n",claims
