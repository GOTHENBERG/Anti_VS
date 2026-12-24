"""S01.3: simulation tick clock, conditional input and diagnostic argument.

Static route witnesses only. No general trust in mutable capabilities. Value
semantics of the two takes use Rust 1.99 std contracts (independently checked
against rust-src by scratch replay). No effects assigned to callback bodies,
upkeep, role dispatch targets, transports, cardinality or presentation.
"""
from collections import Counter, defaultdict
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = 'world-tick-choices.tsv'
FILE = 'src/ecs/systems/tick.rs'
WORLD = 'src/ecs/world.rs'
TABLE = 'src/ecs/table.rs'
BOSS = 'src/ecs/bosses.rs'
TIME = 'src/core/time.rs'
SEALS = {
    FILE:'3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618',
    WORLD:'d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8',
    TABLE:'8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c',
    BOSS:'00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30',
    TIME:'e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b',
    'rust-toolchain.toml':'515c80a149c1e927d497dbebc399e241822aa0197e8f778c21bf5c136c90afd2',
}
TICK = 'ecs::systems::tick::'
ADV = TICK+'advance_tick'
C0 = '::{closure#0}'
C1 = '::{closure#1}'
MAP, ELSE, THEN = ADV+C0, ADV+C1, ADV+C1+C0
BODIES = {ADV,MAP,ELSE,THEN}
CLOCK, CB, INPUT, LOG = ('P1.dec.'+x for x in ('clock','callback','input','log'))
CORE, ROSTER = 'kernel.core.time-and-random', 'kernel.boss.roster'
RES = {
    'clock':(CORE,'World',427,'u32.tick/f32.seconds'),
    'bid':(ROSTER,'BossTable',342,'id:PlayerId(u8)/stable_packed_slot'),
    'bp':(ROSTER,'BossTable',235,'boss_pos+vel+facing:Vec2/still_time:f32'),
    'bin':(ROSTER,'BossTable',264,'human_controlled:bool/input_move+aim:Vec2/dash:bool/accepted_remote_dash:Option<AcceptedRemoteDash>'),
}
LIFE = {
    CORE:'World PCG/clock match scope; active simulation TLS scope thread; visual RNG separate thread resource; frame clock adapter',
    ROSTER:'World.bosses: PlayerId=u8; primary 1 and packed per-match roster',
}
COLUMNS = {
    'id':(10,232,'PlayerId'), 'boss_facing':(13,235,'Vec2'), 'human_controlled':(36,262,'bool'),
    'input_move_dir':(38,265,'Vec2'), 'input_aim_dir':(39,266,'Vec2'), 'input_dash_pressed':(40,267,'bool'),
    'accepted_remote_dash':(41,269,'Option<crate::ecs::systems::tick::AcceptedRemoteDash>'),
}
A = 'actor == 0 && boss_input is Some'
B = 'actor != 0 || boss_input is None'
C = '('+B+') && *human_controlled'
LOOP = 'each entered slot, before dispatch, no alive/role condition'
LOCAL = 'same-phase :115:11 result'
# Body, line, column, HIR mode, place, callee, phase, input value, output, guard, effect.
# A left-side Some is preferred by :137, but its RHS has already been built.
SPEC = (
    (ADV,115,11,'rmw','simulation_tick','',CLOCK,'clock@prior','clock@now','admitted tick',
     'increment u32 by 1; no overflow claim'),
    (ADV,116,46,'read','simulation_tick','core::time::ticks_to_seconds',CLOCK,LOCAL,'-','after :115 returns',
     'new tick converted at 20 Hz before existing :116:11 game_time store; not prior'),
    (ADV,121,48,'read','simulation_tick','core::time::MatchRules::director_decision_due',CB,'clock@now','-','after upkeep returns',
     'guard read even when not due; callback only if tick > 0 and (tick-1) multiple of 8'),
    (MAP,129,43,'read','~bosses[].boss_facing',TICK+'BossInput::sanitized',INPUT,'bp@now','-',A,
     'always pass facing on explicit path; sanitized may use it as fallback, Some even if dash becomes false'),
    (ELSE,130,25,'read','~bosses[].human_controlled','core::bool::<impl bool>::then',INPUT,'bin@command','-',B,
     'then invokes nested closure only if true; not evaluated after Some explicit'),
    (THEN,131,28,'read','~bosses[].input_move_dir','',INPUT,'bin@command','-',C,
     'copy movement without re-sanitizing here, even if :135 returns Some'),
    (THEN,132,23,'read','~bosses[].input_aim_dir','',INPUT,'bin@command','-',C,
     'copy aim without re-sanitizing here, even if :135 returns Some'),
    (THEN,133,44,'borrow-mut','~bosses[].input_dash_pressed','std::mem::take',INPUT,'bin@command','bin@now',C,
     'return old bool and replace only this field with false, even if :135 returns Some'),
    (ADV,135,28,'borrow-mut','~bosses[].accepted_remote_dash','std::option::Option::<T>::take',INPUT,'bin@command','bin@now',LOOP,
     'return old option and replace only this field with None; Some overrides explicit or stored at :137'),
    (ADV,136,26,'read','~bosses[].id','',INPUT,'bid@now','-',LOOP,
     'copy id before role update even on None; log consumes local copy, not another World.id read'),
    (ADV,141,69,'read','simulation_tick',TICK+'log_remote_dash',LOG,'clock@now','-',':138 returned && pending_dash is Some',
     'sample current tick after actor; both applied and skipped; no network or log-body effects'),
)
HELD = {
    120:(31,'borrow-mut','*','ecs::systems::director::update_director'),
    122:(27,'borrow-mut','*','<indirect>'),
    126:(27,'borrow','bosses','ecs::bosses::BossTable::len'),
    127:(28,'borrow-mut','bosses','ecs::bosses::BossTable::row_mut'),
    138:(48,'borrow-mut','*',TICK+'update_boss'),
    147:(61,'borrow','*','ecs::observer::Observer::<W>::active'),
    150:(67,'borrow-mut','*','ecs::systems::coop::update_all_boss_effects_with_presentation'),
    151:(39,'borrow','bosses','ecs::bosses::BossTable::iter'),
    153:(61,'borrow','*','ecs::observer::Observer::<W>::active'),
    154:(56,'borrow-mut','*','ecs::systems::coop::update_post_effects_tick_inner'),
}


