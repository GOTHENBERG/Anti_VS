"""Only Boss Dash and end-of-motion clamp effects, S01.3.

Normal here means ordinary World tick call chains in the sim target, not
execution.  Every conditional access is a may-effect at its actual evaluation
point, not a claim of feasible inputs, observed effects or equality of routes.
"""
from collections import Counter
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-boss-dash.tsv"
FILE = "src/ecs/systems/boss_ai.rs"
TICK = "src/ecs/systems/tick.rs"
ARENA = "src/ecs/systems/arena.rs"
GRID = "src/core/spatial_grid.rs"
WORLD = "src/ecs/world.rs"
BOSS = "src/ecs/bosses.rs"
TABLE = "src/ecs/table.rs"
PROJ = "src/ecs/projectiles.rs"
MOB = "src/ecs/mobs.rs"
NET = "src/ai/neural_net.rs"
SEALS = {
    FILE:"7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c",
    TICK:"3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    ARENA:"7d83e8c692a25005568a89d286f59ca80c26995b6fe79796bc7292bf0de8df59",
    GRID:"14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092",
    WORLD:"d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    BOSS:"00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    TABLE:"8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    PROJ:"530c750c2b5ebb2006c20623fcb565663406b1fa5c4b1ab6dca36c98d04d9cae",
    MOB:"33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    NET:"06ea858dbe3efc35689f94428d08eef308889e6942536ca42eaa2f3c358b002a",
}
BA = "ecs::systems::boss_ai::"
AI = BA+"update_boss_ai_with_presentation"
PLAYER = BA+"update_player_boss_with_presentation"
DASH = BA+"resolve_boss_dash_with_presentation"
CALLBACK = DASH+"::{closure#0}"
CLAMP = BA+"clamp_boss_to_arena"
BODIES = {DASH, CALLBACK, CLAMP}
PA, PP = "P1.dec.ai", "P1.dec.player"
ROSTER, SHOTS, MOBS = "kernel.boss.roster", "kernel.projectiles", "kernel.mobs"
# The bt locator names BossTable :15. Physical type evidence comes from
# BossTable copy columns :15-16 and World BossPlayerState fields :241-242.
RES = {
    "bp": (ROSTER,"BossTable",235,"boss_pos+vel+facing:Vec2/still_time:f32"),
    "bt": (ROSTER,"BossTable",15,"dash_cd+invulnerable_timer+poison_timer+poison_dps:f32"),
    "pr": (SHOTS,"ProjectileTable",91,"id:usize/pos+prev_pos+vel:Vec2/lifetime:f32/pierce:u8/faction+owner+homing+damage"),
    "mv": (MOBS,"MobTable",16,"pos/vel/knockback:Vec2/speed/radius/attack_timer:f32/target_id:Option<u8>"),
}
STORAGE = {
    ROSTER: ("bosses","BossTable",424,38,"World.bosses: PlayerId=u8; primary 1 and packed per-match roster"),
    SHOTS: ("projectiles","ProjectileTable",442,14,"World.projectiles, stable ID, creation to expiry/pierce removal"),
    MOBS: ("mobs","MobTable",441,23,"World.mobs, stable usize id with tick-local packed slot, spawn to combat removal"),
}
# Evaluation order, notably RHS of :247 before the write on the same line.
# line, column, mode, HIR place, mask, physical type, operation/guard
SPEC = (
    (190,89,"read","bosses.boss_facing[]","bp","Vec2","fallback only: !(dash_dir.length_squared() > 0.01); before :196"),
    (191,25,"read","bosses.boss_pos[]","bp","Vec2","old_pos before :194; no intervening walk"),
    (194,11,"write","bosses.boss_pos[]","bp","Vec2","target = clamp_inset_60(old_pos + dir * 180); prior to :247"),
    (195,11,"write","bosses.boss_vel[]","bp","Vec2","Vec2::ZERO"),
    (196,11,"write","bosses.boss_facing[]","bp","Vec2","dir from :190"),
    (197,11,"write","bosses.boss_invulnerable_timer[]","bt","f32","0.25, replacing post-timer value"),
    (198,11,"write","bosses.boss_dash_cooldown[]","bt","f32","5.0 * multiplier after :199 RHS; no credit to that borrow"),
    (208,13,"write","~projectiles.lifetime[]","pr","f32","0.0, no prior TTL test"),
    (209,13,"write","~projectiles.pierce[]","pr","u8","0 after :208, no removal"),
    (223,18,"rmw","~mobs[].knockback_vel","mv","Vec2","current value += dir * 240; includes any earlier serial writes"),
    (247,69,"read","bosses.boss_pos[]","bp","Vec2","post-branch same slot; before :247:11"),
    (247,11,"write","bosses.boss_pos[]","bp","Vec2","inside_arena(:247:69), inset 35, even if unchanged"),
)


