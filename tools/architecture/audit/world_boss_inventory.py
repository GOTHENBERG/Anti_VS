"""S01.3: 5 exact HIR bodies, BossInventory only. No shape or all-route inference.

An HIR receiver is not a store. Seven slot aliases are source-locked, conditional
read/write witnesses on typed Vec<T>, not observed assignments in the World HIR.
Other editions/callers, RNG and the already-reviewed vector lease are separate.
"""
from collections import Counter
from hashlib import sha256
from typing import NamedTuple

from collect_world import SIM, require
from world_phase_now import exact_masks

NAME='world-boss-inventory.tsv'
OWNER='kernel.boss.inventory'
INV='src/ecs/components/inventory.rs'
TBL='src/ecs/table.rs'
BOS='src/ecs/bosses.rs'
WLD='src/ecs/world.rs'
AUT='src/authority.rs'
SY='src/ecs/systems/'
SK=SY+'skills.rs'
CO=SY+'coop.rs'
ME=SY+'meditation.rs'
BA=SY+'boss_ai.rs'
TICK=SY+'tick.rs'
SOURCES={
    INV:'3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e',
    BOS:'00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30',
    WLD:'d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8',
    TBL:'8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c',
    TICK:'3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618',
    CO:'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7',
    ME:'f42a2154e0b6283c53601001b29527a85b2890f9161829cbdd2b14e782434c09',
    SK:'b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b',
    BA:'7f66fee29627e8f25b08be6374e5c99bf10c09170412a46d3dc85061d272847c',
    AUT:'f2ae64a05a7f82ae93cad349771b8e199be0b73d2c28e190d3be972daa026f83',
    'src/content/weapons.rs':'199d5fb4c43c29a1dd35b41e515c5127f7dba143d0ddc1ea504684bd757378bd',
}
SC='ecs::systems::'
BBC=SC+'boss_ai::'
SKILL=SC+'skills::update_skills_with_presentation'
MEDITATE=SC+'meditation::update_meditation_with_presentation'
PENDING=SC+'coop::apply_pending_level_ups_with_presentation'
APPLY=BBC+'apply_perk_choice_with_presentation'
HANDLE=BBC+'handle_boss_level_up_with_presentation'
COOP=SC+'coop::update_all_boss_effects_with_presentation'
CHOOSE=SC+'coop::apply_player_perk_choice_by_index_with_presentation'
ROOTS={SKILL:SK,MEDITATE:ME,PENDING:CO,APPLY:BA,HANDLE:BA}
PER='P1.skills.personal'
MED='P1.skills.meditate'
LEV='P1.skills.levels'
CMD='P7.command.perk_effects'
P7='authority.boss.inventory'
ORDINARY='ordinary authority shared sim crate, no external/codec branch'
NOW='bi@now'
BI='bosses.boss_inventory[]'
ROW='~bosses[].boss_inventory'
BIC='ecs::components::inventory::BossInventory::'
VEC='std::vec::Vec::<T, A>::'
SLICE='core::slice::<impl [T]>::'

def sources(root):
    return {k:(root/k).read_text(encoding='utf8') for k in SOURCES}

