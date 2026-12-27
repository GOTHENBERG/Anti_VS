"""Only the P6 ordinary Director focus segment, not arbitrary sensor callers.

Each witnessed Site is an expression-use (conditional static may-R) via
row(0), not an unconditional load and not a distinct physical memory read.
The three capabilities and three all-dead inventory uses stay uncredited.
The accepted owner subset is guarded by the exact combined metadata pins.
"""
import csv
from hashlib import sha256
from io import StringIO
import json
import re

from collect_world import ROOT, SIM, require
import director_owner_adapter as owner_preview

SRC = "src/ai/sensors.rs"
FLOW = "src/ai/simulation.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
TABLE = "src/ecs/table.rs"
BOSS = "src/ecs/bosses.rs"
HP = "src/ecs/components/combat.rs"
INV = "src/ecs/components/inventory.rs"
BODY = "ai::sensors::extract_director_observations"
DISPATCH = "ai::simulation::run_director_decision"
GATE = "P6.AI1.director_gate"
PHASE = "P6.AI1.director_focus"
ROSTER = "kernel.boss.roster"
INVENTORY = "kernel.boss.inventory"
INPUT = "world.boss.primary"
VEC = "ai.sensor.numeric_vectors"
EPOCH = "current living focus obtained from primary/others, and explicit primary-only lanes"
# Source pins reviewed as normalized UTF8/LF, not a dynamic source discovery.
PINS = {
    SRC: "97db0661e83f060d9d54e7a85a3c8d3520a77e8ca660b8833568be181731ace4",
    FLOW: "46cb0191d27acf46ed3657100d110eaee484c220741ee4e90c32351100167c8f",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    BOSS: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    HP: "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    INV: "3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e",
}
# physical short key, layout mode, root type, exact rustc receiver positions
FIELDS = {
    "boss_pos": ("bp","copy","Vec2",((1158,13),(1186,13))),
    "boss_vel": ("bp","copy","Vec2",((1159,13),(1187,13))),
    "boss_health.current": ("bh","borrow","Health",((1160,14),)),
    "boss_health.max": ("bh","borrow","Health",((1160,44),(1161,13),(1189,13))),
    "boss_inventory.level": ("bi","borrow","BossInventory",((1162,13),(1190,13))),
    "boss_inventory.current_xp": ("bi","borrow","BossInventory",((1163,13),(1191,13))),
    "boss_inventory.xp_to_next_level": ("bi","borrow","BossInventory",((1164,13),(1192,13))),
    "boss_invulnerable_timer": ("bt","copy","f32",((1165,16),)),
    "boss_dash_cooldown": ("bt","copy","f32",((1166,16),)),
    "boss_still_time": ("bp","copy","f32",((1167,16),)),
    "boss_poison_timer": ("bt","copy","f32",((1168,16),)),
    "boss_resistances.flat_armor": ("br","borrow","Resistances",((1208,14),(1208,53))),
    "boss_damage_taken_timer": ("bdt","copy","f32",((1220,39),)),
}
MAX = "core::f32::<impl f32>::max"
CALL_MAX = {(1160,44),(1164,13),(1192,13)}
INVENTORY_MASK = "world.boss.inventory"
READS = {"world.boss.roster",INPUT,"world.clock",INVENTORY_MASK}
RULES = {"systems_sha256":"c1e12f559a218ebec047ff1a3b536c35cb6447d4b003ed1a66383b72c0a30068",
         "data_sha256":"accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b"}


def sources(root=ROOT):
    return {name: (root/name).read_text(encoding="utf8") for name in PINS}


