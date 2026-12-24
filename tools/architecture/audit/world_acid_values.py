"""Checked May-access sites for P1.move.pools. Proof of static effects, not counts at runtime.

Run only after audited registry, phase mask, structural, and existing phase
witness validation. Source seals preserve the exact slot loop, control flow,
aliasing, schema and generated len/retain implementations. Source locations
alone are never authority. One site can be a read *and* a write.
"""
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = 'acid-values.tsv'
PHASE = 'P1.move.pools'
DS = 'kernel.pools-and-holes'
MOV = 'src/ecs/systems/movement.rs'
COOP = 'src/ecs/systems/coop.rs'
TICK = 'src/ecs/systems/tick.rs'
DECL = 'src/ecs/acid_pools.rs'
MACRO = 'src/ecs/table.rs'
WORLD = 'src/ecs/world.rs'
MOVE = 'ecs::systems::movement::update_movement_with_presentation'
INNER = 'ecs::systems::coop::update_post_effects_tick_inner'
TABLE = 'ecs::acid_pools::AcidPoolTable::'
DAMAGE = 'ecs::components::combat::DamagePacket::'
STATUS = 'ecs::components::combat::StatusEffects::apply_poison_from'
SOURCES = {
    MOV:'81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38',
    TICK:'3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618',
    COOP:'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7',
    WORLD:'d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8',
    MACRO:'8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c',
    DECL:'2ce9a3d9bfff3dc1bcabd5f499c7c5b348b3df4e1013282d1ad19ed626292c2f',
}
SCHEMA = dict(id='usize', pos='Vec2', radius='f32', lifetime='f32', dps='f32',
              corrosive='bool', is_director_source='bool', owner_boss_id='Option<u8>')
EACH = 'entry_slot'
NON_DIRECTOR = EACH + '&!is_director_source'
IN_RANGE = NON_DIRECTOR + '&query_candidate&pos.get(idx).is_some&dist_sq<radius_sq'
NOT_IMMUNE = IN_RANGE + '&!poison_immune'
# (line, column, physical column, nearest typed consuming call or empty, guard)
SPEC = (
    (373, 9, 'lifetime', '', EACH),
    (374, 12, 'is_director_source', '', EACH),
    (380, 19, 'pos', '', NON_DIRECTOR),
    (381, 22, 'radius', '', NON_DIRECTOR),
    (388, 55, 'dps', '', NOT_IMMUNE),
    (388, 78, 'owner_boss_id', STATUS, NOT_IMMUNE),
    (390, 20, 'corrosive', '', IN_RANGE),
    (398, 21, 'dps', '', IN_RANGE),
    (401, 30, 'owner_boss_id', DAMAGE+'with_owner', IN_RANGE),
)


def read_sources(root):
    texts = {}
    for name in SOURCES:
        path = (root/name).resolve()
        require(path.is_relative_to((root/'src').resolve()), 'source escaped src')
        texts[name] = path.read_text(encoding='utf8')
    return texts


def source_contract(texts):
    """Reject changes to any lexical guard, alias or slot; no permissive regex matching."""
    for name, digest in SOURCES.items():
        require(sha256(texts[name].encode()).hexdigest() == digest, 'source changed: '+name)
    lines = texts[MOV].splitlines()
    for n, expected in {
        371:'let pools = &mut world.acid_pools;',
        372:'for slot in 0..pools.len() {',
        373:'pools.lifetime[slot] -= dt;',
        374:'if pools.is_director_source[slot] {',
        375:'continue;',
        385:'if world.mobs.visible().positions().get(idx).is_some_and(|point| point.distance_squared(pos) < radius_sq) {',
        387:'if !mob.resistances.is_immune_to(DamageType::Poison) {',
        389:'}', 390:'if pools.corrosive[slot] {', 393:'}',
        394:'world.damage_queue.push(DamagePacket::mob(',
        398:'pools.dps[slot] * dt,',
        401:').with_owner(pools.owner_boss_id[slot]));',
        405:'pools.retain_by(|pools, slot| pools.lifetime[slot] > 0.0);'
    }.items():
        require(lines[n-1].strip()==expected, f'wrong order/guard at {n}')
    fields = [line.split('//')[0].strip().removesuffix(',') for line in texts[DECL].splitlines()[6:14]]
    require([''.join(s.split()) for s in fields] == [f'{k}:{v}' for k,v in SCHEMA.items()],
            'packed schema drift')
    require(texts[WORLD].splitlines()[446].strip()=='pub acid_pools: super::acid_pools::AcidPoolTable,',
            'not authoritative World storage')