def physical(text, data, registry, phases, resources):
    """The roster owns the physical row, not every nested slot."""
    lines={k:v.splitlines() for k,v in text.items()}
    def has(path,n,part):
        require(part in lines[path][n-1],f'physical/alias proof drift {path}:{n}')
    for path,n,part in [
        (WLD,424,'pub bosses: BossRoster,'),(WLD,344,'pub use super::bosses::BossTable as BossRoster;'),
        (WLD,240,'pub boss_inventory: BossInventory,'),
        (BOS,7,'super::table::packed_table!'),(BOS,8,'BossTable, BossPlayerState, BossRef, BossMut, BossIterMut'),
        (BOS,43,'borrow {'),(BOS,47,'boss_inventory: BossInventory,'),
        (BOS,87,'(1..self.len()).map(move |slot| if slot == actor { 0 } else { slot })'),
        (TBL,6,'pub struct Column<T>(pub(super) Vec<T>);'),(TBL,9,'type Target = [T];'),
        (TBL,17,'fn deref_mut(&mut self) -> &mut [T]'),(TBL,35,'pub $borrow: $crate::ecs::table::Column<$borrow_ty>'),
        (TBL,50,"pub $borrow: &'a mut $borrow_ty"),(TBL,164,"fn row_mut(&mut self, index: usize) -> $row_mut<'_>"),
        (TBL,168,'$borrow: &mut self.$borrow[index]'),
        (CO,24,'let mut player = world.bosses.row_mut(actor);'),(CO,56,'let player = world.bosses.row_mut(actor);'),
        (CO,95,'let Some(actor) = world.bosses.index_of(player_id)'),(CO,100,'options.get(usize::from(choice_index))).cloned()'),
        (CO,320,'for actor in 0..world.bosses.len()'),(CO,329,'if world.bosses.boss_health[actor].is_alive()'),
        (ME,99,'for i in world.bosses.other_indices(actor)'),(AUT,111,'Command::SelectPerk'),
        (INV,133,'pub struct WeaponSlot'),(INV,145,'pub struct PassiveSlot'),(INV,276,'pub struct BossInventory'),
        (INV,362,'self.weapons.iter().any(|w| w.kind == kind)'),(INV,370,'self.passives.iter().any(|p| p.kind == kind)'),
        (INV,374,'self.passives.iter().find(|p| p.kind == kind).map(|p| p.level).unwrap_or(0)'),
        (BA,503,'generate_perk_choices(inventory: &BossInventory)'),(BA,615,'generate_relic_choices(inventory: &BossInventory)'),
        (BA,381,'inventory: &BossInventory,'),(BA,391,'for w in &inventory.weapons'),(BA,396,'for p in &inventory.passives'),
        (BA,507,'for i in 0..inventory.weapons.len()'),(BA,619,'for p in &inventory.passives'),
        ('src/content/weapons.rs',20,'fn initial_slot(&self) -> WeaponSlot'),
        ('src/content/weapons.rs',29,'fn upgrade_weapon_stats(damage: f32, cooldown: f32) -> (f32, f32)')]:
        has(path,n,part)
    tables=[t for t in data['physical_storage'] if t['storage_type']=='BossTable']
    require(len(tables)==1 and tables[0]['id']=='storage.BossTable' and
            tables[0]['current_family']=='kernel.boss.roster' and tables[0]['owner_authority']==WLD+':424' and
            tables[0]['column_root_types'].count('boss_inventory: BossInventory')==1,'BossTable physical storage')
    ds=[t for t in data['datasets'] if t['id']==OWNER]
    require(len(ds)==1 and ds[0]['related_physical_storage_ids']==['storage.BossTable'],'nested inventory dataset')
    bi=resources['bi']
    require((bi['dataset'],bi['owner'],bi['type'],bi['source'],bi['line'])==
            (OWNER,'BossTable','BossInventory{WeaponSlot,PassiveSlot,XP,damage_stats}',WLD,240),'bi typed authority')
    reverse=[t for t in registry['dataset_system_join'] if t['dataset']==OWNER]
    require(len(reverse)==1 and sorted(reverse[0]['systems'])==sorted(p for p,node in phases.items()
            if OWNER in node['resources']),'inventory reciprocal join')
    require(registry['editions']['now']=='current same tick, honoring earlier writer order','now edition')
    for typ,fields in {
        'BossInventory':[(277,'weapons','Vec<WeaponSlot>'),(278,'passives','Vec<PassiveSlot>'),
                         (297,'astral_cloak_charges','u8'),(298,'astral_cloak_timer','f32'),(302,'scriptures_orbit_angle','f32')],
        'WeaponSlot':[(134,'kind','WeaponType'),(135,'level','u8'),(136,'cooldown_timer','f32'),(137,'base_cooldown','f32'),
                      (138,'damage','f32'),(139,'is_evolved','bool'),(140,'limit_break_level','u32'),(141,'bonus_projectiles','u32')],
        'PassiveSlot':[(146,'kind','PassiveType'),(147,'level','u8')]}.items():
        for n,field,ty in fields:
            has(INV,n,f'pub {field}: {ty},')
            hints=[t for t in ds[0]['typed_member_hints'] if t['path']==typ+'.'+field]
            require(len(hints)==1 and (hints[0]['rust_type'],hints[0]['line'],hints[0]['source_path'])==(ty,n,INV),
                    f'physical type mismatch {typ}.{field}')
    # Exact find/Some binding, no intervening rebind, concrete slot type from
    # Vec<T>, standard receiver from HIR. These source stores are not HIR sites.
    for n,lhs,kind,body in [
        (694,'w','weapons.iter_mut().find(|w| w.kind == from)',[(695,'w.kind = to;'),(697,'w.is_evolved = true;'),
                (698,'w.damage *= crate::content::weapons::EvolutionRecipe::DAMAGE_MULTIPLIER;'),
                (699,'w.base_cooldown *= crate::content::weapons::EvolutionRecipe::COOLDOWN_MULTIPLIER;')]),
        (717,'w','weapons.iter_mut().find(|w| w.kind == kind)',[(718,'w.level += 1;'),
                (719,'(w.damage, w.base_cooldown) = crate::content::weapons::upgrade_weapon_stats(w.damage, w.base_cooldown);')]),
        (752,'p','passives.iter_mut().find(|p| p.kind == kind)',[(753,'p.level += 1;')]),
        (833,'w','weapons.get_mut(weapon_idx)',[(834,'w.limit_break_level += 1;'),(835,'w.damage *= 1.12;')]),
        (851,'w','weapons.get_mut(weapon_idx)',[(852,'w.limit_break_level += 1;'),(853,'w.base_cooldown = (w.base_cooldown * 0.94).max(0.12);')]),
        (869,'w','weapons.get_mut(weapon_idx)',[(870,'w.limit_break_level += 1;'),(871,'w.bonus_projectiles += 1;')])]:
        has(BA,n,f'if let Some({lhs}) = world.bosses.boss_inventory[actor].{kind} {{')
        for i,statement in body:
            has(BA,i,statement)
    # The relic path does not construct EvolveWeapon or UpgradeWeapon.
    for n,arm in [(510,'EvolveWeapon'),(518,'UpgradeWeapon'),(538,'UpgradePassive'),
                  (600,'LimitBreakDamage'),(601,'LimitBreakCooldown'),(602,'LimitBreakProjectiles'),
                  (622,'UpgradePassive'),(653,'LimitBreakDamage'),(654,'LimitBreakCooldown'),(655,'LimitBreakProjectiles')]:
        has(BA,n,'PerkChoice::'+arm)
    has(BA,794,'PassiveType::TwinPrism => {')
    has(BA,795,'for w in &mut world.bosses.boss_inventory[actor].weapons {')
    has(BA,796,'w.bonus_projectiles += 1;')
    for k,h in SOURCES.items():
        require(sha256(text[k].replace('\r\n','\n').encode('utf8')).hexdigest()==h,'source digest drift: '+k)

