"""Two layout reads in a source-closed ordinary Director altar placement query."""
from hashlib import sha256
from collect_world import SIM, require

NAME = "world-altar-query.tsv"
FILE = "src/content/structures.rs"
AI = "src/ai/simulation.rs"
OUTER = "content::structures::can_place_blood_altar"
BODY = OUTER + "::{closure#0}"
NEURAL = "P6.AI1.director_neural_apply"
FALLBACK = "P6.AI1.director_fallback_apply"
OWNER = "kernel.structures"
MASK = "world.structure.layout"
NORM = {f"N{i:02}" for i in range(64)}
BOTH = NORM | {s.lower() for s in NORM}
FLOWS = {
    NEURAL: "simulation:300 inside decision.should_build_altar, before any Director debit and cooldown; simulation:317 -> structures:278 only after first check succeeds, Director exists, tier cooldown available, spend succeeds and cooldown set; before any success branch",
    FALLBACK: "simulation:463 before spend; no net, cooldown <= 0, points >= 50, priority RNG succeeds; each reached candidate of at most eight; simulation:467 is a separate spawn call, not insertion evidence",
}
GATE = ("unpaused unfinished authoritative current tick after Director upkeep; due callback in ordinary headless"
        " or presented local Boss; first raw requested in-map test, then snap, then boundary margin test on snapped coordinates; current visited slot alive, no prior slot overlaps;"
        " includes the first overlap if any, no visits after it")

def key(n, c, path):
    return (SIM, FILE, BODY, n, c, False, "read", path, "")

def expected():
    pairs = {(p, OWNER) for p in FLOWS}
    return {key(152, 19, "~structures.pos[]"): set(pairs),
            key(153, 20, "~structures.structure_type[]"): set(pairs)}

def require_binding(site, pairs, tags):
    require(site in expected() and pairs == expected()[site] and tags == BOTH,
            "wrong altar query terminal, phase, owner or cfg")

def sources(root):
    out = {}
    for path, pin in SEALS.items():
        f = root/path
        require(f.resolve().is_relative_to((root/"src").resolve()), "altar query source escape")
        data = f.read_bytes()
        require(sha256(data).hexdigest() == pin, "altar query source drift " + path)
        out[path] = data.decode("utf8")
    return out

def report(texts):
    out = ["target\tfile\tbody\tline\tcolumn\texpanded\tmode\tplace\tcall\tphase\towner\tread_mask\twrite_mask\tterminal_type\tguards\tingress\tterminal_sha256"]
    def fingerprint(n):
        return sha256(texts[FILE].splitlines()[n-1].encode()).hexdigest()
    for (key, phases) in expected().items():
        for phase, owner in sorted(phases):
            term = "StructureTable.pos:Column<Vec2>" if key[3] == 152 else "StructureTable.structure_type:Column<u8>"
            out.append("\t".join(map(str, (*key, phase, owner, MASK, "-", term, GATE, FLOWS[phase], fingerprint(key[3])))))
    return "\n".join(out) + "\n"

def one(rows, field, value):
    found = [r for r in rows if r[field] == value]
    require(len(found) == 1, "ambiguous altar query registry: " + value)
    return found[0]