def registry_contract(phases, resources, owners, registry, data, rules):
    require(owners['acid_pools']==resources['pools']['dataset']==DS and
            resources['pools']['owner']=='World.pool_and_hole_tables', 'shared resource owner')
    row, = [r for r in data['physical_storage'] if r['storage_type']=='AcidPoolTable']
    require(row['owner_authority']==WORLD+':447' and row['current_family']==DS
            and row['physical_columns']==8 and row['id']=='storage.AcidPoolTable'
            and [''.join(c.split()) for c in row['column_root_types']]==
                [f'{name}:{ty}' for name,ty in SCHEMA.items()], 'AcidPoolTable identity/layout')
    ds, = [r for r in data['datasets'] if r['id']==DS]
    require(ds['related_physical_storage_ids'].count(row['id'])==1 and
            ds['truth_and_order']=='insertion/dense traversal stable; expire after existing last-tick work',
            'wrong lifetime family')
    reverse, = [r for r in registry['dataset_system_join'] if r['dataset']==DS]
    phase = phases[PHASE]
    require(phase['resources'].count(DS)==1 and reverse['systems'].count(PHASE)==1 and
            phase['order']=='after shots and arcs, before Combat FIFO' and
            phase['apply']=='age/retain and ordered queues/status' and
            phase['parallelism']=='serial' and phase['cfg']=='stock_and_diagnostic',
            'unproven owner/order')
    require(phase['source_refs']==[MOV+':394',MOV+':405'] and
            phases['P1.move.route']['source_refs']==[COOP+':422'] and
            rules['phase'][PHASE]['within']==MOV+':394','missing phase anchors')
    require(registry['editions']['now']=='current same tick, honoring earlier writer order' and
            registry['editions']['after_move']=='current post-movement columns; co-op environment updates later before MovementDone',
            'wrong edition semantics')
    for side, expected in [('reads','pools@now'),('writes','pools@after_move')]:
        masks = phase[side]+rules['phase'][PHASE].get(side,[])
        require([v for v in masks if v.partition('@')[0]=='pools']==[expected], 'wrong phase mask '+side)


def resolve(*, sites, pending, tags, texts, phases, resources, owners, data, registry,
            rules, records, structural, effects):
    source_contract(texts)
    registry_contract(phases, resources, owners, registry, data, rules)
    require(tags=={f'N{i:02}' for i in range(64)}, 'incomplete profile inventory')
    all_tags = tags | {t.lower() for t in tags}
    loc = {}
    for s in sites:
        if s.target==SIM and s.file in (MOV,TICK,COOP):
            loc.setdefault((s.file,s.line,s.column),[]).append(s)

    def exact(n,c,mode,place,call='',path=MOV,body=MOVE):
        matches = loc.get((path,n,c), [])
        require(len(matches)==1, f'ambiguous or missing HIR {path}:{n}:{c}')
        site = matches[0]
        require(not site.expanded and (site.body,site.mode,site.place,site.call)==(body,mode,place,call)
                and sites[site]==all_tags, f'wrong receiver/op/target/cfg {site}')
        return site

    exact(154,56,'borrow-mut','*',INNER,TICK,'ecs::systems::tick::advance_tick')
    exact(422,84,'borrow-mut','*',MOVE,COOP,INNER)
    exact(423,34,'borrow-mut','*','ecs::systems::coop::update_coop_boss_environment',COOP,INNER)
    exact(371,28,'borrow-mut','acid_pools')
    exact(372,20,'borrow','~acid_pools',TABLE+'len')
    exact(383,15,'borrow','spatial_grid','core::spatial_grid::SpatialGrid::query_nearby_into')
    exact(386,33,'borrow-mut','mobs','ecs::mobs::MobTable::row_mut')
    exact(387,21,'borrow','~mobs[].resistances','ecs::components::combat::Resistances::is_immune_to')
    exact(388,21,'borrow-mut','~mobs[].status',STATUS)
    exact(394,23,'borrow-mut','damage_queue','std::vec::Vec::<T, A>::push')
    mid = exact(397,21,'read','~mobs[].id',DAMAGE+'mob')
    retired = exact(405,5,'borrow-mut','~acid_pools',TABLE+'retain_by')
    require(mid not in pending and len([r for r in effects if r['scope']==PHASE and
            r['source']==MOV and r['line']=='397' and r['column']=='21' and r['reads']=='mi@now'])==1,
            'unverified previous id witness')
    require(retired not in pending and (PHASE,'pools@after_move') in structural.get(retired,()),
            'missing independently witnessed membership commit')
    expected = {s for s in sites if s.target==SIM and s.file==MOV and s.body==MOVE
                and s.root()=='acid_pools' and directions(s) and 371<=s.line<=405}
    lines = ['target\tsource\tline\tcolumn\tbody\tmode\tplace\tconsuming_call\tphase\tdataset\ttype\treads\twrites\tguard\torder']
    seen = {}
    src = texts[MOV].splitlines()
    for n,col,field,call,guard in SPEC:
        mode = 'rmw' if n==373 else 'read'
        site = exact(n,col,mode,'~acid_pools.'+field+'[]',call)
        require(src[n-1][col-1:].startswith(f'pools.{field}[slot]'), f'not slot alias {site}')
        record = (PHASE,'pools','pools',DS,directions(site),'present',MOV)
        require(site not in seen and pending.get(site)=='mask-only' and resource_for(site)=='pools'
                and records.get(record,[]).count(site)==1, f'not one fresh mask candidate {site}')
        row = (SIM,MOV,n,col,MOVE,mode,site.place,call or '-',PHASE,DS,SCHEMA[field],
               'pools@now','pools@after_move' if n==373 else '-',guard,
               'age-before-skip' if n==373 else 'post-age/pre-retain')
        lines.append('\t'.join(map(str,row)))
        seen[site] = (PHASE,DS)
    require(set(seen)==expected,'unreviewed terminal in alias span')
    return '\n'.join(lines)+'\n',seen