def sources(root):
    base = (root/"src").resolve()
    require(all((root/p).resolve().is_relative_to(base) for p in SEALS), "source escape")
    return {p:(root/p).read_text("utf8") for p in SEALS}


def contract(texts, phases, resources, owners, data, registry, rules):
    for path, seal in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest() == seal, "source drift: "+path)
        default = seal if path in (NET,GRID,ARENA,PROJ) else None
        require(rules["sources"].get(path,default) == seal, "unsealed source: "+path)

    def lines(path, entries):
        src = texts[path].splitlines()
        for n,exact in entries.items():
            require(src[n-1].strip() == exact, f"flow/layout drift: {path}:{n}")

    lines(WORLD,{344:"pub use super::bosses::BossTable as BossRoster;",424:"pub bosses: BossRoster,",
                 441:"pub mobs: MobTable,",442:"pub projectiles: super::projectiles::ProjectileTable,",
                 233:"pub boss_pos: Vec2,",234:"pub boss_vel: Vec2,",235:"pub boss_facing: Vec2,",
                 241:"pub boss_dash_cooldown: f32,",242:"pub boss_invulnerable_timer: f32,",
                 526:"self.structure_contributors",529:".insert(boss_id);",
                 648:"let (result, updated) = with_game_rng(self.simulation_rng, || run(self));"})
    lines(TABLE,{6:"pub struct Column<T>(pub(super) Vec<T>);",9:"type Target = [T];",
                 17:"fn deref_mut(&mut self) -> &mut [T] {",34:"$(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*",
                 49:"$(pub $copy: &'a mut $copy_ty,)*",167:"$($copy: &mut self.$copy[index],)*"})
    lines(BOSS,{7:"super::table::packed_table! {",8:"BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {",
                11:"boss_pos: Vec2,",12:"boss_vel: Vec2,",13:"boss_facing: Vec2,",
                15:"boss_dash_cooldown: f32,",16:"boss_invulnerable_timer: f32,"})
    lines(PROJ,{6:"super::table::packed_table! {",7:"ProjectileTable, ProjectileEntity, ProjectileRef, ProjectileMut, ProjectileIterMut {",
                10:"pos: Vec2,",16:"lifetime: f32,",18:"pierce: u8,",19:"faction: Faction,"})
    lines(MOB,{13:"$($field: Vec<$component>,)+",128:"&self.pos",136:"&self.health",200:"struct SimulationColumns {",
               204:"knockback_immune: bool,",205:"knockback_vel: Vec2,",218:"visible: VisibleMobs,",219:"simulation: SimulationColumns,",
               263:"pub knockback_immune: bool,",264:"pub knockback_vel: &'a mut Vec2,",404:"&self.visible",
               503:"pub fn row_mut(&mut self, slot: usize) -> MobMut<'_> {",
               518:"knockback_immune: self.simulation.knockback_immune[slot],",
               519:"knockback_vel: &mut self.simulation.knockback_vel[slot],"})
    lines(TICK,{87:"if world.is_network_paused || match_finished(world) {",88:"return None;",
                90:"Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,",
                121:"if MatchRules::director_decision_due(world.simulation_tick) {",122:"director_decision(world, presentation);",
                126:"for actor in 0..world.bosses.len() {",127:"let player = world.bosses.row_mut(actor);",
                128:"let input = if actor == 0 { boss_input } else { None }",130:".or_else(|| player.human_controlled.then(|| BossInput {",
                135:"let pending_dash = player.accepted_remote_dash.take();",137:"let input = pending_dash.map(|dash| dash.input).or(input);",
                138:"let motion = update_boss(presentation, world, actor, input);",162:"if let Some(input) = input {",
                163:"boss_ai::update_player_boss_with_presentation(presentation, world, actor, FIXED_SIM_DT, input.movement, input.aim, input.dash)",
                165:"boss_ai::update_boss_ai_with_presentation(presentation, world, actor, FIXED_SIM_DT)"})
    lines(FILE,{
        27:"update_boss_timers(world, actor, dt);",28:"if !world.bosses.boss_health[actor].is_alive() {",30:"return BossMotion::default();",
        84:"world.bosses.boss_policy_dash[actor] && world.bosses.boss_dash_cooldown[actor] <= 0.0,",
        94:"if should_dash {",95:"resolve_boss_dash_with_presentation(presentation, world, actor, dash_dir);",
        98:"let boss = world.bosses.row_mut(actor);",99:"*boss.boss_pos += *boss.boss_vel * dt;",105:"clamp_boss_to_arena(world, actor);",
        132:"update_boss_timers(world, actor, dt);",133:"if !world.bosses.boss_health[actor].is_alive() {",135:"return BossMotion::default();",
        139:"world.bosses.boss_facing[actor] = move_dir.normalize();",141:"let dashed = dash_pressed && world.bosses.boss_dash_cooldown[actor] <= 0.0;",
        142:"if dashed {",148:"world.bosses.boss_facing[actor]",150:"resolve_boss_dash_with_presentation(presentation, world, actor, direction);",
        158:"let boss = world.bosses.row_mut(actor);",159:"*boss.boss_pos += *boss.boss_vel * dt;",161:"clamp_boss_to_arena(world, actor);",
        190:"let dir = if dash_dir.length_squared() > 0.01 { dash_dir.normalize() } else { world.bosses.boss_facing[actor] };",
        191:"let old_pos = world.bosses.boss_pos[actor];",192:"let dash_target = (old_pos + dir * 180.0)",
        193:".clamp(Vec2::new(60.0, 60.0), Vec2::new(map_w - 60.0, map_h - 60.0));",
        194:"world.bosses.boss_pos[actor] = dash_target;",195:"world.bosses.boss_vel[actor] = Vec2::ZERO;",
        196:"world.bosses.boss_facing[actor] = dir;",197:"world.bosses.boss_invulnerable_timer[actor] = 0.25;",
        198:"world.bosses.boss_dash_cooldown[actor] = BOSS_DASH_BASE_COOLDOWN_SECONDS",
        199:"* world.bosses.boss_inventory[actor].get_cooldown_multiplier();",201:"presentation.cue(Cue::Dash { from: old_pos, to: dash_target });",
        203:"let shots = &mut world.projectiles;",204:"for (slot, &faction) in shots.faction.iter().enumerate() {",
        205:"if faction == crate::ecs::components::combat::Faction::Director",206:"&& shots.pos[slot].distance_squared(dash_target) < 130.0 * 130.0",
        208:"shots.lifetime[slot] = 0.0;",209:"shots.pierce[slot] = 0;",212:"let owner = world.bosses.id[actor];",213:"let pad = Vec2::splat(90.0);",
        214:"world.spatial_grid.query_aabb_unique(dash_target - pad, dash_target + pad, |idx| {",
        215:"let visible = world.mobs.visible();",216:"if let Some(&pos) = visible.positions().get(idx)",
        217:"&& visible.health()[idx].is_alive()",218:"&& pos.distance_squared(dash_target) < 90.0 * 90.0",
        220:"let mob = world.mobs.row_mut(idx);",221:"mob.health.take_attributed_damage(80.0, mob.last_hit_boss_id, Some(owner));",
        222:"if !mob.knockback_immune {",223:"*mob.knockback_vel += dir * 240.0;",
        243:"for id in structure_contribution_ids { world.record_structure_contribution_for(owner, id); }",
        247:"world.bosses.boss_pos[actor] = super::arena::inside_arena(world.bosses.boss_pos[actor]);",
        328:"let should_dash = (mobs_in_close >= dash_danger || is_critical_hp || heavy_ranged_fire)",
        329:"&& world.bosses.boss_dash_cooldown[actor] <= 0.0;"})
    lines(GRID,{528:"f(self.entities[curr as usize]);",536:"f(self.entities[curr as usize]);",545:"f(e);",
                596:"self.visit_cell_unchecked(cx, cy, f);",741:"F: FnMut(usize),",
                748:"if let Some(bounds) = self.clipped_cell_bounds(min_pos, max_pos) {",749:"self.visit_bounds_unique(bounds, &mut f);",
                765:"self.visit_cell_unique(cx, cy, &mut visited, f);",773:"self.visit_cell_unchecked(cx, cy, f);"})
    lines(ARENA,{14:"const ARENA_INSET: f32 = 35.;",20:"pub(super) fn inside_arena(pos: Vec2) -> Vec2 {",
                 22:"pos.x.clamp(ARENA_INSET, MAP_WIDTH - ARENA_INSET),",23:"pos.y.clamp(ARENA_INSET, MAP_HEIGHT - ARENA_INSET),"})
    lines(NET,{111:"pub const BOSS_DASH_BASE_COOLDOWN_SECONDS: f32 = 5.0;"})

    for ds,(field,name,line,size,description) in STORAGE.items():
        table, = [t for t in data["physical_storage"] if t["storage_type"]==name]
        row, = [t for t in data["datasets"] if t["id"]==ds]
        columns = table["column_root_types"]
        require(table["id"]=="storage."+name and table["owner_authority"]==WORLD+":"+str(line)
                and table["physical_columns"]==len(set(columns))==size and table["current_family"]==owners[field]==ds
                and row["related_physical_storage_ids"]==[table["id"]] and row["owner_key_lifetime"]==description,
                "physical owner or lifetime "+name)
        for _,_,_,path,short,kind,_ in SPEC:
            if ds==RES[short][0]:
                require(columns.count(path.split(".")[-1].rstrip("[]")+": "+kind)==1, "wrong physical column "+path)
        reverse, = [r for r in registry["dataset_system_join"] if r["dataset"]==ds]
        require(sorted(reverse["systems"])==sorted(p for p,v in phases.items() if ds in v["resources"])
                and all(reverse["systems"].count(p)==1 for p in (PA,PP)), "reciprocal join "+ds)
    for name,(ds,owner,line,ty) in RES.items():
        r=resources[name]
        require((r["id"],r["dataset"],r["owner"],r["source"],r["line"],r["type"])==(name,ds,owner,BOSS if name == "bt" else WORLD,line,ty),
                "resource mismatch "+name)
    require(registry["editions"]["now"]=="current same tick, honoring earlier writer order" and
            registry["editions"]["retained"]=="previously published derived grid; checks/fallback per caller, not automatically aligned to current HP or rows",
            "edition drift")
    require(rules["columns"]["mobs.knockback_immune"]==["immune","bool",MOBS,MOB+":204"],"wrong immunity guard")
    for p,cfg,n,fence in [(PA,"ai_branch",165,"ordered active role slot; same World not independently mutated"),
                          (PP,"player_branch",163,"input path within current authority and ordered role slot")]:
        row = phases[p]
        require(row["id"]==p and row["checkpoint"]=="P1" and row["cfg"]==cfg and row["parallelism"]=="serial"
                and row["source_refs"].count(TICK+":"+str(n))==1 and row["reads"].count("grid@retained")==1
                and all(row["resources"].count(ds)==1 for ds in STORAGE)
                and row["source_epoch"]=="explicit before/current/active/derived/grant tags defined in phases and P1 editions",
                "wrong decision phase "+p)
        require(registry["fences"].count({"from":"P1.dec.callback","to":p,"contract":fence})==1
                and not any(f["to"]=="P1.dec.callback" and f["from"]==p for f in registry["fences"]), "callback fence "+p)
        extra = rules["phase"][p]
        require(extra["at"]==TICK+":"+str(n) and extra["reads"].count("immune@now")==1
                and (row["reads"]+extra["reads"]).count("pr@now")==1
                and (row["reads"]+extra["reads"]).count("bid@now")==1, "guard prerequisites "+p)
        for short in RES:
            for key in ("reads","writes"):
                masks = [m for m in row[key]+extra.get(key,[]) if m.split("@")[0]==short]
                require(masks==[short+"@now"],"wrong or ambiguous epoch "+p+" "+short)


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    contract(texts, phases, resources, owners, data, registry, rules)
    require(tags=={f"N{i:02}" for i in range(64)}, "incomplete profiles")
    both = tags | {x.lower() for x in tags}
    spans = {}
    for s in sites:
        if s.target==SIM and s.file in (TICK,FILE,WORLD):
            spans.setdefault((s.file,s.line,s.column),[]).append(s)

    def exact(path,body,n,c,mode,place,call=""):
        hits = spans.get((path,n,c),[])
        require(len(hits)==1, f"ambiguous or missing {path}:{n}:{c}")
        s = hits[0]
        require(not s.expanded and (s.body,s.mode,s.place,s.call)==(body,mode,place,call)
                and sites[s]==both, f"typed edge mismatch {path}:{n}:{c}")
        return s

    tick = "ecs::systems::tick::"
    step,advance,update = (tick+x for x in ("step_match_with_presentation","advance_tick","update_boss"))
    lease = "ecs::world::World::run_authoritative"
    pause = exact(TICK,step,87,14,"read","is_network_paused")
    exact(TICK,step,87,50,"borrow","*",tick+"match_finished")
    exact(TICK,step,90,10,"borrow-mut","*",lease)
    rng = exact(WORLD,lease,648,52,"read","simulation_rng","core::random::with_game_rng")
    exact(WORLD,lease+"::{closure#0}",648,75,"borrow-mut","*","<indirect>")
    exact(TICK,step+"::{closure#0}",90,35,"param-mut","*")
    exact(TICK,step+"::{closure#0}",90,69,"borrow-mut","*",advance)
    exact(TICK,advance,109,5,"param-mut","*")
    clock = exact(TICK,advance,116,11,"write","game_time")
    exact(TICK,advance,121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due")
    exact(TICK,advance,122,27,"borrow-mut","*","<indirect>")
    exact(TICK,advance,126,27,"borrow","bosses","ecs::bosses::BossTable::len")
    row = "ecs::bosses::BossTable::row_mut"
    exact(TICK,advance,127,28,"borrow-mut","bosses",row)
    exact(TICK,advance,135,28,"borrow-mut","~bosses[].accepted_remote_dash","std::option::Option::<T>::take")
    exact(TICK,advance,138,48,"borrow-mut","*",update)
    exact(TICK,update,161,57,"param-mut","*")
    for s,p in ((pause,"P1.entry.gate"),(rng,"P1.rng.lease"),(clock,"P1.dec.clock")):
        require(linked.get(s,[]).count(p)==1, "upstream authority anchor")
    # Only the Some/None dispatcher is a claimed entry. Wrappers exist in
    # normal cfg too, but they are not proof of either tick route.
    def edge(b,n,c,call):
        return exact(FILE,b,n,c,"borrow-mut","*",call)

    edges = {edge(BA+"resolve_boss_dash",184,62,DASH)}
    for body,dispatch,col,param,ptr,wrapper,timer,hp,dash,walk,clamp in (
        (AI,165,65,26,89,(23,59),27,28,95,99,105),
        (PLAYER,163,69,125,5,(120,63),132,133,150,159,161)):
        edges.add(exact(TICK,update,dispatch,col,"borrow-mut","*",body))
        edges.add(edge(body.removesuffix("_with_presentation"),*wrapper,body))
        exact(FILE,body,param,ptr,"param-mut","*")
        edge(body,timer,24,BA+"update_boss_timers")
        exact(FILE,body,hp,15,"borrow","bosses.boss_health[]","ecs::components::combat::Health::is_alive")
        edges.add(edge(body,dash,59,DASH))
        exact(FILE,body,walk-1,26,"borrow-mut","bosses",row)
        exact(FILE,body,walk,10,"rmw","~bosses[].boss_pos")
        edges.add(edge(body,clamp,25,CLAMP))
    require({s for s in sites if s.target==SIM and s.call in {AI,PLAYER,DASH,CLAMP} and sites[s]&tags}==edges,
            "unreviewed normal caller")
    exact(FILE,AI,84,23,"read","bosses.boss_policy_dash[]")
    exact(FILE,AI,85,23,"read","bosses.boss_policy_dash_dir[]")
    exact(FILE,PLAYER,139,15,"write","bosses.boss_facing[]")
    exact(FILE,PLAYER,148,19,"read","bosses.boss_facing[]")
    heuristic = BA+"compute_heuristic_movement"
    for n,c in ((88,40),(91,36)):
        exact(FILE,AI,n,c,"borrow","*",heuristic)
    for b,n,c in ((AI,84,63),(heuristic,329,18),(PLAYER,141,40)):
        exact(FILE,b,n,c,"read","bosses.boss_dash_cooldown[]")
    for n,f in ((170,"boss_dash_cooldown"),(173,"boss_invulnerable_timer")):
        exact(FILE,BA+"update_boss_timers",n,15,"write","bosses."+f+"[]")
    exact(FILE,DASH,187,85,"param-mut","*")
    exact(FILE,CLAMP,246,24,"param-mut","*")
    exact(FILE,DASH,199,17,"borrow","bosses.boss_inventory[]","ecs::components::inventory::BossInventory::get_cooldown_multiplier")
    exact(FILE,DASH,203,28,"borrow-mut","projectiles")
    exact(FILE,DASH,204,29,"borrow","~projectiles.faction","core::slice::<impl [T]>::iter")
    exact(FILE,DASH,206,16,"read","~projectiles.pos[]","glam::Vec2::distance_squared")
    exact(FILE,DASH,212,23,"read","bosses.id[]")
    exact(FILE,DASH,214,11,"borrow","spatial_grid","core::spatial_grid::SpatialGrid::query_aabb_unique")
    exact(FILE,CALLBACK,215,29,"borrow","mobs","ecs::mobs::MobTable::visible")
    exact(FILE,CALLBACK,220,29,"borrow-mut","mobs","ecs::mobs::MobTable::row_mut")
    for c,f in ((13,"health"),(53,"last_hit_boss_id")):
        exact(FILE,CALLBACK,221,c,"borrow-mut","~mobs[]."+f,"ecs::components::combat::Health::take_attributed_damage")
    exact(FILE,CALLBACK,222,17,"read","~mobs[].knockback_immune")
    edge(DASH,243,44,"ecs::world::World::record_structure_contribution_for")

    output = ["\t".join(("target","file","body","line","column","mode","place","type","owner","reads","writes",
                         "row","phase","guard","operation","route"))]
    links = {}
    for n,c,mode,place,short,ty,op in SPEC:
        body = {223:CALLBACK,247:CLAMP}.get(n,DASH)
        method = "ecs::systems::arena::inside_arena" if (n,c)==(247,69) else ""
        s=exact(FILE,body,n,c,mode,place,method)
        require(not linked.get(s) and pending.get(s)=="mask-only" and s not in links
                and resource_for(s)==short and directions(s)=={"read":"R","write":"W","rmw":"RW"}[mode],
                "not fresh/unique "+str(s))
        owner=RES[short][0]
        # Only mask lookup erases the closure suffix. Preserve the HIR Site
        # as the actual key including closure#0, cfg and typed method.
        flat=s._replace(body=s.body.partition("::{closure#")[0])
        masks=[k for k,group in records.items() for member in group if member==flat]
        require(sorted(masks)==[(p,short,short,owner,directions(s),"present",FILE) for p in (PA,PP)],
                "ambiguous or absent masks "+str(s))
        links[s]={(PA,owner),(PP,owner)}
        for p in (PA,PP):
            if p==PA:
                route="tick:138>165(None)>27>28(alive)"
                dash=":84(policy) or :328-329(heuristic), cooldown <=0 after timer"
                dash_call,walk_call,clamp_call=95,99,105
            else:
                route="tick:138>163(Some)>132>133(alive)"
                dash=":141 pressed && cooldown <=0 after timer"
                dash_call,walk_call,clamp_call=150,159,161
            row_key="actor"
            if n==247:
                route+=f">({dash_call}:194|{walk_call})>{clamp_call}>247:69>247:11"
                guard=f"dash (:194) or walk (:{walk_call}); pre-Skills, not Movement"
            else:
                route+=f">{dash_call}"
                guard=dash
                if n==190 and p==PP:
                    guard+="; facing current after possible :139, not :148 input selection"
                if n in (208,209):
                    route+=">201>203>204>205>206"
                    row_key="slot=enumerate(faction)"
                    guard+="; Director && dist_sq(target) < 130^2"
                if body==CALLBACK:
                    route+=">214>grid:749>(765>596|773)>(528|536|545)>closure#0:215-222"
                    row_key="idx yielded from retained grid, reindex live MobTable; no identity claim"
                    guard+="; pos.get(idx) Some && alive before hit && dist_sq(target) < 90^2; :221 then !immune, no second HP test"
            rw=[short+"@now" if code in directions(s) else "-" for code in "RW"]
            output.append("\t".join(map(str,(*s[:5],mode,place,ty,owner,*rw,row_key,p,guard,op,route))))
    scope={s for s in sites if s.target==SIM and s.body in BODIES}
    require(Counter(s.body for s in scope)=={DASH:24,CALLBACK:6,CLAMP:3} and
            {s for s in scope if pending.get(s)=="mask-only"}==links.keys() and
            Counter(s.body for s in links)=={DASH:9,CALLBACK:1,CLAMP:2} and
            Counter(s.mode for s in links)=={"read":3,"write":8,"rmw":1}, "scope drift")
    return "\n".join(output)+"\n",links
