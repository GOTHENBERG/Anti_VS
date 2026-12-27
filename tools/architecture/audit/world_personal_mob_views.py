"""S01.3: exact Personal Skills MobTable::visible borrowers with downstream R."""
from hashlib import sha256
from collect_world import SIM, require

NAME = "world-personal-mob-views.tsv"
DIR = "src/ecs/systems/"
FILE, COOP, TICK = (DIR + p + ".rs" for p in ("skills", "coop", "tick"))
WORLD, MOB, HP = ("src/ecs/" + p + ".rs" for p in
                  ("world", "mobs", "components/combat"))
GRID = "src/core/spatial_grid.rs"
SEALS = {
    FILE: "b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    MOB: "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    HP: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    GRID: "14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092",
}
BODY = "ecs::systems::skills::update_skills_with_presentation"
LOOP = "ecs::systems::coop::update_all_boss_effects_with_presentation"
STEP = "ecs::systems::tick::advance_tick"
PHASE = "P1.skills.personal"
M = "kernel.mobs"
H = "kernel.mob.health-status-resistance"
VISIBLE = "ecs::mobs::MobTable::visible"
NORMAL = {f"N{i:02}" for i in range(64)}
BOTH = NORMAL | {t.lower() for t in NORMAL}
ROUTE = "tick:150:67>coop:320/321/323-327/329alive/330returns/331:88>skills:164; within current actor; relative to coop:334 when reached, actor slot 0 before it, later actor slots after it"
DUE = "due and reset :213-216, chosen weapon"
PASSIVE = "passive after :1518, no cooldown"
RADIAL_R = "skills:13 get(idx) succeeds -> copied before strict <; no element on miss"
# pos getter is an ordinary slice borrow; radial_position consumes a value iff get hits.
# Radius here is a scalar weapon argument, not VisibleMobs.radius.
RADIAL = (
    (256,50,"FireAura","boss_pos","125+5*level"),
    (294,50,"NetherBlaze","boss_pos","175"),
    (407,50,"BlizzardStorm","boss_pos","220"),
    (630,54,"ThunderstormWrath","strike_pos","120 for each of 6 random offsets"),
    (991,66,"DivineBell","boss_pos","240; Some supplies push_dir:993"),
    (1015,50,"CathedralAura","boss_pos","340"),
    (1399,54,"AbyssalBeam","target","60*aoe_mult per tactical/random target"),
    (1436,54,"ApocalypseCascade","strike_pt","85*aoe_mult per offset cluster/fallback"),
    (1473,50,"ChronoStasis | InfiniteDilation","boss_pos","ChronoStasis:240*aoe_mult OR InfiniteDilation:420"),
    (1598,38,"SolarRelic","boss_pos","180"),
)
IDS = ((1019,39,1015),(1403,43,1399),(1440,43,1436),(1602,27,1598))
# Use actual declarations, not resource metadata mh:26 (is_elite).
#                 member, type, declaration, accessor, value-source, schema leaves
FIELDS = {
    "mv": (M,"pos:Vec2(44/128)",16,"pos: Vec2",44,128,"pos",[["pos.x","f32"],["pos.y","f32"]]),
    "mi": (M,"id:usize(42/144)",13,"id: usize",42,144,"id",[["id","usize"]]),
    "mh": (H,"health.current:f32(46/136)",19,"health: Health",46,136,"health",[["health.current","f32"]]),
}

def sources(root):
    require(all((root/p).resolve().is_relative_to((root/"src").resolve()) for p in SEALS),"source escape")
    return {p:(root/p).read_text(encoding="utf-8") for p in SEALS}

def spec():
    items = {}
    for n,c,skill,center,radius in RADIAL:
        items[n,c] = ("mv",skill,PASSIVE if n==1598 else DUE,center,radius,RADIAL_R)
    for n,c,hit in IDS:
        _,skill,gate,center,radius,_ = next(x for (line,_),x in items.items() if line==hit)
        items[n,c] = ("mi",skill,gate,center,radius,
                      f":{hit} Some, same idx and valid ID index -> skills:{n} packet arg 3 by value")
    items[1474,51] = ("mh","InfiniteDilation",DUE,"boss_pos","420",
                      ":1473 Some && evolved && valid HP index -> combat:32 current>0, NOT :1477")
    return items

