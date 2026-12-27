"""S01.3 scoped Director proposed-proof adapter, never an automatic phase grant."""
import hashlib, json, tomllib
from collections import defaultdict
from typing import NamedTuple
SIM='anti_vs_sim'; APP='Anti_VS'
SRC='src/ai/sensors.rs'; BODY='ai::sensors::extract_director_observations'
MAIN='src/main.rs'; RNG='src/core/random.rs'; HP='src/ecs/components/combat.rs'
TICK='src/ecs/systems/tick.rs'; WORLD='src/ecs/world.rs'; TABLE='src/ecs/table.rs'; BOSS='src/ecs/bosses.rs'
UP='src/ecs/systems/director.rs'; INV='src/ecs/components/inventory.rs'; TIME='src/core/time.rs'; FLOW='src/ai/simulation.rs'
PRE='P6.AI1.director_'; F,E,G=(PRE+p for p in ('focus','economy','strategy'))
ROSTER='kernel.boss.roster'; INVENTORY='kernel.boss.inventory'; CLOCK='kernel.core.time-and-random'
HOLD=frozenset((n,13) for n in (1190,1191,1192))
FOCUS=frozenset((n,13) for n in (1162,1163,1164))
HIST_CATALOGUE='f01895c24e2ddf4c8933b7b62e5570e39b2ccdce7ddf9d17046668d58efa2843'
HIST_CANDIDATE='a8679b9221d658fc13370dad6f2210dd78b033d9d17c6c863a80575f1d529c21'
BASE_REG='c2f74c62bff77bb283e7a886167e9c71c8f03e2d808d07a8074b4d11348b75f2'
PINS={
  "src/ai/sensors.rs": "97db0661e83f060d9d54e7a85a3c8d3520a77e8ca660b8833568be181731ace4",
  "src/ai/simulation.rs": "46cb0191d27acf46ed3657100d110eaee484c220741ee4e90c32351100167c8f",
  "src/core/time.rs": "e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b",
  "src/ecs/bosses.rs": "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
  "src/ecs/components/inventory.rs": "3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e",
  "src/ecs/systems/tick.rs": "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
  "src/ecs/table.rs": "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
  "src/ecs/world.rs": "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
  "src/ecs/systems/director.rs": "bac2afd5c8cf7a02a9b77946e5ae112681a7c384ab941d12c7872bdf805d5213",
  "src/ecs/components/combat.rs": "c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
  "src/main.rs": "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
  "src/core/random.rs": "2f124435beafa4bf455ae5a42c33fbbb8264cabfd56741265f5e81b43314efcf"
}
SCOPES={
  "P6.AI1.director_focus": "Ordinary due callback, current immutable slot-0 BossInventory only if primary alive (:1162-64 level/current_xp/xp_to_next_level -> obs 8/11/12/13); no other-player attribution or all-dead fallback grant.",
  "P6.AI1.director_economy": "Ordinary due callback, current World.match_rules by value at :1359 (cap_ticks -> seconds -> obs 47); not game_time, boss interval or RNG state.",
  "P6.AI1.director_strategy": "Ordinary due callback, primary slot 0 even for other living focus; inventory.damage_stats melee/ranged/hazard recent (:1562-64 -> 117), totals (:1593-95 -> 125); still_time then damage_taken_timer only if still_time >= 2 (:1569 -> 114); two poison_dps expressions (:1598 -> 126)."
}
STRATEGY_EPOCH="current economy/geometry with borrowed grid, no proof freshness semantics beyond source; primary slot 0 copied scalars and same-row borrowed damage_stats in this immutable extraction before policy"
FINGERPRINTS={tuple(k.split('|')):v for k,v in {
  "Anti_VS|src/main.rs|step_runtime_world_tick_with_presentation": "7d99b34b5752a7869946c6f11d3548387825e088b8e486912ee71ae99f19e2ef",
  "Anti_VS|src/main.rs|step_runtime_world_tick_with_presentation::{closure#0}": "f0fbf09a2d6e9ba736dcea4d8952a358a2f3335b85af0fe2f1b120b66b3b9dbf",
  "anti_vs_sim|src/ai/sensors.rs|ai::sensors::extract_director_observations": "615253065aa384741644515108b5b4df8f4b8f0159bc79251a7756e8bbff4c34",
  "anti_vs_sim|src/ai/simulation.rs|ai::simulation::run_director_decision": "2263589cff6a88d97e91747d9077b38021cf8bd29b711456d646082625a0a71a",
  "anti_vs_sim|src/ai/simulation.rs|ai::simulation::run_headless_simulation_inner": "df533123251c29cfe63c5afebacff20abd34271a28c69204de5f4d39f4ae0bc0",
  "anti_vs_sim|src/ai/simulation.rs|ai::simulation::run_headless_simulation_inner::{closure#0}": "7aaab803b0b8b3583cb1cabe1788f6b1137879c29120ee6d9ea21e3fa8010e55",
  "anti_vs_sim|src/ai/simulation.rs|ai::simulation::update_director_policy_with_presentation": "4a8750ec0f40780eff1cf7cc7958dc788afa427ac39b20dd9b5b932827118b7d",
  "anti_vs_sim|src/ecs/systems/director.rs|ecs::systems::director::update_director": "83053088c73e8d23e522819463d2c39fb965d763e5a7dafb5eedf0aa2c6434c9",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::advance_tick": "29cbf0c94d0ab5cf04a7d62cb9f7bc74027f92b34fc92858f5826c74b0483ea2",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::match_finished": "86d9db1f01de91c77b4cd9d735f6d708ce5700980cad7f3ff262c13e3e66fa61",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::step_match": "b9acccc3aa7b0f85265de21b454452edec430a9678372bd3971944032fcaf535",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::step_match::{closure#0}": "fccd7b787caf883c2859b0fbd46b743bfb85a540d522ede89024f0ab073cb9f8",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::step_match_with_presentation": "67d4614c6c36f0de74aee317e7759fb368054c6f3f00f6a9e0a5d3b34642888f",
  "anti_vs_sim|src/ecs/systems/tick.rs|ecs::systems::tick::step_match_with_presentation::{closure#0}": "974fd5737f9e1297febc76d4009ad57742efbbc623022c799ebae2f5b3b4b5ef",
  "anti_vs_sim|src/ecs/world.rs|ecs::world::World::any_boss_alive": "d88693fd0f2f75e23c61458e14bb781263dbe41292c4b250129e47eadfdbb2cf",
  "anti_vs_sim|src/ecs/world.rs|ecs::world::World::run_authoritative::{closure#0}": "d809e0d1855e7abc15152978510437822ed5c466bc2e68f28852097e349672c9"
}.items()}
ROUTE=tuple(tuple(row) for row in [
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::match_finished",68,64,"borrow","*","ecs::world::World::any_boss_alive"],
    ["anti_vs_sim","src/ecs/world.rs","ecs::world::World::any_boss_alive",505,14,"borrow","bosses","ecs::bosses::BossTable::iter"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::step_match",78,55,"borrow-mut","*","ecs::systems::tick::step_match_with_presentation"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::step_match::{closure#0}",78,103,"borrow-mut","*","<indirect>"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::step_match_with_presentation",87,50,"borrow","*","ecs::systems::tick::match_finished"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::step_match_with_presentation",90,10,"borrow-mut","*","ecs::world::World::run_authoritative"],
    ["anti_vs_sim","src/ecs/world.rs","ecs::world::World::run_authoritative::{closure#0}",648,75,"borrow-mut","*","<indirect>"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::step_match_with_presentation::{closure#0}",90,69,"borrow-mut","*","ecs::systems::tick::advance_tick"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",115,11,"rmw","simulation_tick",""],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",116,11,"write","game_time",""],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",120,31,"borrow-mut","*","ecs::systems::director::update_director"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",122,27,"borrow-mut","*","<indirect>"],
    ["anti_vs_sim","src/ecs/systems/tick.rs","ecs::systems::tick::advance_tick",126,27,"borrow","bosses","ecs::bosses::BossTable::len"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_headless_simulation_inner",200,39,"borrow-mut","*","ecs::systems::tick::step_match"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_headless_simulation_inner::{closure#0}",203,17,"borrow-mut","*","ai::simulation::run_director_decision"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_headless_simulation_inner::{closure#0}",204,23,"read","game_time","ai::simulation::run_director_decision"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::update_director_policy_with_presentation",408,9,"borrow-mut","*","ai::simulation::run_director_decision"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_director_decision",272,5,"param-mut","*",""],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_director_decision",278,65,"borrow","*","ai::sensors::extract_director_observations"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_director_decision",284,54,"borrow-mut","*","ai::simulation::apply_neural_director_decision"],
    ["anti_vs_sim","src/ai/simulation.rs","ai::simulation::run_director_decision",286,45,"borrow-mut","*","ai::simulation::run_director_fallback"],
    ["anti_vs_sim","src/ai/sensors.rs","ai::sensors::extract_director_observations",1148,38,"param-ref","*",""],
    ["anti_vs_sim","src/ai/sensors.rs","ai::sensors::extract_director_observations",1152,25,"borrow","bosses","ecs::bosses::BossTable::row"],
    ["anti_vs_sim","src/ai/sensors.rs","ai::sensors::extract_director_observations",1156,150,"borrow","~bosses[].boss_health","ecs::components::combat::Health::is_alive"],
    ["anti_vs_sim","src/ai/sensors.rs","ai::sensors::extract_director_observations",1170,46,"borrow","bosses","ecs::bosses::BossTable::others"],
    ["Anti_VS","src/main.rs","step_runtime_world_tick_with_presentation",1627,5,"param-mut","*",""],
    ["Anti_VS","src/main.rs","step_runtime_world_tick_with_presentation",1635,9,"borrow-mut","*","anti_vs_sim::ecs::systems::tick::step_match_with_presentation"],
    ["Anti_VS","src/main.rs","step_runtime_world_tick_with_presentation::{closure#0}",1637,10,"param-mut","*",""],
    ["Anti_VS","src/main.rs","step_runtime_world_tick_with_presentation::{closure#0}",1639,95,"borrow-mut","*","anti_vs_sim::ai::simulation::update_director_policy_with_presentation"],
    ["Anti_VS","src/main.rs","step_runtime_world_tick_with_presentation::{closure#0}",1639,108,"read","game_time","anti_vs_sim::ai::simulation::update_director_policy_with_presentation"],
])
TERMS={
    (1162,13):tuple(["~bosses[].boss_inventory.level","","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:279","u32","slot0 current borrowed inventory","8,11","alive(slot0)","PROPOSAL only"]),
    (1163,13):tuple(["~bosses[].boss_inventory.current_xp","","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:280","f32","slot0 current borrowed inventory","12","alive(slot0)","PROPOSAL only"]),
    (1164,13):tuple(["~bosses[].boss_inventory.xp_to_next_level","core::f32::<impl f32>::max","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:281","f32","slot0 current borrowed inventory","12,13","alive(slot0)","PROPOSAL only"]),
    (1190,13):tuple(["~bosses[].boss_inventory.level","","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:279","u32","slot0 current borrowed inventory","8,11","!alive(slot0) && !any_alive(others)","HOLD no-live blocked at :87"]),
    (1191,13):tuple(["~bosses[].boss_inventory.current_xp","","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:280","f32","slot0 current borrowed inventory","12","!alive(slot0) && !any_alive(others)","HOLD no-live blocked at :87"]),
    (1192,13):tuple(["~bosses[].boss_inventory.xp_to_next_level","core::f32::<impl f32>::max","P6.AI1.director_focus","kernel.boss.inventory","world.boss.inventory","bi","src/ecs/components/inventory.rs:281","f32","slot0 current borrowed inventory","12,13","!alive(slot0) && !any_alive(others)","HOLD no-live blocked at :87"]),
    (1359,27):tuple(["match_rules","core::time::MatchRules::cap_seconds","P6.AI1.director_economy","kernel.core.time-and-random","world.rules","rules","src/ecs/world.rs:429","MatchRules","current MatchRules copy: cap_ticks only","47","reaches site; no Director presence guard","PROPOSAL only"]),
    (1562,25):tuple(["~bosses[].boss_inventory.damage_stats.melee_recent","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:224","f32","slot0 current borrowed inventory","117","reaches site; independent of living focus","PROPOSAL only"]),
    (1563,11):tuple(["~bosses[].boss_inventory.damage_stats.ranged_recent","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:225","f32","slot0 current borrowed inventory","117","reaches site; independent of living focus","PROPOSAL only"]),
    (1564,11):tuple(["~bosses[].boss_inventory.damage_stats.hazard_recent","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:226","f32","slot0 current borrowed inventory","117","reaches site; independent of living focus","PROPOSAL only"]),
    (1569,19):tuple(["~bosses[].boss_still_time","","P6.AI1.director_strategy","kernel.boss.roster","world.boss.primary","bp","src/ecs/bosses.rs:24","f32","slot0 copy at :1152","114","reaches site","PROPOSAL only"]),
    (1569,53):tuple(["~bosses[].boss_damage_taken_timer","","P6.AI1.director_strategy","kernel.boss.roster","world.boss.primary","bdt","src/ecs/bosses.rs:25","f32","slot0 copy at :1152","114","primary.boss_still_time>=2.0","PROPOSAL only"]),
    (1593,26):tuple(["~bosses[].boss_inventory.damage_stats.melee_total","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:230","f32","slot0 current borrowed inventory","125","reaches site; independent of living focus","PROPOSAL only"]),
    (1594,11):tuple(["~bosses[].boss_inventory.damage_stats.ranged_total","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:231","f32","slot0 current borrowed inventory","125","reaches site; independent of living focus","PROPOSAL only"]),
    (1595,11):tuple(["~bosses[].boss_inventory.damage_stats.hazard_total","","P6.AI1.director_strategy","kernel.boss.inventory","world.boss.inventory+world.boss.damage_stats","bi","src/ecs/components/inventory.rs:232","f32","slot0 current borrowed inventory","125","reaches site; independent of living focus","PROPOSAL only"]),
    (1598,16):tuple(["~bosses[].boss_poison_dps","","P6.AI1.director_strategy","kernel.boss.roster","world.boss.primary","bt","src/ecs/bosses.rs:28","f32","slot0 copy at :1152","126","reaches site","PROPOSAL only"]),
    (1598,43):tuple(["~bosses[].boss_poison_dps","","P6.AI1.director_strategy","kernel.boss.roster","world.boss.primary","bt","src/ecs/bosses.rs:28","f32","slot0 copy at :1152","126","reaches site","PROPOSAL only"]),
}

def require(ok,why):
    if not ok:raise ValueError(why)

def sha(s):
    return hashlib.sha256(s if isinstance(s,bytes) else s.encode()).hexdigest()

def unique(rows,key):
    found={r[key]:r for r in rows}
    require(len(found)==len(rows),'duplicate '+key)
    return found

def function_fingerprints(sites):
    group=defaultdict(list)
    for s,tags in sorted(sites.items()):
        key=tuple(s[:3])
        if key in FINGERPRINTS:
            group[key].append((tuple(s[3:]),sorted(tags)))
        if key[:2]==(SIM,RNG) and 67<=s[3]<=78:
            raise ValueError('unexpected scoped World site in TLS wrapper')
    return {k:sha(json.dumps(v,separators=(',',':'))) for k,v in group.items()}

def validate_source_shapes(src):
    lines={p:['']+src[p].splitlines() for p in PINS}
    def exact(p,n,s):
        require(lines[p][n].strip()==s,f'source route {p}:{n}')
    for p,n,s in (
      (MAIN,1632,'let local_boss = game_role == crate::render::main_menu::GameRole::Boss;'),
      (MAIN,1633,'tick::step_match_with_presentation('),(MAIN,1636,'local_boss.then_some(input),'),
      (MAIN,1637,'|world, presentation| {'),(MAIN,1638,'if local_boss {'),
      (MAIN,1639,'crate::ai::simulation::update_director_policy_with_presentation(presentation, world, world.game_time, director_model);'),
      (MAIN,1640,'}'),(MAIN,1641,'},'),(MAIN,1642,')'),
      (TICK,68,'world.simulation_tick >= world.match_rules.cap_ticks() || !world.any_boss_alive()'),
      (TICK,78,'step_match_with_presentation(&mut NoPresentation, world, boss_input, |world, _| director_decision(world))'),
      (TICK,87,'if world.is_network_paused || match_finished(world) {'),(TICK,88,'return None;'),
      (TICK,90,'Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,'),
      (TICK,115,'world.simulation_tick += 1;'),(TICK,116,'world.game_time = ticks_to_seconds(world.simulation_tick);'),
      (TICK,120,'director::update_director(world, dt);'),
      (TICK,121,'if MatchRules::director_decision_due(world.simulation_tick) {'),
      (TICK,122,'director_decision(world, presentation);'),(TICK,126,'for actor in 0..world.bosses.len() {'),
      (WORLD,505,'self.bosses.iter().any(|player| player.boss_health.is_alive())'),
      (WORLD,648,'let (result, updated) = with_game_rng(self.simulation_rng, || run(self));'),
      (WORLD,649,'self.simulation_rng = updated;'),
      (RNG,67,'pub(crate) fn with_game_rng<T>(state: Pcg32, run: impl FnOnce() -> T) -> (T, Pcg32) {'),
      (RNG,71,'self.0.set(self.1);'),(RNG,74,'RNG.with(|cell| {'),
      (RNG,75,'let _restore = RestoreRng(cell, cell.replace(state));'),(RNG,76,'let result = run();'),
      (RNG,77,'(result, cell.get())'),(RNG,78,'})'),
      (FLOW,200,'let outcome = step_match(&mut world, None, |world| {'),
      (FLOW,201,'run_director_decision('),(FLOW,203,'world,'),(FLOW,204,'world.game_time,'),
      (FLOW,278,'let obs = crate::ai::sensors::extract_director_observations(world, sim_time);'),
      (FLOW,280,'if let Some(ref net) = model.neural_net {'),
      (FLOW,406,'run_director_decision('),(FLOW,408,'world,'),(FLOW,409,'sim_time,'),
      (SRC,1152,'let primary = world.bosses.row(0);'),
      (SRC,1170,'} else if let Some(alive_player) = world.bosses.others().find(|p| p.boss_health.is_alive()) {'),
      (SRC,1184,'} else {'),(TABLE,188,'(0..self.len()).map(|i| self.row(i))'),
      (BOSS,78,'(1..self.len()).map(|slot| self.row(slot))'),(HP,32,'self.current > 0.0'),
      (TIME,100,'ticks_to_seconds(self.cap_ticks)')):
        exact(p,n,s)
    require(lines[SRC][1156].strip().endswith('if primary.boss_health.is_alive() {'),'alive primary')
    require('primary.boss_still_time >= 2.0 && primary.boss_damage_taken_timer <= 0.0' in lines[SRC][1569],'short-circuit threshold')
    for (n,c),(place,call,_,_,_,_,decl,ty,*_) in TERMS.items():
        expr=place.removeprefix('~bosses[].')
        expect='match_rules.cap_seconds()' if n==1359 else 'primary.'+expr
        if call and n in (1164,1192):expect+='.max(1.0)'
        require(lines[SRC][n][c-1:].startswith(expect),f'term {n}:{c}')
        path,line=decl.split(':')
        require(lines[path][int(line)].strip().endswith(expr.split('.')[-1]+': '+ty+','),'physical declaration')
    # The full pinned upkeep body mutates only Director rows and reads altar
    # columns. Its typed fingerprint rejects the introduction of a World
    # transfer or boss borrow even if the gate/timer snippets still match.
    require(lines[TABLE][157].strip()=='$($copy: self.$copy[index],)*' and
            lines[TABLE][158].strip()=='$($borrow: &self.$borrow[index],)*','slot mapping')
    return lines

def check_routes(sites,profiles,src):
    require(profiles=={f'N{i:02}' for i in range(64)},'ordinary profile mask')
    require(all(p in src and sha(src[p])==h for p,h in PINS.items()),'source fingerprint')
    validate_source_shapes(src)
    require(function_fingerprints(sites)==FINGERPRINTS,'typed function/cfg fingerprint')
    tags=profiles|{p.lower() for p in profiles}
    idx=defaultdict(list)
    for s in sites:
        if tuple(s[:3]) in FINGERPRINTS:idx[tuple(s[:5])].append(s)
    def term(target,file,body,n,c,m,p,call):
        found=idx[target,file,body,n,c]
        require(len(found)==1,'ambiguous typed route/site')
        s=found[0]
        require(tuple(s[5:])==(False,m,p,call) and sites[s]==tags,'edited typed route/site')
        return s
    for r in ROUTE:term(*r)
    return {key:term(SIM,SRC,BODY,*key,'read',row[0],row[1]) for key,row in TERMS.items()}

class ApprovedFreeze(NamedTuple):
    """Independently supplied future SHA. A local effects self-pin is not approval."""
    systems: str
    data: str

def validate_registry(systems, data_raw, rules, freeze):
    # Caller must source approved digests independently after the combined
    # registry review. For scratch there is intentionally no default approval.
    require(isinstance(freeze,ApprovedFreeze),'future freeze absent')
    require(freeze.systems!=BASE_REG and freeze.systems==sha(systems) and
            freeze.data==sha(data_raw) and freeze.systems==rules['systems_sha256'] and
            freeze.data==rules['data_sha256'],'approved freeze drift')
    reg=tomllib.loads(systems); data=tomllib.loads(data_raw)
    require(reg['data_catalog_sha256']==freeze.data,'catalogue cross-pin')
    phases=unique(reg['systems'],'id'); back=unique(reg['dataset_system_join'],'dataset')
    ds=unique(data['datasets'],'id');auth=unique(reg['authority_resources'],'id')
    require(ds.keys()==back.keys(),'catalogue join key space')
    inverse=defaultdict(set)
    for id,p in phases.items():
        require(p['checkpoint']==id.split('.')[0] and len(set(p['resources']))==len(p['resources']),'phase schema')
        for d in p['resources']:inverse[d].add(id)
    require(inverse.keys()==ds.keys() and all(sorted(v)==sorted(back[k]['systems']) for k,v in inverse.items()),'reciprocal registry join')
    require(reg['coverage_counts']['anchored_references']==sum(len(p['source_refs']) for p in phases.values()),'anchor coverage')
    require(all(r['dataset'] in ds for r in auth.values()),'unregistered authority')
    for role in ('neural','fallback'):
        (r,)=[r for r in reg['route_examples'] if r['id']=='P6.director_ordinary_'+role]
        nodes=[PRE+'gate',F,PRE+'altars',E,PRE+'inventory','P6.AI1.grid_query',G,PRE+'team']
        nodes+=([PRE+'context'] if role=='neural' else [])+[PRE+role+'_apply']
        require(r['nodes']==nodes and r['order_edges']==[f'{a} -> {b}' for a,b in zip(nodes,nodes[1:])] and
                json.loads(r['guard'])==dict(callback_due=True,neural=role=='neural',observe_before_policy=True),'registry route')
        require(not any(set(phases[n]['writes']) & {'world.rules','world.boss.primary','world.boss.inventory','world.boss.damage_stats'} for n in nodes),'overlapping route write')
    (physical,)=[r for r in data['physical_storage'] if r['storage_type']=='BossTable']
    require(physical['current_family']==ROSTER and physical['owner_authority']==WORLD+':424' and
            'primary first' in physical['order'] and physical['physical_columns']==38 and
            {'boss_inventory:BossInventory','boss_still_time:f32','boss_damage_taken_timer:f32','boss_poison_dps:f32'} <=
                {''.join(x.split()) for x in physical['column_root_types']},'physical schema drift')
    require(ds[INVENTORY]['owner_key_lifetime'].startswith('Boss logical owner roster PlayerId;') and
            'packed per-match roster' in ds[ROSTER]['owner_key_lifetime'] and
            'clock match scope' in ds[CLOCK]['owner_key_lifetime'],'lifetime drift')
    for k,row in TERMS.items():
        _,_,phase,dataset,masks,short,*_=row
        p=phases[phase]
        require(p['checkpoint']=='P6' and p['scope_note']==SCOPES[phase] and p['cfg']==phases[PRE+'gate']['cfg']
                and 'ordinary authority callback' in p['cfg'],'scoped contract drift')
        require(dataset in p['resources'] and back[dataset]['systems'].count(phase)==1 and
           auth[short]['owner']==('World' if short=='rules' else 'BossTable') and auth[short]['dataset']==dataset,'authority join')
        require(all(p['reads'].count(m)==1 and m not in p['writes'] for m in masks.split('+')),'mask drift')
        require((SRC+':'+str(k[0]) in p['source_refs'])==(k not in HOLD),'HOLD or anchor drift')
    require(phases[F]['source_epoch']=='current living focus obtained from primary/others, and explicit primary-only lanes'
            and phases[E]['source_epoch']=='first current Director, current alive mobs, current rules/clock' and
            phases[G]['source_epoch']==STRATEGY_EPOCH,'source epoch drift')
    return phases

class Proposal(NamedTuple):
    focus: dict
    economy_strategy: dict
    held: tuple

PRIOR_DIGESTS={F:'7a8cac31f9db09a08ae0cc76326e3ddeb648254c6086809899a153587090d0ea',
 E:'70aec2735c8097b9cf8072230de99eab1a95a02015fd9f5e220d00654267efea',
 PRE+'altars':'acb1f035a289f51bb28aefc55a3a5f47cfd1ddb56a4c55b6d0162d522b661a25'}

def preview(sites,profiles,src,systems,data_raw,rules,freeze,pending,existing):
    """Typed candidate map for future independent review. No mutation or credits.

    existing is the exact prior 15 Focus/22 Economy/6 Altars verified maps from
    the same reconciliation, not read from an archive. The pending map may be
    an upstream pre-supplemental one (so existing keys can also be pending).
    """
    observed=check_routes(sites,profiles,src)
    validate_registry(systems,data_raw,rules,freeze)
    want={F:(ROSTER,15),E:('kernel.director',22),PRE+'altars':('kernel.structures',6)}
    require(set(existing)==want.keys(),'missing prior slices')
    accepted=set()
    for phase,bindings in existing.items():
        owner,num=want[phase]
        require(len(bindings)==num,'prior count drift')
        prior_keys=[(s[3],s[4],s[7],s[8]) for s in bindings]
        require(sha(json.dumps(sorted(prior_keys),separators=(',',':')))==PRIOR_DIGESTS[phase],'prior binding digest')
        for s,claims in bindings.items():
            require(s in sites and tuple(s[:3])==(SIM,SRC,BODY) and s[6]=='read' and
                    s not in accepted and claims=={(phase,owner)},'prior overlap or scope')
            accepted.add(s)
    require(not accepted.intersection(observed.values()),'residual overlaps prior proof')
    require(all(pending.get(s)=='effect-no-phase' for s in observed.values()),'not current pending terminals')
    focus={};more={}
    for k,s in observed.items():
        if k in HOLD:continue
        phase,owner=TERMS[k][2:4]
        (focus if k in FOCUS else more)[s]={(phase,owner)}
    require(len(focus)==3 and len(more)==11,'approval scope')
    return Proposal(focus,more,tuple(observed[k] for k in sorted(HOLD)))
