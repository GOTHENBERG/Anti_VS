"""Only the ordinary, living, due neural Boss path. Potential expression reads,
not counts of loads. Never links a borrow, a closure or a different caller."""
from collections import Counter
import csv
from hashlib import sha256
from io import StringIO
import json

from collect_world import ROOT, SIM, require

S = "src/ai/sensors.rs"
AI = "src/ecs/systems/boss_ai.rs"
TICK = "src/ecs/systems/tick.rs"
TABLE = "src/ecs/table.rs"
W = "src/ecs/world.rs"
HP = "src/ecs/components/combat.rs"
INV = "src/ecs/components/inventory.rs"
NET = "src/ai/neural_net.rs"
KIND = "src/content/structures.rs"
TIME = "src/core/time.rs"
BOSS, DIRECTOR, SHOT, ACID, ST = (
    "src/ecs/"+name+".rs" for name in ("bosses","directors","projectiles","acid_pools","structures"))
ENTRY = "ai::sensors::extract_boss_observations"
BODY = ENTRY + "_with_scratch"
P2 = "P2.ai.boss_observations"
P6 = "P6.AI1.boss_"
GATE, PROJ, SURF, ACT, SCR, FEATURES, ALLIES, FWD = (
    P6+k for k in ("gate","projectiles","surfaces","actor_context","structure_scratch",
                   "structure_features","allies","forward"))
R, I, D = "kernel.boss.roster","kernel.boss.inventory","kernel.director"
J, A, H = "kernel.projectiles","kernel.pools-and-holes","kernel.structures"
C, V, TLS = "kernel.core.time-and-random","ai.sensor.numeric_vectors","ai.sensor.structure_work"
REG = {"systems_sha256":"c1e12f559a218ebec047ff1a3b536c35cb6447d4b003ed1a66383b72c0a30068",
       "data_sha256":"accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b"}
# Reviewed normalized UTF8/LF source snapshots, not hashes learned at runtime.
PINS = {
    S: "97db0661e83f060d9d54e7a85a3c8d3520a77e8ca660b8833568be181731ace4",
    AI: "7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    W: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    HP: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    INV: "3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e",
    NET: "06ea858dbe3efc35689f94428d08eef308889e6942536ca42eaa2f3c358b002a",
    KIND: "c143623e7f9adb4b98d36e588478326959646f891f696a1c39195cd26efe3214",
    TIME: "e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    DIRECTOR: "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
    SHOT: "530c750c2b5ebb2006c20623fcb565663406b1fa5c4b1ab6dca36c98d04d9cae",
    ACID: "2ce9a3d9bfff3dc1bcabd5f499c7c5b348b3df4e1013282d1ad19ed626292c2f",
    ST: "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
}
# Root table, physical owner, World anchor, packed copy and borrowed declarations.
LAYOUT = {
    "bosses":(BOSS,"BossTable",R,424,range(10,42),range(44,50)),
    "directors":(DIRECTOR,"DirectorTable",D,451,range(6,25),()),
    "projectiles":(SHOT,"ProjectileTable",J,442,range(9,23),()),
    "acid_pools":(ACID,"AcidPoolTable",A,447,range(7,15),()),
    "structures":(ST,"StructureTable",H,446,range(8,19),range(21,23)),
}
LIFE = {
    R:"World.bosses: PlayerId=u8; primary 1 and packed per-match roster",
    I:"Boss logical owner roster PlayerId; weapon/passive slot index stable within offer/application",
    D:"World.directors table, match role, not per-boss input",
    J:"World.projectiles, stable ID, creation to expiry/pierce removal",
    A:"World acid_pools/black_holes, stable IDs and explicit optional/linked owners, spawn to expiry",
    H:"World.structures ID, build to combat destruction; contributor set keyed stable structure ID",
    C:"World PCG/clock match scope; active simulation TLS scope thread; visual RNG separate thread resource; frame clock adapter",
    V:{"key":"schema ordinal cell/channel","lifetime":"one extraction to net forward","owner":"inference invocation"},
    TLS:{"key":"ordered structure slot, staged role group",
         "lifetime":"one extraction of derived rows; capacity retained across extractions on the owning thread",
         "owner":"one Boss sensor extractor scratch"},
}

