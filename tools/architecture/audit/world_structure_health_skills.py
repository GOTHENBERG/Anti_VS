"""S01.3: six explicitly typed Structure health terminals, only the scheduled P1 route."""
from hashlib import sha256

from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-structure-health-skills.tsv"
FILE = "src/ecs/systems/skills.rs"
COOP = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
STRUCT = "src/ecs/structures.rs"
TABLE = "src/ecs/table.rs"
HP = "src/ecs/components/combat.rs"
CONTENT = "src/content/structures.rs"
SEALS = {
  "src/ecs/systems/skills.rs": "1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64",
  "src/ecs/systems/coop.rs": "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53",
  "src/ecs/systems/tick.rs": "541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18",
  "src/ecs/world.rs": "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
  "src/ecs/structures.rs": "fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c",
  "src/ecs/table.rs": "f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2",
  "src/ecs/components/combat.rs": "48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4",
  "src/content/structures.rs": "13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0"
}
BODY = "ecs::systems::skills::update_world_structures_with_presentation"
LOOP = "ecs::systems::coop::update_all_boss_effects_with_presentation"
STEP = "ecs::systems::tick::advance_tick"
PHASE = "P1.skills.structures"
DATASET = "kernel.structures"
MASK = "st@now"
NORM = {f"N{i:02}" for i in range(64)}
BOTH = NORM | {s.lower() for s in NORM}
ROUTE = "tick:150:67 > coop:320 roster loop > coop:333-334:98 only when slot 0 exists and the branch is reached; outside its alive gate, before any later slot"
WALL = ":1773 WALL and alive; :1774 lifetime -= dt; :1775 new lifetime <= 0"
ACT = ":1786 no active obelisk and no live hero; :1788 expired cycle; pick inactive obelisk from nonempty :1797; :1801 get_mut Some; :1802 activate then :1803 timer"
RESET = ":1870-1871 active OBELISK; :1873 row_mut; :1874 timer -= dt; :1875 new timer <= 0; :1876 deactivate first"
ROWS = {
    (1776, 23): ("write", "structures.health[].current", WALL, "store 0.0 into current of the selected slot; no removal or death dispatch"),
    (1804, 21): ("write", "~structures[].health.max", ACT, "store local obelisk_hp from :1798 before :1805; no previous max read"),
    (1805, 21): ("write", "~structures[].health.current", ACT, "store same local obelisk_hp from :1798, not a read of :1804"),
    (1877, 17): ("write", "~structures[].health.max", RESET, "store local obelisk_reset_hp from :1867 into the same row before :1878"),
    (1878, 37): ("read", "~structures[].health.max", RESET, "RHS copies the fresh :1877 max in same row before :1878:17, not old HP"),
    (1878, 17): ("write", "~structures[].health.current", RESET, "store current after RHS :1878:37; independent typed terminal"),
}
CONTEXT = (
    (TICK, STEP, 150, 67, "borrow-mut", "*", LOOP),
    (COOP, LOOP, 320, 27, "borrow", "bosses", "ecs::bosses::BossTable::len"),
    (COOP, LOOP, 334, 98, "borrow-mut", "*", BODY),
    (FILE, BODY, 1801, 46, "borrow-mut", "structures", "ecs::structures::StructureTable::get_mut"),
    (FILE, BODY, 1873, 28, "borrow-mut", "structures", "ecs::structures::StructureTable::row_mut"),
)


def key(n, c):
    mode, place, *_ = ROWS[n, c]
    return SIM, FILE, BODY, n, c, False, mode, place, ""


def expected():
    return {key(n,c): {(PHASE, DATASET)} for n,c in ROWS}


def require_binding(site, pairs, tags):
    require(site in expected() and pairs == expected()[site] and tags == BOTH,
            "wrong Structure HP terminal, phase, owner or cfg")


def sources(root):
    result = {}
    for path, pin in SEALS.items():
        file = root / path
        require(file.resolve().is_relative_to((root/"src").resolve()), "Structure HP source escape")
        raw = file.read_bytes()
        require(sha256(raw).hexdigest() == pin, "Structure HP source drift: " + path)
        result[path] = raw.decode("utf8")
    return result


