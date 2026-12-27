"""Eight reviewed terminal Sites in the normal headless entry; no generic P2 grants."""
from hashlib import sha256
import json

from collect_world import SIM, require

I='P2.ai.headless_init'; R='P2.ai.match_result'
F='src/ai/simulation.rs'
BOD='ai::simulation::run_headless_simulation_inner'
ROSTER='kernel.boss.roster'; INV='kernel.boss.inventory'; SCOPE='kernel.world.scope'
TIME='kernel.core.time-and-random'; IDENTITY='kernel.world.identity-and-contributors'
INIT='new seeded World before first authoritative tick'
RESULT='current committed final World; not a live ECS owner'
ENTRY=F+':127'
REGISTERED_EPOCH={I:INIT,R:RESULT}
# phase, line, column, HIR mode/place, exact short local mask, owner, terminal, effect/guard
TERMS=(
 (I,173,15,'write','bosses.boss_pos[]','bp@seeded_pre_tick',ROSTER,'BossTable.boss_pos[0]:Vec2',
  'conditional W; primary slot 0 (PlayerId 1); clamped count>1 after clone, before append/setup; no membership'),
 (R,225,30,'read','bosses.boss_inventory[].level','bi@final_committed_world',INV,'BossTable.boss_inventory[0].level:u32',
  'R; primary u32 to usize before others fold, not all slots, whole inventory or averaged level'),
 (R,249,33,'read','boss_altars_destroyed_total','altar_total@final_committed_world',SCOPE,'World.boss_altars_destroyed_total:usize',
  'R; final destruction counter after max HP result expression; not altars_built, uptime or slots'),
 (R,250,37,'read','boss_obelisks_deactivated_total','obelisk_total@final_committed_world',SCOPE,'World.boss_obelisks_deactivated_total:usize',
  'R; final deactivation counter after altar counter; not cycle timer'),
 (I,163,11,'write','match_rules','rules@seeded_pre_tick',TIME,'World.match_rules:MatchRules',
  'W; fresh seeded World; replace default with input before clone/setup/first tick; no fixed_dt or RNG'),
 (R,228,29,'read','total_damage_dealt_to_boss','total@final_committed_world',IDENTITY,'World.total_damage_dealt_to_boss:f32',
  'R; final damage tally after level fold, before Director lookup; :246 uses local value'),
 (R,243,30,'read','game_time','clock@final_committed_world',TIME,'World.game_time:f32',
  'R; final committed seconds into survival_time; no tick, cap or callback read'),
 (R,247,32,'read','bosses.boss_health[].max','bh@final_committed_world',ROSTER,'BossTable.boss_health[0].max:f32',
  'R; primary slot 0 max before others fold; no current HP, alive predicate or borrowed receiver'),
)
def contract():
 return dict(schema='anti-vs-world-headless-terminals/1',source=F,body=BOD,caller=ENTRY,phase={
  phase:{'source_epoch':epoch,'terminals':{
   f'{n}:{c}':dict(direction=('W' if m=='write' else 'R'),mask=mask,dataset=ds,field=field)
   for p,n,c,m,place,mask,ds,field,guard in TERMS if p==phase}}
  for phase,epoch in REGISTERED_EPOCH.items()})

NAME='world-headless-terminals.tsv'
W='src/ecs/world.rs'
B='src/ecs/bosses.rs'
HEALTH='src/ecs/components/combat.rs'
V='src/ecs/components/inventory.rs'
T='src/ecs/table.rs'
K='src/ecs/systems/tick.rs'
CLOCK='src/core/time.rs'
PINS={
    F:'6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4',
    W:'2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff',
    B:'53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2',
    HEALTH:'48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4',
    V:'a7b0100968dba8eff1445492635d1ffd677f4c3f91b5d0a3968a1f3f4bdf29a7',
    T:'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
    K:'541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18',
    CLOCK:'0a980ec843afb61eb3a9595e23238f876043166718e7ccff5de707b6baa1147d',
}
NORM={f'N{i:02}' for i in range(64)}
BOTH=NORM|{n.lower() for n in NORM}
RAW='a35e75468ccc35dbd21b21ebcbce37f32626e4400b14c986cd467c8a251a5197'
ROOTS={'bosses':ROSTER,'boss_altars_destroyed_total':SCOPE,'boss_obelisks_deactivated_total':SCOPE,
       'match_rules':TIME,'game_time':TIME,'total_damage_dealt_to_boss':IDENTITY}
# Authority-resource types are coarser than these terminals. Keep their exact
# catalogue anchors distinct from the actual source fields checked below.
WORLD_TERMINALS={
    163:('rules','match_rules',429,429,'MatchRules/fixed_dt:f32'),
    228:('total','total_damage_dealt_to_boss',457,457,'total_damage_dealt_to_boss:f32'),
    243:('clock','game_time',427,428,'u32.tick/f32.seconds'),
}

