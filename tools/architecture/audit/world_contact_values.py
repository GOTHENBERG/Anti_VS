"""Selected Boss contacts: only terminal uses of MobMut copies and StructureMut references.

Preconditions: checked, same-revision World/registry/masks and prior catalogue.
These are conditional source-level reads, not dynamic hits, distinct storage
loads, additional writes, or evidence that every input can reach a branch.
"""
from collections import Counter
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-contact-values.tsv"
COM = "src/ecs/systems/combat.rs"
COOP = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
MOVE = "src/ecs/systems/movement.rs"
MOBS = "src/ecs/mobs.rs"
STRUCT = "src/ecs/structures.rs"
TABLE = "src/ecs/table.rs"
WORLD = "src/ecs/world.rs"
SEALS = {
    COM: "549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    MOVE: "81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    MOBS: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    STRUCT: "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
}
P1 = "P1.combat.projectiles"
P7 = "P7.combat.boss_projectiles"
DM, DS = "kernel.mobs", "kernel.structures"
C = "ecs::systems::combat::"
O = "ecs::systems::coop::"
BODY = C + "resolve_projectile_contacts"
BEFORE = C + "update_combat_with_presentation"
INNER = O + "update_post_effects_tick_inner"
LIVE = O + "update_all_boss_combat_with_presentation"
MOTION = "ecs::systems::movement::update_movement_with_presentation"
CONTACT = C + "select_projectile_contacts"
MOB = "ecs::mobs::MobTable::"
ST = "ecs::structures::StructureTable::"
DAMAGE = "ecs::components::combat::DamagePacket::"
ID, POS, SELECTED = "authority.mob.id_hp", "authority.mob.pos", "authority.structure.selected_state"
# Dataset, source field, physical column type, P1 edition, P7 read resource, canonical leaf.
FIELDS = {
    "mid": (DM, "id", "usize", "mi@now", ID, "mob.id"),
    "mpos": (DM, "pos", "Vec2", "mv@after_move", POS, "mob.pos"),
    "sid": (DS, "id", "usize", "st@after_combat", SELECTED, "structure.id"),
    "stype": (DS, "structure_type", "u8", "st@after_combat", SELECTED, "structure.kind"),
    "spos": (DS, "pos", "Vec2", "st@after_combat", SELECTED, "structure.pos"),
}
# Source order, including left-to-right short-circuit evaluation. No extra applied>0
# check for a mob proc. Owner profile != owner slot != Some(owner_id).
CRIT = "is_crit (:862-863 chance>0 && roll_slot_luck) && presentation_enabled"
TESLA = "Some(op)=owner_profile && op.tesla_chance>0 && roll_slot_luck(owner_slot,op.tesla_chance)"
UKE = "Some(op)=owner_profile && op.has_ukulele && roll_slot_luck(owner_slot,0.25)"
MORTAR = "Some(op)=owner_profile && op.has_calamity_mortar"
CHAIN = "source_weapon==Some(ChainLightning); independent of owner_profile"
STORM = "source_weapon==Some(StormGodWrath); independent of owner_profile"
PRESENT = "presentation_enabled (sampled :812)"
SPEC = (
    (869,33,"mid","packet","selected Mob; no extra gate",DAMAGE+"mob"),
    (879,53,"mpos","crit particle",CRIT,""),
    (880,53,"mpos","critical hit",CRIT,""),
    (890,52,"mpos","Tesla start",TESLA,""),
    (891,60,"mid","Tesla target",TESLA,""),
    (904,52,"mpos","Ukulele start",UKE,""),
    (905,60,"mid","Ukulele target",UKE,""),
    (915,61,"mpos","mortar center",MORTAR,""),
    (932,48,"mpos","native chain start",CHAIN,""),
    (933,56,"mid","native chain target",CHAIN,""),
    (944,48,"mpos","Storm start",STORM,""),
    (945,56,"mid","Storm target",STORM,""),
    (989,53,"mpos","particle, still :861 copy",PRESENT,""),
    (996,34,"sid","packet","selected Structure; no extra gate",DAMAGE+"structure"),
    (1004,53,"stype","reward predicate","left operand before applied>0 and owner tests",C+"is_reward_structure"),
    (1006,73,"sid","contribution key","is_reward_structure && applied>0 && Some(oid)=owner_id",""),
    (1010,54,"spos","structure particle",PRESENT,""),
    (1011,55,"spos","structure hit",PRESENT,""),
)


