"""S01.3 exact FIFO tail writes: fourteen P1 skills, plus one scoped Acid movement."""
import csv
import json
from dataclasses import dataclass
from collections.abc import Mapping
from hashlib import sha256
from io import StringIO

KIND = "damage_fifo_push"
NAME = "world-damage-fifo-push.tsv"
SIM = "anti_vs_sim"
PHASE = "P1.skills.personal"
DATASET = "sim.combat.damage_fifo"
MASK = "fifo@queued"
CALL = "std::vec::Vec::<T, A>::push"
SKILLS = "src/ecs/systems/skills.rs"
COUNTRY = {"x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"}
KEYS_SHA = "435aeb4a66a6144ee2fe304d18c3e82b739480008d656f9a0596ff85d055fc95"
ALL = frozenset(f"{n}{i:02}" for n in ("N", "n") for i in range(64))
REFS = tuple("src/ecs/systems/skills.rs:"+str(i) for i in (1313,1317,1327,1329,1330))
EPOCH = "ordinary authority tick pause/finished veto; after that tick's Decisions and selected actor's prior alive guard and meditation; before optional slot0 structures and post-effects"
NO_SCOPE = "no P7, separate status/HP/death/kill owner writes, reads/masks beyond append, drain, compaction, consumer or evidence of runtime occurrence"
ROLE = frozenset({(PHASE,DATASET)})
_TOKEN = object()
MOVE_SOURCE = "src/ecs/systems/movement.rs"
MOVE_BODY = "ecs::systems::movement::update_movement_with_presentation"
MOVE_KEY = (SIM, MOVE_SOURCE, MOVE_BODY, 394, 23, False, "borrow-mut", "damage_queue", CALL)
MOVE_PHASE = "P1.move.pools"
MOVE_ROLE = frozenset({(MOVE_PHASE, DATASET)})
MOVE_PHASE_SHA = "1c5f0f79cee4113b2040a57551feb81cab88faebd19afc026187047c287e73aa"
MOVE_SPANS = (
    (MOVE_SOURCE, 370, 405, "f84b34b2183ee22cf37f9fdee279afaa7d4c382ab47fa750ce71d5b9dac988f5"),
    ("src/ecs/systems/coop.rs", 415, 428, "0dcbe4862f2dbe49d47eb733e8179fe0cf0a6f310ef05729b56e2ce363c2ecdc"),
    ("src/ecs/systems/tick.rs", 149, 157, "684c2e192f1c67fc06402dc4675647cc4a4a9765eda890f0960d5c4567a65b24"),
)
MOVE_REPORT = (
    "World.damage_queue Vec<DamagePacket>::push tail mob",
    "Acid pool (non-Director)",
    "ordinary authority tick after Skills; Movement before cooperative environment, observed MovementDone and Combat FIFO",
    "after age and non-Director check; visited candidate has a position with distance_squared < radius^2; poison immunity and corrosion do not gate this append",
    "no P7; no additional pool, mob ID, status, armor, HP or attribution credit; no drain, compaction, consumer or runtime occurrence",
)

def need(ok, message):
    if not ok:
        raise ValueError(message)

def h(b):
    return sha256(b).hexdigest()

def j(x):
    return json.dumps(x,sort_keys=True,ensure_ascii=True,separators=(",",":")).encode()

def sources(root):
    root=root.resolve(strict=True)
    picked = {}
    for n in SOURCE_PINS:
        p = root / n
        need(p.is_file() and p.resolve(strict=True)==p and not p.is_symlink()
             and p.is_relative_to(root / "src"), "noncanonical FIFO evidence source")
        picked[n] = p.read_bytes()
    return picked