def bind_sources(src, rules, data):
    for name, expected in PINS.items():
        require(sha256(src[name].encode()).hexdigest()==expected, "source drift "+name)
        require(rules["sources"].get(name, expected)==expected, "different registry source pin "+name)
    for name in (BOSS,TABLE,INV):
        require(rules["sources"].get(name)==PINS[name], "missing generated row/borrow pin "+name)
    require(all(rules[k]==v for k,v in RULES.items()), "rebase focus before accepting new registries")
    lines={name: [""]+s.splitlines() for name,s in src.items()}
    def snippet(path,n,body):
        require(body in lines[path][n], f"review {path}:{n}")
    snippet(WORLD,344,"pub use super::bosses::BossTable as BossRoster;")
    snippet(WORLD,424,"pub bosses: BossRoster,")
    snippet(WORLD,682,"bosses: BossRoster::from_players(vec![BossPlayerState::new(")
    snippet(WORLD,683,"PRIMARY_BOSS_ID,")
    snippet(TABLE,157,"$($copy: self.$copy[index],)*")
    snippet(TABLE,158,"$($borrow: &self.$borrow[index],)*")
    snippet(BOSS,78,"(1..self.len()).map(|slot| self.row(slot))")
    snippet(HP,32,"self.current > 0.0")
    for n,decl in ((22,"current: f32"),(23,"max: f32"),(67,"flat_armor: f32")):
        snippet(HP,n,"pub "+decl)
    for n,decl in ((279,"level: u32"),(280,"current_xp: f32"),(281,"xp_to_next_level: f32")):
        snippet(INV,n,"pub "+decl)
    # Contract maps current BossTable to primary slot, not to arbitrary IDs.
    storage,=[r for r in data["physical_storage"] if r["storage_type"]=="BossTable"]
    squash=lambda s:"".join(s.split()).removesuffix(",")
    layout=lines[BOSS]
    snippet(BOSS,9,"copy {")
    snippet(BOSS,43,"borrow {")
    parsed=[(kind,*squash(layout[i]).split(":",1)) for kind,region in
            (("copy",range(10,42)),("borrow",range(44,50))) for i in region]
    require(storage["current_family"]==ROSTER and storage["owner_authority"]==WORLD+":424" and
            "primary first" in storage["order"] and storage["physical_columns"]==len(parsed)==38 and
            [f"{col}:{ty}" for _,col,ty in parsed]==list(map(squash,storage["column_root_types"])),
            "unreviewed BossTable physical mapping")
    for field,(_,kind,ty,_) in FIELDS.items():
        require(parsed.count((kind,field.partition(".")[0],ty))==1, "column binding "+field)
    snippet(SRC,1152,"let primary = world.bosses.row(0);")
    snippet(SRC,1156,"if primary.boss_health.is_alive() {")
    snippet(SRC,1170,"else if let Some(alive_player) = world.bosses.others().find(|p| p.boss_health.is_alive())")
    snippet(SRC,1181,"alive_player.boss_still_time >= 1.2")
    snippet(SRC,1184,"} else {")
    snippet(SRC,1196,"0.0,")
    snippet(SRC,1208,"primary.boss_resistances.flat_armor")
    snippet(SRC,1220,"if boss_still >= 1.0 && primary.boss_damage_taken_timer <= 0.0")
    for field,(_,_,_,spans) in FIELDS.items():
        for n,c in spans:
            require(lines[SRC][n][c-1:].startswith("primary."+field),f"non-primary {n}:{c}")
    snippet(FLOW,278,"extract_director_observations(world, sim_time)")
    snippet(FLOW,280,"if let Some(ref net) = model.neural_net")
    snippet(TICK,121,"if MatchRules::director_decision_due(world.simulation_tick)")