def sources(root):
    require(all((root/p).resolve().is_relative_to((root/'src').resolve()) for p in SEALS if p.startswith('src/'))
            and (root/'rust-toolchain.toml').resolve().parent==root.resolve(),'source escape')
    return {p:(root/p).read_text('utf8') for p in SEALS}


def source_contract(texts, rules, data):
    def at(path, expected):
        lines=texts[path].splitlines()
        for n,value in expected.items():
            require(lines[n-1].strip()==value,f'flow/layout {path}:{n}')
    at(TABLE,{6:'pub struct Column<T>(pub(super) Vec<T>);',9:'type Target = [T];',
              17:'fn deref_mut(&mut self) -> &mut [T] {',18:'&mut self.0',
              33:'pub $first: $crate::ecs::table::Column<$first_ty>,',34:'$(pub $copy: $crate::ecs::table::Column<$copy_ty>,)*',
              47:"pub struct $row_mut<'a> {",48:"pub $first: &'a mut $first_ty,",49:"$(pub $copy: &'a mut $copy_ty,)*",
              164:"pub fn row_mut(&mut self, index: usize) -> $row_mut<'_> {",
              166:'$first: &mut self.$first[index],',167:'$($copy: &mut self.$copy[index],)*'})
    at(WORLD,{221:'pub type PlayerId = u8;',231:'pub struct BossPlayerState {',
              344:'pub use super::bosses::BossTable as BossRoster;',423:'pub struct World {',424:'pub bosses: BossRoster,',
              427:'pub simulation_tick: u32,',648:'let (result, updated) = with_game_rng(self.simulation_rng, || run(self));'})
    at(BOSS,{7:'super::table::packed_table! {',8:'BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {',9:'copy {',43:'borrow {'})
    for field,(n,m,ty) in COLUMNS.items():
        at(BOSS,{n:f'{field}: {ty},'})
        at(WORLD,{m:f'pub {field}: {ty},'})
    at(TIME,{4:'pub const SIM_TICKS_PER_SECOND: u32 = 20;',16:'pub fn ticks_to_seconds(ticks: u32) -> f32 {',
             17:'ticks as f32 / SIM_TICKS_PER_SECOND as f32',62:'pub const DIRECTOR_DECISION_TICKS: u32 = 8;',
             107:'pub fn director_decision_due(tick: u32) -> bool {',108:'tick > 0 && (tick - 1).is_multiple_of(Self::DIRECTOR_DECISION_TICKS)'})
    at(FILE,{11:'#[derive(Clone, Copy, Debug)]',12:'pub struct BossInput {',18:'#[derive(Clone, Copy, Debug)]',
             19:'pub struct AcceptedRemoteDash {',20:'pub action_id: u64,',21:'pub input: BossInput,',
             29:'pub fn sanitized(self, facing: Vec2) -> Self {',
             49:'Self { movement, aim, dash: self.dash && self.movement.is_finite() && self.aim.is_finite() }',
             87:'if world.is_network_paused || match_finished(world) {',88:'return None;',
             90:'Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,',
             96:'#[cfg(feature = "state-observer")]',98:'if world.is_network_paused || match_finished(world) { return None; }',
             100:'let result = world.run_authoritative(|world| {',
             101:'advance_tick(&mut NoPresentation, world, None, |_, _| {}, Some(observer))',
             107:'fn advance_tick(',109:'world: &mut World,',110:'boss_input: Option<BossInput>,',
             115:'world.simulation_tick += 1;',116:'world.game_time = ticks_to_seconds(world.simulation_tick);',
             120:'director::update_director(world, dt);',121:'if MatchRules::director_decision_due(world.simulation_tick) {',
             122:'director_decision(world, presentation);',126:'for actor in 0..world.bosses.len() {',
             127:'let player = world.bosses.row_mut(actor);',128:'let input = if actor == 0 { boss_input } else { None }',
             129:'.map(|input| input.sanitized(*player.boss_facing))',130:'.or_else(|| player.human_controlled.then(|| BossInput {',
             131:'movement: *player.input_move_dir,',132:'aim: *player.input_aim_dir,',
             133:'dash: std::mem::take(&mut *player.input_dash_pressed),',134:'}));',
             135:'let pending_dash = player.accepted_remote_dash.take();',136:'let player_id = *player.id;',
             137:'let input = pending_dash.map(|dash| dash.input).or(input);',
             138:'let motion = update_boss(presentation, world, actor, input);',139:'if let Some(dash) = pending_dash {',
             140:'let event = if motion.dashed { "applied" } else { "skipped" };',
             141:'log_remote_dash(event, player_id, dash.action_id, world.simulation_tick);',
             143:'summary.record_motion(motion);',162:'if let Some(input) = input {',
             163:'boss_ai::update_player_boss_with_presentation(presentation, world, actor, FIXED_SIM_DT, input.movement, input.aim, input.dash)',
             165:'boss_ai::update_boss_ai_with_presentation(presentation, world, actor, FIXED_SIM_DT)'})
    for p,h in SEALS.items():
        default=h if p in (TIME,'rust-toolchain.toml') else None
        require(sha256(texts[p].encode()).hexdigest()==h and rules['sources'].get(p,default)==h,'source seal '+p)
    def compact(s):
        return ''.join(s.split())
    layout,=[d for d in data['physical_storage'] if d['storage_type']=='BossTable']
    columns=[compact(texts[BOSS].splitlines()[i-1]).removesuffix(',') for i in (*range(10,42),*range(44,50))]
    require(layout['id']=='storage.BossTable' and layout['current_family']==ROSTER and layout['owner_authority']==WORLD+':424'
            and layout['physical_columns']==len(set(columns))==38 and columns==[compact(s) for s in layout['column_root_types']],
            'physical storage')