def source_check(blobs):
    need(set(blobs)==set(SOURCE_PINS), "wrong FIFO source set")
    src={}
    for n, b in blobs.items():
        need(h(b) in SOURCE_PINS[n] and h(b.replace(b"\r\n",b"\n"))==SOURCE_PINS[n][1], "stale exact FIFO source/slot/queue/order/branch pin "+n)
        src[n]=b.decode().splitlines()
    for n, fits in SOURCE_LINES.items():
        for l, expected in fits.items():
            need(src[n][l-1].strip()==expected, "wrong exact FIFO source branch or ordered issuer")
    for key, detail in PROPOSAL.items():
        l=key[3]
        a, g, target, end, packet, _variant, _why=detail
        code=src[SKILLS]
        need(code[a-1].strip()==ANCHOR_ARMS[a] and code[g-1].strip()==ANCHOR_GUARDS[g]
             and tuple(x.strip() for x in code[l-1:end])==packet
             and packet[0]=="world.damage_queue.push(DamagePacket::"+target+"("
             and packet[-1]==").with_owner(owner_boss_id));",
             "wrong selected FIFO root, per-weapon slot, guard or packet")
    need(set(PROPOSAL)=={k for k,v in BOUNDARY.items() if v[0]=="CANDIDATE"}, "held or prior FIFO terminal promoted")
    for srcname, first, last, digest in MOVE_SPANS:
        need(h(("\n".join(src[srcname][first-1:last])+"\n").encode())==digest,
             "different exact Acid movement guard, packet or issuer span")
    return src


def phase_check(registry, phases, resources, owners, data):
    zz=[p for p in registry["systems"] if p["id"]==PHASE]
    rr=[p for p in registry["authority_resources"] if p["id"]=="fifo"]
    join=[x["systems"] for x in registry["dataset_system_join"] if x["dataset"]==DATASET]
    ds=[x for x in data["datasets"] if x["id"]==DATASET]
    need(owners.get("damage_queue")==DATASET and len(rr)==1 and rr[0]==resources.get("fifo")==RESOURCE, "wrong FIFO World owner or packet field")
    need(len(zz)==len(join)==len(ds)==1 and zz[0]==phases.get(PHASE) and zz[0]["resources"].count(DATASET)==1 and join[0].count(PHASE)==1,
         "missing exact reciprocal FIFO phase/dataset")
    need(zz[0]["writes"].count(MASK)==1, "missing exact FIFO W fifo@queued")
    need(h(j(zz[0]))==PHASE_SHA and set(REFS)<set(zz[0]["source_refs"]) and h(j(ds[0]))==DATA_SHA, "FIFO phase/epoch/old source refs or exact resource declaration drift")

def move_phase_check(registry, phases, resources, owners, data):
    mp = [p for p in registry["systems"] if p["id"]==MOVE_PHASE]
    reverse = [r["systems"] for r in registry["dataset_system_join"] if r["dataset"]==DATASET]
    dataset = [d for d in data["datasets"] if d["id"]==DATASET]
    need(len(mp)==len(reverse)==len(dataset)==1 and mp[0]==phases.get(MOVE_PHASE)
         and mp[0]["resources"].count(DATASET)==reverse[0].count(MOVE_PHASE)==1,
         "missing exact reciprocal Acid movement FIFO phase/dataset")
    need(owners.get("damage_queue")==DATASET and resources.get("fifo")==RESOURCE
         and h(j(dataset[0]))==DATA_SHA and mp[0]["writes"].count(MASK)==1
         and not any(mask.startswith("fifo@") for mask in mp[0]["reads"]),
         "wrong Acid movement W-only resource/mask")
    before = {"path":MOVE_SOURCE, "line":394, "token":"damage_queue.push", "role":"Movement/appends after Skills"}
    need(mp[0]["source_refs"].count(MOVE_SOURCE+":394")==1 and dataset[0]["writers"].count(before)==1
         and h(j(mp[0]))==MOVE_PHASE_SHA, "wrong exact Acid movement phase, order or writer anchor")