def key(n,c,m,p): return (SIM,F,BOD,n,c,False,m,p,'')
def expected():
    return {key(n,c,m,p):{(phase,ds)} for phase,n,c,m,p,mask,ds,field,guard in TERMS}

def require_binding(site,pairs,tags):
    require(expected().get(site)==pairs and bool(pairs) and tags==BOTH,
            'wrong headless terminal effect, owner, phase or cfg')

def sources(root):
    result={}
    for rel in PINS:
        path=root/rel
        require(path.resolve().is_relative_to((root/'src').resolve()), 'headless source escape')
        result[rel]=path.read_bytes()
    return result

def source_check(blobs):
    require(set(blobs)==set(PINS),'wrong headless source set')
    out={}
    for p,digest in PINS.items():
        require(sha256(blobs[p]).hexdigest()==digest,'headless source drift '+p)
        out[p]=blobs[p].decode('utf8').splitlines()
    # Strings identify sealed semantic anchors, never discover access or infer a phase.
    spans={
      F:{127:'run_headless_simulation_inner(boss_model, director_model, seed, rules, boss_count, |_| {}, on_frame)',
         157:'rules: MatchRules,',162:'let mut world = World::seeded(seed, true);',
         163:'world.match_rules = rules;',164:'world.boss_model = Some({',169:'boss_count.clamp(1, crate::ecs::world::MAX_BOSSES)',
         170:'if boss_count > 1 {',173:'world.bosses.boss_pos[0] =',175:'for player_index in 1..boss_count {',
         197:'setup(&mut world);',199:'while !tick::match_finished(&world)',
         209:'expect("headless match is not paused")',213:'on_frame(&world);',
         216:'for _ in world.structures.living_altar_slots()',219:'}',221:'let boss_won = world.any_boss_alive();',
         225:'world.bosses.boss_inventory[0].level as usize',226:'world.bosses.others().map',
         227:'let final_level = (total_levels / world.boss_player_count()) as u32;',
         228:'let dmg_to_boss = world.total_damage_dealt_to_boss;',229:'let (director_grades,',
         242:'MatchResult {',243:'survival_time: world.game_time,',
         246:'damage_dealt_to_boss: dmg_to_boss,',
         247:'world.bosses.boss_health[0].max + world.bosses.others().map',
         249:'altars_destroyed: world.boss_altars_destroyed_total,',250:'obelisks_deactivated: world.boss_obelisks_deactivated_total,'},
      W:{222:'PRIMARY_BOSS_ID: PlayerId = 1',223:'MAX_BOSSES: usize = 8',233:'pub boss_pos: Vec2',
          424:'pub bosses: BossRoster',428:'pub game_time: f32',429:'pub match_rules: MatchRules',
          457:'pub total_damage_dealt_to_boss: f32',458:'pub boss_altars_destroyed_total: usize',459:'pub boss_obelisks_deactivated_total: usize',
          642:'pub fn seeded',682:'BossRoster::from_players(vec![BossPlayerState::new(',683:'PRIMARY_BOSS_ID,',
          691:'game_time: 0.0,',692:'match_rules: MatchRules::default(),',709:'total_damage_dealt_to_boss: 0.0,'},
       B:{11:'boss_pos: Vec2',45:'boss_health: Health',47:'boss_inventory: BossInventory',
          70:'Some(players.into_iter().collect())',78:'(1..self.len()).map(|slot| self.row(slot))'},
       HEALTH:{21:'pub struct Health {',23:'pub max: f32,'},
       CLOCK:{47:'pub struct MatchRules {'},
      T:{34:'pub $copy: $crate::ecs::table::Column<$copy_ty>',35:'pub $borrow: $crate::ecs::table::Column<$borrow_ty>'},
      V:{279:'pub level: u32'},
      K:{68:'world.simulation_tick >= world.match_rules.cap_ticks() || !world.any_boss_alive()',
         87:'if world.is_network_paused || match_finished(world)',90:'Some(world.run_authoritative',
         116:'world.game_time = ticks_to_seconds(world.simulation_tick);'}}
    require(all(s in out[p][n-1] for p,xs in spans.items() for n,s in xs.items()),
            'headless source/order/slot anchor drift')
    for _,member,_,line,_ in WORLD_TERMINALS.values():
        declared_type={'match_rules':'MatchRules','game_time':'f32','total_damage_dealt_to_boss':'f32'}[member]
        require(out[W][line-1].strip().split('//',1)[0].strip()==f'pub {member}: {declared_type},',
                'headless World field/type drift '+member)
    require(out[B][45-1].strip()=='boss_health: Health,' and out[HEALTH][23-1].strip()=='pub max: f32,',
            'headless exact Health.max declaration drift')
    return out


def one(rows,field,v):
    hit=[r for r in rows if r.get(field)==v]
    require(len(hit)==1,'missing/duplicate headless registry entry: '+v)
    return hit[0]