def registry_contract(phases, resources, owners, data, registry, rules):
    for field,ds in [('simulation_tick',CORE),('game_time',CORE),('bosses',ROSTER)]:
        require(owners[field]==ds,'container '+field)
    for ds,life in LIFE.items():
        r,=[d for d in data['datasets'] if d['id']==ds]
        require(r['owner_key_lifetime']==life and (ds!=ROSTER or r['related_physical_storage_ids']==['storage.BossTable']),'lifetime '+ds)
        rev,=[s for s in registry['dataset_system_join'] if s['dataset']==ds]
        require(sorted(rev['systems'])==sorted(p for p,r in phases.items() if ds in r['resources']),'reciprocal '+ds)
    for short,(ds,owner,n,ty) in RES.items():
        r=resources[short]
        require((r['id'],r['dataset'],r['owner'],r['source'],r['line'],r['type'])==(short,ds,owner,WORLD,n,ty),'resource '+short)
    for key,desc in [('prior','previous committed authority, not a cached copy of current'),
                     ('command','ordered positive commands applied before tick; wrapper also captures paused state before matching script command'),
                     ('now','current same tick, honoring earlier writer order')]:
        require(registry['editions'][key]==desc,'edition '+key)
    for p,lines,query,order,apply,reads,writes in (
        (CLOCK,(116,),'derive time from new tick','before gameplay decisions','publish clock immediately',['clock@prior','rules@prior'],['clock@now']),
        (CB,(121,122),'positive tick cadence; bound FnOnce may mutate World','after upkeep before Boss loop',
         'exclusive scoped delegate, observed replay no-op',['rules@now','clock@now','x@now','dspawn@now','id@now','bdt@now'],
         ['x@now','rng@active','sink@view','dspawn@now','id@now','mh@now','mi@now','mv@now']),
        (INPUT,(127,129,133,135),'slot0 explicit else human stored input, then always take accepted intent and prefer it',
         'per slot before actor','consume two distinct flags/options as code permits',['bid@now','bp@now','bin@command'],['bin@now']),
        (LOG,(141,),'ordinary accepted intent status after act','before summary','diagnostic only',['bid@now','clock@now'],['log@diag'])):
        r=phases[p]
        require(r['id']==p and r['checkpoint']=='P1' and r['parallelism']=='serial'
                and r['source_epoch']=='explicit before/current/active/derived/grant tags defined in phases and P1 editions'
                and r['cfg']==('callback_bound' if p==CB else 'stock_and_diagnostic')
                and [ref for ref in r['source_refs'] if ref.startswith(FILE+':')]==[FILE+':'+str(n) for n in lines]
                and (r['query'],r['order'],r['apply'])==(query,order,apply),'phase '+p)
        require(r['reads']==reads and r['writes']==writes and p not in rules['phase'],'epoch '+p)
        for mask in reads+writes:
            if mask.split('@')[0] in RES:
                require(r['resources'].count(RES[mask.split('@')[0]][0])==1,'owner '+p)
    for p,n in [('P1.entry.gate',87),('P1.entry.gate',98),('P1.dec.upkeep',120),
                ('P1.dec.route',138),('P1.dec.sum',143),('P1.dec.player',163),('P1.dec.ai',165)]:
        require(phases[p]['source_refs'].count(FILE+':'+str(n))==1,'neighbor '+p)
    require(phases['P1.rng.lease']['source_refs'].count(WORLD+':648')==1 and
            phases['P1.dec.route']['order']=='each slot exactly one child arm' and
            phases['P1.dec.player']['cfg']=='player_branch' and phases['P1.dec.ai']['cfg']=='ai_branch','routing')
    for a,b,desc in ((CLOCK,'P1.dec.upkeep','clock and ordinary gate before Director upkeep'),
                     ('P1.dec.upkeep',CB,'same current Director, callback may no-op by role'),
                     (CB,'P1.dec.player','input path within current authority and ordered role slot'),
                     (CB,'P1.dec.ai','ordered active role slot; same World not independently mutated'),
                     ('P7.command.input',INPUT,'ordinary World commands before next eligible authority tick')):
        require([f for f in registry['fences'] if {f['from'],f['to']}=={a,b}]==[{'from':a,'to':b,'contract':desc}],'fence '+a+'>'+b)


