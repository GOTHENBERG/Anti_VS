"""Audited static radial slice: World receivers versus detached table effects.

A proof is a typed call path and a matching direction at an exact reviewed
owner and phase, not an execution count. Only the three grid receivers have
full value-read witnesses. The aliases, identity-length checks, conditional
table delegates and whole World carriers are *not* promoted by this module.
"""
from collections import defaultdict
from hashlib import sha256

from check_world import SIM, OWNERS, Site, check_registry
from collect_world import require

COMBAT = "src/ecs/systems/combat.rs"
COOP = "src/ecs/systems/coop.rs"
MOBS = "src/ecs/mobs.rs"
GRID = "src/core/spatial_grid.rs"
HEALTH = "src/ecs/components/combat.rs"
PINS = {
    COMBAT: "549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    MOBS: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    GRID: "14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092",
    HEALTH: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    "src/ecs/world.rs": "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    "src/ecs/table.rs": "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
}
C = "ecs::systems::combat::"
U = "ecs::systems::coop::"
BURST = C+"apply_radial_mob_burst"
LEAF = C+"apply_radial_hit_to_mob"
CLOSURE = BURST+"::{closure#0}"
BOSS = C+"apply_damage_to_boss_slot"
REVIVE = C+"apply_phylactery_revives"
UPDATE = C+"update_combat_with_presentation"
GATE = U+"update_all_boss_combat_with_presentation"
G = "core::spatial_grid::SpatialGrid::"
M = "ecs::mobs::MobTable::"
GM, MT, HP = "kernel.spatial-grid", "kernel.mobs", "kernel.mob.health-status-resistance"
P1, P7 = "P1.combat.", "P7.combat."
STANDARD = {f"N{i:02d}" for i in range(64)}
ALL = STANDARD | {t.lower() for t in STANDARD}
# Prove only the exact receiver. A collocated borrow of unrelated storage
# must never inherit a witness. The closure ID is not normalized.
SITES = {
    (346,15):(BURST, "borrow", "spatial_grid", G+"is_empty"),
    (346,48):(BURST, "borrow", "spatial_grid", G+"len"),
    (346,76):(BURST, "borrow", "mobs", M+"len"),
    (348,35):(BURST, "borrow", "spatial_grid", ""),
    (349,31):(BURST, "borrow-mut", "mobs", ""),
    (350,9):(BURST, "borrow", "~spatial_grid", G+"query_aabb_unique"),
    (351,37):(CLOSURE, "borrow-mut", "~mobs", LEAF),
    (354,30):(BURST, "borrow", "mobs", M+"len"),
    (355,48):(BURST, "borrow-mut", "mobs", LEAF),
    (389,36):(BOSS, "borrow-mut", "*", BURST),
    (397,32):(BOSS, "borrow-mut", "*", BURST),
    (1566,32):(REVIVE, "borrow-mut", "*", BURST),
}
GRID_READS = {
    (346,15): ("SpatialGrid.entities.is_empty", "every entered burst"),
    (346,48): ("SpatialGrid.entities.len", "nonempty grid; before comparing packed count"),
    (350,9): ("SpatialGrid.query_aabb_unique", "nonempty && equal counts; query checks bounds; callback not guaranteed"),
}
DEFER = {
    (346,76): "nonempty guard reads visible.id.len, not id values; missing membership read",
    (354,30): "dense fallback uses visible.id.len, not id values; missing membership read",
    (348,35): "shared alias producer, not a terminal; query receiver at 350:9",
    (349,31): "mutable alias producer, not a terminal; closure argument at 351:37",
    (351,37): "captured mutable table via closure; see leaf effects, row copy set not fully certified",
    (355,48): "inline table reborrow; see leaf effects, row copy set not fully certified",
    (389,36): "whole World transfer: +0 impulse, row copies and membership not fully registered",
    (397,32): "whole World transfer: +0 impulse, row copies and membership not fully registered",
    (1566,32): "whole World transfer: 480 impulse, missing current grid, position, HP/credit and velocity contract",
}
# P1 phase, entry span, body, optional boss-helper span, P7 phase.
ROUTES = (
    ("mob",422,40,"resolve_mob_contacts",(550,49),"mob_contacts"),
    ("kamikaze",424,47,"resolve_kamikaze_explosions",(650,21),"kamikaze"),
    ("fifo",426,39,"apply_queued_damage",(697,61),"fifo"),
    ("projectiles",427,47,"resolve_projectile_contacts",(1073,63),"director_projectiles"),
    ("phylactery",438,44,"apply_phylactery_revives",None,"phylactery"),
)
# The typed caller anchors differ between index coarse-grain and detailed
# authority phases. Fix the pre-retirement index at the movement/entry repair
# epoch only for these pre-expiry callers, not Phylactery (post-compaction).
GRID_PHASES = {
    P1+"mob": (422, "grid@after_move"),
    P1+"fifo": (426, "grid@after_move"),
    P1+"projectiles": (427, "grid@after_move"),
    P7+"fifo": (697, "authority.grid"),
    P7+"director_projectiles": (1073, "authority.grid"),
}
PROFILE_ROUTES = {
    389: ("barrier && shroud; early return", "220.0", "200.0", "0.0"),
    397: ("!barrier && shroud; before debit", "150.0", "75.0", "0.0"),
    1566: ("drained revive tuple after once-only passive gate", "320.0", "160.0", "480.0"),
}