def key(n,c):
    return (SIM,FILE,BODY,n,c,False,"borrow","mobs",VISIBLE)

def expected():
    return {key(n,c):{(PHASE,FIELDS[row[0]][0])} for (n,c),row in spec().items()}

def require_binding(site,pairs,tags):
    want=expected()
    require(site in want and want[site]==pairs and tags==BOTH,
            f"wrong personal Mob view route, owner, cfg or typed receiver: {site}")

def sources_ok(texts):
    for path, pin in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest()==pin,"personal Mob view source drift: "+path)
    lines={name:text.splitlines() for name,text in texts.items()}
    def at(path,n,needle):
        require(needle in lines[path][n-1],f"personal Mob view anchor {path}:{n}")
    for path,anchors in {
        WORLD:{441:"mobs: MobTable"},
        MOB:{13:"$field: Vec<$component>",41:"pub struct VisibleMobs",218:"visible: VisibleMobs",
             403:"fn visible(&self) -> &VisibleMobs",404:"&self.visible"},
        HP:{22:"current: f32",32:"self.current > 0.0",129:"pub fn mob(",132:"id: usize",140:"DamageTarget::Mob { index, id }"},
        TICK:{150:"coop::update_all_boss_effects_with_presentation(presentation, world, dt);"},
        COOP:{320:"for actor in 0..world.bosses.len()",321:"apply_pending_level_ups_with_presentation",
              323:"&mut *boss.death_ray_active",329:"world.bosses.boss_health[actor].is_alive()",
              330:"update_meditation_with_presentation",331:"update_skills_with_presentation",334:"update_world_structures_with_presentation"},
        FILE:{12:"fn radial_position(mobs: &crate::ecs::mobs::VisibleMobs",13:"mobs.positions().get(slot).copied().filter(|pos| pos.distance_squared(center) < radius_sq)",
              213:"for weapon in &mut weapons",214:"weapon.cooldown_timer -= dt",215:"if weapon.cooldown_timer <= 0.0",
              216:"weapon.cooldown_timer = weapon.base_cooldown * cd_multiplier",222:"match weapon.kind",
              1473:"if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some()",
              1474:"&& (!evolved || world.mobs.visible().health()[idx].is_alive())",1465:"let evolved = weapon.kind == WeaponType::InfiniteDilation;",
              1476:"let mob = world.mobs.row_mut(idx);",1477:"mob.health.current * 0.35",
              1518:" = weapons;",1591:"let has_solar_relic",1594:"if has_solar_relic"},
    }.items():
        for n,needle in anchors.items():at(path,n,needle)
    for _,_,locator,ty,column,access,field,_ in FIELDS.values():
        at(WORLD,locator,"pub "+ty+",")
        at(MOB,column,ty+",")
        at(MOB,access,"&self."+field)
    for n,c,_,center,_ in RADIAL:
        require(lines[FILE][n-1][c-1:].startswith(f"mobs.visible(), idx, {center}, "),f"radial source {n}")
    for n,c,hit in IDS:
        require(lines[FILE][n-1][c-1:].startswith("mobs.visible().ids()[idx],") and
                "if radial_position(" in lines[FILE][hit-1] and ").is_some() {" in lines[FILE][hit-1] and
                "world.damage_queue.push(DamagePacket::mob(" in lines[FILE][n-4] and
                lines[FILE][n-3].strip()=="Some(0)," and lines[FILE][n-2].strip()=="idx,",
                f"owned ID after condition {n}")

def exactly(entries,k,key="id"):
    n=[x for x in entries if x[key]==k]
    require(len(n)==1,"personal Mob view registry row "+k)
    return n[0]