def unit_check(units,tags):
    triples = {u["key"]["triple"] for u in units}
    need(len(triples)==1 and triples<=COUNTRY and tags.get("dev-stock-000")=="N00", "wrong FIFO native target or profile")
    ns=[u for u in units if u["key"]["target"]==SIM and u["key"]["package"]==SIM and u["key"]["kind"]=="lib" and u["key"]["test"] is False]
    need(len(ns)==64 and {tags.get(u["profile"]) for u in ns}=={f"N{i:02}" for i in range(64)},
         "missing FIFO normal SIM profile")
    ts=[u for u in units if u["key"]["target"]==SIM and u["key"]["package"]==SIM and u["key"]["kind"]=="lib" and u["key"]["test"] is True]
    need(len(ts)==64 and {tags.get(u["profile"]) for u in ts}=={f"N{i:02}" for i in range(64)},
         "missing exact FIFO compiled test SIM profile")
    one=[u for u in ns if u["profile"]=="dev-stock-000"]
    need(len(one)==1 and one[0]["key"]["features"]==[] and one[0]["key"]["debug_assertions"] is True,
         "wrong ordinary stock FIFO SIM cfg")

def typed(s):
    return tuple(getattr(s,n) for n in ("target","file","body","line","column","expanded","mode","place","call"))

def eligible_universe(sites):
    found={}
    for s, ts in sites.items():
        k=typed(s)
        if k[6]!="borrow-mut" or k[7] not in ("damage_queue","~damage_queue") or k[8]!=CALL or not any(t.startswith("N") for t in ts):
            continue
        need(k not in found,"duplicate real FIFO typed key")
        need(k in BOUNDARY and frozenset(ts)==BOUNDARY[k][1],"unexpected FIFO typed site or exact paired profile membership")
        found[k]=s
    need(set(found)==set(BOUNDARY) and len(found)==20, "not exact paired FIFO 20")
    normalized="".join(sorted("\t".join((*map(str,k),",".join(sorted(sites[s]))))+"\n" for k,s in found.items())).encode()
    need(h(normalized)==KEYS_SHA, "exact normalized FIFO keys changed")
    return found

def issuers(sites):
    got=set()
    for s, tags in sites.items():
        k=typed(s)
        identity=(k[0],k[1],k[3],k[4],k[8])
        if identity in EDGES:
            want, cfg=EDGES[identity]
            need(identity not in got and want==k and cfg==frozenset(tags), "stale, duplicate or foreign exact FIFO issuer/profile")
            got.add(identity)
    need(got==set(EDGES), "missing FIFO authority/qualification edge")

def require_binding(s,pairs,tags):
    k=typed(s)
    need(k in BINDINGS and pairs==BINDINGS[k] and frozenset(tags)==ALL, "unapproved FIFO kind/phase/mask/cfg/old or HOLD terminal")

@dataclass(frozen=True)
class Bound(Mapping):
    issuer: object
    members: tuple

    def __post_init__(self):
        need(self.issuer is _TOKEN and len(self.members)==15 and {typed(k) for k in self.members}==set(BINDINGS),
             "non-authenticated exact FIFO group")

    def __iter__(self): return iter(self.members)
    def __len__(self): return len(self.members)
    def __getitem__(self,k):
        if k not in self.members: raise KeyError(k)
        return BINDINGS[typed(k)]


def _bound(sites):
    picked=tuple(s for s in sites if typed(s) in BINDINGS)
    for s in picked: require_binding(s,BINDINGS[typed(s)],sites[s])
    return Bound(_TOKEN,picked)

def require_group(b,sites):
    need(type(b) is Bound and b.issuer is _TOKEN and dict(b)==BINDINGS, "non-authenticated exact FIFO group")
    for s in b: require_binding(s,b[s],sites[s])

def anti_join(found,pending,linked,previous,diagnostics):
    need({"health_heal_group","personal_skills","world_support_init","diagnostics"}<=set(previous)
         and KIND not in previous, "missing earlier Health/personal/initializer proofs or duplicate FIFO resolver")
    need(h(diagnostics)==DIAGNOSTICS, "earlier diagnostic review drift")
    for k,s in found.items():
        state,_=BOUNDARY[k]
        need(not linked.get(s) and all(s not in bb for bb in previous.values()), "FIFO overlaps prior consumed evidence")
        if state=="CANDIDATE":
            need(pending.get(s)=="borrow-mut","FIFO candidate no longer pure pending borrow-mut")
        else:
            need(pending.get(s) in ("borrow-mut","mask-only"), "old registered or HOLD FIFO state changed")
        need((k in PROPOSAL)==(state=="CANDIDATE"),"old :1317 or HOLD FIFO row promoted")