def physical_sources(src):
    # Named witnesses make branch and receiver assumptions auditable, and
    # the full reviewed source digest covers enclosing control flow.
    lines = {p: src[p].splitlines() for p in PINS}
    def at(file, n, expr):
        require(lines[file][n-1].strip() == expr, f"radial flow changed: {file}:{n}")
    at(COOP,374,"if world.any_boss_alive() {")
    at(COMBAT,412,"if world.spatial_grid.len() != world.mobs.len() {")
    at(COMBAT,415,"world.rebuild_spatial_grid();")
    at(COMBAT,1305,"world.rebuild_spatial_grid();")
    at(COMBAT,368,"if !amount.is_finite() || amount <= 0.0 || !world.bosses.boss_health[slot].is_alive() {")
    at(COMBAT,374,"let shroud = player.boss_inventory.has_weapon(WeaponType::BloodEmperorShroud);")
    at(COMBAT,375,"let triggered = if player.boss_inventory.astral_cloak_charges > 0 {")
    at(COMBAT,384,"if barrier_triggered {")
    at(COMBAT,387,"if has_shroud {")
    at(COMBAT,391,"return 0.0;")
    at(COMBAT,394,"if has_shroud {")
    at(COMBAT,1545,"if !player.boss_health.is_alive()")
    at(COMBAT,1546,"&& player.boss_inventory.has_passive(PassiveType::RevivalPhylactery)")
    at(COMBAT,1547,"&& !player.boss_inventory.has_used_phylactery_revive")
    at(COMBAT,1552,"phylactery_bursts.push((*player.id, *player.boss_pos));")
    at(COMBAT,1555,"for (boss_id, rev_pos) in phylactery_bursts.drain(..) {")
    for line, (_,radius,amount,impulse) in PROFILE_ROUTES.items():
        center = "rev_pos" if line==1566 else "boss_pos"
        at(COMBAT,line,f"apply_radial_mob_burst(world, {center}, {radius}, {amount}, {impulse}, Some(boss_id));")
    at(COMBAT,346,"if !world.spatial_grid.is_empty() && world.spatial_grid.len() == world.mobs.len() {")
    at(COMBAT,348,"let spatial_grid = &world.spatial_grid;")
    at(COMBAT,349,"let mobs = &mut world.mobs;")
    at(COMBAT,350,"spatial_grid.query_aabb_unique(center - pad, center + pad, |mob_idx| {")
    at(COMBAT,351,"apply_radial_hit_to_mob(mobs, mob_idx, center, radius_sq, damage, knockback_impulse, owner_boss_id);")
    at(COMBAT,354,"for slot in 0..world.mobs.len() {")
    at(COMBAT,355,"apply_radial_hit_to_mob(&mut world.mobs, slot, center, radius_sq, damage, knockback_impulse, owner_boss_id);")
    at(COMBAT,316,"mobs: &mut crate::ecs::mobs::MobTable,")
    at(COMBAT,324,"let Some(&pos) = mobs.visible().positions().get(slot) else { return };")
    at(COMBAT,327,"if dist_sq < radius_sq {")
    at(COMBAT,328,"let mob = mobs.row_mut(slot);")
    at(COMBAT,329,"let applied = mob.health.take_attributed_damage(damage, mob.last_hit_boss_id, owner_boss_id);")
    at(COMBAT,330,"if applied > 0.0 && knockback_impulse > 0.0 && dist_sq > 1.0 && !mob.knockback_immune {")
    at(COMBAT,331,"*mob.vel += (diff / dist_sq.sqrt()) * knockback_impulse;")
    for n, x in (
        (91,"self.id.len()"), (128,"&self.pos"), (299,"self.visible.len()"), (404,"&self.visible"),
        (508,"vel: &mut self.visible.vel[slot],"), (510,"health: &mut self.visible.health[slot],"),
        (518,"knockback_immune: self.simulation.knockback_immune[slot],"),
        (527,"last_hit_boss_id: &mut self.simulation.last_hit_boss_id[slot],")):
        at(MOBS,n,x)
    for n, x in (
        (170,"self.entities.len()"), (175,"self.entities.is_empty()"),
        (748,"if let Some(bounds) = self.clipped_cell_bounds(min_pos, max_pos) {"),
        (749,"self.visit_bounds_unique(bounds, &mut f);"),
        (765,"self.visit_cell_unique(cx, cy, &mut visited, f);"),
        (773,"self.visit_cell_unchecked(cx, cy, f);"),
        (596,"self.visit_cell_unchecked(cx, cy, f);"),
        (528,"f(self.entities[curr as usize]);"),(536,"f(self.entities[curr as usize]);"),
        (544,"for &e in &self.entities[start..end] {"), (545,"f(e);")):
        at(GRID,n,x)
    for n,x in (
        (32,"self.current > 0.0"),
        (38,"if !self.is_alive() || !amount.is_finite() || amount <= 0.0 {"),
        (42,"self.current = (before - amount).max(0.0);"),
        (53,"let applied = self.take_damage(amount);"),
        (54,"if applied > 0.0 && owner_boss_id.is_some() {"),
        (55,"*last_hit_boss_id = owner_boss_id;")):
        at(HEALTH,n,x)
    for path, pin in PINS.items():
        require(sha256(src[path].encode()).hexdigest()==pin, f"radial source digest changed: {path}")


