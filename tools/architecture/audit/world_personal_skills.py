"""S01.3: personal Skills direct terminals, P1 only. Never infer a write from a borrow."""
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-personal-skills.tsv"
FILE = "src/ecs/systems/skills.rs"
COOP = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
BOSS = "src/ecs/bosses.rs"
MOB = "src/ecs/mobs.rs"
HP = "src/ecs/components/combat.rs"
TABLE = "src/ecs/table.rs"
ACID = "src/ecs/acid_pools.rs"
PROJ = "src/ecs/projectiles.rs"
INV = "src/ecs/components/inventory.rs"
SEALS = {
    FILE: "b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    MOB: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    HP: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    ACID: "2ce9a3d9bfff3dc1bcabd5f499c7c5b348b3df4e1013282d1ad19ed626292c2f",
    PROJ: "530c750c2b5ebb2006c20623fcb565663406b1fa5c4b1ab6dca36c98d04d9cae",
    INV: "3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e",
}
BODY = "ecs::systems::skills::update_skills_with_presentation"
LOOP = "ecs::systems::coop::update_all_boss_effects_with_presentation"
STEP = "ecs::systems::tick::advance_tick"
PHASE = "P1.skills.personal"
P7 = "P7.skills.weapon_scratch"
R, H, S, I = "kernel.boss.roster", "kernel.mob.health-status-resistance", "kernel.skills.scratch", "kernel.boss.inventory"
W = "bosses.boss_inventory[].weapons"
RES = {"bs": (R,"BossTable","death_ray_active:Option<(Vec2,Vec2,f32)>/selected_ability_timers"),
       "mh": (H,"MobTable","Health/StatusEffects/Resistances/last_hit_boss_id:Option<u8>"),
       "ss": (S,"World.scratch","SkillScratch"),
       "bi": (I,"BossTable","BossInventory{WeaponSlot,PassiveSlot,XP,damage_stats}")}
ROUTE = "tick:150:67>coop:320 packed actor,321 level,323-327 old ray even if KO,329 alive,330 meditation returns>331:88 same actor; slot0 before 334, later actors after"
ANGLE = "after :167-174 captures, no weapon/cooldown gate"
DUE = "for each slot :213 in vector order, :214 decrement, :215 <=0, :216 reset; "
END = "normal return after both append calls :1645>1646 including empty; never on panic"
# (line,col,mode,place,call,short,leaf,guard,evaluation). Branches 296 and 1477
# are mutually exclusive per weapon; not a global line-ordered pair.
ROWS = (
 (178,53,"read","bosses.blade_squall_angle[]","","bs","f32",ANGLE,"actor current angle RHS before :178:11"),
 (178,11,"write","bosses.blade_squall_angle[]","","bs","f32",ANGLE,"actor = (old + dt*6) % (PI*2), before :179"),
 (179,54,"read","bosses.light_bastion_angle[]","","bs","f32",ANGLE,"actor current angle RHS after :178:11, before :179:11"),
 (179,11,"write","bosses.light_bastion_angle[]","","bs","f32",ANGLE,"actor = (old + dt*4) % (PI*2), before :180 inventory"),
 (296,47,"read","~mobs[].health.max","","mh","f32",DUE+"NetherBlaze; :293 ordered idx inside strict radius 175 via :13; no HP gate",
  ":295 row_mut(idx) -> visible.health[idx].max * 0.10 + effective_damage, BEFORE immunity/burn and deferred damage; no HP debit"),
 (1477,56,"read","~mobs[].health.current","","mh","f32",DUE+"InfiniteDilation ONLY (not ChronoStasis); :1472 ordered idx inside strict radius 420 then :1474 current>0",
  ":1476 row_mut(idx) -> same visible.health[idx].current * 0.35 then max(effective_damage), BEFORE freeze and deferred damage; not the guard read"),
 (1536,15,"write","bosses.death_ray_active[]","","bs","Option<(Vec2,Vec2,f32)>",
  ":206 false; any due DeathRay :353-355 sets true; :1518 return weapons then optionally regen, :1527 true",
  "once per actor overwrite Some(start=:167, end=start+450*dir, timer=0.28); dir=:199 target normalized_or_zero, +X only on None; before audio/beam; false no store here"),
 (1647,11,"write","scratch.skills.projectiles","","ss","Vec<ProjectileEntity>",END,
  "return :203 local Vec drained at :1645 to SkillScratch, no membership credit; before :1648"),
 (1648,11,"write","scratch.skills.acid_pools","","ss","Vec<AcidPoolEntity>",END,
  "return :204 local Vec drained at :1646 to SkillScratch after :1647, before :1649; not an ID or table write"),
)
HOLD = ((210,49,"borrow-mut",W,"std::mem::take","bi","Vec<WeaponSlot>","before :213","existing authoritative:210>1518 lease; receiver not a fresh terminal"),
        (1518,11,"write",W,"","bi","Vec<WeaponSlot>","after loop, before :1521","return side of same excluded lease; no duplicate inventory or per-slot credit"))