def sources(root=ROOT):
    return {p:(root/p).read_text("utf8") for p in PINS}

def bind(src, rules, owners, data):
    require(all(rules[k]==v for k,v in REG.items()),"registry rebase")
    text = {p:[""]+src[p].splitlines() for p in PINS}
    for p,h in PINS.items():
        require(sha256(src[p].encode()).hexdigest()==h,"source drift "+p)
        require(rules["sources"].get(p,h)==h,"different registered source "+p)
    for p in (BOSS,DIRECTOR,ST,TABLE,AI,TICK,KIND,W,INV):
        require(rules["sources"].get(p)==PINS[p],"lost source pin "+p)
    def at(path,n,fragment):
        require(fragment in text[path][n],f"source boundary {path}:{n}")
    # Same slot, not IDs, guest records, a primary/Boss-0 substitution, or previous tick.
    for p,n,frag in (
        (W,344,"BossTable as BossRoster"),(W,428,"pub game_time: f32"),(W,429,"pub match_rules: MatchRules"),
        (TABLE,9,"type Target = [T]"),(TABLE,12,"&self.0"),(TABLE,34,"Column<$copy_ty>"),
        (TABLE,35,"Column<$borrow_ty>"),(TABLE,157,"$copy: self.$copy[index]"),
        (TABLE,158,"$borrow: &self.$borrow[index]"),(TABLE,173,"(index < self.len()).then(|| self.row(index))"),
        (TABLE,180,"self.get(0)"),(HP,22,"pub current: f32"),(HP,23,"pub max: f32"),
        (HP,32,"self.current > 0.0"),(HP,67,"pub flat_armor: f32"),(INV,279,"pub level: u32"),
        (INV,280,"pub current_xp: f32"),(INV,281,"pub xp_to_next_level: f32"),
        (INV,287,"pub damage_stats: BossDamageStats"),(INV,222,"pub struct BossDamageStats"),
        (INV,224,"pub melee_recent: f32"),(INV,225,"pub ranged_recent: f32"),(INV,226,"pub hazard_recent: f32"),
        (NET,107,"pub const INPUT_SIZE: usize = 260;"),(TIME,99,"fn cap_seconds(self) -> f32"),
        (TICK,120,"update_director(world, dt)"),(TICK,122,"director_decision(world, presentation)"),
        (TICK,126,"for actor in 0..world.bosses.len()"),(TICK,138,"update_boss(presentation, world, actor, input)"),
        (TICK,162,"if let Some(input) = input"),(TICK,165,"update_boss_ai_with_presentation(presentation, world, actor,"),
        (AI,27,"update_boss_timers(world, actor, dt)"),(AI,28,"!world.bosses.boss_health[actor].is_alive()"),
        (AI,30,"return BossMotion::default()"),(AI,37,"Some(ref model) = world.boss_model"),
        (AI,38,"Some(ref net) = model.neural_net"),(AI,40,"!world.bosses.boss_policy_has_cached_action[actor]"),
        (AI,41,"|| world.bosses.boss_policy_think_ticks[actor] >= world.match_rules.boss_decision().ticks()"),
        (AI,44,"extract_boss_observations(world, actor)"),(AI,45,"net.forward(&obs)"),
        (S,14,"SENSOR_STRUCTURE_BUFFER: RefCell<SensorStructureScratch>"),
        (S,123,"SENSOR_STRUCTURE_BUFFER.with_borrow_mut(|scratch| extract_boss_observations_with_scratch(world, actor, scratch))"),
        (S,129,"fn extract_boss_observations_with_scratch("),(S,130,"world: &World"),
        (S,134,"let mut obs = [0.0f32; INPUT_SIZE]"),(S,135,"let boss = world.bosses.row(actor)"),
        (S,136,"let boss_pos = boss.boss_pos;"),(S,184,"let shots = &world.projectiles"),
        (S,185,"shots.faction.iter().enumerate()"),(S,186,"faction != Faction::Director"),
        (S,190,"lifetime <= 0.0 || shots.pierce[slot] == 0"),(S,194,"Some((r, c)) = boss_cell_of("),
        (S,198,"shots.vel[slot] - boss.boss_vel"),(S,200,"relative_speed_sq <= 1.0"),
        (S,209,"miss_distance <= danger_radius && t_closest < best_tti"),
        (S,218,"let pools = &world.acid_pools"),(S,219,"pools.is_director_source.iter().enumerate()"),
        (S,220,"!is_director_source || pools.lifetime[slot] <= 0.0"),
        (S,239,"world.directors.first().map_or(0, |d| d.grade_pestilence)"),(S,240,"pestilence_lvl > 0"),
        (S,243,"let structures = &world.structures"),(S,244,"structures.health.iter().enumerate()"),
        (S,245,"!health.is_alive()"),(S,281,"[&mob_grid, &proj_grid, &hazard_grid, &wall_grid]"),
        (S,353,"!has_nearby_threat && boss.boss_damage_taken_timer"),
        (S,354,"can_meditate && boss.boss_still_time >= 2.0 && boss.boss_vel.length_squared()"),
        (S,359,"if let Some(dir) = world.directors.first()"),(S,411,"let structures = &world.structures"),
        (S,435,"&mut scratch.altars"),(S,436,"&mut scratch.obelisks"),(S,437,"alive_altars.clear()"),
        (S,438,"obelisk_list.clear()"),(S,439,"let mut active_rift = None"),
        (S,440,"structures.structure_type.iter().enumerate()"),(S,441,"kind == crate::content::structures::STRUCTURE_OBELISK"),
        (S,442,"let hp = &structures.health[slot]"),(S,444,"structures.is_active[slot] && hp.is_alive()"),
        (S,445,"if is_active"),(S,450,"obelisk_list.push("),(S,451,"if is_active && active_rift.is_none()"),
        (S,455,"if let Some(tier) = crate::content::structures::altar_tier_from_structure_type(kind)"),
        (S,456,"let hp = &structures.health[slot]"),(S,457,"if hp.is_alive()"),
        (S,460,"alive_altars.push("),(S,465,"alive_altars.sort_unstable_by"),(S,466,"obelisk_list.sort_unstable_by"),
        (S,600,"world.bosses.others_in_context(actor)"),(S,622,"let base = 239 + index * 4"),
        (S,787,'feature(257, "facing.x"'),(S,788,'feature(258, "facing.y"'),(S,649,"obs")):
        at(p,n,frag)
    columns={}
    def squash(x):
        return "".join(x.partition("//")[0].split()).removesuffix(",")
    for root,(p,ty,owner,n,copy,borrow) in LAYOUT.items():
        at(W,n,f"pub {root}: "+("BossRoster" if root=="bosses" else f"super::{root}::{ty}"))
        at(p,copy.start-2,ty+",")
        at(p,copy.start-1,"copy {")
        at(p,copy.stop+1,"borrow {")
        actual=[]
        for kind,ns in (("copy",copy),("borrow",borrow)):
            for i in ns:
                col=squash(text[p][i])
                name,root_ty=col.split(":",1)
                require((root,name) not in columns,"duplicate column")
                actual.append(col)
                columns[root,name]=(kind,root_ty)
        storage,=[v for v in data["physical_storage"] if v["storage_type"]==ty]
        require(owners[root]==owner==storage["current_family"] and storage["owner_authority"]==W+":"+str(n)
                and storage["physical_columns"]==len(actual)
                and actual==list(map(squash,storage["column_root_types"])),"layout "+ty)
    require(owners["match_rules"]==owners["game_time"]==C,"clock owner")
    return columns,text[S]

