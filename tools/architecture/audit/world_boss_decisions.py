"""Ordinary tick -> Boss decision reads/writes, scoped static evidence.
No transitive credit for borrowing, no assertion of execution or value ranges.
"""
from collections import Counter, defaultdict
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import resource_for, directions

NAME = 'world-boss-decisions.tsv'
FILE = 'src/ecs/systems/boss_ai.rs'
TICK = 'src/ecs/systems/tick.rs'
WORLD = 'src/ecs/world.rs'
TABLE = 'src/ecs/table.rs'
BOSS = 'src/ecs/bosses.rs'
GEMS = 'src/ecs/gems.rs'
COMBAT = 'src/ecs/components/combat.rs'
INV = 'src/ecs/components/inventory.rs'
MODEL = 'src/ai/models.rs'
TIME = 'src/core/time.rs'
SEALS = {
    FILE:'7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c',
    TICK:'3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618',
    WORLD:'d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8',
    TABLE:'8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c',
    BOSS:'00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30',
    GEMS:'604f554bca3128a7fd6c30be3fa24aa081ea6ddb74b4ae7cee8c8f059e8ee336',
    COMBAT:'c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2',
    INV:'3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e',
    MODEL:'8ca35400279eb99f5de6b09dacbd7d70be26013b4ffa034b3160ce56479abe70',
    TIME:'e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b'
}
BA = 'ecs::systems::boss_ai::'
AI = BA+'update_boss_ai_with_presentation'
PLAYER = BA+'update_player_boss_with_presentation'
TIMERS = BA+'update_boss_timers'
HEUR = BA+'compute_heuristic_movement'
BODIES = {AI, TIMERS, HEUR}
PA, PP = 'P1.dec.ai', 'P1.dec.player'
ROSTER, INVENTORY, GEM = 'kernel.boss.roster','kernel.boss.inventory','kernel.gems'
NET, CORE = 'ai.weights','kernel.core.time-and-random'
# bt locates BossTable dash cooldown :15; invulnerability is :16.
# BossPlayerState counterparts are :241,242. Likewise g:109 names
# the row declaration, not the storage at World :443.
RES = {
    'bt':(ROSTER,'BossTable',15,'dash_cd+invulnerable_timer+poison_timer+poison_dps:f32'),
    'bh':(ROSTER,'BossTable',238,'boss_health:Health(current/max:f32)/Resistances'),
    'bi':(INVENTORY,'BossTable',240,'BossInventory{WeaponSlot,PassiveSlot,XP,damage_stats}'),
    'g':(GEM,'GemTable',109,'id:usize/pos:Vec2/xp:f32/magnet:bool'),
    'model':(NET,'AI policy',462,'read-only BossModel / DirectorModel'),
    'rules':(CORE,'World',429,'MatchRules/fixed_dt:f32')
}
LIFE = {
    ROSTER:'World.bosses: PlayerId=u8; primary 1 and packed per-match roster',
    INVENTORY:'Boss logical owner roster PlayerId; weapon/passive slot index stable within offer/application',
    GEM:'World.gems row stable ID and world lifetime collision reservation set',
    NET:{'key':'layer,row,column','lifetime':'model lifetime','owner':'owning Boss/Director net'},
    CORE:'World PCG/clock match scope; active simulation TLS scope thread; visual RNG separate thread resource; frame clock adapter'
}
TIMED = ((169,57,'bosses.boss_dash_cooldown[]','bt'),(172,62,'bosses.boss_invulnerable_timer[]','bt'),
         (175,77,'bosses.boss_inventory[].perk_announcement_timer','bi'))