def structural_calls(preview):
    # The structural driver accepts the full inline borrow at :355:37;
    # the World driver points to its place at :355:48. Do not join by line.
    have = set()
    for row in preview:
        if len(row)!=11:
            raise ValueError("unexpected structural schema")
        if row[0]==SIM and row[1]==COMBAT and (row[4]==LEAF or row[9]==LEAF):
            require((row[5],row[7],row[8],row[10])==("False","::ecs::mobs::MobTable","","ffffffffffffffff/ffffffffffffffff"), "wrong typed MobTable argument")
            key = (int(row[2]),int(row[3]),row[4],row[6],row[9])
            require(key not in have, "duplicate structural evidence")
            have.add(key)
    require(have=={(328,19,LEAF,"receiver",M+"row_mut"),
                   (351,37,CLOSURE,"argument",LEAF),
                   (355,37,BURST,"argument",LEAF)}, "detached table receiver or wrong closure")


def check_owners(phases, resources, data, registry):
    require(OWNERS["mobs"]==MT and OWNERS["spatial_grid"]==GM, "World root owner drift")
    for short, owner, dataset in (("grid","World.derived",GM),("mi","MobTable",MT),("mv","MobTable",MT),("mh","MobTable",HP)):
        require((resources[short]["owner"],resources[short]["dataset"])==(owner,dataset), "wrong registry owner "+short)
    require(resources["grid"]["type"]=="SpatialGrid_index_versioned_by_producing_phase" and
            resources["mi"]["type"]=="id:usize/tier:u8/is_hero:bool/owner_hero_id:Option<usize>",
            "grid/index versus identity type drift")
    storage = {x["storage_type"]: x for x in data["physical_storage"]}["MobTable"]
    columns = [x.replace(" ","") for x in storage["column_root_types"]]
    require(storage["current_family"]==MT and all(columns.count(c)==1 for c in
        ["id:usize","pos:Vec2","health:Health","last_hit_boss_id:Option<u8>","vel:Vec2","knockback_immune:bool"]), "physical MobTable schema mismatch")
    require(registry["editions"]["after_move"]=="current post-movement columns; co-op environment updates later before MovementDone", "grid epoch changed")
    require(all(f"{COOP}:{i}" in phases[P1+"route"]["source_refs"] for i in (374,375,428)), "unregistered living route")
    init=phases[P1+"init"]
    require("grid@after_move" in init["writes"] and f"{COMBAT}:415" in init["source_refs"], "entry repair epoch not pinned")
    for phase,(anchor,mask) in GRID_PHASES.items():
        node=phases[phase]
        cfg = "living_combat" if phase.startswith(P1) else "ordinary authority shared sim crate, no external/codec branch"
        require(node["cfg"]==cfg and f"{COMBAT}:{anchor}" in node["source_refs"] and
                node["resources"].count(GM)==1 and node["reads"].count(mask)==1,
                "missing grid owner/direction/anchor: "+phase)
        if phase.startswith(P1):
            require([m for m in node["reads"] if m.partition("@")[0]=="grid"]==[mask], "ambiguous grid epoch")
    for key in (P1+"kamikaze", P1+"phylactery", P7+"mob_contacts", P7+"kamikaze", P7+"phylactery"):
        require(GM not in phases[key]["resources"], "recheck missing grid joins: "+key)
    for _,_,_,_,_,label in ROUTES:
        require("authority.mob.membership" not in phases[P7+label]["reads"], "recheck membership mask")
    require("authority.mob.membership" in phases[P7+"same_count_gate"]["reads"], "membership source changed")
    for key in (P7+"fifo",P7+"director_projectiles"):
        node=phases[key]
        require({MT,HP} <= set(node["resources"]) and "authority.mob.pos" in node["reads"] and
                {"authority.mob.hp","authority.mob.kill_credit"}<=set(node["writes"]), "missing partial Shroud mask")
    require("authority.mob.id_hp" in phases[P7+"fifo"]["reads"] and
            "authority.mob.id_hp" not in phases[P7+"director_projectiles"]["reads"], "recheck HP read")
    require("authority.mob.kill_credit" not in phases[P7+"kamikaze"]["writes"] and
            not {"authority.mob.hp","authority.mob.kill_credit"}.intersection(phases[P7+"mob_contacts"]["writes"]),
            "recheck contact gap")
    require(not {GM,MT,HP}.intersection(phases[P7+"phylactery"]["resources"]), "recheck phylactery owner gap")


