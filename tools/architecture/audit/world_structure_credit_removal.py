"""P7 structure death: lookup and conditional outer-map removal only."""
from hashlib import sha256
SIM='anti_vs_sim'
FILE='src/ecs/systems/combat.rs'
WORLD='src/ecs/world.rs'
COOP='src/ecs/systems/coop.rs'
TICK='src/ecs/systems/tick.rs'
CB='ecs::systems::combat::'
CP='ecs::systems::coop::'
ST=CB+'collect_structure_deaths_and_rewards'
MAIN=CB+'update_combat_with_presentation'
POST=CP+'update_post_effects_tick_inner'
GATE=CP+'update_all_boss_combat_with_presentation'
PHASE='P7.combat.structure_death'
OWNER='kernel.world.identity-and-contributors'
EVENT='sim.combat.scratch.destroyed_events'
DROPS='sim.combat.scratch.dropped_gems'
MASK='authority.structure.credits'
REMOVE='std::collections::HashMap::<K, V, S, A>::remove'
NAME='world-structure-credit-removal.tsv'
TAGS={f'{case}{i:02d}' for case in 'Nn' for i in range(64)}
SEALS={'src/content/structures.rs': 'c143623e7f9adb4b98d36e588478326959646f891f696a1c39195cd26efe3214',
 'src/ecs/components/combat.rs': 'c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2',
 'src/ecs/gems.rs': '604f554bca3128a7fd6c30be3fa24aa081ea6ddb74b4ae7cee8c8f059e8ee336',
 'src/ecs/structures.rs': 'bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985',
 'src/ecs/systems/combat.rs': '549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb',
 'src/ecs/systems/coop.rs': 'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7',
 'src/ecs/systems/tick.rs': '3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618',
 'src/ecs/table.rs': '8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c',
 'src/ecs/world.rs': 'd0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8'}
ARMS={
 1371:('structure_contributors','altar type 1 or 22..36; nonlive event :1351; :1358 before :1372/:1383'),
 1406:('structure_contributors','obelisk type 3; active nonlive :1346 reset and retained; :1402 before :1407'),
 1407:('obelisk_contributors','obelisk type 3; active nonlive :1346 reset and retained; after :1406 before :1409/:1449'),
}
def require(ok,msg):
    if not ok: raise ValueError(msg)

def key(body,n,col,place,call,mode='borrow-mut',file=FILE):
    return SIM,file,body,n,col,False,mode,place,call

def expected():
    return {key(ST,n,23,p,REMOVE):{(PHASE,OWNER)} for n,(p,_) in ARMS.items()}

def require_binding(site,pairs):
    require(site in expected() and pairs==expected()[site], 'unapproved route or terminal')

def sources(root):
    base=(root/'src').resolve()
    require(all((root/f).resolve().is_relative_to(base) for f in SEALS), 'source escape')
    return {f:(root/f).read_text(encoding='utf8') for f in SEALS}

def one(seq,k,field='id'):
    rows=[o for o in seq if o[field]==k]
    require(len(rows)==1, 'missing/duplicate '+k)
    return rows[0]