def registry_check(registry, data, phases, resources, owners, rules):
    t = one(data["physical_storage"], "storage_type", "StructureTable")
    a = one(registry["authority_resources"], "id", "st")
    require(owners["structures"] == OWNER and resources["st"] == a
            and (a["owner"], a["dataset"], t["owner_authority"], t["current_family"], t["physical_columns"]) ==
            ("StructureTable", OWNER, "src/ecs/world.rs:446", OWNER, 13)
            and {"pos: Vec2","structure_type: u8"} <= set(t["column_root_types"])
            and one(data["datasets"], "id", OWNER)["classification"] == "authoritative", "altar query physical owner")
    join = one(registry["dataset_system_join"], "dataset", OWNER)["systems"]
    for phase, kind, lines, epoch in [
        (NEURAL,"neural",(290,300,308,309,317),"current selected neural choice and same-frame authority after Decision upkeep"),
        (FALLBACK,"fallback",(438,454,467),"current role valid fallback, observations computed but not consumed as neural input"),
    ]:
        sys = phases[phase]
        p2id = f"P2.ai.director_{kind}_apply"
        p2 = phases[p2id]
        req = {f"{AI}:{n}" for n in lines}
        route = one(registry["route_examples"],"id","P6.director_ordinary_"+kind)
        for q in (phase,p2id):
            require(phases[q] == one(registry["systems"],"id",q) and phases[q]["resources"].count(OWNER) == join.count(q) == 1
                    and q not in rules["join"].get(OWNER,[]), "altar query reciprocal owner")
        require(sys["reads"].count(MASK)==1 and "director.action_route" in sys["reads"] and sys["source_epoch"]==epoch
                and MASK not in rules["phase"][phase].get("reads",[])
                and p2["source_epoch"]=="current authority within synchronous callback; not previous gameplay state"
                and req <= set(sys["source_refs"]) and route["nodes"][-1]==phase,
                "altar query existing read, route or epoch")
        import json
        require(json.loads(route["guard"])=={"callback_due":True,"neural":kind=="neural","observe_before_policy":True},
                "altar query route guard")

def resolve(sites, pending, tags, texts, phases, resources, owners, data, registry, rules, linked, used):
    require(tags == NORM, "altar query scope cfg")
    require(set(texts) == set(SEALS), "altar query source scope")
    for f, t in texts.items():
        require(sha256(t.encode()).hexdigest() == SEALS[f], "altar query source drift " + f)
    registry_check(registry, data, phases, resources, owners, rules)
    for point, profiles in POINTS:
        require(sites.get(point) == profiles, "altar query missing typed/per-profile route: " + str(point))
    bindings = expected()
    for site, pairs in bindings.items():
        require_binding(site, pairs, sites[site])
        require(pending.get(site) == "effect-no-phase", "altar query terminal not pending")
        require(site not in used and not linked.get(site), "altar query duplicate provenance")
    return report(texts), {s: bindings[s] for s in sites if s in bindings}


SEALS = {'src/ai/neural_net.rs': '858ddd3fd5a664caf8f90a952ad1f3ae2145407e2349981ce54f58e7d3c99946',
 'src/ai/simulation.rs': '6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4',
 'src/authority.rs': '38f394ee2b6e2a7d1705e4ed9516a0ce8fe45eaa7792925af72adf12894e0cbe',
 'src/content/structures.rs': '13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0',
 'src/core/mod.rs': '71db0ddf44a3cfe4b039835c773974c3298bbd68cd3ec60e3b0a1ccbb34b3981',
 'src/core/random.rs': 'a8d4da9a5ab3e609a6df4594124df4d844316e699011b2d9a9c980f28d08518d',
 'src/core/time.rs': '0a980ec843afb61eb3a9595e23238f876043166718e7ccff5de707b6baa1147d',
 'src/ecs/components/combat.rs': '48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4',
 'src/ecs/structures.rs': 'fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c',
 'src/ecs/systems/skills.rs': '1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64',
 'src/ecs/systems/tick.rs': '541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18',
 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff',
 'src/main.rs': '0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d',
 'src/qa/director.rs': '295e26ba13e812e382075cd48612f62cb7b9a451218d11f61762e202fea37dbe'}
