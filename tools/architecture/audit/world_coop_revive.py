"""S01.3 ordinary Coop Revives, exact typed calls and conditional terminal effects.

The only route witnessed is advance_tick -> post_effects -> with_presentation.
A direct update_revives API call is NOT assigned a tick phase. The row projection,
iteration handle and roster length are NOT counted as value/HP/position effects.
This is a narrow static proof for the reviewed source; not runtime coverage.
"""
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-coop-revive.tsv"
COOP, TICK, BOSS, WORLD, TABLE, HP = (
    "src/ecs/" + path + ".rs" for path in (
        "systems/coop", "systems/tick", "bosses", "world", "table", "components/combat"))
SEALS = {
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    HP: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
}
PRE = "ecs::systems::coop::"
INNER = PRE + "update_post_effects_tick_inner"
MAIN = PRE + "update_revives_with_presentation"
CLOSURE = MAIN + "::{closure#1}"
ALIVE = "ecs::components::combat::Health::is_alive"
DIST = "glam::Vec2::distance_squared"
BT = "ecs::bosses::BossTable::"
S, P, Q = "P1.rev.snapshot", "P1.rev.commit", "P7.revive.revive_progress"
ROSTER, REV = "kernel.boss.roster", "kernel.coop.soul-link-and-revive"
TAGS = {f"N{i:02}" for i in range(64)}
FULL = TAGS | {t.lower() for t in TAGS}
OWNER = {"bh": ROSTER, "bt": ROSTER, "bp": ROSTER, "rev": REV}
COLS = {"bh": "boss_health: Health", "bp": "boss_pos: Vec2",
        "bt": "boss_invulnerable_timer: f32", "rev": "revive_progress: f32"}
PREVIOUS = {(494, 14): Q, (499, 10): Q, (501, 43): P, (501, 13): P}
PROGRESS = "~bosses[].revive_progress"
HEALTH = "~bosses[].boss_health"
POSITION = "~bosses[].boss_pos"
# complete pinned body, incl. old credits and transfer witnesses
SPEC = {
    (476,82): ("param-mut","*",""),
    (480,25): ("borrow","bosses",BT+"iter"),
    (486,27): ("borrow","bosses",BT+"len"),
    (487,28): ("borrow-mut","bosses",BT+"row_mut"),
    (488,12): ("borrow",HEALTH,ALIVE),
    (489,68): ("read",POSITION,DIST),
    (491,17): ("read",PROGRESS,""),
    (491,50): ("borrow",HEALTH,ALIVE),
    (494,14): ("write",PROGRESS,""),
    (498,13): ("read",PROGRESS,""),
    (499,10): ("rmw",PROGRESS,""),
    (500,13): ("read",PROGRESS,""),
    (501,43): ("read",HEALTH+".max",""),
    (501,13): ("write",HEALTH+".current",""),
    (502,14): ("write","~bosses[].boss_invulnerable_timer",""),
    (504,14): ("write",PROGRESS,""),
    (505,24): ("read",POSITION,""),
}
HOLD = {
    (480,25): "iter producer; filter closure#0 has no separate typed World terminal; not closure#1",
    (486,27): "id column length, not an ID value; no membership read at P1.rev.commit (not snapshot)",
    (487,28): "BossMut(actor) lease only; never a World write by itself",
}
# D means !is_alive(), not <=0 for unordered floats. A is frozen-slice any().
QUAL = "D && A"
DONE = QUAL + " && post499>=REVIVE_SECONDS"
# Physical leaf relative to BossTable; not a write to the scratch alive array.
TERMS = {
    (488,12): (P,"bh","bh@after_combat","boss_health[actor].current","each actor; is_alive via Health:32"),
    (489,68): (P,"bp","bp@after_combat","boss_pos[actor]","D; per invoked any predicate only; prior helper and inclusive radius"),
    (491,17): (P,"rev","rev@after_combat","revive_progress[actor]","!D || !A; before :494 reset"),
    (491,50): (P,"bh","bh@after_combat","boss_health[actor].current","(!D || !A) && progress>0; Health:32"),
    (498,13): (P,"rev","rev@after_combat","revive_progress[actor]",QUAL+"; read before dt test"),
    (500,13): (Q,"rev","authority.boss.revive","revive_progress[actor]",QUAL+"; current after :499 += dt, not ingress"),
    (502,14): (P,"bt","bt@after_revive","boss_invulnerable_timer[actor]",DONE+"; 1.0"),
    (504,14): (P,"rev","rev@after_revive","revive_progress[actor]",DONE+"; reset after ReviveDone"),
    (505,24): (P,"bp","bp@after_combat","boss_pos[actor]",DONE+"; unchanged position copied to local"),
}


def sources(root):
    return {k: (root / k).read_text(encoding="utf8") for k in SEALS}