CALL = 'core::time::MatchRules::boss_decision'
# body, row, column, direction, place, called method, mask, type, key, guard, operation
def terms():
    for n,rhs,place,mask in TIMED:
        def term(row,col,mode,guard,effect):
            return TIMERS,row,col,mode,place,'',mask,'f32','actor',guard,effect
        yield term(n,14,'read','before alive check, independent of other timers','guard value > 0.0 (false also for NaN)')
        positive = f':{n}:14 > 0.0, before alive check'
        yield term(n+1,rhs,'read',positive,'same actor, RHS read before write; dt=FIXED_SIM_DT')
        yield term(n+1,15,'write',positive,f'store (:{n+1}:{rhs} - dt).max(0.0), not an unconditional decrement')
    yield AI,37,79,'read','boss_model','','model','Option<BossModel>','World','alive','if let Some(ref model): inspect option, no weight dereference claimed'
    yield AI,41,73,'read','match_rules',CALL,'rules','MatchRules','World','alive && Some(model) && Some(net) && has_cached_action','after :39 increment and :41:26, RHS of || only; boss_decision().ticks() sets refresh threshold'
    yield HEUR,265,26,'read','bosses.boss_health[].current','','bh','f32','actor','heuristic','numerator of hp_ratio; after alive gate'
    yield HEUR,265,68,'read','bosses.boss_health[].max','','bh','f32','actor','heuristic','denominator, no non-zero claim'
    yield HEUR,285,29,'read','gems.pos[]','','g','Vec2','slot from :283 enumerate(is_magnet)','heuristic && is_magnet for this slot','read before :287 strict distance test; not the :299 iterator or just the final winner'
    yield HEUR,327,35,'read','bosses.boss_inventory[].ranged_damage_recent','','bi','f32','actor','heuristic','value after :180 returned, >40.0 evaluated before :328 OR, even if crowded'
    yield HEUR,329,18,'read','bosses.boss_dash_cooldown[]','','bt','f32','actor','heuristic && (mobs_in_close >= dash_danger || is_critical_hp || heavy_ranged_fire)','post-timer value <= 0.0; RHS of && only, before possible :95'

def sources(root):
    base=(root/'src').resolve()
    require(all((root/p).resolve().is_relative_to(base) for p in SEALS),'source escape')
    return {p:(root/p).read_text('utf8') for p in SEALS}

