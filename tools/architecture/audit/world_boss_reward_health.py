"""Typed Health::heal may-effects on the two ordinary P1 obelisk reward routes."""
from hashlib import sha256

from collect_world import SIM, require

NAME = "world-boss-reward-health.tsv"
FILE = "src/ecs/systems/combat.rs"
COOP = "src/ecs/systems/coop.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
BOSSES = "src/ecs/bosses.rs"
TABLE = "src/ecs/table.rs"
HP = "src/ecs/components/combat.rs"
SEALS = {
    FILE: "a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88",
    COOP: "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53",
    TICK: "541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18",
    WORLD: "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
    BOSSES: "53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2",
    TABLE: "f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2",
    HP: "48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4",
}
HEAL = "ecs::components::combat::Health::heal"
ALIVE = "ecs::components::combat::Health::is_alive"
ROW = "ecs::bosses::BossTable::row_mut"
CB = "ecs::systems::combat::"
CP = "ecs::systems::coop::"
DEATH = CB + "collect_structure_deaths_and_rewards"
RELIC = CB + "grant_boss_relic_reward"
POST = CP + "update_post_effects_tick_inner"
COMBAT = CP + "update_all_boss_combat_with_presentation"
STEP = "ecs::systems::tick::advance_tick"
PHASE = "P1.combat.structure_deaths"
DATASET = "kernel.boss.roster"
MASK = "bh@after_combat"
EPOCH = "same Combat barrier epoch, serial TTL/HP/compaction changes; committed information may differ after each ordered pass"
NORM = {f"N{i:02}" for i in range(64)}
BOTH = NORM | {s.lower() for s in NORM}
ROUTE = "tick:154:56 > coop:428:60 > coop:374 any_boss_alive true > coop:375:84 > combat:434:56 > retired/reset event:1356 > obelisk:1402 > actor:1409"
GUARDS = {
    (1413, 25): (DEATH, ROUTE + " > :1410 row_mut > :1412 this actor alive",
                 "R current/max; W current after evaluating current + 0.15 * max and clamping to max; :1413:49 argument read remains separate"),
    (1647, 9): (RELIC, ROUTE + " > :1415 nonhuman > :1424:83 same actor > :1635 row_mut > :1636-:1637 no relic choice",
                "R current and new same-row max from :1646; W current after min(current + 250.0, max); no individual alive test on fallback"),
}
POINTS = (
    (TICK, STEP, 154, 56, "borrow-mut", "*", POST),
    (COOP, POST, 428, 60, "borrow-mut", "*", COMBAT),
    (COOP, COMBAT, 374, 8, "borrow", "*", "ecs::world::World::any_boss_alive"),
    (COOP, COMBAT, 375, 84, "borrow-mut", "*", CB+"update_combat_with_presentation"),
    (FILE, CB+"update_combat_with_presentation", 434, 56, "borrow-mut", "*", DEATH),
    (FILE, DEATH, 1410, 40, "borrow-mut", "bosses", ROW),
    (FILE, DEATH, 1412, 24, "borrow", "~bosses[].boss_health", ALIVE),
    (FILE, DEATH, 1413, 49, "read", "~bosses[].boss_health.max", ""),
    (FILE, DEATH, 1415, 25, "read", "~bosses[].human_controlled", ""),
    (FILE, DEATH, 1424, 83, "borrow-mut", "*", RELIC),
    (FILE, RELIC, 1635, 24, "borrow-mut", "bosses", ROW),
    (FILE, RELIC, 1636, 73, "borrow", "~bosses[].boss_inventory", "ecs::systems::boss_ai::generate_relic_choices"),
    (FILE, RELIC, 1646, 9, "rmw", "~bosses[].boss_health.max", ""),
)
PRIOR_MAX = {"scope": PHASE, "source": FILE, "line": "1646", "column": "9",
             "place": "~bosses[].boss_health.max", "mode": "rmw", "reads": MASK, "writes": MASK,
             "dataset": DATASET, "previous_status": "missing-W",
             "via": FILE+":434>"+FILE+":1424", "transfer": "-"}


def key(n, col):
    body, _, _ = GUARDS[n, col]
    return SIM, FILE, body, n, col, False, "borrow-mut", "~bosses[].boss_health", HEAL


def expected():
    return {key(*point): {(PHASE, DATASET)} for point in GUARDS}


def require_binding(site, pairs, tags):
    require(site in expected() and pairs == expected()[site] and tags == BOTH,
            "wrong boss reward heal terminal, phase, owner or cfg")


def sources(root):
    out = {}
    for path, pin in SEALS.items():
        file = root / path
        require(file.resolve().is_relative_to((root/"src").resolve()), "boss reward source escape")
        raw = file.read_bytes()
        require(sha256(raw).hexdigest() == pin, "boss reward source drift: " + path)
        out[path] = raw.decode("utf8")
    return out


def report(texts):
    head = "target file body line column expanded mode place call phase owner read_mask write_mask terminal_type route effect call_sha256 leaf_sha256"
    out = ["\t".join(head.split())]
    for (n,col),(_,guard,effect) in sorted(GUARDS.items()):
        out.append("\t".join(map(str, (*key(n,col), PHASE, DATASET, MASK, MASK,
                                     "BossTable.boss_health:Column<Health>; current/max:f32",
                                     guard, effect,
                                     sha256(texts[FILE].splitlines()[n-1].encode()).hexdigest(),
                                     sha256(texts[HP].splitlines()[60].encode()).hexdigest()))))
    return "\n".join(out) + "\n"