def sources(root):
    require(all((root / p).resolve().is_relative_to((root / "src").resolve()) for p in SEALS), "source escape")
    return {p:(root/p).read_text("utf8") for p in SEALS}

def key(row):
    return (SIM,FILE,BODY,*row[:2],False,*row[2:5])

def expected():
    return {key(row):{(PHASE,RES[row[5]][0])} for row in ROWS}

def require_binding(site,pairs):
    require(site in expected() and pairs == expected()[site], f"wrong terminal, route or owner: {site}")

def check_sources(texts,rules):
    for path, pin in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest()==pin and
                rules["sources"].get(path,pin if path in (ACID,PROJ,HP) else None)==pin, "source drift "+path)
    def at(path,checks):
        lines=texts[path].splitlines()
        for n,v in checks.items(): require(v in lines[n-1],f"source anchor {path}:{n}")
    at(TICK,{117:"let dt = FIXED_SIM_DT;",150:"coop::update_all_boss_effects_with_presentation(presentation, world, dt);"})
    at(COOP,{320:"for actor in 0..world.bosses.len()",321:"level_ups_with_presentation(presentation, world, actor);",
             323:"&mut *boss.death_ray_active",326:"*boss.death_ray_active = None;",329:"if world.bosses.boss_health[actor].is_alive()",
             330:"meditation_with_presentation(presentation, world, actor, dt);",331:"update_skills_with_presentation(presentation, world, actor, dt);",
             333:"if actor == 0",334:"update_world_structures_with_presentation"})
    at(WORLD,{19:"pub health: Health,",255:"blade_squall_angle: f32",256:"light_bastion_angle: f32",257:"death_ray_active: Option<(Vec2, Vec2, f32)>",
              344:"BossTable as BossRoster",353:"skills: crate::ecs::systems::skills::SkillScratch",397:"DEATH_RAY_LIFETIME: f32 = 0.28",
              424:"bosses: BossRoster",437:"scratch: TickScratch",441:"mobs: MobTable",442:"projectiles: super::projectiles::ProjectileTable",447:"acid_pools: super::acid_pools::AcidPoolTable"})
    at(BOSS,{8:"BossTable, BossPlayerState",29:"blade_squall_angle: f32",30:"light_bastion_angle: f32",31:"death_ray_active: Option<(Vec2, Vec2, f32)>"})
    at(MOB,{46:"health: Health,",128:"&self.pos",136:"&self.health",218:"visible: VisibleMobs",255:"health: &'a mut Health",
            404:"&self.visible",503:"fn row_mut(&mut self, slot: usize) -> MobMut",510:"health: &mut self.visible.health[slot]"})
    at(HP,{22:"current: f32",23:"max: f32",32:"self.current > 0.0"})
    at(TABLE,{9:"type Target = [T];",18:"&mut self.0",34:"Column<$copy_ty>",140:"fn append(&mut self, entities:",142:"self.extend(entities.drain(..));"})
    at(PROJ,{7:"ProjectileTable, ProjectileEntity"}); at(ACID,{5:"AcidPoolTable, AcidPoolEntity"})
    at(INV,{134:"kind: WeaponType",136:"cooldown_timer: f32",277:"weapons: Vec<WeaponSlot>"})
    at(FILE,{13:"pos.distance_squared(center) < radius_sq",20:"projectiles: Vec<ProjectileEntity>",21:"acid_pools: Vec<AcidPoolEntity>",
             178:"blade_squall_angle[actor] + dt * 6.0",179:"light_bastion_angle[actor] + dt * 4.0",
             203:"take(&mut world.scratch.skills.projectiles)",204:"take(&mut world.scratch.skills.acid_pools)",206:"let mut death_ray_fire = false",
             210:"take(&mut world.bosses.boss_inventory[actor].weapons)",213:"for weapon in &mut weapons",214:"weapon.cooldown_timer -= dt",
             215:"if weapon.cooldown_timer <= 0.0",216:"weapon.base_cooldown * cd_multiplier",290:"WeaponType::NetherBlaze",
             291:"aura_radius = 175.0",294:"radial_position(world.mobs.visible(), idx",295:"world.mobs.row_mut(idx)",296:"mob.health.max * 0.10 + effective_damage",
             353:"WeaponType::DeathRay",354:"death_ray_fire = true",1465:"weapon.kind == WeaponType::InfiniteDilation",1467:"(420.0, 4.0",
             1473:"radial_position(world.mobs.visible(), idx",1474:"(!evolved || world.mobs.visible().health()[idx].is_alive())",
             1476:"world.mobs.row_mut(idx)",1477:"if evolved { (mob.health.current * 0.35).max(effective_damage) } else { effective_damage }",
             1518:"boss_inventory[actor].weapons = weapons",1527:"if death_ray_fire",1536:"death_ray_active[actor] = Some((boss_pos, beam_end, crate::ecs::world::DEATH_RAY_LIFETIME))",
             1645:"projectiles.append(&mut new_projectiles)",1646:"acid_pools.append(&mut new_acid_pools)",
             1647:"scratch.skills.projectiles = new_projectiles",1648:"scratch.skills.acid_pools = new_acid_pools"})
    for path,n,r,kind in ((W,210,1518,"authoritative"),("scratch.skills.projectiles",203,1647,"append"),("scratch.skills.acid_pools",204,1648,"append")):
        require(rules["lease"][path]==["skills",n,[r],kind], "transfer drift "+path)

