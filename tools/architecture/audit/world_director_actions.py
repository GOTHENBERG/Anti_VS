"""P6 ordinary selected actions only. Typed terminals, not transitive helper effects.

No effect inferred from first_mut, spend_points, any FnOnce, or a callee borrowing
World. Disjoint from sensor inputs. One unjoined roster read is evidence, not credit.
"""
from hashlib import sha256
from io import StringIO
from pathlib import Path
import csv
import json

SIM = "anti_vs_sim"
APP = "Anti_VS"
FLOW = "src/ai/simulation.rs"
TICK = "src/ecs/systems/tick.rs"
MAIN = "src/main.rs"
WORLD = "src/ecs/world.rs"
DDECL = "src/ecs/directors.rs"
BDECL = "src/ecs/bosses.rs"
TABLE = "src/ecs/table.rs"
TIME = "src/core/time.rs"
UPKEEP = "src/ecs/systems/director.rs"
PREFIX = "ai::simulation::"
ENTRY = PREFIX + "run_director_decision"
NEURAL = PREFIX + "apply_neural_director_decision"
FALLBACK = PREFIX + "run_director_fallback"
P2 = "P2.ai.director_"
P6 = "P6.AI1.director_"
DIRECTOR = "kernel.director"
ROSTER = "kernel.boss.roster"
MASK = "world.director.current"
PRIMARY = "world.boss.primary"
PINS = {
    FLOW: "46cb0191d27acf46ed3657100d110eaee484c220741ee4e90c32351100167c8f",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    MAIN: "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    DDECL: "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
    BDECL: "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    TIME: "e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b",
    UPKEEP: "bac2afd5c8cf7a02a9b77946e5ae112681a7c384ab941d12c7872bdf805d5213",
}
# Full rustc provenance *before* this packet (body, place/mode/call, cfg, no links).
# No later catalogue bindings are fed back into this calculation.
RAW = {NEURAL: (24, "e5c519089ed901866ac96c37f93a728e06859dba898646fcc1f03e1601716c4c"),
       FALLBACK: (36, "d501d7f91f4dc5711025495ea364310faee53464fc861db3e05cd88418c3baa9")}
EPOCH = {"neural": "current selected neural choice and same-frame authority after Decision upkeep",
         "fallback": "current role valid fallback, observations computed but not consumed as neural input"}


def need(ok, message):
    if not ok:
        raise ValueError(message)


def one(rows, key, value):
    items = [item for item in rows if item[key] == value]
    need(len(items) == 1, "missing or ambiguous " + value)
    return items[0]


def sources(root):
    return {k: (Path(root) / k).read_text("utf8") for k in PINS}


def check_sources(src, owners, data, rules):
    for path, expected in PINS.items():
        need(sha256(src[path].encode()).hexdigest() == expected, "source drift: " + path)
        # Upkeep and app/time providers are independent source pins.
        # Require agreement if the base registry also names their bytes.
        if path not in (TIME, MAIN, UPKEEP) or path in rules["sources"]:
            need(rules["sources"].get(path) == expected, "source registry drift: " + path)
    world = src[WORLD].splitlines()
    need(world[343].strip() == "pub use super::bosses::BossTable as BossRoster;" and
         world[423].strip() == "pub bosses: BossRoster," and
         world[450].strip() == "pub directors: super::directors::DirectorTable," and
         "|| run(self)" in world[647], "current authority World does not match")
    table = src[TABLE].splitlines()
    need("self.get_mut(0)" in table[180] and "self.row_mut(index)" in table[176] and
         "&mut self.$copy[index]" in table[166], "first_mut must project mutable slot zero")
    for root, dataset, typename, at, size, lifetime in (
        ("directors", DIRECTOR, "DirectorTable", 451, 19, "World.directors table, match role, not per-boss input"),
        ("bosses", ROSTER, "BossTable", 424, 38, "World.bosses: PlayerId=u8; primary 1 and packed per-match roster"),
    ):
        d = one(data["datasets"], "id", dataset)
        storage = one(data["physical_storage"], "storage_type", typename)
        need(owners[root] == storage["current_family"] == dataset and
             storage["owner_authority"] == WORLD + ":" + str(at) and
             storage["physical_columns"] == len(storage["column_root_types"]) == size and
             d["classification"] == ("authoritative" if root == "directors" else
                                     "authoritative plus cosmetic nickname/skin projection") and
             d["owner_key_lifetime"] == lifetime,
             "owner, slot lifetime or storage drift: " + dataset)
        cols = ["".join(s.split()) for s in storage["column_root_types"]]
        if root == "directors":
            declared = ["".join(s.split("//")[0].split()).removesuffix(",")
                        for s in src[DDECL].splitlines()[5:24]]
            need(cols == declared, "DirectorTable column drift")
            types = dict(c.split(":", 1) for c in cols)
            need(len(types) == size, "duplicate Director column")
        else:
            need(cols[1] == "boss_pos:Vec2" and src[BDECL].splitlines()[10].strip() == "boss_pos: Vec2,",
                 "primary position storage drift")
    return types