def registry_ok(phases,resources,owners,data,reg,rules,leaves):
    require(owners["mobs"]==M,"Mob root owner")
    table=exactly(data["physical_storage"],"MobTable","storage_type")
    require((table["current_family"],table["owner_authority"])==(M,WORLD+":441"),"MobTable ownership")
    node=phases[PHASE]; pr=rules["phase"].get(PHASE,{})
    require(node==exactly(reg["systems"],PHASE) and
            (node["checkpoint"],node["cfg"],node["parallelism"],pr.get("at"),node["order"])==
            ("P1","stock_and_diagnostic","serial",COOP+":331","within same actor step, before possible slot0 structures") and
            node["source_refs"].count(COOP+":331")==1,"Personal Skills route")
    require(reg["editions"]["now"]=="current same tick, honoring earlier writer order","wrong Mob value epoch")
    for short,(ds,_,_,ty,_,_,_,leaves_want) in FIELDS.items():
        actual=resources[short]
        require(actual==exactly(reg["authority_resources"],short) and
                (actual["dataset"],actual["owner"])==(ds,"MobTable"),"Mob registry resource "+short)
        require(table["column_root_types"].count(ty)==1 and all(leaves[t].count(term)==1
                for t in ("MobTable","VisibleMobs") for term in leaves_want),"Mob physical leaf "+short)
        require(node["resources"].count(ds)==1 and
                exactly(reg["dataset_system_join"],ds,"dataset")["systems"].count(PHASE)==1 and
                exactly(data["datasets"],ds),"Mob reciprocal owner "+short)
        require([m for m in node["reads"]+pr.get("reads",[]) if m.partition("@")[0]==short]==[short+"@now"],
                "noncurrent or missing Mob read "+short)

def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,linked,leaves,used):
    sources_ok(texts)
    registry_ok(phases,resources,owners,data,registry,rules,leaves)
    require(tags==NORMAL,"Mob view normal profile mask")
    def point(path,body,n,c,mode,place,callee):
        nominal=(SIM,path,body,n,c)
        found=[s for s in sites if s[:5]==nominal]
        require(len(found)==1 and found[0][5:]==(False,mode,place,callee) and sites[found[0]]==BOTH,
                f"wrong exact Mob view path or cfg: {path}:{n}:{c}")
        return found[0]
    point(TICK,STEP,150,67,"borrow-mut","*",LOOP)
    point(COOP,LOOP,320,27,"borrow","bosses","ecs::bosses::BossTable::len")
    point(COOP,LOOP,329,18,"borrow","bosses.boss_health[]","ecs::components::combat::Health::is_alive")
    point(COOP,LOOP,330,96,"borrow-mut","*","ecs::systems::meditation::update_meditation_with_presentation")
    point(COOP,LOOP,331,88,"borrow-mut","*",BODY)
    out=["target\tfile\tbody\tline\tcolumn\texpanded\tmode\tplace\tcall\tdecision\tphase\towner\tmask\teffect\tfield\tlocator\tprofiles\troute\tskill\tgate\tcenter\tradius\tconsumer\treceiver_line_sha256"]
    add={}
    for (n,c),(short,skill,gate,center,radius,consumer) in sorted(spec().items()):
        site=point(FILE,BODY,n,c,"borrow","mobs",VISIBLE)
        require(pending.get(site)=="borrow" and site not in used and not linked.get(site),f"stale Mob view receiver: {site}")
        ds,field,loc,_,_,_,_,_=FIELDS[short]
        pairs={(PHASE,ds)}
        require_binding(site,pairs,sites[site])
        add[site]=pairs
        out.append("\t".join(map(str,(*site,"GO",PHASE,ds,short+"@now","conditional R",field,f"{WORLD}:{loc}",
                                      "N00-63;n00-63",ROUTE,skill,gate,center,radius,consumer,
                                      sha256(texts[FILE].splitlines()[n-1].encode()).hexdigest()))))
    require(len(add)==15 and add==expected(),"wrong count or unexpected personal Mob view binding")
    return "\n".join(out)+"\n",add