def approved():
    return {(n,c):(body,mode,v,call,p,RES[origin.split('@')[0] if origin!=LOCAL else 'clock'][0])
            for body,n,c,mode,v,call,p,origin,*_ in SPEC}


def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,records,linked):
    source_contract(texts,rules,data)
    registry_contract(phases,resources,owners,data,registry,rules)
    require(tags=={f'N{i:02}' for i in range(64)},'profiles')
    cfg=tags|{t.lower() for t in tags}
    obs={t for t in cfg if int(t[1:])%32 in {4,5,6,7,28,29,30,31}}
    spans=defaultdict(list)
    for s in sites:
        if s.target==SIM and s.file in (FILE,WORLD):
            spans[s.file,s.line,s.column].append(s)
    def exact(path,b,n,c,mode,v,call='',profiles=cfg):
        here=spans[path,n,c]
        require(len(here)==1,f'span {path}:{n}:{c}')
        s=here[0]
        require(not s.expanded and (s.body,s.mode,s.place,s.call)==(b,mode,v,call) and sites[s]==profiles,
                f'typed site {path}:{n}:{c}')
        return s
    lease='ecs::world::World::run_authoritative'
    role=TICK+'update_boss'
    edges=set()
    for b,n,col,g,cc,profiles in ((TICK+'step_match_with_presentation',90,10,87,69,cfg),
                                 (TICK+'step_match_observed',100,18,98,43,obs)):
        pause=exact(FILE,b,g,14,'read','is_network_paused',profiles=profiles)
        exact(FILE,b,g,50,'borrow','*',TICK+'match_finished',profiles)
        exact(FILE,b,n,col,'borrow-mut','*',lease,profiles)
        exact(FILE,b+C0,n,35 if n==90 else 43,'param-mut','*',profiles=profiles)
        edges.add(exact(FILE,b+C0,n if n==90 else 101,cc,'borrow-mut','*',ADV,profiles))
        require(linked.get(pause)==['P1.entry.gate'],'entry anchor')
    rng=exact(WORLD,lease,648,52,'read','simulation_rng','core::random::with_game_rng')
    exact(WORLD,lease+C0,648,75,'borrow-mut','*','<indirect>')
    param=exact(FILE,ADV,109,5,'param-mut','*')
    old=exact(FILE,ADV,116,11,'write','game_time')
    require(linked.get(old)==[CLOCK] and linked.get(rng)==['P1.rng.lease'],'old anchors')
    exact(FILE,role,161,57,'param-mut','*')
    exact(FILE,role,163,69,'borrow-mut','*','ecs::systems::boss_ai::update_player_boss_with_presentation')
    exact(FILE,role,165,65,'borrow-mut','*','ecs::systems::boss_ai::update_boss_ai_with_presentation')
    held={}
    for n,(c,m,v,call) in HELD.items():
        s=exact(FILE,ADV,n,c,m,v,call,obs if n in (147,153) else cfg)
        held[s]=('whole-' if v=='*' else '')+m
        if n==138:
            edges.add(s)
    require({s for s in sites if s.target==SIM and s.call in (ADV,role) and sites[s]&tags}==edges,'caller set')
    scope={s for s in sites if s.target==SIM and s.file==FILE and s.body in BODIES}
    links={}
    header='target file body line column expanded mode place call phase dataset direction type key guard input_value output_mask operation'
    rows=['\t'.join(header.split())]
    for b,n,c,mode,place,call,p,origin,output,guard,op in SPEC:
        s=exact(FILE,b,n,c,mode,place,call)
        short='clock' if origin==LOCAL else origin.split('@')[0]
        ds=RES[short][0]
        d='RW' if n in (115,133,135) else 'R'
        require(resource_for(s)==short and directions(s)==d and ('W' in d)==(output!='-')
                and (output=='-' or output in phases[p]['writes'])
                and ((n==116 and origin==LOCAL) or (n!=116 and origin in phases[p]['reads'])),'direction/epoch '+str(n))
        # compare_masks strips all closure suffixes. Prove the normalized
        # representative has exactly one raw identity before joining back.
        norm=s._replace(body=ADV)
        raw={x for x in scope if x._replace(body=ADV)==norm}
        masks=[k for k,group in records.items() for v in group if v==norm]
        require(raw=={s} and masks==[(p,short,short,ds,d,'present',FILE)],'normalized mask '+str(n))
        require(pending.get(s)=='mask-only' and not linked.get(s) and s not in links,'pending '+str(n))
        if n in (133,135):
            require(rules['lease'].get(place)==['tick',n,[],'consume'],'take lease '+str(n))
        links[s]={(p,ds)}
        ty,key=('u32','World.simulation_tick') if ds==CORE else (COLUMNS[place.split('.')[-1]][2],'BossTable[actor] via :127')
        rows.append('\t'.join(map(str,(*s,p,ds,d,ty,key,guard,origin,output,op))))
    require(len(scope)==23 and scope=={param,old}|set(links)|set(held)
            and Counter(s.body for s in links)=={ADV:6,MAP:1,ELSE:1,THEN:3}
            and {s:pending[s] for s in scope if s in pending}==held|{s:'mask-only' for s in links},'scope drift')
    return '\n'.join(rows)+'\n',links