def check_sources(texts, rules):
    for name, expected in SEALS.items():
        require(sha256(texts[name].encode()).hexdigest() == expected and
                (name == HP or rules["sources"].get(name) == expected), "revive pin " + name)
    checks = {
        TICK: {154: "coop::update_post_effects_tick_inner(presentation, world, dt,"},
        WORLD: {344:"pub use super::bosses::BossTable as BossRoster;", 424:"pub bosses: BossRoster,"},
        BOSS: {8:"BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {", 10:"id: PlayerId,",
               11:"boss_pos: Vec2,", 16:"boss_invulnerable_timer: f32,", 32:"revive_progress: f32,",
               45:"boss_health: Health,"},
        TABLE: {49:"$(pub $copy: &'a mut $copy_ty,)*", 50:"$(pub $borrow: &'a mut $borrow_ty,)*",
                109:"pub fn len(&self) -> usize { self.$first.len() }",
                164:"pub fn row_mut(&mut self, index: usize) -> $row_mut<'_> {",
                167:"$($copy: &mut self.$copy[index],)*", 168:"$($borrow: &mut self.$borrow[index],)*",
                188:"(0..self.len()).map(|i| self.row(i))"},
        HP: {22:"pub current: f32,", 23:"pub max: f32,", 31:"pub fn is_alive(&self) -> bool {",
             32:"self.current > 0.0"},
        COOP: {428:"update_all_boss_combat_with_presentation(presentation, world, dt);",
               433:"update_revives_with_presentation(presentation, world, dt);",
               477:"let mut alive_positions = [Vec2::ZERO; MAX_BOSSES];",
               480:"for player in world.bosses.iter().filter(|player| player.boss_health.is_alive()) {",
               481:"alive_positions[alive_count] = player.boss_pos;", 482:"alive_count += 1;",
               484:"let alive_slice = &alive_positions[..alive_count];",
               486:"for actor in 0..world.bosses.len() {",
               487:"let player = world.bosses.row_mut(actor);",
               488:"if player.boss_health.is_alive()",
               489:"|| !alive_slice.iter().any(|pos| pos.distance_squared(*player.boss_pos) <= REVIVE_RADIUS * REVIVE_RADIUS)",
               491:"if *player.revive_progress > 0.0 && !player.boss_health.is_alive() {",
               494:"*player.revive_progress = 0.0;", 495:"continue;",
               498:"if *player.revive_progress == 0.0 && dt > 0.0 { presentation.push_audio(AudioEvent::ReviveStart); }",
               499:"*player.revive_progress += dt;", 500:"if *player.revive_progress >= REVIVE_SECONDS {",
               501:"player.boss_health.current = (player.boss_health.max * REVIVE_HEALTH_FRACTION).max(1.0);",
               502:"*player.boss_invulnerable_timer = 1.0;", 503:"presentation.push_audio(AudioEvent::ReviveDone);",
               504:"*player.revive_progress = 0.0;", 505:"let pos = *player.boss_pos;"},
    }
    for file, anchors in checks.items():
        lines = texts[file].splitlines()
        for n, value in anchors.items():
            require(lines[n-1].strip() == value, f"revive order/control drift {file}:{n}")


def check_contracts(phases, resources, owners, data, registry, rules):
    from check_world import check_registry
    require((phases,resources) == check_registry(data,registry), "revive stale registry")
    edition = registry["editions"]
    require(edition["revive_prior"] == "alive-position snapshot after Combat and before any ordinary Revives row writes"
            and edition["after_revive"] == "current ordinary revive output, no new helpers during that same pass"
            and edition["after_combat"] == "same Combat barrier epoch, serial TTL/HP/compaction changes; committed information may differ after each ordered pass",
            "revive edition")
    for a,b in (("P1.combat.phylactery",S),(S,P),(P,"P1.rng.commit")):
        require(sum((f["from"],f["to"]) == (a,b) for f in registry["fences"]) == 1, "revive fence")
    s,p,q = phases[S], phases[P], phases[Q]
    for row, refs in ((s,[433,481]),(p,[487,492,498,501,503,506]),(q,[486,492,494,498,499,501])):
        require(row["source_refs"] == [f"{COOP}:{n}" for n in refs] and
                {ROSTER,REV} <= set(row["resources"]) and not rules["phase"].get(row["id"]),
                "revive anchors/resources")
    require(s["cfg"] == p["cfg"] == "stock_and_diagnostic" and s["parallelism"] == p["parallelism"] == "serial"
            and s["reads"] == ["bh@after_combat","bp@after_combat","bid@now"]
            and s["writes"] == ["alive@revive_prior"]
            and s["order"] == "before per-slot revive; newly revived helps next tick"
            and p["reads"] == ["alive@revive_prior","bh@after_combat","bp@after_combat","rev@after_combat","rules@now"]
            and p["writes"] == ["rev@after_revive","bh@after_revive","bt@after_revive","sink@view"]
            and p["query"] == "downed player and within inclusive radius from prior alive snapshot"
            and p["order"] == "packed slot updates and ordered break/start/done"
            and q["cfg"] == "ordinary authority shared sim crate, no external/codec branch"
            and q["source_epoch"] == "current target HP/pos plus fixed same-phase before-revive helper poses"
            and q["reads"].count("revive.alive_prior") == 1
            and all(q[f].count("authority.boss.revive") == 1 for f in ("reads","writes")),
            "revive stage or current epoch")
    storage, = [d for d in data["physical_storage"] if d["storage_type"] == "BossTable"]
    require(owners["bosses"] == storage["current_family"] == ROSTER and storage["id"] == "storage.BossTable"
            and storage["owner_authority"] == f"{WORLD}:424" and storage["physical_columns"] == 38
            and len(storage["column_root_types"]) == 38, "revive physical root")
    require(resources["alive"]["dataset"] == REV and resources["alive"]["owner"] == "Revives"
            and resources["alive"]["storage"] == "lexical prior-to-revive snapshot", "revive snapshot")
    for key, col in COLS.items():
        require(resources[key]["dataset"] == OWNER[key] and resources[key]["owner"] == "BossTable" and
                storage["column_root_types"].count(col) == 1, "revive column " + key)