def registry_guard(phases, owners, data, registry):
    focus=phases[PHASE]
    require(focus["checkpoint"]=="P6" and focus["source_epoch"]==EPOCH and
            focus["query"]=="choose living primary or first living other, else default current primary; do not substitute focus for explicitly primary-only lanes." and
            set(focus["reads"])==READS and set(focus["writes"])=={"director.obs.focus","director.obs.actor"} and
            set(focus["resources"])=={ROSTER,VEC,INVENTORY} and focus["scope_note"]==owner_preview.SCOPES[PHASE] and owners["bosses"]==ROSTER and
            focus["cfg"]==phases[GATE]["cfg"] and "ordinary authority callback" in focus["cfg"],
            "P6 focus owner, mask, guard or epoch changed")
    reverse={r["dataset"]:r["systems"] for r in registry["dataset_system_join"]}
    require(reverse[ROSTER].count(PHASE)==reverse[VEC].count(PHASE)==1 and
            reverse[INVENTORY].count(PHASE)==1 and "P6.AI1.director_inventory" in reverse[INVENTORY],
            "reciprocal focus ownership changed")
    roster,=[d for d in data["datasets"] if d["id"]==ROSTER]
    require(roster["owner_key_lifetime"]=="World.bosses: PlayerId=u8; primary 1 and packed per-match roster",
            "review roster lifetime")
    for key in {t[0] for t in FIELDS.values()}:
        r,=[x for x in registry["authority_resources"] if x["id"]==key]
        require(r["owner"]=="BossTable" and r["dataset"]==(INVENTORY if key=="bi" else ROSTER),
                "resource mapping "+key)
    for phase,file,positions in (
            (GATE,FLOW,(270,278,281,282,284,286)),(PHASE,SRC,(1148,1151,1152,1208)),
            ("P2.ai.director_observations",SRC,(1148,)),("P2.ai.director_dispatch",FLOW,(270,278)),
            ("P1.dec.callback",TICK,(121,122)),("P1.dec.upkeep",TICK,(120,)),
            ("P2.ai.headless_tick_provider",FLOW,(200,201)),
            ("P2.ai.director_presented_provider",FLOW,(403,406))):
        require({f"{file}:{n}" for n in positions}<=set(phases[phase]["source_refs"]),
                "source entry "+phase)
    for path in ("neural","fallback"):
        route,=[r for r in registry["route_examples"] if r["id"]=="P6.director_ordinary_"+path]
        nodes=route["nodes"]
        require(nodes[:3]==[GATE,PHASE,"P6.AI1.director_altars"] and nodes[-1]=="P6.AI1.director_"+path+"_apply" and
                route["order_edges"]==[f"{a} -> {b}" for a,b in zip(nodes,nodes[1:])] and
                json.loads(route["guard"])==dict(callback_due=True,neural=path=="neural",observe_before_policy=True)
                and not READS.intersection(phases[GATE]["writes"]), "route order "+path)

def guard_for(line):
    if line<=1168:
        return "alive(slot0)"
    if line<=1192:
        return "!alive(slot0) && !any_alive(others)"
    if line==1208:
        return "primary-only (including other focus)"
    if line==1220:
        return "selected_boss_still>=1 (primary or first living other); primary-only"
    raise ValueError("review guard")