def verify_registry(phases, resources, owners, data, registry, rules, leaves):
    def one(rows, name, field="id"):
        match = [r for r in rows if r[field] == name]
        require(len(match) == 1, "missing/duplicate boss reward registry: " + name)
        return match[0]

    auth = one(registry["authority_resources"], "bh")
    require(owners["bosses"] == DATASET and resources["bh"] == auth and
            (auth["owner"],auth["dataset"],auth["source"],auth["line"]) ==
            ("BossTable",DATASET,WORLD,238), "boss reward wrong physical owner")
    phase = phases[PHASE]
    gate = phases["P1.combat.route"]
    require(gate == one(registry["systems"],"P1.combat.route")
            and (gate["query"],gate["order"],gate["cfg"]) ==
            ("global Combat iff any Boss alive","once after MovementDone","stock_and_diagnostic")
            and all(gate["source_refs"].count(COOP+":"+str(n))==1 for n in (374,375,428)),
            "boss reward missing living Combat gate")
    require(phase == one(registry["systems"], PHASE) and
            (phase["cfg"], phase["parallelism"], phase["order"]) ==
            ("living_combat", "serial", "after mob deaths") and
            all(phase["source_refs"].count(FILE+":"+str(n))==1 for n in (433,434,436,1356)),
            "boss reward wrong scheduled phase")
    require(phase["resources"].count(DATASET)==1 and
            one(registry["dataset_system_join"],DATASET,"dataset")["systems"].count(PHASE)==1 and
            PHASE not in rules.get("join",{}).get(DATASET,()),
            "boss reward reciprocal owner missing or duplicate")
    rule = rules["phase"][PHASE]
    def fields(row, direction):
        return [m for m in row.get(direction,()) if m.split("@",1)[0]=="bh"]
    require(rule.get("at")==FILE+":434" and "within" not in rule and
            rules["delegate"][PHASE]["relic"]==[FILE+":1424",FILE+":1642"],
            "boss reward wrong additive route or delegate")
    require(fields(phase,"reads")==[MASK] and fields(phase,"writes")==[] and
            fields(rule,"reads")==[] and fields(rule,"writes")==[MASK] and
            registry["editions"]["after_combat"]==EPOCH,
            "boss reward wrong epoch, unproven write or duplicate base mask")
    ds = one(data["datasets"], DATASET)
    st = one(data["physical_storage"], "storage.BossTable")
    require(ds["classification"]=="authoritative plus cosmetic nickname/skin projection" and
            ds["related_physical_storage_ids"].count("storage.BossTable")==1 and
            (st["storage_type"],st["current_family"],st["owner_authority"])==
            ("BossTable",DATASET,WORLD+":424") and st["column_root_types"].count("boss_health: Health")==1
            and all(leaves["BossTable"].count(["boss_health."+f,"f32"])==1 for f in ("current","max")),
            "boss reward physical column or leaf drift")


def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,records,effects,linked,leaves,used):
    require(set(texts)==set(SEALS) and all(sha256(texts[f].encode()).hexdigest()==v for f,v in SEALS.items()),
            "boss reward source drift")
    leaf = texts[HP].splitlines()
    require(leaf[59].strip()=="pub fn heal(&mut self, amount: f32) {" and
            leaf[60].strip()=="self.current = (self.current + amount).min(self.max);",
            "boss reward missing Health assignment")
    verify_registry(phases,resources,owners,data,registry,rules,leaves)
    require(tags==NORM, "boss reward ordinary profiles")

    def point(path, body, n, col, mode, place, call):
        found = [s for s in sites if s[:5]==(SIM,path,body,n,col)]
        require(len(found)==1 and found[0][5:]==(False,mode,place,call) and sites[found[0]]==BOTH,
                f"wrong boss reward typed route or terminal: {path}:{n}:{col}")
        return found[0]

    prior = {n:point(*p) for p in POINTS if (n:=p[2]) in (1413,1646)}
    for p in POINTS:
        point(*p)
    prior_r = (PHASE,"bh","bh",DATASET,"R","present",FILE)
    prior_w = (PHASE,"bh","bh",DATASET,"RW","missing-W",FILE)
    require(prior[1413] in records.get(prior_r,()) and prior[1646] in records.get(prior_w,())
            and [r for r in effects if (r["source"],r["line"],r["column"])==(FILE,"1646","9")]==[PRIOR_MAX],
            "boss reward prior max argument or store must remain separate")
    result = {}
    for n,col in GUARDS:
        s = point(FILE, GUARDS[n,col][0], n,col,"borrow-mut","~bosses[].boss_health",HEAL)
        require(pending.get(s)=="borrow-mut" and s not in used and not linked.get(s),
                "boss reward missing pending terminal or duplicate witness")
        require(not any(s in group for group in records.values()) and not any(
                (r["source"],r["line"],r["column"])==(FILE,str(n),str(col)) for r in effects),
                "boss reward terminal already present in literal masks or effects")
        result[s] = {(PHASE,DATASET)}
        require_binding(s,result[s],sites[s])
    return report(texts), result