def registry_guard(phases,data,registry):
    for owner,lifetime in LIFE.items():
        row,=[x for x in data["datasets"] if x["id"]==owner]
        require(row["owner_key_lifetime"]==lifetime,"owner lifetime "+owner)
        if owner in (V,TLS):
            use,=[v for v in row["mutation_phase_and_access"]["uses"] if v["file"]==S]
            require(use["sha"]=="6c8d88eef5802f847280e46c79653bf2ae352844d33eead83a836311905d88a7"
                    and ({120,129} if owner==V else {14,32,435,437,440,450,452,460,465,466})<=set(use["lines"]),
                    "sensor lifetime anchors "+owner)
        else:
            require(row["classification"].startswith("authoritative"),"non-authority "+owner)
    for short in ("bp","bt","br","bh","bdt","bi"):
        res,=[v for v in registry["authority_resources"] if v["id"]==short]
        require(res["owner"]=="BossTable" and res["dataset"]==(I if short=="bi" else R),"Boss resource "+short)
    for phase,path,ns in (("P1.dec.upkeep",TICK,(120,)),("P1.dec.callback",TICK,(121,122)),
            ("P1.dec.input",TICK,(127,135)),("P1.dec.route",TICK,(138,)),("P1.dec.ai",TICK,(165,)),
            ("P1.dec.ai",AI,(26,28,39,41,44)),("P1.dec.ai",S,(120,353)),("P2.ai.boss_basis",AI,(26,)),
            (P2,S,(120,)),(GATE,AI,(26,39,40,43,44,45,73,88,91)),(FWD,AI,(43,44,45,73)),
            (PROJ,S,(179,184,204,209)),(SURF,S,(218,239,269)),(ACT,S,(134,135,384,411,417)),
            (SCR,S,(32,435,437,450,460,465,466)),(ALLIES,S,(600,619))):
        require({f"{path}:{n}" for n in ns}<=set(phases[phase]["source_refs"]),"anchor "+phase)
    require(phases["P1.dec.callback"]["order"]=="after upkeep before Boss loop"
            and phases["P1.dec.route"]["order"]=="each slot exactly one child arm"
            and phases["P1.dec.ai"]["cfg"]=="ai_branch","ordered dispatch")
    route,=[r for r in registry["route_examples"] if r["id"]=="P6.boss_living_due_neural"]
    nodes=[GATE,"P6.AI1.grid_query",P6+"mobs",PROJ,SURF,ACT,SCR,FEATURES,ALLIES,FWD]
    require(route["nodes"]==nodes and route["order_edges"]==[f"{a} -> {b}" for a,b in zip(nodes,nodes[1:])]
            and json.loads(route["guard"])==dict(living=True,model_and_net=True,refresh_due=True),"P6 order/guard")
    # The registry decomposes feature production, not a physical reorder of Rust.
    # P6 actor setup has explicit :134/:135 anchors before the grid passes.
    cfg="common sim ordinary prior Director/previous actor decisions -> current selected living AI Boss slot; human routes separate"
    for phase,epoch,resources,writes in (
        (P2,"current authority within synchronous callback; not previous gameplay state",{V,TLS,"kernel.world.scope"},None),
        (GATE,"current after Director callback and previously ordered own phase Bosses; prior cached action not current observation",
            {"ai.policy.records","ai.weights",R},None),
        (PROJ,"current live projectile typed column sequence matching selected actor current pos and own motion",
            {V,J},{"boss.obs.projectile_grid","boss.obs.closest_projectile"}),
        (SURF,"current acid/structure state and current narrow Director grade",
            {V,D,A,H},{"boss.obs.hazard_grid","boss.obs.wall_grid"}),
        (ACT,"current selected actor and first current Director; own clock/rules",
            {V,I,R,D,"kernel.gems"},{"boss.obs.actor","boss.obs.context"}),
        (SCR,"current entity columns, retained owner capacity only from previous calls",{TLS,H},{"sensors.boss_structure_tls"}),
        (FEATURES,"current scratch from same extraction, not previous World",{V,TLS,H},None),
        (ALLIES,"current other Boss roster relative to selected actor",{V,R},{"boss.obs.team"}),
        (FWD,"on due living model refresh only, current freshly assembled array",{"ai.policy.records",V,"ai.weights"},None)):
        row=phases[phase]
        direct,=[x for x in registry["systems"] if x["id"]==phase]
        require(row==direct and row["checkpoint"]==phase.split(".")[0] and row["source_epoch"]==epoch
                and set(row["resources"])==resources and len(row["resources"])==len(resources)
                and (phase==P2 or row["cfg"]==cfg),"phase owner/epoch "+phase)
        reverse={v["dataset"] for v in registry["dataset_system_join"] if phase in v["systems"]}
        require(reverse==resources and all(v["systems"].count(phase)<=1 for v in registry["dataset_system_join"]),
                "reverse join "+phase)
        if writes is not None:
            require(set(row["writes"])==writes and writes<=set(phases[FEATURES if phase==SCR else FWD]["reads"]),
                    "output "+phase)
    require(phases[P2]["reads"]==["current World immutable view and actor slot"]
            and phases[P2]["query"]=="actual chosen Boss after shared Director callback and earlier actor slots"
            and phases[ACT]["query"]=="actor health/status/motion/timers/inventory/XP/damage and first Director economy/grades/current time; distant gem and early altar narrow checks."
            and phases[PROJ]["query"]=="faction/lifetime/pierce gate before trajectory; damage lane only for qualifying grid hit."
            and phases[SCR]["query"]=="clear two typed projected working sets; collect every qualifying living altar and all obelisks; first active chosen in source order before nearest sorts."
            and phases[ALLIES]["reads"]==["world.boss.roster","world.boss.actor"],"role query")
    require(all(not any(w.startswith("world.") for w in phases[node]["writes"]) for node in nodes[1:-1]),
            "intervening World write")