def move_anti_join(found,pending,linked,previous):
    # Keep the earlier 20-row universe and its prior scoped HOLD byte-for-byte.
    # Only this named shadow HOLD may acquire the separate Movement role.
    s=found[MOVE_KEY]
    need(BOUNDARY[MOVE_KEY]==("HOLD", ALL) and MOVE_KEY not in PROPOSAL
         and pending.get(s)=="borrow-mut" and not linked.get(s)
         and all(s not in prior for prior in previous.values()),
         "Acid movement FIFO is not an independent pure pending tail append")


def render():
    o=StringIO(newline="")
    w=csv.writer(o,delimiter="\t",lineterminator="\n")
    w.writerow(("target","source","body","line","column","expanded","mode","place","callee","direction","phase","dataset",
                "mask","physical","weapon_branch","same_source_epoch","control","exclusions"))
    w.writerow((*MOVE_KEY,"W",MOVE_PHASE,DATASET,MASK,*MOVE_REPORT))
    for k,d in sorted(PROPOSAL.items()):
        _arm,_guard,target,_end,_packet,weapon,guard=d
        w.writerow((*k,"W",PHASE,DATASET,MASK,"World.damage_queue Vec<DamagePacket>::push tail "+target,
                    weapon,EPOCH,guard,NO_SCOPE))
    return o.getvalue()

def resolve(*,sites,pending,units,tags,phases,resources,owners,data,registry,linked,previous,diagnostics,blobs,approved):
    unit_check(units,tags)
    source_check(blobs)
    phase_check(registry,phases,resources,owners,data)
    move_phase_check(registry,phases,resources,owners,data)
    found=eligible_universe(sites)
    issuers(sites)
    anti_join(found,pending,linked,previous,diagnostics)
    move_anti_join(found,pending,linked,previous)
    txt=render()
    need(txt.encode()==approved, "exact sealed FIFO sidecar differs")
    bound=_bound(sites)
    require_group(bound,sites)
    return txt,bound

SOURCE_PINS = {'src/ecs/components/combat.rs': ('48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4',
                                  'c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2'),
 'src/ecs/observer/effect_probe.rs': ('44cc9c6c64f7db17ce3c5282ce15b3142cf2d4e019753e82fff51dac39c7a426',
                                      '44cc9c6c64f7db17ce3c5282ce15b3142cf2d4e019753e82fff51dac39c7a426'),
 'src/ecs/systems/coop.rs': ('f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53',
                             'f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7'),
 'src/ecs/systems/movement.rs': ('4abdb73b29f1c024dcd2493a8d417ab12a9435f8968127003b44f35f698fe8ce',
                                 '81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38'),
 'src/ecs/systems/skills.rs': ('1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64',
                               'b2f4ecac7c042248c8e134be161873a5b80d941fdf3ad9c208c020764af9ca9b'),
 'src/ecs/systems/tick.rs': ('541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18',
                             '3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618'),
 'src/ecs/world.rs': ('2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff',
                      'd0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8')}