def source_contract(texts, rules):
    def match(path, lines):
        src=texts[path].splitlines()
        for n,txt in lines.items():
            require(src[n-1].strip()==txt,f'flow/layout {path}:{n}')
    match(TABLE,{6:'pub struct Column<T>(pub(super) Vec<T>);',9:'type Target = [T];',
                 11:'fn deref(&self) -> &[T] {',17:'fn deref_mut(&mut self) -> &mut [T] {',
                 34:'$(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*',
                 35:'$(pub $borrow: $crate::ecs::table::Column<$borrow_ty>,)*'})
    match(WORLD,{109:'pub struct SoulGemEntity {',111:'pub pos: Vec2,',238:'pub boss_health: Health,',
                 240:'pub boss_inventory: BossInventory,',241:'pub boss_dash_cooldown: f32,',242:'pub boss_invulnerable_timer: f32,',
                 344:'pub use super::bosses::BossTable as BossRoster;',423:'pub struct World {',424:'pub bosses: BossRoster,',
                 429:'pub match_rules: MatchRules,',443:'pub gems: super::gems::GemTable,',462:'pub boss_model: Option<crate::ai::models::BossModel>,',
                 648:'let (result, updated) = with_game_rng(self.simulation_rng, || run(self));'})
    match(BOSS,{7:'super::table::packed_table! {',8:'BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {',9:'copy {',
                15:'boss_dash_cooldown: f32,',16:'boss_invulnerable_timer: f32,',17:'boss_policy_think_ticks: u32,',
                18:'boss_policy_has_cached_action: bool,',43:'borrow {',45:'boss_health: Health,',47:'boss_inventory: BossInventory,'})
    match(GEMS,{4:'super::table::packed_table! {',5:'GemTable, SoulGemEntity, GemRef, GemMut, GemIterMut {',6:'copy {',8:'pos: Vec2,'})
    match(COMBAT,{21:'pub struct Health {',22:'pub current: f32,',23:'pub max: f32,',31:'pub fn is_alive(&self) -> bool {',32:'self.current > 0.0'})
    match(INV,{276:'pub struct BossInventory {',286:'pub ranged_damage_recent: f32,',289:'pub perk_announcement_timer: f32,',
               343:'pub fn update_damage_decay(&mut self, dt: f32) {'})
    match(MODEL,{25:'pub struct BossModel {',39:'pub neural_net: Option<crate::ai::neural_net::NeuralNet>,'})
    match(TIME,{4:'pub const SIM_TICKS_PER_SECOND: u32 = 20;',5:'pub const FIXED_SIM_DT: f32 = 1.0 / SIM_TICKS_PER_SECOND as f32;',
                21:'pub struct BossDecisionInterval(u32);',37:'pub fn ticks(self) -> u32 {',38:'self.0',
                46:'#[derive(Clone, Copy, Debug, PartialEq, Eq)]',47:'pub struct MatchRules {',49:'boss_decision: BossDecisionInterval,',
                103:'pub fn boss_decision(self) -> BossDecisionInterval {',104:'self.boss_decision'})
    match(TICK,{87:'if world.is_network_paused || match_finished(world) {',88:'return None;',
                90:'Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,',
                121:'if MatchRules::director_decision_due(world.simulation_tick) {',122:'director_decision(world, presentation);',
                126:'for actor in 0..world.bosses.len() {',127:'let player = world.bosses.row_mut(actor);',
                128:'let input = if actor == 0 { boss_input } else { None }',130:'.or_else(|| player.human_controlled.then(|| BossInput {',
                135:'let pending_dash = player.accepted_remote_dash.take();',137:'let input = pending_dash.map(|dash| dash.input).or(input);',
                138:'let motion = update_boss(presentation, world, actor, input);',162:'if let Some(input) = input {',
                163:'boss_ai::update_player_boss_with_presentation(presentation, world, actor, FIXED_SIM_DT, input.movement, input.aim, input.dash)',
                165:'boss_ai::update_boss_ai_with_presentation(presentation, world, actor, FIXED_SIM_DT)'})
    for n in (27,132):
        match(FILE,{n:'update_boss_timers(world, actor, dt);',n+1:'if !world.bosses.boss_health[actor].is_alive() {',n+3:'return BossMotion::default();'})
    for n,_,place,_ in TIMED:
        field='world.'+place.replace('[]','[actor]')
        match(FILE,{n:f'if {field} > 0.0 {{',n+1:f'{field} = ({field} - dt).max(0.0);',n+2:'}'})
    match(FILE,{37:'let (desired_vel, should_dash, dash_dir) = if let Some(ref model) = world.boss_model {',
                38:'if let Some(ref net) = model.neural_net {',39:'world.bosses.boss_policy_think_ticks[actor] += 1;',
                40:'if !world.bosses.boss_policy_has_cached_action[actor]',
                41:'|| world.bosses.boss_policy_think_ticks[actor] >= world.match_rules.boss_decision().ticks()',
                43:'world.bosses.boss_policy_think_ticks[actor] = 0;',87:'} else {',
                88:'compute_heuristic_movement(world, actor, boss_pos, map_w, map_h, Some(model))',90:'} else {',
                91:'compute_heuristic_movement(world, actor, boss_pos, map_w, map_h, None)',
                168:'fn update_boss_timers(world: &mut World, actor: usize, dt: f32) {',
                180:'world.bosses.boss_inventory[actor].update_damage_decay(dt);',252:'world: &World,',257:'model: Option<&BossModel>,',
                265:'let hp_ratio = world.bosses.boss_health[actor].current / world.bosses.boss_health[actor].max;',
                266:'let is_critical_hp = hp_ratio < retreat_hp;',283:'for (slot, &is_magnet) in world.gems.is_magnet.iter().enumerate() {',
                284:'if is_magnet {',285:'let pos = world.gems.pos[slot];',287:'if dist_sq < min_magnet_dist_sq {',
                299:'for &pos in world.gems.pos.iter() {',327:'let heavy_ranged_fire = world.bosses.boss_inventory[actor].ranged_damage_recent > 40.0;',
                328:'let should_dash = (mobs_in_close >= dash_danger || is_critical_hp || heavy_ranged_fire)',
                329:'&& world.bosses.boss_dash_cooldown[actor] <= 0.0;'})
    for path,h in SEALS.items():
        default=h if path in (COMBAT,GEMS,MODEL,TIME) else None
        require(sha256(texts[path].encode()).hexdigest()==h and rules['sources'].get(path,default)==h,'source seal '+path)