def routes(sites,phases,rules,profiles):
    """Only the disjoint current pre-ray, living and command paths below."""
    tags=profiles|{t.lower() for t in profiles}
    require(len(profiles)==64,'normal profile count')
    def check(f,body,n,c,mode,place,call):
        key=(SIM,f,body,n,c,False,mode,place,call)
        require(sites.get(key)==tags and sum(1 for s in by_position.get((f,n,c),()) if not s.expanded)==1,
                f'missing or ambiguous typed edge {body}:{n}:{c} {call}')
    by_position={}
    for s in sites:
        if s.target==SIM:
            by_position.setdefault((s.file,s.line,s.column),[]).append(s)
    for f,b,n,c in ((SK,SKILL,164,81),(ME,MEDITATE,10,85),(CO,PENDING,21,91),(BA,APPLY,689,85),
                    (BA,HANDLE,475,88),(CO,COOP,319,91),(CO,CHOOSE,94,101)):
        check(f,b,n,c,'param-mut','*','')
    for f,b,n,c,call in (
        (TICK,SC+'tick::advance_tick',150,67,COOP),(CO,COOP,321,65,PENDING),
        (CO,COOP,330,96,MEDITATE),(CO,COOP,331,88,SKILL),(CO,PENDING,60,63,APPLY),
        (CO,PENDING,72,62,HANDLE),(BA,HANDLE,500,55,APPLY),
        (AUT,'authority::execute_command_inner',117,17,CHOOSE),(CO,CHOOSE,114,85,APPLY)):
        check(f,b,n,c,'borrow-mut','*',call)
    for n,b in ((24,PENDING),(56,PENDING),(98,CHOOSE)):
        check(CO,b,n,28,'borrow-mut','bosses','ecs::bosses::BossTable::row_mut')
    check(CO,CHOOSE,95,29,'borrow','bosses','ecs::bosses::BossTable::index_of')
    check(CO,CHOOSE,99,24,'borrow','~bosses[].level_up_options','std::option::Option::<T>::as_ref')
    check(ME,MEDITATE,99,20,'borrow','bosses','ecs::bosses::BossTable::other_indices')
    for p,f,n,anchor in ((LEV,CO,321,321),(MED,CO,330,330),(PER,CO,331,331),('P7.command.entryperk',AUT,117,115)):
        spec=rules['phase'][p]
        require(f in rules['sources'] and spec['at']==f+':'+str(n) and
                spec.get('anchor',spec['at'])==f+':'+str(anchor),'unreviewed route '+p)
    for p,f,numbers in (('P1.skills.route',TICK,[150]),(LEV,CO,[321]),(MED,CO,[330]),(PER,CO,[331]),
                        ('P7.command.entryperk',AUT,[111,115]),('P7.skills.offers',CO,[94,114]),
                        (CMD,BA,[689,693,716,751,832,850])):
        node=phases[p]
        require(node['id']==p and node['checkpoint']==p.split('.')[0] and
                node['cfg']==('stock_and_diagnostic' if p.startswith('P1.') else ORDINARY) and
                all(f+':'+str(n) in node['source_refs'] for n in numbers),'route anchors '+p)
    require(phases[CMD]['source_epoch']=='current chosen nonempty offer after prior provider’s stable actor binding, or owned automatic level/relic choice',
            'perk command epoch')
    require(all(OWNER in phases[p]['resources'] for p in (LEV,PER,MED,CMD,'P7.skills.offers')),'detached inventory phase')