def check_registry(phases,resources,owners,data,registry,rules,leaves):
    def one(rows,name,k="id"):
        found=[r for r in rows if r[k]==name]; require(len(found)==1, "duplicate/missing "+name)
        return found[0]
    require(registry["data_catalog_sha256"]==rules["data_sha256"],"data epoch")
    require((owners["bosses"],owners["mobs"],owners["scratch"])==(R,"kernel.mobs","kernel.world.tick-scratch"),"root owners")
    for table,owner,n,cols in (
        ("BossTable",R,424,("blade_squall_angle:f32","light_bastion_angle:f32","death_ray_active:Option<(Vec2,Vec2,f32)>")),
        ("MobTable","kernel.mobs",441,("health:Health",))):
        row=one(data["physical_storage"],table,"storage_type")
        types=["".join(t.split()) for t in row["column_root_types"]]
        require((row["current_family"],row["owner_authority"])==(owner,f"{WORLD}:{n}") and
                all(types.count(k)==1 for k in cols),"physical ownership or type "+table)
    for tab,fields in (("BossTable",["blade_squall_angle","light_bastion_angle","death_ray_active.Some.0.x",
             "death_ray_active.Some.0.y","death_ray_active.Some.1.x","death_ray_active.Some.1.y","death_ray_active.Some.2"]),
             ("MobTable",["health.current","health.max"]),("VisibleMobs",["health.current","health.max"])):
        require(all(leaves[tab].count([f,"f32"])==1 for f in fields),"missing typed leaf "+tab)
    require(["death_ray_active.tag","logical Option::None | Some"] in leaves["BossTable"],"ray tag")
    require(one(data["datasets"],H)["classification"]=="authoritative" and
            one(data["datasets"],S)["classification"]=="temporary authoritative staging + derived nearby buffer","nested domain drift")
    for name,path,n in (("route",TICK,150),("levels",COOP,321),("ray",COOP,323),("meditate",COOP,330),("personal",COOP,331),("structures",COOP,334)):
        ident="P1.skills."+name; node=phases[ident]
        require(node==one(registry["systems"],ident) and (node["checkpoint"],node["cfg"],node["parallelism"])==
                ("P1","stock_and_diagnostic","serial") and node["source_refs"].count(f"{path}:{n}")==1,"phase "+name)
    node=phases[PHASE]; rule=rules["phase"][PHASE]
    require((rule["at"],node["order"],node["query"],node["reduction"])==
            (COOP+":331","within same actor step, before possible slot0 structures","live selected slot and owned skills","typed per-ability order"),"route")
    require(registry["editions"]["now"]=="current same tick, honoring earlier writer order" and
            registry["editions"]["scratch"]=="phase-local or TLS selector/actor work, not a persistent authority replacement","edition")
    for short,spec in RES.items():
        res=resources[short]
        # The mh:26 metadata locator currently points to is_elite. It is NOT
        # the type proof. Bind Health via world:19, mobs:46/510 and leaves instead.
        require(res==one(registry["authority_resources"],short) and (res["dataset"],res["owner"],res["type"])==spec,"resource "+short)
        ds=spec[0]
        require(node["resources"].count(ds)==1 and one(registry["dataset_system_join"],ds,"dataset")["systems"].count(PHASE)==1,"join "+ds)
        for side in ("reads","writes"):
            era=short+("@scratch" if short=="ss" else "@now")
            require([m for m in node[side]+rule.get(side,[]) if m.partition("@")[0]==short]==[era],"ambiguous mask "+short)