SOURCE_LINES = {'src/ecs/components/combat.rs': {100: 'pub struct DamagePacket {',
                                  102: 'pub owner_boss_id: Option<u8>,',
                                  103: 'pub target: DamageTarget,',
                                  129: 'pub fn mob(',
                                  140: 'target: DamageTarget::Mob { index, id },',
                                  148: 'pub fn structure(',
                                  158: 'target: DamageTarget::Structure { id },',
                                  166: 'pub fn with_owner(mut self, owner_boss_id: Option<u8>) -> Self {',
                                  167: 'self.owner_boss_id = owner_boss_id;'},
 'src/ecs/observer/effect_probe.rs': {17: 'let mut world = World::seeded(90, true);',
                                      23: 'world.damage_queue.push(DamagePacket::mob(None, 0, 333, 9.0, '
                                          'DamageType::True, 0.0).with_owner(Some(1)));'},
 'src/ecs/systems/coop.rs': {320: 'for actor in 0..world.bosses.len() {',
                             321: 'apply_pending_level_ups_with_presentation(presentation, world, actor);',
                             329: 'if world.bosses.boss_health[actor].is_alive() {',
                             330: 'crate::ecs::systems::meditation::update_meditation_with_presentation(presentation, '
                                  'world, actor, dt);',
                             331: 'crate::ecs::systems::skills::update_skills_with_presentation(presentation, '
                                  'world, actor, dt);',
                             332: '}',
                             333: 'if actor == 0 {',
                             334: 'crate::ecs::systems::skills::update_world_structures_with_presentation(presentation, '
                                  'world, dt);'},
 'src/ecs/systems/movement.rs': {394: 'world.damage_queue.push(DamagePacket::mob(',
                                 401: ').with_owner(pools.owner_boss_id[slot]));'},
 'src/ecs/systems/skills.rs': {13: 'mobs.positions().get(slot).copied().filter(|pos| '
                                   'pos.distance_squared(center) < radius_sq)',
                               174: 'let owner = world.bosses.id[actor];',
                               175: 'let owner_boss_id = Some(owner);',
                               210: 'let mut weapons = std::mem::take(&mut '
                                    'world.bosses.boss_inventory[actor].weapons);',
                               213: 'for weapon in &mut weapons {',
                               214: 'weapon.cooldown_timer -= dt;',
                               215: 'if weapon.cooldown_timer <= 0.0 {',
                               222: 'match weapon.kind {',
                               1313: 'let start = world.damage_queue.len();',
                               1317: 'world.damage_queue.push(DamagePacket::mob(',
                               1327: 'let end = world.damage_queue.len();',
                               1328: 'if start < end {',
                               1329: 'world.scratch.damage_drains.push(QueuedDamageDrain {',
                               1474: '&& (!evolved || world.mobs.visible().health()[idx].is_alive())',
                               1518: 'world.bosses.boss_inventory[actor].weapons = weapons;',
                               1527: 'if death_ray_fire {',
                               1549: 'let damage_queue = &mut world.damage_queue;',
                               1566: 'world.spatial_grid.query_segment_thick(boss_pos, beam_end, 188.0, '
                                     'try_mob);',
                               1569: 'try_mob(mob_idx);',
                               1594: 'if has_solar_relic {'},
 'src/ecs/systems/tick.rs': {87: 'if world.is_network_paused || match_finished(world) {',
                             90: 'Some(world.run_authoritative(|world| advance_tick(presentation, world, '
                                 'boss_input, director_decision,',
                             98: 'if world.is_network_paused || match_finished(world) { return None; }',
                             101: 'advance_tick(&mut NoPresentation, world, None, |_, _| {}, Some(observer))',
                             150: 'coop::update_all_boss_effects_with_presentation(presentation, world, dt);',
                             153: 'if let Some(obs) = observer.as_deref_mut() { obs.active(world, '
                                  'Barrier::SkillsDone); }'},
 'src/ecs/world.rs': {454: 'pub(in crate::ecs) damage_queue: Vec<DamagePacket>,',
                      647: 'pub fn run_authoritative<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {',
                      648: 'let (result, updated) = with_game_rng(self.simulation_rng, || run(self));'}}