def sources(root):
    require(all((root/p).resolve().is_relative_to((root/"src").resolve()) for p in SEALS), "source escape")
    return {p:(root/p).read_text("utf8") for p in SEALS}


def check_lines(texts, rules):
    for path,pin in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest()==pin==rules["sources"][path], "source drift "+path)

    def lines(path, anchors):
        src = texts[path].splitlines()
        for n,expr in anchors.items():
            require(src[n-1].strip()==expr, f"source line {path}:{n}")

    lines(WORLD, {441:"pub mobs: MobTable,",446:"pub structures: super::structures::StructureTable,",
                  118:"pub id: usize,",119:"pub pos: Vec2,",124:"pub structure_type: u8,"})
    lines(MOBS, {13:"$($field: Vec<$component>,)+",41:"pub struct VisibleMobs {",42:"id: usize,",44:"pos: Vec2,",
                 128:"&self.pos",144:"&self.id",218:"visible: VisibleMobs,",249:"pub struct MobMut<'a> {",
                 250:"pub id: usize,",252:"pub pos: Vec2,",404:"&self.visible",
                 503:"pub fn row_mut(&mut self, slot: usize) -> MobMut<'_> {",
                 505:"id: self.visible.id[slot],",507:"pos: self.visible.pos[slot],",
                 623:"pub pos: &'a mut Vec2,",679:"pos,",696:"&mut self.visible.pos[..],",
                 711:".for_each(|(slot, columns)| row(slot, columns));",717:"&mut self.visible.pos[slot],"})
    lines(STRUCT, {5:"super::table::packed_table! {",
                   6:"StructureTable, StructureEntity, StructureRef, StructureMut, StructureIterMut {",
                   7:"copy {",8:"id: usize,",9:"pos: Vec2,",12:"structure_type: u8,"})
    # StructureMut is generated with references, including the *first* field.
    lines(TABLE, {6:"pub struct Column<T>(pub(super) Vec<T>);",9:"type Target = [T];",18:"&mut self.0",
                  25:"copy { $first:ident: $first_ty:ty, $($copy:ident: $copy_ty:ty,)* }",
                  33:"pub $first: $crate::ecs::table::Column<$first_ty>,",
                  34:"$(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*",
                  48:"pub $first: &'a mut $first_ty,",49:"$(pub $copy: &'a mut $copy_ty,)*",
                  164:"pub fn row_mut(&mut self, index: usize) -> $row_mut<'_> {",
                  166:"$first: &mut self.$first[index],",167:"$($copy: &mut self.$copy[index],)*"})
    lines(TICK, {87:"if world.is_network_paused || match_finished(world) {",88:"return None;",
                 154:"coop::update_post_effects_tick_inner(presentation, world, dt,"})
    lines(COOP, {374:"if world.any_boss_alive() {",
                 375:"crate::ecs::systems::combat::update_combat_with_presentation(presentation, world, dt);",
                 422:"crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);",
                 423:"update_coop_boss_environment(world, dt);",428:"update_all_boss_combat_with_presentation(presentation, world, dt);"})
    lines(MOVE, {200:"world.mobs.for_each_motion(!is_headless, |idx, mob| {",201:"update_single_mob(",
                 205:"});",214:"world.rebuild_spatial_grid();"})
    lines(COM, {
        17:"enum ProjectileTarget {",18:"Mob(usize),",19:"Structure(usize),",26:"target: ProjectileTarget,",
        40:"self.distance.total_cmp(&other.distance)",41:".then_with(|| self.id.cmp(&other.id))",
        42:".then_with(|| self.target.cmp(&other.target))",47:"if limit == 0 {",48:"contacts.clear();",
        49:"} else if limit < contacts.len() {",
        50:"let (before_last, _, _) = contacts.select_nth_unstable_by(limit - 1, ProjectileContact::compare);",
        51:"before_last.sort_unstable_by(ProjectileContact::compare);",52:"contacts.truncate(limit);",
        54:"contacts.sort_unstable_by(ProjectileContact::compare);",
        276:"slot.is_some_and(|slot| bosses.boss_inventory[slot].roll_luck(chance))",
        426:"apply_queued_damage(presentation, world, &mut scratch);",
        427:"resolve_projectile_contacts(presentation, world, &mut scratch, pestilence_lvl);",
        433:"collect_mob_deaths_and_drops(presentation, world, &mut scratch);",
        434:"collect_structure_deaths_and_rewards(presentation, world, &mut scratch);",
        451:"fn is_reward_structure(st_type: u8) -> bool {",
        576:"structures.health[slot].is_alive()",
        577:"&& crate::content::structures::boss_can_damage_kind(structures.structure_type[slot], structures.is_active[slot])",
        766:"contacts.clear();",767:"let positions = mobs.positions();",770:"let ids = mobs.ids();",
        771:"spatial_grid.query_segment_thick(",775:"|index| {",
        776:"let Some(&pos) = positions.get(index).filter(|_| health[index].is_alive()) else {",777:"return;",
        779:"let Some(distance) = sweep.first_circle_contact(pos, radii[index] + geometry.radius) else {",780:"return;",
        784:"id: ids[index],",785:"target: ProjectileTarget::Mob(index),",
        789:"for index in 0..structures.len() {",790:"if !structure_accepts_boss_damage(structures, index) {",791:"continue;",
        793:"if let Some(distance) = sweep.first_circle_contact(structures.pos[index], structures.radius[index] + geometry.radius) {",
        796:"id: structures.id[index],",797:"target: ProjectileTarget::Structure(index),",
        803:"keep_first_projectile_contacts(contacts, usize::from(geometry.pierce));",
        812:"let presentation_enabled = presentation.enabled();",817:"let mobs = &mut world.mobs;",
        818:"let structures = &mut world.structures;",822:"for slot in 0..projectiles.len() {",
        824:"if projectiles.lifetime[slot] <= 0.0 || pierce == 0 {",825:"continue;",829:"if faction == Faction::Boss {",
        841:"select_projectile_contacts(geometry, spatial_grid, mobs.visible(), structures, max_mob_radius, projectile_contacts);",
        842:"if projectile_contacts.is_empty() {",843:"continue;",847:"let owner_slot = owner_id.and_then(|id| bosses.index_of(id));",
        848:"let owner_profile = owner_id.and_then(|id| profiles.iter().find(|p| p.boss_id == id));",
        854:"for contact in projectile_contacts.iter() {",859:"match contact.target {",
        860:"ProjectileTarget::Mob(idx) => {",861:"let mob = mobs.row_mut(idx);",
        862:"let is_crit = crit_chance > 0.0",863:"&& roll_slot_luck(owner_slot, crit_chance, bosses);",
        878:"if is_crit && presentation_enabled {",883:"if let Some(op) = owner_profile {",
        885:"if op.tesla_chance > 0.0",886:"&& roll_slot_luck(owner_slot, op.tesla_chance, bosses)",
        900:"if op.has_ukulele",901:"&& roll_slot_luck(owner_slot, 0.25, bosses)",
        914:"if op.has_calamity_mortar {",930:"if source_weapon == Some(WeaponType::ChainLightning) {",
        942:"if source_weapon == Some(WeaponType::StormGodWrath) {",961:"*mob.knockback_vel += push_dir * 120.0;",
        988:"if presentation_enabled {",992:"ProjectileTarget::Structure(idx) => {",993:"let st = structures.row_mut(idx);",
        1004:"if is_reward_structure(*st.structure_type) && applied > 0.0 {",1005:"if let Some(oid) = owner_id {",
        1009:"if presentation_enabled {",1016:"} else if faction == Faction::Director {",
    })