class Proof(NamedTuple):
    group:str
    direction:str
    reads:str
    writes:str
    guard:str
    evidence:str
    row:str

def approved():
    result={}
    def add(body,n,c,mode,place,method,group,direction,reads,writes,guard,evidence,row='actor'):
        key=(SIM,ROOTS[body],body,n,c,False,mode,place,method)
        require(key not in result,'duplicate inventory witness')
        result[key]=Proof(group,direction,reads,writes,guard,evidence,row)
    for n,c,mode,leaf,ty,guard in [
        (180,11,'write','scriptures_orbit_angle','f32','living; assignment'),
        (180,72,'read','scriptures_orbit_angle','f32','living; previous angle'),
        (188,15,'rmw','astral_cloak_timer','f32','cloak || shroud'),
        (189,18,'read','astral_cloak_timer','f32','cloak || shroud; compare recharge'),
        (190,19,'write','astral_cloak_timer','f32','recharge due; reset even at cap'),
        (191,22,'read','astral_cloak_charges','u8','recharge due; compare cap'),
        (192,23,'rmw','astral_cloak_charges','u8','recharge due && below cap'),
        (1489,30,'read','astral_cloak_charges','u8','due AstralCloak; compare cap=3'),
        (1490,31,'rmw','astral_cloak_charges','u8','due AstralCloak && charges<3'),
        (1498,30,'read','astral_cloak_charges','u8','due BloodEmperorShroud; compare cap=4'),
        (1499,31,'rmw','astral_cloak_charges','u8','due BloodEmperorShroud && charges<4')]:
        dr={'read':'R','write':'W','rmw':'RW'}[mode]
        value=leaf+':'+ty
        add(SKILL,n,c,mode,BI+'.'+leaf,'','scalar',dr,value if 'R' in dr else '-',value if 'W' in dr else '-',
            guard,'hir@skills:'+str(n)+(' via :213,215,222' if n>1400 else ''))
    for body,n,c,method,via,guard in [
        (SKILL,168,31,'get_cooldown_multiplier','565>567,571>374;575,579>370','living'),
        (SKILL,169,27,'get_armor_penetration','586>587>374','living'),
        (SKILL,170,26,'get_damage_multiplier','495>496>458:459,467>374;461,464>370;477:479,482,485,488>370','living'),
        (SKILL,171,26,'get_projectile_speed_multiplier','517>518>374','living'),
        (SKILL,172,26,'get_aoe_multiplier','442>443,445>374;444>370','living'),
        (SKILL,173,28,'get_twin_prism_projectiles','392>393>374','living'),
        (SKILL,183,27,'has_weapon','361>362','AstralCloak'),
        (SKILL,184,28,'has_weapon','361>362','BloodEmperorShroud'),
        (SKILL,1521,26,'get_hp_regen','533>534>523:524-527>374','living; post-restore'),
        (SKILL,1589,34,'has_passive','369>370','ColossalEye'),
        (SKILL,1590,38,'has_passive','369>370','ElderMageShard'),
        (SKILL,1591,33,'has_passive','369>370','SolarRelic'),
        (SKILL,1612,35,'has_passive','369>370','BlessedHeart'),
        (MEDITATE,59,30,'get_passive_level','373>374','own SporeMushroom before is_still check'),
        (MEDITATE,100,35,'get_passive_level','373>374','other SporeMushroom before other live gate')]:
        leaf={'has_weapon':'weapons[].kind','has_passive':'passives[].kind'}.get(method,'passives[].kind,passives[].level?match')
        add(body,n,c,'borrow',BI,BIC+method,'getter','R',leaf,'-',guard,'inventory:'+via,
            'i=other_indices(actor)@meditation:99>bosses:86-87' if body==MEDITATE and n==100 else 'actor')
    for body,n,c,method,guard,row in [
        (PENDING,30,51,'generate_relic_choices','human && no open offer && pending relic','row_mut(actor):24'),
        (PENDING,41,50,'generate_perk_choices','human && no open offer && no pending relic && pending level','row_mut(actor):24'),
        (PENDING,58,47,'generate_relic_choices','AI; while pending relic','row_mut(actor):56'),
        (HANDLE,476,48,'generate_perk_choices','AI; while pending level','actor'),
        (HANDLE,489,20,'evaluate_perk_choice','AI; each generated choice if nonempty','actor')]:
        leaf,via={
            'generate_relic_choices':('passives.len,passives[].kind,passives[].level?,weapons[].kind?',
                                      '615>619-621,627,629-633,642-643,651-652'),
            'generate_perk_choices':('weapons.len,weapons[].kind/level/is_evolved?,passives.len,passives[].kind/level?',
                                     '503>507-509,515-518,523-527,535-537,543,550-588,598-599;inventory:378-385,362,370,374'),
            'evaluate_perk_choice':('weapons[].kind,passives[].kind,weapons[].level?match',
                                    '379>391-397,418,429-430,440-441')}[method]
        add(body,n,c,'borrow',ROW if body==PENDING else BI,BBC+method,'choice-input','R',leaf,'-',guard,
            'boss_ai:'+via+';inventory projection only',row)
    for n,c,vec,guard in ((734,29,'weapons','no matching kind'),(754,29,'passives','no matching kind')):
        add(APPLY,n,c,'borrow',BI+'.'+vec,VEC+'len','length','R',vec+'.len','-',guard,'metadata only; no payload access')
    for n,vec,guard,typ in ((736,'weapons','no matching kind && len < MAX_WEAPON_SLOTS','WeaponSlot@735'),
                            (755,'passives','no matching kind && len < MAX_PASSIVE_SLOTS','PassiveSlot@755-758')):
        add(APPLY,n,23,'borrow-mut',BI+'.'+vec,VEC+'push','append','W','-',vec+'[append]:'+typ,guard,
            'Vec::push; logical append only; no allocator or previous payload claim')
    for n,method,reads,writes,guard,proof in [
        (694,SLICE+'iter_mut','kind;damage,base_cooldown?match','kind,is_evolved,damage,base_cooldown','EvolveWeapon; first matching kind',
         'w:&mut WeaponSlot :694 find>695,697-699'),
        (717,SLICE+'iter_mut','kind;level,damage,base_cooldown?match','level,damage,base_cooldown','UpgradeWeapon; first matching kind',
         'w:&mut WeaponSlot :717 find>718-720'),
        (752,SLICE+'iter_mut','kind;level?match','level','UpgradePassive; first matching kind','p:&mut PassiveSlot :752 find>753'),
        (795,'std::iter::IntoIterator::into_iter','bonus_projectiles','bonus_projectiles',
         'UpgradePassive TwinPrism; every present slot even if no passive append','w:&mut WeaponSlot :795 for>796'),
        (833,SLICE+'get_mut','limit_break_level,damage','limit_break_level,damage','LimitBreakDamage; Some(index)',
         'w:&mut WeaponSlot :833 Some>834-835'),
        (851,SLICE+'get_mut','limit_break_level,base_cooldown','limit_break_level,base_cooldown','LimitBreakCooldown; Some(index)',
         'w:&mut WeaponSlot :851 Some>852-853'),
        (869,SLICE+'get_mut','limit_break_level,bonus_projectiles','limit_break_level,bonus_projectiles',
         'LimitBreakProjectiles; Some(index)','w:&mut WeaponSlot :869 Some>870-871')]:
        field='passives' if n==752 else 'weapons'
        add(APPLY,n,41 if n==795 else 36,'borrow-mut',BI+'.'+field,method,'slot-conditional','RW',reads,writes,
            guard+'; no store on miss/empty','typed receiver + pinned source alias '+proof)
    for n,c,mode,method in ((210,49,'borrow-mut','std::mem::take'),(1518,11,'write','')):
        add(SKILL,n,c,mode,BI+'.weapons',method,'transfer-excluded','-','-','-','no new phase','existing lease only')
    return result

