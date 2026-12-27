"""Conditional R witnesses, never W, for the P6 Director economy source block.

Observe explicit run_director_decision -> extract_director_observations only.
The typed HIR places are *uses of a copied value*, not a measurement of
memory fetches. No credit for a borrow, downstream strategies or other callers.
"""
import csv
from hashlib import sha256
from io import StringIO
import json
import re

from collect_world import ROOT, SIM, require

FILE = "src/ai/sensors.rs"
FLOW = "src/ai/simulation.rs"
TICK = "src/ecs/systems/tick.rs"
TABLE = "src/ecs/table.rs"
DECL = "src/ecs/directors.rs"
WORLD = "src/ecs/world.rs"
BODY = "ai::sensors::extract_director_observations"
ENTRY = "ai::simulation::run_director_decision"
P6 = "P6.AI1.director_"
PHASE = P6 + "economy"
OWNER = "kernel.director"
MASK = "world.director.current"
FIRST = "ecs::directors::DirectorTable::first"

# Reviewed source, not live-discovered policy. Check all inputs in LF/UTF-8.
PINS = {
    FILE: "97db0661e83f060d9d54e7a85a3c8d3520a77e8ca660b8833568be181731ace4",
    FLOW: "46cb0191d27acf46ed3657100d110eaee484c220741ee4e90c32351100167c8f",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    DECL: "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
}
# Each typed rustc span begins at the receiver dir in dir.field, not the field token.
SPANS = {
    "points": ((1286,19),(1286,33),(1294,27),(1296,52)),
    "income_rate": ((1287,19),(1287,38)),
    "altar_cooldown": ((1288,20),(1296,23)),
    "grade_fury": ((1289,19),(1289,44),(1298,22)),
    "grade_carapace": ((1290,19),(1290,48),(1299,26)),
    "grade_pestilence": ((1291,19),(1291,50),(1300,28)),
    "total_points_spent": ((1292,19),(1292,45),(1295,26)),
    "time_since_last_spawn": ((1297,28),),
    "squad_cooldowns": ((1301,27),),
}

def sources(root=ROOT):
    return {k:(root/k).read_text("utf8") for k in PINS}


def bind_source(src, rules, data):
    for path, expected in PINS.items():
        require(sha256(src[path].encode()).hexdigest() == expected, "source drift " + path)
        require(rules["sources"].get(path, expected) == expected, "registry source drift " + path)
    require(rules["sources"].get(TABLE) == PINS[TABLE], "generated row mapping not pinned")
    require(src[WORLD].splitlines()[450].strip() == "pub directors: super::directors::DirectorTable,",
            "wrong world receiver")
    # Copy roots only: first() -> get(0) -> conditional row(0); no ID lookup.
    layout = src[DECL].splitlines()
    require(layout[4].strip() == "copy {" and layout[25].strip() == "borrow {" and
            layout[26].strip() == "}", "review copy layout")
    actual = ["".join(line.partition("//")[0].split()).removesuffix(",") for line in layout[5:24]]
    storage, = [r for r in data["physical_storage"] if r["storage_type"] == "DirectorTable"]
    require(storage["current_family"] == OWNER and storage["owner_authority"] == WORLD+":451" and
            storage["physical_columns"] == len(actual) == 19 and
            actual == ["".join(v.split()) for v in storage["column_root_types"]],
            "physical column mapping")
    columns = dict(item.split(":",1) for item in actual)
    require(len(columns)==19 and set(SPANS) <= columns.keys(), "ambiguous Director column")
    block = src[FILE].splitlines()
    require(block[1284].strip()=="if let Some(dir) = world.directors.first() {" and
            block[1301].strip()=="}" and "dir.altar_cooldown <= 0.0 && dir.points" in block[1295],
            "optional/short-circuit guard")
    actual_spans={(n, m.start()+1, m[1]) for n in range(1286,1302)
                  for m in re.finditer(r"\bdir\.(\w+)",block[n-1])}
    require(actual_spans == {(n,c,k) for k,l in SPANS.items() for n,c in l}, "field span drift")
    return columns