def check_registry(phases, resources, owners, data, registry, rules):
    spec = {
        "mi": (DM,"MobTable",13,"id:usize/tier:u8/is_hero:bool/owner_hero_id:Option<usize>"),
        "mv": (DM,"MobTable",16,"pos/vel/knockback:Vec2/speed/radius/attack_timer:f32/target_id:Option<u8>"),
        "st": (DS,"StructureTable",117,"id:usize/pos:Vec2/radius:f32/kind:u8/Health/active:bool+timers"),
    }
    for key,(ds,table,line,types) in spec.items():
        row=resources[key]
        require((row["id"],row["dataset"],row["owner"],row["source"],row["line"],row["type"])==
                (key,ds,table,WORLD,line,types),"authority resource "+key)
    for ds,root,name,line,width,lifetime in (
            (DM,"mobs","MobTable",441,23,"World.mobs, stable usize id with tick-local packed slot, spawn to combat removal"),
            (DS,"structures","StructureTable",446,13,"World.structures ID, build to combat destruction; contributor set keyed stable structure ID")):
        table,=[t for t in data["physical_storage"] if t["storage_type"]==name]
        dataset,=[d for d in data["datasets"] if d["id"]==ds]
        fields=table["column_root_types"]
        require(table["id"]=="storage."+name and table["current_family"]==ds==owners[root]
                and table["owner_authority"]==WORLD+":"+str(line) and len(fields)==len(set(fields))==width==table["physical_columns"]
                and dataset["related_physical_storage_ids"]==[table["id"]] and dataset["owner_key_lifetime"]==lifetime,
                "storage owner "+root)
        for family,field,ty,_,_,_ in FIELDS.values():
            if family==ds:
                require([v for v in fields if v.partition(":")[0]==field]==[f"{field}: {ty}"],"column "+root+"."+field)
        join,=[x for x in registry["dataset_system_join"] if x["dataset"]==ds]
        require(sorted(join["systems"])==sorted(p for p,t in phases.items() if ds in t["resources"])
                and all(join["systems"].count(p)==phases[p]["resources"].count(ds)==1 for p in (P1,P7)),
                "reciprocal owner "+ds)
    for p,cfg,epoch,seq in (
        (P1,"living_combat","explicit before/current/active/derived/grant tags defined in phases and P1 editions","serial"),
        (P7,"ordinary authority shared sim crate, no external/codec branch",
         "current swept previous/current Projectile poses and current target HP after earlier same-stage hits",
         "same World ordered source stage, except qualified same-slot MotionRow partition")):
        node=phases[p]
        require((node["id"],node["checkpoint"],node["cfg"],node["source_epoch"],node["parallelism"])==
                (p,p[:2],cfg,epoch,seq),"contact stage "+p)
    require(rules["phase"][P1]["at"]==COM+":427" and rules["phase"][P7]["within"]==COM+":806","stage anchor")
    for phase,path,lines in (
        ("P1.move.route",COOP,[422]),("P1.move.mob",MOVE,[200,201]),("P1.move.index",MOVE,[214]),
        ("P1.combat.route",COOP,[374,375,428]),("P1.combat.fifo",COM,[426]),
        (P1,COM,[427,817,818,841,861,961]),(P7,COM,[39,46,575,757,806,829,841,861,879,880,915,1006,1011]),
        ("P1.combat.mob_deaths",COM,[433]),("P1.combat.structure_deaths",COM,[434])):
        for n in lines:
            require(phases[phase]["source_refs"].count(path+":"+str(n))==1,"missing source edge "+phase+":"+str(n))
    ed=registry["editions"]
    require(ed["now"]=="current same tick, honoring earlier writer order"
            and ed["after_move"]=="current post-movement columns; co-op environment updates later before MovementDone"
            and ed["after_combat"]=="same Combat barrier epoch, serial TTL/HP/compaction changes; committed information may differ after each ordered pass",
            "edition contract")
    def lane(p,mode,short):
        return sorted(k for k in phases[p][mode]+rules["phase"].get(p,{}).get(mode,[]) if k.partition("@")[0]==short)
    # mv is mixed. MotionRow owns current position; the Combat RMW writes
    # knockback only, NOT its sibling pos, including on successive contacts.
    require(lane("P1.move.mob","writes","mv")==lane("P1.move.index","reads","mv")==["mv@after_move"]
            and lane(P1,"reads","mi")==["mi@now"] and lane(P1,"reads","mv")==["mv@after_combat","mv@after_move"]
            and lane(P1,"reads","st")==["st@after_combat"] and lane("P1.combat.fifo","writes","st")==["st@after_combat"]
            and lane(P1,"writes","mv")==["mv@after_combat"]
            and registry["fences"].count({"from":"P1.move.mob","to":"P1.move.index",
                                         "contract":"disjoint slot mutable columns then join current SpatialGrid"})==1,
            "phase lane/ordering")
    aliases={entry["resource"]:entry["canonical_fields"] for entry in registry["alias_sets"]}
    require(len(aliases)==len(registry["alias_sets"]) and aliases[ID]==["mob.hp","mob.id"] and POS not in aliases
            and aliases[SELECTED]==["structure.active","structure.hp","structure.id","structure.kind",
                                   "structure.pos","structure.radius","structure.resistances","structure.timers"],
            "canonical fields")
    for _,_,_,_,resource,leaf in FIELDS.values():
        require(lane(P7,"reads",resource)==[resource] and leaf in aliases.get(resource,[resource.removeprefix("authority.")]),
                "exact Boss target leaf "+leaf)
    route,=[r for r in registry["route_examples"] if r["id"]=="P7.active_tick_living_combat"]
    # This is a logical route: the two projectile roles are cases in ONE loop.
    segment=["P7.movement."+n for n in ("mob_motion","spatial_join","projectile","arcs_acid","primary_hazards",
              "gem_pull","visual_age","coop_hazards")]+["P7.combat."+n for n in ("same_count_gate","mob_contacts",
              "structure_contacts","kamikaze","fifo","boss_projectiles","director_projectiles","chain","mortar",
              "expiry","mob_death","structure_death")]
    i=route["nodes"].index(segment[0])
    require(route["nodes"][i:i+len(segment)]==segment and all(route["nodes"].count(n)==1 for n in segment)
            and all(route["order_edges"].count(a+" -> "+b)==1 for a,b in zip(segment,segment[1:]))
            and phases[segment[0]]["writes"].count(POS)==1 and phases[segment[1]]["reads"].count(POS)==1,
            "movement through retirement")
    for p in segment[1:segment.index("P7.combat.director_projectiles")+1]:
        for write in phases[p]["writes"]+rules["phase"].get(p,{}).get("writes",[]):
            fields=aliases.get(write,[write.removeprefix("authority.")])
            require(not set(fields).intersection(row[-1] for row in FIELDS.values()),"intervening target-field writer "+p)


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    check_lines(texts,rules)
    check_registry(phases,resources,owners,data,registry,rules)
    require(tags=={f"N{i:02}" for i in range(64)},"bad profile set")
    cfg=tags | {t.lower() for t in tags}
    index={}
    for s in sites:
        if s.target==SIM and s.file in (COM,TICK,COOP,MOVE):
            index.setdefault((s.file,s.line,s.column),[]).append(s)
    def exact(path,body,n,col,mode,place,call=""):
        matches=index.get((path,n,col),[])
        require(len(matches)==1, f"missing or ambiguous HIR {path}:{n}:{col}")
        s=matches[0]
        require((s.body,s.expanded,s.mode,s.place,s.call)==(body,False,mode,place,call)
                and sites[s]==cfg, f"wrong body, mode, alias, call or cfg {path}:{n}:{col}")
        return s

    exact(TICK,"ecs::systems::tick::advance_tick",154,56,"borrow-mut","*",INNER)
    exact(COOP,INNER,422,84,"borrow-mut","*",MOTION)
    exact(MOVE,MOTION,200,11,"borrow-mut","mobs",MOB+"for_each_motion")
    exact(MOVE,MOTION,214,9,"borrow-mut","*","ecs::world::World::rebuild_spatial_grid")
    exact(COOP,INNER,423,34,"borrow-mut","*",O+"update_coop_boss_environment")
    exact(COOP,INNER,428,60,"borrow-mut","*",LIVE)
    exact(COOP,LIVE,374,8,"borrow","*","ecs::world::World::any_boss_alive")
    exact(COOP,LIVE,375,84,"borrow-mut","*",BEFORE)
    for n,col,name in ((422,40,"resolve_mob_contacts"),(423,46,"resolve_structure_contacts"),
                       (424,47,"resolve_kamikaze_explosions"),(426,39,"apply_queued_damage"),
                       (427,47,"resolve_projectile_contacts"),(428,41,"apply_chain_lightning"),(429,43,"apply_mortar_explosions"),
                       (431,24,"expire_projectiles"),(433,48,"collect_mob_deaths_and_drops"),(434,56,"collect_structure_deaths_and_rewards")):
        exact(COM,BEFORE,n,col,"borrow-mut","*",C+name)
    exact(COM,BODY,806,73,"param-mut","*")
    exact(COM,BODY,817,31,"borrow-mut","mobs")
    exact(COM,BODY,818,37,"borrow-mut","structures")
    exact(COM,BODY,841,54,"borrow","~spatial_grid",CONTACT)
    exact(COM,BODY,841,68,"borrow","~mobs",MOB+"visible")
    exact(COM,BODY,841,84,"borrow","~structures",CONTACT)
    exact(COM,BODY,861,39,"borrow-mut","~mobs",MOB+"row_mut")
    exact(COM,BODY,993,38,"borrow-mut","~structures",ST+"row_mut")
    for n,col in ((863,76),(886,84),(901,73)):
        exact(COM,BODY,n,col,"borrow-mut","~bosses",C+"roll_slot_luck")
    known=exact(COM,BODY,961,34,"rmw","~mobs[].knockback_vel")
    require(linked.get(known)==[P1] and known not in pending,"prior knockback anchor")
    groups=Counter(s for group in records.values() for s in group if s.target==SIM and s.file==COM and s.body==BODY)
    incoming={s for s,v in pending.items() if s.target==SIM and s.file==COM and s.body==BODY and v=="mask-only"
              and s.place.startswith(("~mobs[].","~structures[]."))}
    lines=["\t".join("source body line column mode place callee dataset physical type selection row value guard use p1 mask p7 read canonical".split())]
    claims={}
    for n,col,key,use,guard,call in SPEC:
        ds,field,ty,mask,p7,leaf=FIELDS[key]
        is_mob=ds==DM
        root="mobs" if is_mob else "structures"
        s=exact(COM,BODY,n,col,"read",f"~{root}[].{field}",call)
        short=mask.partition("@")[0]
        row=(P1,short,short,ds,"R","present",COM)
        require(s not in linked and s not in claims and s in incoming and directions(s)=="R"
                and resource_for(s)==short and records.get(row,[]).count(s)==groups[s]==1, f"not a fresh read {n}")
        # rustc field span starts on st, immediately following explicit '*'.
        expr=("mob." if is_mob else "*st.")+field
        start=col-1 if is_mob else col-2
        line=texts[COM].splitlines()[n-1]
        require(line[start:].startswith(expr) and line[start+len(expr)] in ",)", "source projection "+str(n))
        if is_mob:
            selection=":775-785 callback index -> Mob(index) -> :860 idx"
            slot=":817>861:39 MobMut[ idx ]"
            origin="MobTable.visible."+field+"[idx]"
            value="copy :861 mobs.rs:"+("505" if field=="id" else "507")
        else:
            selection=":789-797 packed index -> Structure(index) -> :992 idx"
            slot=":818>993:38 StructureMut[ idx ]"
            origin="StructureTable."+field+"[idx]"
            value="*st."+field+" at use via table.rs:"+("166" if field=="id" else "167")
        claims[s]={(P1,ds),(P7,ds)}
        lines.append("\t".join(map(str,(COM,BODY,n,col,s.mode,s.place,s.call or "-",ds,origin,ty,selection,slot,
                                          value,guard,use,P1,mask,P7,p7,leaf))))
    require(set(claims)==incoming and len(claims)==18,"missing or additional contact value")
    return "\n".join(lines)+"\n", claims