PROPOSAL = {
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 261, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        252, 256, 'mob', 268,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'mob.id,', 'effective_damage,', 'DamageType::Fire,', 'armor_pen,', ').with_owner(owner_boss_id));'),
        'FireAura', 'visited near candidate and radial_position succeeds; nonimmune test only decorates burn; append even when status blocked',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 276, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        252, 275, 'structure', 282,
        ('world.damage_queue.push(DamagePacket::structure(', 'Some(0),', 'structures.id[slot],', 'effective_damage * 0.8,', 'DamageType::Fire,', 'armor_pen,', ').with_owner(owner_boss_id));'),
        'FireAura', 'all packed structure positions in their iteration order; squared radius-plus-structure-radius strict overlap; no alive/type filter',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 300, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        290, 294, 'mob', 307,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'mob.id,', 'percent_dmg,', 'DamageType::Fire,', 'armor_pen + 0.25,', ').with_owner(owner_boss_id));'),
        'NetherBlaze', 'visited near candidate within 175 radius; max-health term only operand; nonimmune test governs burn, not append',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 316, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        290, 315, 'structure', 322,
        ('world.damage_queue.push(DamagePacket::structure(', 'Some(0),', 'structures.id[slot],', 'effective_damage * 1.3,', 'DamageType::Fire,', 'armor_pen + 0.25,', ').with_owner(owner_boss_id));'),
        'NetherBlaze', 'packed structure overlap < (175+radius)^2; follows mob loop; packet amount effective_damage*1.3 only',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 412, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        403, 407, 'mob', 419,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'mob.id,', 'effective_damage,', 'DamageType::Ice,', 'armor_pen,', ').with_owner(owner_boss_id));'),
        'BlizzardStorm', 'visited near candidate within 220 radius; nonimmune test governs freeze, not append',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 428, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        403, 427, 'structure', 434,
        ('world.damage_queue.push(DamagePacket::structure(', 'Some(0),', 'structures.id[slot],', 'effective_damage,', 'DamageType::Ice,', 'armor_pen,', ').with_owner(owner_boss_id));'),
        'BlizzardStorm', 'packed structure overlap < (220+radius)^2, after mob loop; no direct status',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 633, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        620, 630, 'mob', 640,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'mob.id,', 'effective_damage,', 'DamageType::True,', '1.0,', ').with_owner(owner_boss_id));'),
        'ThunderstormWrath', 'each of six actual strike iterations: spatial near, then strict 120^2 position; repeat targets across strikes not deduplicated',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 997, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        987, 991, 'mob', 1004,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'mob.id,', 'effective_damage,', 'DamageType::Holy,', 'armor_pen + 0.35,', ').with_owner(owner_boss_id));'),
        'DivineBell', '240-radius radial_position Some; knockback-immunity blocks prior knockback only, not append',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1016, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1011, 1015, 'mob', 1023,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'world.mobs.visible().ids()[idx],', 'effective_damage,', 'DamageType::Holy,', 'armor_pen + 0.60,', ').with_owner(owner_boss_id));'),
        'CathedralAura', '340-radius radial_position Some on visited candidates; no additional live-mob predicate',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1400, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1390, 1399, 'mob', 1407,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'world.mobs.visible().ids()[idx],', 'effective_damage,', 'DamageType::True,', '1.0,', ').with_owner(owner_boss_id));'),
        'AbyssalBeam', 'per 1+bonus+extra beams and resolved target/fallback; visited near candidate with strict beam_rad squared',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1413, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1390, 1412, 'structure', 1419,
        ('world.damage_queue.push(DamagePacket::structure(', 'Some(0),', 'structures.id[slot],', 'effective_damage * 1.5,', 'DamageType::True,', '1.0,', ').with_owner(owner_boss_id));'),
        'AbyssalBeam', 'per beam after mob loop; packed overlap with beam_rad+radius, no alive/faction check',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1437, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1427, 1436, 'mob', 1444,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0),', 'idx,', 'world.mobs.visible().ids()[idx],', 'effective_damage * 1.5,', 'DamageType::True,', '1.0,', ').with_owner(owner_boss_id));'),
        'ApocalypseCascade', 'per 5+bonus+extra strikes at strike_pt; visited near candidate with strict beam_rad squared',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1450, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1427, 1449, 'structure', 1456,
        ('world.damage_queue.push(DamagePacket::structure(', 'Some(0),', 'structures.id[slot],', 'effective_damage * 2.0,', 'DamageType::True,', '1.0,', ').with_owner(owner_boss_id));'),
        'ApocalypseCascade', 'per strike after mob loop; packed overlap with beam_rad+radius, no alive/faction check',
    ),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1479, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): (
        1464, 1473, 'mob', 1481,
        ('world.damage_queue.push(DamagePacket::mob(', 'Some(0), idx, mob.id, damage, kind, penetration,', ').with_owner(owner_boss_id));'),
        'ChronoStasis | InfiniteDilation', 'strict radial check; only evolved variant additionally requires living target; damage/current calculation and prior freeze do not add HP-write authority',
    ),
}
BINDINGS = {**dict.fromkeys(PROPOSAL, ROLE), MOVE_KEY: MOVE_ROLE}
ANCHOR_ARMS = {252: 'WeaponType::FireAura => {',
 290: 'WeaponType::NetherBlaze => {',
 403: 'WeaponType::BlizzardStorm => {',
 620: 'WeaponType::ThunderstormWrath => {',
 987: 'WeaponType::DivineBell => {',
 1011: 'WeaponType::CathedralAura => {',
 1390: 'WeaponType::AbyssalBeam => {',
 1427: 'WeaponType::ApocalypseCascade => {',
 1464: 'WeaponType::ChronoStasis | WeaponType::InfiniteDilation => {'}