def resolve(sites,pending,texts,phases,owners,data,registry,rules,linked):
    for path,pin in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest()==pin and rules['sources'].get(path,pin)==pin,
                'source drift '+path)
    def line(file,n,frag):
        require(frag in texts[file].splitlines()[n-1], f'line drift {file}:{n}')
    for n,frag in {
        418:'std::mem::take(&mut world.scratch.combat)',433:'collect_mob_deaths_and_drops(',
        434:'collect_structure_deaths_and_rewards(',436:'apply_corpse_explosions(',
        437:'distribute_gem_xp_and_level_ups(',448:'world.scratch.combat = scratch;',
        1335:'dropped_gems, destroyed_events',1337:'world.structures.retain_live_or(',
        1339:'kind == crate::content::structures::STRUCTURE_OBELISK',1340:'if structures.is_active[slot]',
        1346:'destroyed_events.push((structures.id[slot], structures.pos[slot], kind))',
        1351:'destroyed_events.push((structures.id[slot], structures.pos[slot], kind))',
        1356:'for (st_id, st_pos, st_type) in destroyed_events.drain(..)',
        1358:'is_altar_structure_type(altar_type)',1390:'STRUCTURE_WALL =>',1402:'STRUCTURE_OBELISK =>',
        1383:'dropped_gems.push(',1395:'dropped_gems.push(',1449:'dropped_gems.push(',
        1456:'_ => {}',1482:'world.append_dropped_gems(&mut scratch.dropped_gems, &mut scratch.nearby)',
    }.items(): line(FILE,n,frag)
    for n,(place,_) in ARMS.items(): line(FILE,n,'world.'+place+'.remove(&st_id);')
    line(WORLD,425,'pub obelisk_contributors: HashMap<usize, HashSet<u8>>')
    line(WORLD,426,'pub structure_contributors: HashMap<usize, HashSet<u8>>')
    line(WORLD,741,'self.gems.append(drops);')
    line('src/ecs/structures.rs',31,'table.health[slot].is_alive() || keep_dead(table, slot)')
    line('src/ecs/components/combat.rs',32,'self.current > 0.0')
    line(COOP,374,'if world.any_boss_alive()')
    require(registry['data_catalog_sha256']==rules['data_sha256'],'wrong data epoch')
    node=one(registry['systems'],PHASE)
    require(node==phases[PHASE] and node['checkpoint']=='P7' and
            node['cfg']=='ordinary authority shared sim crate, no external/codec branch' and
            node['source_epoch']=='Current post-damage Boss and Structure health upon living Combat :434 after Mob retirement and before corpse effects. Reset HP is captured once before scanning selected nonlive slots.',
            'wrong phase/epoch')
    for n in (434,1334,1335,1337,1346,1351,1356,1357,1358,1383,1390,1395,1402,1449,1456):
        require(node['source_refs'].count(FILE+':'+str(n))==1,'route anchor '+str(n))
    def owner(dataset,mask,mode):
        require(node['resources'].count(dataset)==1 and
                one(registry['dataset_system_join'],dataset,'dataset')['systems'].count(PHASE)==1,
                'missing bidirectional owner '+dataset)
        for col,code in (('reads','R'),('writes','W')):
            require(node[col].count(mask)==int(code in mode),'mask '+mask+'/'+code)
        return one(data['datasets'],dataset)
    item=owner(OWNER,MASK,'RW')
    require('two outer HashMap<usize,HashSet<u8>>' in item['rust_container_and_physical_layout'] and
            item['owner_key_lifetime']=='World match, entity-ID/key relations until existing removal or reset',
            'not an outer key ledger')
    for dataset,mask,mode,wr,rd in (
        (EVENT,'combat.structure_dead','RW',[1346,1351],[1356]),
        (DROPS,'combat.gem_drops','W',[1282,1290,1383,1395,1449],[1482])):
        ds=owner(dataset,mask,mode)
        require(ds['owner']=='World.scratch.combat.'+dataset.split('.')[-1] and
                ds['lifetime']=='Combat-local; capacity retained between ticks in World.scratch.combat',
                'scratch lifetime/owner')
        for side,rows in (('writers',wr),('readers',rd)):
            require([(r['path'],r['line']) for r in ds[side]]==[(FILE,n) for n in rows],
                    'scratch chain '+dataset)
    def point(k):
        require(sites.get(k)==TAGS, 'typed callee/site/cfg '+str(k))
    edges=[key('ecs::systems::tick::advance_tick',154,56,'*',POST,file=TICK),
           key(POST,428,60,'*',GATE,file=COOP),
           key(GATE,374,8,'*','ecs::world::World::any_boss_alive','borrow',COOP),
           key(GATE,375,84,'*',MAIN,file=COOP),
           key(MAIN,418,49,'scratch.combat','std::mem::take'),
           key(MAIN,433,48,'*',CB+'collect_mob_deaths_and_drops'),
           key(MAIN,434,56,'*',ST),key(MAIN,436,43,'*',CB+'apply_corpse_explosions'),
           key(MAIN,437,51,'*',CB+'distribute_gem_xp_and_level_ups'),
           key(ST,1337,11,'structures','ecs::structures::StructureTable::retain_live_or'),
           key(CB+'distribute_gem_xp_and_level_ups',1482,5,'*','ecs::world::World::append_dropped_gems'),
           key('ecs::world::World::append_dropped_gems',741,14,'gems','ecs::gems::GemTable::append',file=WORLD)]
    for k in edges: point(k)
    require({tuple(s) for s,ts in sites.items() if s[0]==SIM and s[-1]==ST and any(t.isupper() for t in ts)}
            =={edges[6]}, 'unreviewed direct caller')
    require({tuple(s) for s in sites if s[:3]==(SIM,FILE,ST) and s[-1]==REMOVE}==set(expected()),
            'unreviewed map removal')
    output=['target\tfile\tbody\tline\tcolumn\texpanded\tmode\tplace\tcall\tphase\towner\tread\tconditional_write\tguard\tepoch']
    result={}
    for site in sorted(s for s in sites if s in expected()):
        point(site)
        require(owners[site[7]]==OWNER and pending.get(site)=='borrow-mut' and not linked.get(site),
                'wrong owner or prior credit')
        result[site]={(PHASE,OWNER)}
        require_binding(site,result[site])
        output.append('\t'.join(map(str,(*site,PHASE,OWNER,MASK+':lookup(st_id)',
                            MASK+':remove_if_present; returned set unused',ARMS[site[3]][1],
                            'living tick:154>coop:428>374>375>combat:433>434>1337 returned>1356 drain; before 436/437'))))
    require(result==expected(),'missing terminal')
    return '\n'.join(output)+'\n',result