def registry_contract(phases, resources, owners, data, registry, rules):
    for field,ds in [('bosses',ROSTER),('gems',GEM),('boss_model',NET),('match_rules',CORE)]:
        require(owners[field]==ds,'container '+field)
    for table,ds,n,size,fields in (
        ('BossTable',ROSTER,424,38,['boss_inventory: BossInventory','boss_health: Health','boss_dash_cooldown: f32','boss_invulnerable_timer: f32',
                                     'boss_policy_think_ticks: u32','boss_policy_has_cached_action: bool']),
        ('GemTable',GEM,443,4,['pos: Vec2','is_magnet: bool'])):
        row,=[r for r in data['physical_storage'] if r['storage_type']==table]
        cols=row['column_root_types']
        require(row['id']=='storage.'+table and row['owner_authority']==WORLD+':'+str(n) and row['current_family']==ds
                and row['physical_columns']==len(set(cols))==len(cols)==size and set(fields)<=set(cols),'layout '+table)
    for ds,life in LIFE.items():
        row,=[r for r in data['datasets'] if r['id']==ds]
        rel=['storage.BossTable'] if ds in (ROSTER,INVENTORY) else ['storage.GemTable'] if ds==GEM else None
        require(row['owner_key_lifetime']==life and row.get('related_physical_storage_ids')==rel,'lifetime '+ds)
        reverse,=[r for r in registry['dataset_system_join'] if r['dataset']==ds]
        require(sorted(reverse['systems'])==sorted(p for p,r in phases.items() if ds in r['resources']),'reciprocal '+ds)
    for short,(ds,owner,n,kind) in RES.items():
        r=resources[short]
        require((r['id'],r['dataset'],r['owner'],r['source'],r['line'],r['type'])==(short,ds,owner,BOSS if short=='bt' else WORLD,n,kind),'resource '+short)
    require(registry['editions']['now']=='current same tick, honoring earlier writer order','edition')
    for p,cfg,n,fence in ((PA,'ai_branch',165,'ordered active role slot; same World not independently mutated'),
                          (PP,'player_branch',163,'input path within current authority and ordered role slot')):
        row,extra=phases[p],rules['phase'][p]
        require(row['id']==p and row['cfg']==cfg and row['checkpoint']=='P1' and row['parallelism']=='serial'
                and row['source_epoch']=='explicit before/current/active/derived/grant tags defined in phases and P1 editions'
                and extra['at']==TICK+':'+str(n) and row['source_refs'].count(extra['at'])==1,'phase '+p)
        require(registry['fences'].count({'from':'P1.dec.callback','to':p,'contract':fence})==1
                and not any(f['to']=='P1.dec.callback' and f['from']==p for f in registry['fences']),'fence '+p)
        for short in (RES if p==PA else ('bt','bi','bh')):
            require(row['resources'].count(RES[short][0])==1,'missing resource '+short)
            for side in ('reads','writes'):
                expected=[] if side=='writes' and short not in ('bi','bt') else [short+'@now']
                require([m for m in row[side]+extra.get(side,[]) if m.split('@')[0]==short]==expected,'epoch '+short+' '+p)
    require(registry['fences'].count({'from':PA,'to':'P6.AI1.boss_gate','contract':'ordinary scheduled valid living AI role only, not human path'})==1,
            'AI gate')
    require(all(phases[PA]['source_refs'].count(FILE+':'+str(n))==1 for n in (26,28,39,41,44))
            and all(phases[PA][k].count('bai@now')==1 for k in ('reads','writes')),'AI cache gate')