ANCHOR_GUARDS = {256: 'if radial_position(world.mobs.visible(), idx, boss_pos, aura_radius * aura_radius).is_some() {',
 275: 'if pos.distance_squared(boss_pos) < (aura_radius + structures.radius[slot]).powi(2) {',
 294: 'if radial_position(world.mobs.visible(), idx, boss_pos, aura_radius * aura_radius).is_some() {',
 315: 'if pos.distance_squared(boss_pos) < (aura_radius + structures.radius[slot]).powi(2) {',
 407: 'if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some() {',
 427: 'if pos.distance_squared(boss_pos) < (radius + structures.radius[slot]).powi(2) {',
 630: 'if radial_position(world.mobs.visible(), idx, strike_pos, 120.0 * 120.0).is_some() {',
 991: 'if let Some(pos) = radial_position(world.mobs.visible(), idx, boss_pos, radius * radius) {',
 1015: 'if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some() {',
 1399: 'if radial_position(world.mobs.visible(), idx, target, beam_rad * beam_rad).is_some() {',
 1412: 'if pos.distance_squared(target) < (structures.radius[slot] + beam_rad).powi(2) {',
 1436: 'if radial_position(world.mobs.visible(), idx, strike_pt, beam_rad * beam_rad).is_some() {',
 1449: 'if pos.distance_squared(strike_pt) < (structures.radius[slot] + beam_rad).powi(2) {',
 1473: 'if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some()'}