F32="core::f32::<impl f32>::"
MAX=F32+"max"
CLAMP=F32+"clamp"
SHOT_GATE="Director && !(lifetime<=0.0) && pierce!=0"
ACTIVE="obelisk && is_active[slot] && hp.is_alive()"
# Receiver, place after the table root, output/evidence lane, exact short-circuit condition.
# Guards apply to an expression use on the admitted route, not eager row copy loads.
def terminals():
    records={}
    def row(n,c,root,field,token,phase,dataset,mask,lane,guard,call="",hold=""):
        require((n,c) not in records,"duplicate span")
        prefix="~"+root+("[]" if root in ("bosses","directors") else "")+"."
        place=prefix+field if field else root
        records[n,c]=(place,token,call,phase,dataset,mask,str(lane),guard,hold)
    def boss(n,c,field,lane,guard="actor",call="",phase=ACT,hold=""):
        inv=field.startswith("boss_inventory.")
        row(n,c,"bosses",field,"boss."+field,phase,I if inv else R,
            "world.boss.inventory" if inv else "world.boss.actor",lane,guard,call,hold)
    boss(136,20,"boss_pos","selected origin @135")
    for n,c,field,lane,guard in (
        (189,24,"lifetime","gate and time clamp","Director"),(190,31,"pierce","gate","Director && !(lifetime<=0.0)"),
        (193,28,"pos","25..49/130/131/149",SHOT_GATE),(195,33,"damage","25..49",SHOT_GATE+" && cell=Some"),
        (198,28,"vel","130/131/149",SHOT_GATE),(208,36,"radius","130/131/149",SHOT_GATE+" && !(speed_sq<=1.0)")):
        row(n,c,"projectiles",field+"[]","shots."+field+"[slot]",PROJ,J,"world.projectile."+field,
            lane,guard,MAX if n==208 else "")
    boss(198,46,"boss_vel","130/131/149",SHOT_GATE,phase=PROJ,hold="missing roster resource and join in projectile phase")
    for n,c,field in ((220,35,"lifetime"),(223,19,"pos"),(224,26,"radius"),(225,23,"dps")):
        row(n,c,"acid_pools",field+"[]","pools."+field+"[slot]",SURF,A,"world.acid."+field,"50..74",
            "director-source" if n==220 else "director-source && !(lifetime<=0.0)")
    row(248,23,"structures","pos[]","structures.pos[slot]",SURF,H,"world.structure.pos","50..74",
        "first Director pestilence>0 && health[slot].is_alive()")
    boss(337,17,"boss_health.current",116)
    boss(337,44,"boss_health.max",116,call=MAX)
    for c in (16,52):
        boss(338,c,"boss_resistances.flat_armor",117)
    boss(339,19,"boss_dash_cooldown",118)
    boss(340,17,"boss_dash_cooldown",119)
    for c in (16,52):
        boss(341,c,"boss_inventory.level",120)
    boss(342,19,"boss_inventory.xp_to_next_level",121,call=MAX)
    boss(343,17,"boss_inventory.current_xp",121)
    boss(353,46,"boss_damage_taken_timer",122,"!has_nearby_threat")
    boss(354,41,"boss_still_time",122,"can_meditate")
    boss(354,72,"boss_vel",122,"can_meditate && still_time>=2.0","glam::Vec2::length_squared")
    boss(356,17,"boss_still_time",123)
    for n,c,field in ((360,34,"points"),(361,39,"income_rate"),(363,45,"grade_fury"),
                      (364,49,"grade_carapace"),(365,51,"grade_pestilence")):
        for column in (20,c):
            row(n,column,"directors",field,"dir."+field,ACT,D,"world.director.current",n-236,"first()=Some(slot0)")
    for n,c,field,mask,call in ((417,27,"match_rules","world.rules","core::time::MatchRules::cap_seconds"),
                               (418,23,"game_time","world.clock","")):
        row(n,c,field,"",field,ACT,C,mask,142,"actor",call,"no clock owner or reciprocal join in context")
    for n,stat,lane in ((419,"melee",143),(420,"ranged",144),(426,"hazard",146)):
        boss(n,17,"boss_inventory.damage_stats."+stat+"_recent",lane)
    boss(427,17,"boss_poison_timer",147)
    boss(428,17,"boss_poison_dps",148)
    for n,c,field,guard in ((443,23,"pos","obelisk"),(444,29,"is_active","obelisk"),
                             (446,18,"health.current",ACTIVE),(446,31,"health.max",ACTIVE),
                             (452,42,"state_timer",ACTIVE+" && first active"),
                             (458,27,"pos","altar tier && alive"),(459,32,"health.current","altar tier && alive"),
                             (459,45,"health.max","altar tier && alive")):
        col,_,sub=field.partition(".")
        token="hp."+sub if sub else "structures."+col+"[slot]"
        mask="world.structure."+("active" if col=="is_active" else col)
        row(n,c,"structures",col+"[]"+("."+sub if sub else ""),token,SCR,H,mask,
            "altar scratch" if n>=458 else "first active" if n==452 else "obelisk scratch",
            guard,MAX if sub=="max" else "")
    for n,axis in ((632,"x"),(633,"y")):
        boss(n,16,"boss_facing."+axis,n-375,call=CLAMP,phase=None,
             hold="own facing after ally output, no exact late actor phase")
    return records