def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked):
    source_contract(texts,rules)
    registry_contract(phases,resources,owners,data,registry,rules)
    require(tags=={f'N{i:02}' for i in range(64)},'profiles')
    cfg=tags | {t.lower() for t in tags}
    spans=defaultdict(list)
    for s in sites:
        if s.target==SIM and s.file in (FILE,TICK,WORLD):
            spans[s.file,s.line,s.column].append(s)
    def exact(path,b,n,c,m,v,call=''):
        found=spans[path,n,c]
        require(len(found)==1,f'span {path}:{n}:{c}')
        s=found[0]
        require(not s.expanded and (s.body,s.mode,s.place,s.call)==(b,m,v,call) and sites[s]==cfg,f'typed site {path}:{n}:{c}')
        return s
    tick='ecs::systems::tick::'
    step,advance,dispatch=(tick+x for x in ('step_match_with_presentation','advance_tick','update_boss'))
    lease='ecs::world::World::run_authoritative'
    gate=exact(TICK,step,87,14,'read','is_network_paused')
    exact(TICK,step,87,50,'borrow','*',tick+'match_finished')
    exact(TICK,step,90,10,'borrow-mut','*',lease)
    rng=exact(WORLD,lease,648,52,'read','simulation_rng','core::random::with_game_rng')
    exact(WORLD,lease+'::{closure#0}',648,75,'borrow-mut','*','<indirect>')
    exact(TICK,step+'::{closure#0}',90,35,'param-mut','*')
    exact(TICK,step+'::{closure#0}',90,69,'borrow-mut','*',advance)
    exact(TICK,advance,109,5,'param-mut','*')
    clock=exact(TICK,advance,116,11,'write','game_time')
    exact(TICK,advance,121,48,'read','simulation_tick','core::time::MatchRules::director_decision_due')
    exact(TICK,advance,122,27,'borrow-mut','*','<indirect>')
    exact(TICK,advance,126,27,'borrow','bosses','ecs::bosses::BossTable::len')
    exact(TICK,advance,127,28,'borrow-mut','bosses','ecs::bosses::BossTable::row_mut')
    exact(TICK,advance,135,28,'borrow-mut','~bosses[].accepted_remote_dash','std::option::Option::<T>::take')
    exact(TICK,advance,138,48,'borrow-mut','*',dispatch)
    exact(TICK,dispatch,161,57,'param-mut','*')
    edges=set()
    for b,n,col,formal,ptr,wrap,wcol,timer in ((AI,165,65,26,89,23,59,27),(PLAYER,163,69,125,5,120,63,132)):
        edges.add(exact(TICK,dispatch,n,col,'borrow-mut','*',b))
        # Public/no-presentation shims are separate callers, not phase entries.
        edges.add(exact(FILE,b.removesuffix('_with_presentation'),wrap,wcol,'borrow-mut','*',b))
        exact(FILE,b,formal,ptr,'param-mut','*')
        edges.add(exact(FILE,b,timer,24,'borrow-mut','*',TIMERS))
        exact(FILE,b,timer+1,15,'borrow','bosses.boss_health[]','ecs::components::combat::Health::is_alive')
    exact(FILE,TIMERS,168,23,'param-mut','*')
    exact(FILE,TIMERS,180,11,'borrow-mut','bosses.boss_inventory[]','ecs::components::inventory::BossInventory::update_damage_decay')
    inc=exact(FILE,AI,39,19,'rmw','bosses.boss_policy_think_ticks[]')
    exact(FILE,AI,40,23,'read','bosses.boss_policy_has_cached_action[]')
    ticks=exact(FILE,AI,41,26,'read','bosses.boss_policy_think_ticks[]')
    exact(FILE,AI,43,23,'write','bosses.boss_policy_think_ticks[]')
    for n,c in ((88,40),(91,36)):
        edges.add(exact(FILE,AI,n,c,'borrow','*',HEUR))
    exact(FILE,HEUR,252,5,'param-ref','*')
    for n,c,f in ((283,37,'is_magnet'),(299,27,'pos')):
        exact(FILE,HEUR,n,c,'borrow','gems.'+f,'core::slice::<impl [T]>::iter')
    require({s for s in sites if s.target==SIM and s.call in {AI,PLAYER,TIMERS,HEUR} and sites[s]&tags}==edges,'unchecked caller')
    for s,p in ((gate,'P1.entry.gate'),(rng,'P1.rng.lease'),(clock,'P1.dec.clock'),(inc,PA),(ticks,PA)):
        require(linked.get(s,[]).count(p)==1,'authority/cache anchor')
    links={}
    header='target file body line column expanded mode place call phase dataset read_mask write_mask type key route guard operation'
    out=['\t'.join(header.split())]
    for b,n,c,m,v,call,short,ty,key,guard,op in terms():
        s=exact(FILE,b,n,c,m,v,call)
        ds=RES[short][0]
        d={'read':'R','write':'W'}[m]
        require(not linked.get(s) and pending.get(s)=='mask-only' and s not in links
                and resource_for(s)==short and directions(s)==d,'stale or duplicate site '+str(s))
        allowed=(PA,PP) if b==TIMERS else (PA,)
        masks=[k for k,group in records.items() for member in group if member==s]
        require(sorted(masks)==[(p,short,short,ds,d,'present',FILE) for p in allowed],'route or mask '+str(s))
        links[s]={(p,ds) for p in allowed}
        for p in allowed:
            route='tick:87/90>advance:126/138>165(None)>27' if p==PA else 'tick:87/90>advance:126/138>163(Some)>132'
            if b==TIMERS:
                route+='>168..180; precedes :'+('28' if p==PA else '133')
            else:
                route+='>:28(alive)>:37'
                if b==HEUR:
                    route+='>(:88 Some(model) without net | :91 no model)>:252'
                elif n==41:
                    route+='>:38(Some net)>:39>:40(cached)>:41:26'
            rw=[short+'@now' if x==d else '-' for x in 'RW']
            out.append('\t'.join(map(str,(*s,p,ds,*rw,ty,key,route,guard,op))))
    scope={s for s in sites if s.target==SIM and s.file==FILE and s.body in BODIES}
    require(Counter(s.body for s in scope)=={TIMERS:11,HEUR:11,AI:38}
            and links.keys()=={s for s in scope if pending.get(s)=='mask-only'}
            and Counter(s.body for s in links)=={TIMERS:9,HEUR:5,AI:2}
            and Counter(s.mode for s in links)=={'read':13,'write':3},'scope drift')
    return '\n'.join(out)+'\n',links