def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,records,linked,leaves,used):
    check_sources(texts,rules)
    check_registry(phases,resources,owners,data,registry,rules,leaves)
    both=tags | {t.lower() for t in tags}
    require(tags=={f"N{i:02}" for i in range(64)}, "tag drift")
    def point(p,b,n,c,m,v,k=""):
        pos=[s for s in sites if (s.target,s.file,s.body,s.line,s.column)==(SIM,p,b,n,c)]
        require(len(pos)==1 and pos[0][5:]==(False,m,v,k) and sites[pos[0]]==both,f"typed edge or cfg {p}:{n}:{c}")
        return pos[0]
    point(TICK,STEP,150,67,"borrow-mut","*",LOOP)
    point(COOP,LOOP,320,27,"borrow","bosses","ecs::bosses::BossTable::len")
    point(COOP,LOOP,329,18,"borrow","bosses.boss_health[]","ecs::components::combat::Health::is_alive")
    point(COOP,LOOP,330,96,"borrow-mut","*","ecs::systems::meditation::update_meditation_with_presentation")
    point(COOP,LOOP,331,88,"borrow-mut","*",BODY)
    def hit(*args):return point(FILE,BODY,*args)
    hit(164,81,"param-mut","*")
    hit(167,26,"read","bosses.boss_pos[]")
    hit(199,53,"borrow","*","ecs::systems::skills::select_nearest_target")
    for n in (294,1473,1474):hit(n,51 if n==1474 else 50,"borrow","mobs","ecs::mobs::MobTable::visible")
    for n in (295,1476):hit(n,45,"borrow-mut","mobs","ecs::mobs::MobTable::row_mut")
    for n,c,p,t in ((203,57,"projectiles","ProjectileTable"),(204,56,"acid_pools","AcidPoolTable")):
        hit(n,c,"borrow-mut","scratch.skills."+p,"std::mem::take")
        hit(n+1442,11,"borrow-mut",p,f"ecs::{p}::{t}::append")
    regular=[s for s in sites if (s.target,s.file,s.body)==(SIM,FILE,BODY)]
    outstanding={s for s in regular if pending.get(s)=="mask-only" and s not in used}
    require(len(regular)==148 and outstanding=={key(r) for r in ROWS+HOLD},"slice drift or double count")
    head="target file body line column expanded mode place call decision phase owner mask direction type profiles route guard evaluation"
    report=["\t".join(head.split())]; links={}
    for row in ROWS+HOLD:
        n,c,m,v,k,short,leaf,guard,ev=row
        s=hit(n,c,m,v,k); ds=RES[short][0]; d=directions(s)
        require(resource_for(s)==short and not linked.get(s) and pending.get(s)=="mask-only" and s not in used,"stale candidate")
        expected_masks=[(PHASE,short,short,ds,d,"present",FILE)]
        if short=="ss": expected_masks.append((P7,"ss","authority.skill_scratch",S,d,"present",FILE))
        require(sorted(a for a,g in records.items() for member in g if s==member)==expected_masks,"literal mask drift")
        if row in HOLD:
            decision="HOLD"; phase="-"
        else:
            decision="GO"; phase=PHASE
            links[s]={(PHASE,ds)}; require_binding(s,links[s])
        mask=short+("@scratch" if short=="ss" else "@now")
        report.append("\t".join(map(str,(*s,decision,phase,ds,mask,d,leaf,"N00-63;n00-63",ROUTE,guard,ev))))
    require(links==expected(),"wrong scope")
    return "\n".join(report)+"\n",links