def binding(site):
    """Independent whitelist for the supplemental adapter."""
    coord = site.line, site.column
    require(coord in TERMS and site.target == SIM and site.file == COOP and not site.expanded
            and site.body == (CLOSURE if site.line == 489 else MAIN)
            and (site.mode,site.place,site.call) == SPEC[coord], "not a revive terminal")
    phase, resource = TERMS[coord][:2]
    return phase, OWNER[resource]


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    check_sources(texts, rules)
    check_contracts(phases, resources, owners, data, registry, rules)
    require(tags == TAGS, "incomplete revive profiles")
    locations = {}
    for s in sites:
        if s.target == SIM and s.file in (COOP,TICK):
            locations.setdefault((s.file,s.line,s.column), []).append(s)

    def exact(file, n, c, body, mode, place, call):
        matches = locations.get((file,n,c), ())
        require(len(matches) == 1 and matches[0][2:] == (body,n,c,False,mode,place,call)
                and sites[matches[0]] == FULL, f"revive HIR drift {file}:{n}:{c}")
        return matches[0]

    exact(TICK,154,56,"ecs::systems::tick::advance_tick","borrow-mut","*",INNER)
    exact(COOP,428,60,INNER,"borrow-mut","*",PRE+"update_all_boss_combat_with_presentation")
    exact(COOP,433,52,INNER,"borrow-mut","*",MAIN)
    by = {k:exact(COOP,*k,CLOSURE if k[0] == 489 else MAIN,*values) for k,values in SPEC.items()}
    require(set(by.values()) == {s for s in sites if s.target == SIM and
            (s.body == MAIN or s.body.startswith(MAIN+"::"))}, "revive body or closure drift")
    rows = ["line\tcolumn\tbody\tmode\tplace\tcallee\tdecision\tphase\tdataset\tleaf\taccess\tmask\tcondition_or_hold"]
    bindings = {}
    for point,x in sorted(by.items()):
        if x.mode.startswith("param-"):
            require(x not in pending, "revive parameter misclassified")
            continue
        if directions(x):
            # compare_masks normalizes closure keys; raw identity must have
            # passed exact() above. Never use a normalized body for a credit.
            short = resource_for(x)
            key = (P, short, short, OWNER[short], directions(x), "present", COOP)
            normalized = x._replace(body=MAIN)
            require(records.get(key, []).count(normalized) == 1, f"revive missing mask {x}")
        if point in PREVIOUS:
            require(x not in pending and linked.get(x, []) == [PREVIOUS[point]], "revive predecessor drift")
            continue
        reason = "mask-only" if directions(x) else x.mode
        require(pending.get(x) == reason and not linked.get(x), "not a fresh revive site")
        prefix = (*point,x.body,x.mode,x.place,x.call or "-")
        if point in HOLD:
            row = (*prefix,"HOLD","-","-","-","-","-",HOLD[point])
        else:
            phase, short, mask, leaf, guard = TERMS[point]
            scope, dataset = binding(x)
            direction = directions(x) or ("R" if x.call == ALIVE else "")
            require(direction in ("R","W") and resource_for(x) == short and scope == phase
                    and dataset in phases[phase]["resources"]
                    and phases[phase]["reads" if direction=="R" else "writes"].count(mask) == 1,
                    "revive unregistered terminal")
            bindings[x] = {(scope,dataset)}
            row = (*prefix,"BOUND",scope,dataset,leaf,direction,mask,guard)
        rows.append("\t".join(map(str,row)))
    require(len(bindings) == 9 and len(rows) == 13, "revive count drift")
    return "\n".join(rows)+"\n", bindings