# P2 prose alone is not an exact mask; pair with the corresponding P6 mask.
# Freeze all four reviewed rows (including scope/order/cfg), not other systems.
APPLY_ROWS = {
    P2+"neural_apply": "a6328f0ed2725b1f64682213de77133987dac45e70bfa6864273e1853d59b155",
    P2+"fallback_apply": "137876b6d6cd69e317f3372abe5d8ae70dc749dc2e5904322f89a15a57a84d6f",
    P6+"neural_apply": "a660a4b9b1a5e5414020f3d767f50bfcc0b9df9d99d0a4c7772f0c8d22ad9cc3",
    P6+"fallback_apply": "410f38ae1c329af8f7212114f9441a1154d6013b6f11f464f1980ad0a5e538e6",
}


def check_routes(phases, registry):
    def refs(phase, path, *lines):
        row = phases[phase]
        need(row == one(registry["systems"], "id", phase) and row["checkpoint"] == phase[:2] and
             {f"{path}:{n}" for n in lines} <= set(row["source_refs"]), "phase references: " + phase)

    def route(name, nodes, guard=None):
        item = one(registry["route_examples"], "id", name)
        need(item["nodes"] == nodes and
             item["order_edges"] == [f"{a} -> {b}" for a, b in zip(nodes, nodes[1:])],
             "route edges: " + name)
        if guard is not None:
            predicates = json.loads(item["guard"])
            need(set(predicates) == set(guard) and all(predicates[k] is v for k,v in guard.items()),
                 "route guard: " + name)

    refs("P1.dec.upkeep", TICK, 120)
    refs("P1.dec.callback", TICK, 121, 122)
    refs("P2.frame.callback_provider", MAIN, 1632, 1633, 1639)
    refs("P2.ai.headless_tick_provider", FLOW, 199, 200, 201)
    refs(P2+"presented_provider", FLOW, 403, 406)
    refs(P2+"dispatch", FLOW, 270, 278, 282, 284, 286)
    refs(P6+"gate", FLOW, 270, 278, 281, 282, 284, 286)
    for prefix in (P2, P6):
        refs(prefix+"context", FLOW, 416, 419, 424, 433)
        refs(prefix+"neural_apply", FLOW, 290, 300, 350, 380)
        refs(prefix+"fallback_apply", FLOW, 438, 454, 500, 568)
    refs(P2+"fallback_apply", FLOW, 481, 537)
    refs(P6+"fallback_apply", FLOW, 467, 529)
    refs(P6+"neural_apply", FLOW, 308, 309, 317)
    local = ["P2.frame.camera_gate", "P2.frame.boss_intent", "P2.frame.commands_outer",
             "P2.frame.command_apply", "P2.frame.tick_driver", "P2.frame.callback_provider",
             P2+"presented_provider", P2+"dispatch", "P2.frame.commit_view", "P2.frame.borrow",
             "P2.frame.borrow_auth", "P2.frame.paint", "P2.frame.postpaint"]
    refs("P2.frame.tick_driver", MAIN, 1660)
    route("P2.local_boss_due", local)
    need(one(registry["route_examples"], "id", "P2.local_boss_due")["guard"] ==
         "scoped source-order route, not a runtime execution", "local Boss route guard")
    need("director.action_route" in phases[P6+"gate"]["writes"] and
         "director.context" in phases[P6+"context"]["writes"], "missing selected input")
    for kind in ("neural", "fallback"):
        neural = kind == "neural"
        suffix = kind+"_apply"
        p2, p6 = phases[P2+suffix], phases[P6+suffix]
        for phase in (P2+suffix, P6+suffix):
            for owner in (DIRECTOR, ROSTER):
                count = int(owner == DIRECTOR)
                need(phases[phase]["resources"].count(owner) == count and
                     one(registry["dataset_system_join"], "dataset", owner)["systems"].count(phase) == count,
                     "re-review owner/join or HOLD: " + phase + "/" + owner)
        need(p2["source_epoch"] == "current authority within synchronous callback; not previous gameplay state"
             and p6["source_epoch"] == EPOCH[kind] and p6["reads"].count(MASK) == p6["writes"].count(MASK) == 1
             and "director.action_route" in p6["reads"] and ("director.context" in p6["reads"]) == neural
             and (PRIMARY in p6["reads"]) == (not neural) and PRIMARY not in p6["writes"]
             and p6["ownership"] == "same canonically selected typed World/diagnostic owner",
             "apply masks or epoch: " + kind)
        route("P2.headless_"+("policy" if neural else "fallback")+"_match",
              ["P2.ai.headless_init", "P2.ai.headless_tick_provider", P2+"dispatch"] +
              ([P2+"context"] if neural else []) + [P2+suffix, "P2.ai.match_result"])
        nodes = [P6+k for k in ("gate","focus","altars","economy","inventory")] + ["P6.AI1.grid_query",
                 P6+"strategy",P6+"team"] + ([P6+"context"] if neural else []) + [P6+suffix]
        route("P6.director_ordinary_"+kind, nodes,
              dict(callback_due=True, neural=neural, observe_before_policy=True))
        need(all(MASK not in phases[p]["writes"] for p in nodes[:-1]), "earlier Director change")


    for name, pin in APPLY_ROWS.items():
        checked = json.dumps(phases[name], sort_keys=True, separators=(",",":")).encode()
        need(sha256(checked).hexdigest() == pin, "apply semantics: "+name)