def check_registry(phases, resources, owners, data, registry, rules, leaves):
    def one(rows, name, field="id"):
        match = [x for x in rows if x[field] == name]
        require(len(match) == 1, "missing/duplicate Structure HP registry: " + name)
        return match[0]

    require(owners["structures"] == DATASET, "wrong Structure HP root owner")
    authority = one(registry["authority_resources"], "st")
    require(resources["st"] == authority and (authority["dataset"], authority["owner"],
            authority["source"], authority["line"]) == (DATASET, "StructureTable", WORLD, 117),
            "wrong Structure HP resource")
    sys = phases[PHASE]
    require(sys == one(registry["systems"], PHASE) and
            (sys["checkpoint"], sys["cfg"], sys["parallelism"], sys["query"], sys["order"]) ==
            ("P1", "stock_and_diagnostic", "serial", "once for actor0 regardless HP after personal branch",
             "before actor1 effects, before post-move grid rebuild") and
            sys["source_refs"].count(COOP+":334") == 1 and rules["phase"][PHASE]["at"] == COOP+":334",
            "wrong Structure HP scheduled route")
    require(sys["resources"].count(DATASET) == 1 and
            one(registry["dataset_system_join"], DATASET, "dataset")["systems"].count(PHASE) == 1,
            "no reciprocal Structure HP owner")
    for side in ("reads", "writes"):
        require([m for m in sys[side] + rules["phase"][PHASE].get(side,[]) if m.partition("@")[0] == "st"] == [MASK],
                "Structure HP wrong or ambiguous mask " + side)
    require(registry["editions"]["now"] == "current same tick, honoring earlier writer order",
            "Structure HP edition drift")

    ds = one(data["datasets"], DATASET)
    st = one(data["physical_storage"], "storage.StructureTable")
    require(ds["classification"] == "authoritative" and
            ds["related_physical_storage_ids"].count("storage.StructureTable") == 1 and
            (st["storage_type"], st["current_family"], st["owner_authority"]) == ("StructureTable", DATASET, WORLD+":446") and
            st["column_root_types"].count("health: Health") == 1 and
            all(leaves["StructureTable"].count(["health."+f,"f32"]) == 1 for f in ("current", "max")),
            "Structure HP physical storage mismatch")


def report(texts):
    head = "target file body line column expanded mode place call phase owner mask direction type route guard evaluation source_line_sha256"
    out = ["\t".join(head.split())]
    for (n,c),(m,p,g,e) in sorted(ROWS.items()):
        out.append("\t".join(map(str, (*key(n,c), PHASE, DATASET, MASK, "R" if m=="read" else "W",
                                     "StructureTable.health:Column<Health>."+p.rsplit(".",1)[1]+":f32",
                                     ROUTE, g, e,
                                     sha256(texts[FILE].splitlines()[n-1].encode()).hexdigest()))))
    return "\n".join(out) + "\n"


def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,records,linked,leaves,used):
    require(set(texts) == set(SEALS) and all(sha256(texts[f].encode()).hexdigest() == v for f,v in SEALS.items()),
            "Structure HP source drift")
    check_registry(phases, resources, owners, data, registry, rules, leaves)
    require(tags == NORM, "Structure HP ordinary profile set")

    def point(path, body, n, c, mode, place, call):
        found = [s for s in sites if s[:5] == (SIM,path,body,n,c)]
        require(len(found)==1 and found[0][5:]==(False,mode,place,call) and sites[found[0]]==BOTH,
                f"wrong Structure HP typed context or cfg: {path}:{n}:{c}")
        return found[0]

    for context in CONTEXT:
        point(*context)
    for (n,c),(m,p,*_) in ROWS.items():
        point(FILE,BODY,n,c,m,p,"")
    outstanding = {s for s in sites if s[:3] == (SIM,FILE,BODY) and pending.get(s) == "mask-only" and s not in used}
    require(outstanding == set(expected()), "Structure HP pending slice drift")
    links = {}
    for (n,c),(m,p,*_) in ROWS.items():
        s = point(FILE,BODY,n,c,m,p,"")
        require(not linked.get(s), "Structure HP already linked")
        expected_mask = (PHASE,"st","st",DATASET,"R" if m=="read" else "W","present",FILE)
        require(resource_for(s) == "st" and directions(s) == expected_mask[4] and
                [mask for mask,group in records.items() if s in group] == [expected_mask],
                "Structure HP literal mask drift")
        links[s] = {(PHASE,DATASET)}
        require_binding(s, links[s], sites[s])
    return report(texts), links