QA = {t for t in BOTH if int(t[1:]) & 24 == 24}
POINTS = (
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_headless_simulation_inner', 200, 39, False, 'borrow-mut', '*', 'ecs::systems::tick::step_match'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_headless_simulation_inner::{closure#0}', 203, 17, False, 'borrow-mut', '*', 'ai::simulation::run_director_decision'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 272, 5, False, 'param-mut', '*', ''), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 278, 65, False, 'borrow', '*', 'ai::sensors::extract_director_observations'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 281, 42, False, 'borrow', '*', 'ai::simulation::build_director_context'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 284, 54, False, 'borrow-mut', '*', 'ai::simulation::apply_neural_director_decision'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_decision', 286, 45, False, 'borrow-mut', '*', 'ai::simulation::run_director_fallback'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::apply_neural_director_decision', 300, 34, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::apply_neural_director_decision', 317, 106, False, 'borrow-mut', '*', 'content::structures::try_spawn_tier_altar_with_presentation'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::update_director_policy_with_presentation', 408, 9, False, 'borrow-mut', '*', 'ai::simulation::run_director_decision'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_fallback', 463, 38, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/ai/simulation.rs', 'ai::simulation::run_director_fallback', 467, 75, False, 'borrow-mut', '*', 'content::structures::spawn_blood_altar_with_presentation'), BOTH),
    (('anti_vs_sim', 'src/authority.rs', 'authority::execute_command_inner', 365, 46, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/authority.rs', 'authority::execute_command_inner', 378, 39, False, 'borrow-mut', '*', 'content::structures::try_spawn_tier_altar_with_presentation'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar', 132, 30, False, 'param-ref', '*', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar', 147, 29, False, 'borrow', 'structures', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar', 148, 6, False, 'borrow', '~structures.health', 'core::slice::<impl [T]>::iter'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar::{closure#0}', 152, 19, False, 'read', '~structures.pos[]', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar::{closure#0}', 153, 20, False, 'read', '~structures.structure_type[]', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar::{closure#0}', 166, 19, False, 'read', '~structures.radius[]', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::can_place_blood_altar::{closure#0}', 166, 79, False, 'read', '~structures.radius[]', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::find_furthest_altar_spawn', 191, 41, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::find_furthest_altar_spawn', 202, 35, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::find_furthest_altar_spawn', 230, 38, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::try_spawn_blood_altar_with_presentation', 256, 31, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::try_spawn_tier_altar_with_presentation', 276, 88, False, 'param-mut', '*', ''), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::try_spawn_tier_altar_with_presentation', 278, 31, False, 'borrow', '*', 'content::structures::can_place_blood_altar'), BOTH),
    (('anti_vs_sim', 'src/content/structures.rs', 'content::structures::try_spawn_tier_altar_with_presentation', 281, 54, False, 'borrow-mut', '*', 'content::structures::spawn_tier_altar_with_presentation'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match', 78, 55, False, 'borrow-mut', '*', 'ecs::systems::tick::step_match_with_presentation'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match::{closure#0}', 78, 103, False, 'borrow-mut', '*', '<indirect>'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_with_presentation', 87, 14, False, 'read', 'is_network_paused', ''), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_with_presentation', 87, 50, False, 'borrow', '*', 'ecs::systems::tick::match_finished'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_with_presentation', 90, 10, False, 'borrow-mut', '*', 'ecs::world::World::run_authoritative'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::step_match_with_presentation::{closure#0}', 90, 69, False, 'borrow-mut', '*', 'ecs::systems::tick::advance_tick'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 115, 11, False, 'rmw', 'simulation_tick', ''), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 120, 31, False, 'borrow-mut', '*', 'ecs::systems::director::update_director'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 121, 48, False, 'read', 'simulation_tick', 'core::time::MatchRules::director_decision_due'), BOTH),
    (('anti_vs_sim', 'src/ecs/systems/tick.rs', 'ecs::systems::tick::advance_tick', 122, 27, False, 'borrow-mut', '*', '<indirect>'), BOTH),
    (('anti_vs_sim', 'src/ecs/world.rs', 'ecs::world::World::run_authoritative::{closure#0}', 648, 75, False, 'borrow-mut', '*', '<indirect>'), BOTH),
    (('Anti_VS', 'src/main.rs', 'step_runtime_world_tick_with_presentation', 1635, 9, False, 'borrow-mut', '*', 'anti_vs_sim::ecs::systems::tick::step_match_with_presentation'), BOTH),
    (('Anti_VS', 'src/main.rs', 'step_runtime_world_tick_with_presentation::{closure#0}', 1639, 95, False, 'borrow-mut', '*', 'anti_vs_sim::ai::simulation::update_director_policy_with_presentation'), BOTH),
    (('Anti_VS', 'src/main.rs', 'advance_runtime_frame_with_presentation', 1660, 85, False, 'borrow-mut', '*', 'step_runtime_world_tick_with_presentation'), BOTH),
    (('Anti_VS', 'src/qa/director.rs', 'qa::director::<impl qa::lab::Lab>::preview', 97, 40, False, 'borrow', '*', 'anti_vs_sim::content::structures::can_place_blood_altar'), QA),
)