def typed_paths(sites, profiles):
    need(profiles == {f"N{i:02}" for i in range(64)}, "normal cfg universe")
    tags = profiles | {t.lower() for t in profiles}

    def require_site(path, body, n, c, mode, place="*", call=""):
        target = APP if path == MAIN else SIM
        found = [s for s in sites if s[:5] == (target, path, body, n, c)]
        need(len(found) == 1 and found[0][5:] == (False, mode, place, call)
             and sites[found[0]] == tags, f"typed path/cfg: {path}:{n}:{c}")
        return found[0]

    # Indirect calls are explicitly NOT treated as resolved function identities:
    # bind FnOnce providers using the local, pinned closures and same-World handoff.
    step = "ecs::systems::tick::step_match"
    present = step+"_with_presentation"
    tick = "ecs::systems::tick::advance_tick"
    auth = "ecs::world::World::run_authoritative"
    head = PREFIX+"run_headless_simulation_inner"
    provider = PREFIX+"update_director_policy_with_presentation"
    app = "step_runtime_world_tick_with_presentation"
    closure = "::{closure#0}"
    for path, body, n, c, call in (
            (FLOW, head, 200, 39, step), (FLOW, head+closure, 203, 17, ENTRY),
            (TICK, step, 78, 55, present), (TICK, step+closure, 78, 103, "<indirect>"),
            (MAIN, "advance_runtime_frame_with_presentation", 1660, 85, app),
            (MAIN, app, 1635, 9, SIM+"::"+present), (MAIN, app+closure, 1639, 95, SIM+"::"+provider),
            (FLOW, provider, 408, 9, ENTRY), (TICK, present, 90, 10, auth),
            (WORLD, auth+closure, 648, 75, "<indirect>"), (TICK, present+closure, 90, 69, tick),
            (TICK, tick, 120, 31, "ecs::systems::director::update_director"),
            (TICK, tick, 122, 27, "<indirect>"),
            (FLOW, ENTRY, 284, 54, NEURAL), (FLOW, ENTRY, 286, 45, FALLBACK)):
        require_site(path, body, n, c, "borrow-mut", "*", call)
    require_site(TICK, present, 87, 14, "read", "is_network_paused")
    require_site(TICK, present, 87, 50, "borrow", "*", "ecs::systems::tick::match_finished")
    require_site(TICK, tick, 121, 48, "read", "simulation_tick", "core::time::MatchRules::director_decision_due")
    require_site(FLOW, ENTRY, 272, 5, "param-mut")
    require_site(FLOW, ENTRY, 278, 65, "borrow", "*", "ai::sensors::extract_director_observations")
    require_site(FLOW, ENTRY, 281, 42, "borrow", "*", PREFIX+"build_director_context")
    # No test-only direct invocation, observed no-op or arbitrary provider can establish ordinary credit.
    callers = {(s.body,s.line,s.column,s.call) for s,t in sites.items() if s.target == SIM and
               s.call in (ENTRY,NEURAL,FALLBACK) and s.place == "*" and t & profiles}
    need(callers == {(head+closure,203,17,ENTRY), (provider,408,9,ENTRY),
                     (ENTRY,284,54,NEURAL), (ENTRY,286,45,FALLBACK)}, "ordinary dispatch set")
    for body, (count, digest) in RAW.items():
        members = sorted(s for s in sites if s[:3] == (SIM,FLOW,body))
        provenance = [(s[3:],sorted(sites[s]),[]) for s in members]
        need(len(members) == count and
             sha256(json.dumps(provenance,separators=(",",":")).encode()).hexdigest() == digest,
             "complete action provenance: "+body)
    for body, line, slots in ((NEURAL, 292, ((357,47),(369,47),(384,47))),
                              (FALLBACK, 440, ((464,51),(538,39)))):
        require_site(FLOW, body, line, 5, "param-mut")
        for n,c in slots:
            require_site(FLOW, body, n,c, "borrow-mut","directors","ecs::directors::DirectorTable::first_mut")
        for n,c in (((360,24),(372,24),(387,24)) if body == NEURAL else ((465,24),(547,16),(555,16),(561,16))):
            require_site(FLOW, body,n,c,"borrow-mut","~directors[]","ecs::directors::DirectorMut::<'_>::spend_points")
    return require_site