def as_tsv(header, rows):
    return "\t".join(header.split())+"\n"+"".join("\t".join(map(str,row))+"\n" for row in rows)


def verify_radial(sites, data, registry, src, preview):
    physical_sources(src)
    structural_calls(preview)
    phases,resources=check_registry(data,registry)
    check_owners(phases,resources,data,registry)
    locations=defaultdict(list)
    population=set()
    for s,tags in sites.items():
        if s.target!=SIM or not any(t.isupper() for t in tags):
            continue
        locations[s.file,s.line,s.column].append(s)
        if s.call in (BURST,LEAF) or (s.body in (BURST,CLOSURE) and not s.mode.startswith("param-")):
            population.add(s)
    def exact(n,col,body,mode,place,call,file=COMBAT):
        s=Site(SIM,file,body,n,col,False,mode,place,call)
        require(locations[file,n,col]==[s] and sites[s]==ALL, f"typed edge/epoch/profile drift {file}:{n}:{col}")
        return s
    cohort={k:exact(*k,*spec) for k,spec in SITES.items()}
    require(set(cohort.values())==population, "missing or additional radial World site")
    exact(428,60,U+"update_post_effects_tick_inner","borrow-mut","*",GATE,COOP)
    exact(374,8,GATE,"borrow","*","ecs::world::World::any_boss_alive",COOP)
    exact(375,84,GATE,"borrow-mut","*",UPDATE,COOP)
    # These already-reviewed epoch boundaries are prerequisites only.
    exact(412,14,UPDATE,"borrow","spatial_grid",G+"len")
    exact(412,42,UPDATE,"borrow","mobs",M+"len")
    exact(415,9,UPDATE,"borrow-mut","*","ecs::world::World::rebuild_spatial_grid")
    retire=C+"collect_mob_deaths_and_drops"
    exact(433,48,UPDATE,"borrow-mut","*",retire)
    exact(1305,9,retire,"borrow-mut","*","ecs::world::World::rebuild_spatial_grid")
    outer={C+local for _,_,_,local,_,_ in ROUTES}|{BOSS}
    expected={Site(SIM,COMBAT,UPDATE,n,col,False,"borrow-mut","*",C+local) for _,n,col,local,_,_ in ROUTES}
    expected.update(Site(SIM,COMBAT,C+local,*hop,False,"borrow-mut","*",BOSS)
                    for _,_,_,local,hop,_ in ROUTES if hop)
    require({s for s,t in sites.items() if s.target==SIM and s.call in outer and any(k.isupper() for k in t)}
            ==expected, "unexpected radial predecessor")
    # Branch, lifetime and column order are located in the pinned source above.
    # No caller inherits its sibling's masks. No write from the borrow alone.
    links=defaultdict(set)
    walks, scopes = [], []
    for phase,entry,col,local,hop,label in ROUTES:
        exact(entry,col,UPDATE,"borrow-mut","*",C+local)
        require(f"{COMBAT}:{entry}" in phases[P1+phase]["source_refs"], "unanchored living-combat caller")
        if hop:
            exact(*hop,C+local,"borrow-mut","*",BOSS)
            if P1+phase in GRID_PHASES:
                require(f"{COMBAT}:{hop[0]}" in phases[P1+phase]["source_refs"], "lacking exact P1 Shroud hop")
        for line in ((389,397) if hop else (1566,)):
            gate,radius,damage,impulse=PROFILE_ROUTES[line]
            path = "coop:428>374?alive>375>combat:"+str(entry)+(">"+str(hop[0]) if hop else "")+">"+str(line)
            witnesses=[]
            for p in (P1+phase,P7+label):
                if p in GRID_PHASES:
                    anchor,mask=GRID_PHASES[p]
                    require(anchor==entry or (hop and anchor==hop[0]), "detached grid witness")
                    witnesses.append(p+"="+mask)
                    for point in GRID_READS:
                        links[cohort[point]].add((p,GM))
            # P7 Shroud effects here describe the selected terminal set only;
            # they do NOT certify every copied row field or all callers.
            if label=="fifo":
                lane="position R; current HP R+conditional W; conditional credit W"
            elif label=="director_projectiles":
                lane="position R; HP W and credit W conditional; HP R mask absent"
            elif label=="phylactery":
                lane="HOLD: no P7 spatial-grid, mobs or mob-status owner; post-compaction; no velocity proof"
            elif label=="kamikaze":
                lane="HOLD: incomplete grid/mobs join and no kill-credit write"
            else:
                lane="HOLD: incomplete grid/mobs join and no mob HP/kill-credit write"
            scopes.append((path,gate,",".join(witnesses) or "-",P7+label,lane))
            for walk,slot,edge in (
                ("indexed:nonempty && equal count; valid clipped cells","mob_idx=grid.entities[*]","350>closure#0:351"),
                ("dense:empty || count mismatch","slot=0..visible.id.len","354>355")):
                walks.append((path+">"+edge+">324",walk,slot,radius,damage,impulse,
                              "pos.get(slot) && dist_sq<radius_sq",
                              "HP R; W if alive && finite positive damage",
                              "W if applied>0 && owner=Some",
                              "RW if applied>0 && dist_sq>1 && !knockback_immune" if line==1566 else "no impulse; no velocity RMW"))
    rows=[]
    for coord,s in sorted(cohort.items()):
        phase_ids=sorted(k for k,_ in links.get(s,()))
        rows.append((*coord,s.body,s.mode,s.place,s.call or "-", "witnessed" if phase_ids else "review",
                     ",".join(phase_ids) or "-", "; ".join(GRID_READS[coord]) if phase_ids else DEFER[coord]))
    require(len(links)==3 and sum(map(len,links.values()))==15 and len(walks)==18,"radial scope drift")
    return (as_tsv("line column body borrow place callee status phases explanation",rows),
            as_tsv("route activation grid_read_masks p7 partial_terminal_scope",scopes),
            as_tsv("route branch slot radius damage impulse row_if health credit velocity",walks),
            dict(links))