def registry_check(phases,resources,owners,data,registry,rules):
    require(rules.get('headless_terminals')==contract(),'wrong or unused headless_terminal schema/field/mask/phase')
    require(not {I,R}&rules['phase'].keys(),'headless exact slice cannot use generic phase rules')
    require(not {'seeded_pre_tick','final_committed_world'}&registry['editions'].keys(),
            'headless epochs must remain local')
    for phase,needed in ((I,(153,162,169,178)),(R,(221,240,241,242))):
        node=one(registry['systems'],'id',phase)
        require(node==phases.get(phase) and node['checkpoint']=='P2' and
                node['source_epoch']==REGISTERED_EPOCH[phase] and
                all(node['source_refs'].count(F+':'+str(n))==1 for n in needed),
                'headless registered phase/source/epoch drift '+phase)
    for phase,n,c,m,p,mask,ds,field,g in TERMS:
        require(owners.get(p.split('.')[0])==ROOTS[p.split('.')[0]],'headless root owner drift')
        node=phases[phase]; join=one(registry['dataset_system_join'],'dataset',ds)
        one(data['datasets'],'id',ds)
        require(join['systems'].count(phase)==node['resources'].count(ds)==1 and phase not in rules['join'].get(ds,[]),
                'headless reciprocal owner drift '+phase+':'+ds)
        short=mask.partition('@')[0]
        if n in (249,250):
            require(short not in resources and rules['columns'].get(p)==[short,'usize',ds,W+':'+str(n+209)],
                    'headless final counter field drift '+p)
        elif n in WORLD_TERMINALS:
            s,member,at,_,ty=WORLD_TERMINALS[n]
            a=one(registry['authority_resources'],'id',s)
            require(short==s and p==member and resources.get(s)==a and
                    (a['owner'],a['dataset'],a['source'],a['line'],a['type'])==('World',ds,W,at,ty),
                    'headless exact World authority drift '+p)
        else:
            a=one(registry['authority_resources'],'id',short)
            require(resources.get(short)==a and (a['owner'],a['dataset'])==('BossTable',ds),
                    'headless BossTable authority drift '+p)
            if n == 247:
                require(short=='bh' and p=='bosses.boss_health[].max' and
                        (a['source'],a['line'],a['type'])==(W,238,'boss_health:Health(current/max:f32)/Resistances'),
                        'headless exact BossTable Health.max authority drift')
    table=one(data['physical_storage'],'storage_type','BossTable')
    require((table['owner_authority'],table['current_family'],table['physical_columns'])==(W+':424',ROSTER,38) and
            all(table['column_root_types'].count(field)==1 for field in ('boss_pos: Vec2','boss_inventory: BossInventory','boss_health: Health')),
            'headless physical storage drift')
    for suffix,mid in (('policy',['P2.ai.director_context','P2.ai.director_neural_apply']),
                       ('fallback',['P2.ai.director_fallback_apply'])):
        r=one(registry['route_examples'],'id','P2.headless_'+suffix+'_match')
        nodes=[I,'P2.ai.headless_tick_provider','P2.ai.director_dispatch']+mid+[R]
        require(r['nodes']==nodes and r['order_edges']==[a+' -> '+b for a,b in zip(nodes,nodes[1:])] and
                r['guard']=='scoped source-order route, not a runtime execution',
                'headless match route drift '+suffix)

def report(lines):
    rows=['target file body line column expanded mode place call phase dataset mask field guard caller source_epoch source_line_sha256'.replace(' ','\t')]
    for phase,n,c,m,p,mask,ds,field,g in TERMS:
        source=lines[F][n-1]
        tail=(phase,ds,mask,field,g,ENTRY,REGISTERED_EPOCH[phase],sha256(source.encode()).hexdigest())
        rows.append('\t'.join(map(str,(*key(n,c,m,p),*tail))))
    return '\n'.join(rows)+'\n'

def resolve(*,sites,pending,tags,blobs,phases,resources,owners,data,registry,rules,linked,used):
    require(tags==NORM,'headless full ordinary cfg required')
    lines=source_check(blobs)
    registry_check(phases,resources,owners,data,registry,rules)
    keys=sorted(s for s in sites if s[:3]==(SIM,F,BOD))
    require(len(keys)==29 and all(sites[k]==BOTH for k in keys),'headless typed body/cfg drift')
    raw=[(s[3:],sorted(sites[s]),[]) for s in keys]
    require(sha256(json.dumps(raw,separators=(',',':')).encode()).hexdigest()==RAW,
            'headless typed body/projection drift')
    approved=expected()
    witnesses={s:approved[s] for s in keys if s in approved}
    require(witnesses==approved, "missing exact headless terminals")
    for s,pairs in witnesses.items():
        require_binding(s,pairs,sites.get(s))
        require(pending.get(s)=='effect-no-phase' and s not in used and not linked.get(s),
                'headless terminal already linked, used or not pending')
    return report(lines), witnesses