BOUNDARY = {
    ('anti_vs_sim', 'src/ecs/observer/effect_probe.rs', 'ecs::observer::effect_probe::fixture', 23, 11, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('HOLD', frozenset('N04,N05,N06,N07,N28,N29,N30,N31,N36,N37,N38,N39,N60,N61,N62,N63,n04,n05,n06,n07,n28,n29,n30,n31,n36,n37,n38,n39,n60,n61,n62,n63'.split(","))),
    ('anti_vs_sim', 'src/ecs/systems/movement.rs', 'ecs::systems::movement::update_movement_with_presentation', 394, 23, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('HOLD', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 261, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 276, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 300, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 316, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 412, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 428, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 633, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 997, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1016, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1317, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('PRIOR_REGISTERED_NO_REPEAT', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1400, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1413, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1437, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1450, 39, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1479, 35, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('CANDIDATE', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1577, 17, False, 'borrow-mut', '~damage_queue', 'std::vec::Vec::<T, A>::push'): ('HOLD', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation', 1599, 23, False, 'borrow-mut', 'damage_queue', 'std::vec::Vec::<T, A>::push'): ('HOLD', ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills_with_presentation::{closure#3}', 1555, 17, False, 'borrow-mut', '~damage_queue', 'std::vec::Vec::<T, A>::push'): ('HOLD', ALL),
}
EDGES = {
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 316, 68, 'ecs::systems::coop::update_all_boss_effects_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects', 316, 68, False, 'borrow-mut', '*', 'ecs::systems::coop::update_all_boss_effects_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 331, 88, 'ecs::systems::skills::update_skills_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_all_boss_effects_with_presentation', 331, 88, False, 'borrow-mut', '*', 'ecs::systems::skills::update_skills_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 422, 84, 'ecs::systems::movement::update_movement_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_post_effects_tick_inner', 422, 84, False, 'borrow-mut', '*', 'ecs::systems::movement::update_movement_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/movement.rs', 157, 60, 'ecs::systems::movement::update_movement_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/movement.rs', 'ecs::systems::movement::update_movement', 157, 60, False, 'borrow-mut', '*', 'ecs::systems::movement::update_movement_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/skills.rs', 161, 58, 'ecs::systems::skills::update_skills_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/skills.rs', 'ecs::systems::skills::update_skills', 161, 58, False, 'borrow-mut', '*', 'ecs::systems::skills::update_skills_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/tick.rs', 90, 69, 'ecs::systems::tick::advance_tick'): (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_with_presentation::{closure#0}', 90, 69, False, 'borrow-mut', '*', 'ecs::systems::tick::advance_tick'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/tick.rs', 101, 43, 'ecs::systems::tick::advance_tick'): (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_observed::{closure#0}', 101, 43, False, 'borrow-mut', '*', 'ecs::systems::tick::advance_tick'), frozenset('N04,N05,N06,N07,N28,N29,N30,N31,N36,N37,N38,N39,N60,N61,N62,N63,n04,n05,n06,n07,n28,n29,n30,n31,n36,n37,n38,n39,n60,n61,n62,n63'.split(","))),
    ('anti_vs_sim', 'src/ecs/systems/tick.rs', 150, 67, 'ecs::systems::coop::update_all_boss_effects_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 150, 67, False, 'borrow-mut', '*', 'ecs::systems::coop::update_all_boss_effects_with_presentation'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/tick.rs', 154, 56, 'ecs::systems::coop::update_post_effects_tick_inner'): (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 154, 56, False, 'borrow-mut', '*', 'ecs::systems::coop::update_post_effects_tick_inner'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 423, 34, 'ecs::systems::coop::update_coop_boss_environment'): (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_post_effects_tick_inner', 423, 34, False, 'borrow-mut', '*', 'ecs::systems::coop::update_coop_boss_environment'), ALL),
    ('anti_vs_sim', 'src/ecs/systems/coop.rs', 428, 60, 'ecs::systems::coop::update_all_boss_combat_with_presentation'): (('anti_vs_sim', 'src/ecs/systems/coop.rs', 'ecs::systems::coop::update_post_effects_tick_inner', 428, 60, False, 'borrow-mut', '*', 'ecs::systems::coop::update_all_boss_combat_with_presentation'), ALL),
}
RESOURCE = {'dataset': 'sim.combat.damage_fifo',
 'id': 'fifo',
 'line': 454,
 'owner': 'World',
 'source': 'src/ecs/world.rs',
 'storage': 'authority/derived/compound as declared',
 'type': 'damage_queue:Vec<DamagePacket>'}
PHASE_SHA = '689679933c50d5a221d9a087f6b48f3262c5178a005d08d5a2e109b2eab49fab'
DATA_SHA = '5a3288aacbe4c8d518a34726d85fad7ef703fcc4f800c2d09bfc5a8e044c9ce6'
DIAGNOSTICS = '7a8f401e95eeafee8c2c33318f657f25ef68377c0ef651fde7c7b7f52518ccc1'