def terminals():
    """Ordered logical accesses with lazy branch guards. A failed spend in a taken
    fallback branch does not try a different branch. Grades are sampled after the
    (optional) earlier altar/recruit stage, not from observations or a prior tick.
    """
    for action, grade, start, cost in ((17,"fury",358,100),(18,"carapace",370,120),(19,"pestilence",385,150)):
        path = f"Some(net); altar stage returned; action={action}; Some(first_mut)"
        field = "grade_"+grade
        yield NEURAL,start,21,"read",field,path
        path += f"; {grade}<MAX"
        yield NEURAL,start+1,42,"read",field,path
        yield NEURAL,start+3,26,"rmw",field,path+f"; spend({cost}*({grade}+1)) succeeded"
    gate = "None(net); cooldown<=0 && points>=BLOOD_ALTAR_COST && draw<priority; attempted candidate 0..8"
    yield FALLBACK,460,36,"read","boss_pos",gate
    paid = gate+"; can_place && Some(first_mut) && spend(BLOOD_ALTAR_COST)"
    # Assignment evaluates RHS first, no implicit read of the old cooldown.
    yield FALLBACK,466,53,"read","altar_max_cooldown",paid
    yield FALLBACK,466,26,"write","altar_cooldown",paid
    base = "None(net); altar and recruitment stages returned; Some(first_mut)"
    for n,c,k in ((539,35,"fury"),(540,39,"carapace"),(541,41,"pestilence")):
        yield FALLBACK,n,c,"read","grade_"+k,base+f"; compute {k} cost"
    for grade,line,pointcol,refcol,furycol in (("pestilence",543,13,17,47),("carapace",551,20,17,45)):
        field = "grade_"+grade
        yield FALLBACK,line,pointcol,"read","points",base
        funds = base+f"; points>={grade}_cost"
        yield FALLBACK,line+1,17,"read",field,funds
        limit = funds+f"; {grade}<MAX"
        yield FALLBACK,line+2,refcol,"read",field,limit
        yield FALLBACK,line+2,furycol,"read","grade_fury",limit
        yield FALLBACK,line+5,18,"rmw",field,limit+f"; {grade}<=fury && spend({grade}_cost)"
        base += f"; !({grade} affordable && {grade}<MAX && {grade}<=fury)"
    yield FALLBACK,559,20,"read","points",base
    yield FALLBACK,560,17,"read","grade_fury",base+"; points>=fury_cost"
    yield FALLBACK,563,14,"rmw","grade_fury",base+"; points>=fury_cost && fury<MAX && spend(fury_cost)"