def phase_contract(registry, phases, data, owners):
    row=phases[PHASE]
    require(owners["directors"] == OWNER and OWNER in row["resources"] and
            MASK in row["reads"] and MASK not in row["writes"] and
            row["source_epoch"] == "first current Director, current alive mobs, current rules/clock" and
            "director.obs.economy" in row["writes"] and row["checkpoint"]=="P6",
            "expected current P6 economy owner, source epoch and mask")
    join, = [r for r in registry["dataset_system_join"] if r["dataset"] == OWNER]
    dataset, = [d for d in data["datasets"] if d["id"] == OWNER]
    require(join["systems"].count(PHASE)==1 and dataset["classification"]=="authoritative" and
            dataset["owner_key_lifetime"]=="World.directors table, match role, not per-boss input",
            "reciprocal Director ownership or lifetime drift")
    for phase, path, positions in (
            (P6+"gate",FLOW,(270,278,281,282,284,286)),(PHASE,FILE,(1276,1320)),
            (P6+"inventory",FILE,(1395,)),("P2.ai.director_observations",FILE,(1148,)),
            ("P1.dec.callback",TICK,(121,122)),("P1.dec.upkeep",TICK,(120,)),
            ("P2.ai.director_dispatch",FLOW,(270,278)),("P2.ai.headless_tick_provider",FLOW,(200,201)),
            ("P2.ai.director_presented_provider",FLOW,(403,406))):
        require({f"{path}:{n}" for n in positions} <= set(phases[phase]["source_refs"]),
                "missing source entry "+phase)
    for kind in ("neural", "fallback"):
        route, = [r for r in registry["route_examples"] if r["id"]=="P6.director_ordinary_"+kind]
        nodes=route["nodes"]
        require(nodes[:5]==[P6+c for c in ("gate","focus","altars","economy","inventory")] and
                nodes[-1]==P6+kind+"_apply" and
                route["order_edges"]==[f"{a} -> {b}" for a,b in zip(nodes,nodes[1:])] and
                json.loads(route["guard"])=={"callback_due":True,"neural":kind=="neural",
                                             "observe_before_policy":True}, "route order/guard "+kind)
        require(all(MASK not in phases[p]["writes"] for p in nodes[:4]), "earlier policy write")


def verify_director(sites, phases, owners, data, registry, rules, profiles, src):
    """Return (canonical TSV, site -> {(phase,dataset)}), no links for first()."""
    columns=bind_source(src,rules,data)
    phase_contract(registry,phases,data,owners)
    require(profiles=={f"N{i:02}" for i in range(64)}, "all normal profiles required")
    expected_tags = profiles | {p.lower() for p in profiles}

    def exact(path, body, line, col, mode, place, call=""):
        rows=[s for s in sites if s.target==SIM and s.file==path and s.body==body and
              (s.line,s.column)==(line,col)]
        require(len(rows)==1, f"missing or ambiguous typed place {path}:{line}:{col}")
        s=rows[0]
        require(not s.expanded and (s.mode,s.place,s.call)==(mode,place,call) and
                sites[s]==expected_tags, f"typed guard/receiver/cfg mismatch: {s}")
        return s

    # The indirect FnOnce at :122 is intentionally NOT a resolved HIR callee.
    # Tick time follows from the pinned dispatch block and concrete provider
    # closures. No attribution to every possible caller of the sensor.
    tick = "ecs::systems::tick::advance_tick"
    exact(TICK,tick,120,31,"borrow-mut","*","ecs::systems::director::update_director")
    exact(TICK,tick,121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due")
    exact(TICK,tick,122,27,"borrow-mut","*","<indirect>")
    exact(FLOW,"ai::simulation::run_headless_simulation_inner",200,39,"borrow-mut","*",
          "ecs::systems::tick::step_match")
    exact(FLOW,"ai::simulation::run_headless_simulation_inner::{closure#0}",203,17,"borrow-mut","*",ENTRY)
    exact(FLOW,"ai::simulation::update_director_policy_with_presentation",408,9,"borrow-mut","*",ENTRY)
    exact(FLOW,ENTRY,272,5,"param-mut","*")
    exact(FLOW,ENTRY,278,65,"borrow","*",BODY)
    exact(FLOW,ENTRY,284,54,"borrow-mut","*","ai::simulation::apply_neural_director_decision")
    exact(FLOW,ENTRY,286,45,"borrow-mut","*","ai::simulation::run_director_fallback")
    exact(FILE,BODY,1148,38,"param-ref","*")
    receiver=exact(FILE,BODY,1285,30,"borrow","directors",FIRST)
    records={receiver:("-", "receiver-only", "if-let-input")}
    links={}
    for field,spans in SPANS.items():
        for line,col in spans:
            site=exact(FILE,BODY,line,col,"read","~directors[]."+field)
            guard="Some(dir)"
            if (line,col)==(1296,52):
                guard+=" && dir.altar_cooldown<=0.0"
            records[site]=(columns[field],"conditional-copy-use",guard)
            links[site]={(PHASE, OWNER)}
    require(len(links)==22 and set(records)=={s for s in sites if s.target==SIM and s.file==FILE and
            s.body==BODY and 1285<=s.line<=1301}, "review added/removed operations")
    buf=StringIO()
    w=csv.writer(buf,delimiter="\t",lineterminator="\n")
    w.writerow([*receiver._fields,"phase","dataset","mask","type","scope","guard","row","normal/test"])
    for s,(ty,reason,guard) in sorted(records.items()):
        phase,mask=(PHASE,MASK) if s in links else ("-","-")
        w.writerow([*s,phase,OWNER,mask,ty,reason,guard,"first-current/slot0","64/64"])
    return buf.getvalue(),links