def resolve(*, sites, pending, data, registry, phases, resources, rules, profiles, texts, masks, helpers):
    """Validate complete queue before emitting any subset. No writes on failure."""
    physical(texts,data,registry,phases,resources)
    routes(sites,phases,rules,profiles)
    scope={s for s in pending if s.target==SIM and s.body in ROOTS and s.file==ROOTS[s.body] and 'boss_inventory' in s.place}
    checked=approved()
    require(len(scope)==44 and scope==checked.keys(),'five-body inventory pending drift')
    require(Counter(s.mode for s in scope)=={'borrow':22,'borrow-mut':10,'read':5,'write':3,'rmw':4},'queue modes')
    require(Counter(p.group for p in checked.values())=={'getter':15,'scalar':11,'choice-input':5,'length':2,
            'append':2,'slot-conditional':7,'transfer-excluded':2},'inventory partition')
    links={}
    output=['\t'.join(('target','file','body','line','column','expanded','mode','place','call','normal/test',
                     'group','row','direction','read_leaf','write_leaf','guard','evidence','owner','links','routes'))]
    for s in sorted(scope):
        p=checked[s]
        require(sites.get(s)==profiles|{x.lower() for x in profiles},f'cfg drift {s.body}:{s.line}')
        require(pending[s]==('mask-only' if p.group in ('scalar','transfer-excluded') else s.mode),
                f'pending reason drift {s}')
        if p.group=='transfer-excluded':
            lease=[row for row in helpers if row['scope']=='transfer' and row['evidence']=='hir'
                and row['source']==s.file and (int(row['line']),int(row['column']))==(s.line,s.column)
                and row['lane']==s.place and row['via_or_lease']=='authoritative:210>1518']
            require(len(lease)==1,'existing vector lease drift')
            claim=route=owner='-'
        else:
            owner=OWNER
            if p.group=='scalar':
                candidates=[m for m in masks if (m['phase'],m['resource'],m['dataset'],m['direction'],m['source'],m['status'])
                     ==(PER,'bi',OWNER,p.direction,s.file,'present') and
                     f'{s.line}:{s.column}={s.place}' in m['positions'].split()]
                require(len(candidates)==1,'scalar position/mask drift')
            phase={SKILL:PER,MEDITATE:MED,PENDING:LEV,HANDLE:LEV,APPLY:LEV}[s.body]
            # :60 is only the automatic relic branch. Do not attribute weapon
            # upgrades or evolutions to a generator that cannot emit them.
            automatic=('321:65>coop:72:62>boss_ai:500:55' if s.line in (694,717,734,736)
                       else '321:65>(coop:60:63 | coop:72:62>boss_ai:500:55)')
            tail={SKILL:'331:88',MEDITATE:'330:96',PENDING:'321:65',
                  HANDLE:'321:65>coop:72:62',APPLY:automatic}[s.body]
            route='tick:150:67>coop:'+tail
            pair=exact_masks(phases[phase],'bi',p.direction)
            require(pair is not None and OWNER in phases[phase]['resources'],'bi@now direction or edition')
            claim=phase+':R='+pair[0]+',W='+pair[1]
            links[s]={(phase,OWNER)}
            if s.body==APPLY:
                pair=[]
                for code,key in [('R','reads'),('W','writes')]:
                    if code in p.direction:
                        require(phases[CMD][key].count(P7)==1,'command inventory mask')
                        pair.append(P7)
                    else:
                        pair.append('-')
                claim+=';'+CMD+':R='+pair[0]+',W='+pair[1]
                links[s].add((CMD,OWNER))
                route+=';authority:111>117:17>coop:95,99-100?selected>114:85'
        output.append('\t'.join(map(str,(*s,'64/64',*p[:1],p.row,*p[1:-1],owner,claim,route))))
    require(len(links)==42 and sum(map(len,links.values()))==53,'inventory coverage')
    return '\n'.join(output)+'\n',links