def verify_focus(sites, phases, owners, data, registry, rules, profiles, src, *, preview=None):
    """Use after check_registry() and read_registry(); links cover the named P6 route only."""
    bind_sources(src,rules,data)
    registry_guard(phases,owners,data,registry)
    require(preview is None or isinstance(preview, owner_preview.Proposal), "invalid Director owner review")
    require(profiles=={f"N{i:02}" for i in range(64)}, "profile set")
    tags = profiles | {t.lower() for t in profiles}
    index={}
    for s in sites:
        if s.target==SIM and s.file in {SRC,FLOW,TICK}:
            index.setdefault((s.file,s.body,s.line,s.column),[]).append(s)
    def physical(file,body,n,c,mode,place,call=""):
        found=index.get((file,body,n,c),[])
        require(len(found)==1,f"missing or ambiguous {file}:{n}:{c}")
        site=found[0]
        require((site.expanded,site.mode,site.place,site.call)==(False,mode,place,call) and sites[site]==tags,
                f"typed receiver, call or cfg drift {file}:{n}:{c}")
        return site
    tick="ecs::systems::tick::advance_tick"
    physical(TICK,tick,120,31,"borrow-mut","*","ecs::systems::director::update_director")
    physical(TICK,tick,121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due")
    # This is an indirect FnOnce. Its typed provider bodies and exact source
    # establish a scoped route, not HIR resolution of an arbitrary callback.
    physical(TICK,tick,122,27,"borrow-mut","*","<indirect>")
    physical(FLOW,"ai::simulation::run_headless_simulation_inner",200,39,"borrow-mut","*",
             "ecs::systems::tick::step_match")
    physical(FLOW,"ai::simulation::run_headless_simulation_inner::{closure#0}",203,17,"borrow-mut","*",DISPATCH)
    physical(FLOW,"ai::simulation::update_director_policy_with_presentation",408,9,"borrow-mut","*",DISPATCH)
    physical(FLOW,DISPATCH,272,5,"param-mut","*")
    physical(FLOW,DISPATCH,278,65,"borrow","*",BODY)
    physical(FLOW,DISPATCH,284,54,"borrow-mut","*","ai::simulation::apply_neural_director_decision")
    physical(FLOW,DISPATCH,286,45,"borrow-mut","*","ai::simulation::run_director_fallback")
    physical(SRC,BODY,1148,38,"param-ref","*")
    row=physical(SRC,BODY,1152,25,"borrow","bosses","ecs::bosses::BossTable::row")
    physical(SRC,BODY,1156,150,"borrow","~bosses[].boss_health","ecs::components::combat::Health::is_alive")
    physical(SRC,BODY,1170,46,"borrow","bosses","ecs::bosses::BossTable::others")
    rows={}
    links={}
    for field,(key,layout,ty,spans) in FIELDS.items():
        for line,col in spans:
            site=physical(SRC,BODY,line,col,"read","~bosses[]."+field,MAX if (line,col) in CALL_MAX else "")
            if key=="bi" and (line,col) in owner_preview.HOLD:
                require(preview is None or (site in preview.held and site not in preview.focus),
                        "all-dead branch cannot gain ordinary authority")
                status="HOLD all-dead branch rejected by the named ordinary tick gate"
                mask=phase=owner="-"
            elif key=="bi" and preview is None:
                # First pass produces old links using current HIR; it does not
                # import the historical report or claim any new authority.
                status="HOLD pending exact live-primary proof preview"
                mask=phase=owner="-"
            elif key=="bi":
                require((line,col) in owner_preview.FOCUS and preview.focus.get(site)=={(PHASE,INVENTORY)},
                        "unreviewed focus inventory proof")
                status="scoped-inventory-read"
                phase,owner,mask=PHASE,INVENTORY,INVENTORY_MASK
                links[site]={(phase,owner)}
            else:
                status="scoped-read"
                phase,owner,mask=PHASE,ROSTER,INPUT
                links[site]={(PHASE,ROSTER)}
            rows[site]=(status,guard_for(line),layout,ty,key,phase,owner,mask)
    scope=[s for s in sites if s.target==SIM and s.file==SRC and s.body==BODY and 1152<=s.line<=1220]
    require(len(scope)==24 and set(rows)=={s for s in scope if s.mode=="read"} and
            len(rows)==21 and len(links)==(15 if preview is None else 18), "scope drift")
    if preview is not None:
        require(set(preview.focus)=={site for site,claims in links.items() if claims=={(PHASE,INVENTORY)}} and
                set(preview.held)=={site for site in rows if (site.line,site.column) in owner_preview.HOLD}, "preview drift")
    output=StringIO()
    w=csv.writer(output,delimiter="\t",lineterminator="\n")
    w.writerow([*row._fields,"status","guard","row_field","root_type","short","phase","dataset","mask","input","normal/test"])
    for site,summary in sorted(rows.items()):
        w.writerow([*site,*summary,"primary@current/slot0","64/64"])
    return output.getvalue(),links