def verify_actions(sites, phases, owners, data, registry, rules, profiles, src):
    types = check_sources(src,owners,data,rules)
    app_src = src[MAIN].splitlines()
    assert_ordinary_boss = (
        app_src[1631].strip()=="let local_boss = game_role == crate::render::main_menu::GameRole::Boss;"
        and app_src[1637].strip()=="if local_boss {"
        and "let Some(summary) = step_runtime_world_tick_with_presentation(" in app_src[1659]
    )
    need(assert_ordinary_boss, "local Boss invocation guard")
    check_routes(phases,registry)
    exact = typed_paths(sites,profiles)
    output = StringIO()
    w = csv.writer(output,delimiter="\t",lineterminator="\n")
    w.writerow(["target","file","body","line","column","expanded","mode","place","call",
                "normal/test","caller","selected_phase","owner","mask","direction","type","slot","status","guard"])
    links, seen = {}, set()
    for body,n,c,mode,key,guard in terminals():
        roster = key == "boss_pos"
        place = "bosses.boss_pos[]" if roster else "~directors[]."+key
        s = exact(FLOW,body,n,c,mode,place)
        need(s not in seen, "duplicate terminal")
        seen.add(s)
        arm = "neural_apply" if body == NEURAL else "fallback_apply"
        if roster:
            phase, owner, mask, ty, status = "-", ROSTER, PRIMARY, "Vec2", "HOLD:missing-apply-owner-and-join"
            need((n,c,mode) == (460,36,"read"), "unreviewed roster terminal")
        else:
            phase,owner,mask,ty,status = P6+arm,DIRECTOR,MASK,types[key],"conditional-current"
            links[s] = {(phase,owner)}
        w.writerow([*s,"64/64",P2+arm,phase,owner,mask,{"read":"R","write":"W","rmw":"RW"}[mode],
                    ty,"primary[0]" if roster else "first_mut[0]",status,guard])
    need(len(links) == 27 and len(seen)==28 and seen == {s for s in sites if
         s.target == SIM and s.file == FLOW and s.body in RAW and s.mode in ("read","write","rmw")},
         "terminal coverage")
    return output.getvalue(),links