def verify_boss_sensors(sites, phases, owners, data, registry, rules, profiles, src, pending):
    """Use the actual pre-supplemental pending dict from world_functions.catalog.
    The five holds have no returned pair; never forward the report as links."""
    columns,lines=bind(src,rules,owners,data)
    registry_guard(phases,data,registry)
    require(profiles=={f"N{i:02}" for i in range(64)},"expected 64 profiles")
    tags=profiles|{p.lower() for p in profiles}
    index={}
    for s in sites:
        if s.target==SIM and s.file in (TICK,AI,S):
            index.setdefault((s.file,s.body,s.line,s.column),[]).append(s)
    def exact(path,body,n,c,mode,place,call=""):
        found=index.get((path,body,n,c),[])
        require(len(found)==1,f"missing/ambiguous {path}:{n}:{c}")
        s=found[0]
        require((s.expanded,s.mode,s.place,s.call)==(False,mode,place,call) and sites[s]==tags,
                f"typed place, mode, call or cfg {path}:{n}:{c}")
        return s
    tick="ecs::systems::tick::advance_tick"
    arm="ecs::systems::tick::update_boss"
    ai="ecs::systems::boss_ai::update_boss_ai_with_presentation"
    alive="ecs::components::combat::Health::is_alive"
    it="core::slice::<impl [T]>::iter"
    first="ecs::directors::DirectorTable::first"
    exact(TICK,tick,120,31,"borrow-mut","*","ecs::systems::director::update_director")
    exact(TICK,tick,121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due")
    exact(TICK,tick,122,27,"borrow-mut","*","<indirect>")
    exact(TICK,tick,126,27,"borrow","bosses","ecs::bosses::BossTable::len")
    exact(TICK,tick,138,48,"borrow-mut","*",arm)
    exact(TICK,arm,165,65,"borrow-mut","*",ai)
    exact(AI,ai,27,24,"borrow-mut","*","ecs::systems::boss_ai::update_boss_timers")
    exact(AI,ai,28,15,"borrow","bosses.boss_health[]",alive)
    exact(AI,ai,37,79,"read","boss_model")
    exact(AI,ai,40,23,"read","bosses.boss_policy_has_cached_action[]")
    exact(AI,ai,41,26,"read","bosses.boss_policy_think_ticks[]")
    exact(AI,ai,41,73,"read","match_rules","core::time::MatchRules::boss_decision")
    exact(AI,ai,44,73,"borrow","*",ENTRY)
    exact(S,ENTRY,120,34,"param-ref","*")
    exact(S,ENTRY+"::{closure#0}",123,104,"borrow","*",BODY)
    exact(S,BODY,130,5,"param-ref","*")
    # Only receiver witnesses. In particular these carry no permission to grant
    # the implicit values of iter(), is_alive(), or other World borrows.
    for n,c,place,call in (
        (135,22,"bosses","ecs::bosses::BossTable::row"),(184,24,"projectiles",""),
        (185,29,"~projectiles.faction",it),(218,24,"acid_pools",""),(219,40,"~acid_pools.is_director_source",it),
        (239,32,"directors",first),(243,33,"structures",""),(244,31,"~structures.health",it),
        (359,30,"directors",first),(411,29,"structures",""),(440,26,"~structures.structure_type",it),
        (442,23,"~structures.health[]",""),(444,59,"~structures.health[]",alive),
        (456,23,"~structures.health[]",""),(457,16,"~structures.health[]",alive),
        (600,59,"bosses","ecs::bosses::BossTable::others_in_context")):
        exact(S,BODY,n,c,"borrow",place,call)
    scope=[s for s in sites if s[:3]==(SIM,S,BODY)]
    require(Counter(s.mode for s in scope)=={"param-ref":1,"borrow":23,"read":54},"body scope")
    links={}
    rows={}
    for (n,c),(place,token,call,phase,ds,mask,lane,guard,hold) in terminals().items():
        site=exact(S,BODY,n,c,"read",place,call)
        require(pending.get(site)=="effect-no-phase" and site not in rows,"not fresh read")
        require(lines[n][c-1:].startswith(token),f"receiver span {n}:{c}")
        root=site.root()
        if root in LAYOUT:
            field=place.split(".")[1].removesuffix("[]")
            kind,ty=columns[root,field]
            ds_expected=I if root=="bosses" and field=="boss_inventory" else owners[root]
            require(ds==ds_expected,"wrong physical dataset")
            if root in ("bosses","directors"):
                borrow=field in {"boss_health","boss_resistances","boss_inventory"}
                require(kind==("borrow" if borrow else "copy"),"row projection "+field)
                key=("row(actor)" if root=="bosses" else "first()/slot0")+"."+kind
            else:
                key="current[slot]:"+("health" if n==248 else
                    {"projectiles":"faction","acid_pools":"is_director_source","structures":"structure_type"}[root])
        else:
            require(root in {"game_time","match_rules"} and ds==C and lines[n][c-7:c-1]=="world.", "unreviewed direct field")
            key,ty="World",("MatchRules" if n==417 else "f32")
        if phase:
            require(mask in phases[phase]["reads"] and mask not in phases[phase]["writes"],"mask "+mask)
        if hold:
            require((phase is None and n in (632,633)) or
                    (phase is not None and ds not in phases[phase]["resources"] and n in (198,417,418)),
                    "review hold")
        else:
            require(phase in {PROJ,SURF,ACT,SCR} and ds in phases[phase]["resources"],"phase owner")
            links[site]={(phase,ds)}
        rows[site]=("HOLD" if hold else "conditional-read",key,ty,lane,guard,ds,
                    phase or "-",mask if phase else "-",hold or "-")
    require(set(rows)=={s for s in scope if s.mode=="read"} and len(rows)==54 and len(links)==49
            and Counter(pair for pairs in links.values() for pair in pairs)=={
                (ACT,R):13,(ACT,I):7,(ACT,D):10,(PROJ,J):6,(SURF,A):4,(SURF,H):1,(SCR,H):8},
            "unexpected scoped reads")
    buf=StringIO()
    out=csv.writer(buf,delimiter="\t",lineterminator="\n")
    out.writerow([*scope[0]._fields,"status","key","root_type","output","guard","physical_dataset",
                  "candidate_phase","read_mask","hold_reason","normal/test"])
    for s,row in sorted(rows.items()):
        out.writerow([*s,*row,"64/64"])
    return buf.getvalue(),links
