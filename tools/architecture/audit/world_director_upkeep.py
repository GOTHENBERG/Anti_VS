"""Ordinary tick -> DirectorTable::iter_mut: exact guarded value effects.

One static site per span, NOT invocation counts. The phase's read mask is
its external input, not a snapshot to be read after the local :31 write.
No credit for iterators, borrowed cooldown arrays, audit callers, or policy.
"""
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "world-director-upkeep.tsv"
FILE = "src/ecs/systems/director.rs"
TICK = "src/ecs/systems/tick.rs"
WORLD = "src/ecs/world.rs"
TABLE = "src/ecs/table.rs"
DECL = "src/ecs/directors.rs"
TIME = "src/core/time.rs"
RNG = "src/core/random.rs"
PROBE = "src/ai/fitness_audit_pairs.rs"
BODY = "ecs::systems::director::update_director"
PHASE = "P1.dec.upkeep"
OWNER = "kernel.director"
SEALS = {
    PROBE: "8b23cc548a6a5c75372647a64a6b53e7676e002f3ce209c308bbbacb540bcb07",
    FILE: "bac2afd5c8cf7a02a9b77946e5ae112681a7c384ab941d12c7872bdf805d5213",
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    DECL: "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
    TIME: "e6e764ca6cf54320cc1eb4eac6ff2f5df7076d95cfaead07e485623db9e1364b",
    RNG: "2f124435beafa4bf455ae5a42c33fbbb8264cabfd56741265f5e81b43314efcf",
}
ALTAR = ":16 > 0.0"
WALL = ":26 > 0.0"
PAY = ":32 >= 2.0 on result of :31"
ENTRY = "di@command"
T1 = "same-row local result :31 (before :33)"
# In evaluation order; for assignments the RHS is evaluated before the store.
# :31 produces an internal value that escapes only if :32 is false.
SPEC = (
    (6,10,"rmw","time_since_last_spawn","each",ENTRY,"old + dt"),
    (16,13,"read","altar_cooldown","each",ENTRY,"-"),
    (17,42,"read","altar_cooldown",ALTAR,ENTRY,"-"),
    (17,14,"write","altar_cooldown",ALTAR,"-","(:17:42 - dt).max(0.0)"),
    (26,13,"read","wall_cooldown","each",ENTRY,"-"),
    (27,41,"read","wall_cooldown",WALL,ENTRY,"-"),
    (27,14,"write","wall_cooldown",WALL,"-","(:27:41 - dt).max(0.0)"),
    (31,10,"rmw","income_timer","each",ENTRY,"old + dt; superseded iff :32 true"),
    (32,13,"read","income_timer","each",T1,"-"),
    (33,14,"rmw","income_timer",PAY,T1,"result :31 - 2.0 once"),
    (38,34,"read","income_rate",PAY,ENTRY,"-"),
    (38,14,"rmw","points",PAY,ENTRY,"old + (:38:34 + altar_income from :35-37)"),
)


def sources(root):
    base = (root / "src").resolve()
    require(all((root / p).resolve().is_relative_to(base) for p in SEALS), "outside src")
    return {p: (root / p).read_text("utf8") for p in SEALS}


def source_contract(texts, rules, data):
    for path, expected in SEALS.items():
        require(sha256(texts[path].encode()).hexdigest() == expected, "source changed: " + path)
        # A local source seal is necessary for the four sources outside world-effects.
        default = expected if path in (FILE, TIME, RNG, PROBE) else None
        require(rules["sources"].get(path, default) == expected, "stale source: " + path)

    def at(path, wanted):
        lines = texts[path].splitlines()
        for n, expr in wanted.items():
            require(lines[n-1].strip() == expr, f"changed layout/flow {path}:{n}")

    at(PROBE, {73:"fn with_altar_income_probe(live_altar: bool) -> f32 {",
               74:"let mut world = World::seeded(88, true);",
               84:"for _ in 0..20 {",85:"update_director(&mut world, 2.0);"})
    at(TIME, {4:"pub const SIM_TICKS_PER_SECOND: u32 = 20;",
              5:"pub const FIXED_SIM_DT: f32 = 1.0 / SIM_TICKS_PER_SECOND as f32;"})
    at(RNG, {76:"let result = run();"})
    at(WORLD, {153:"pub struct DirectorState {", 155:"pub points: f32,",
               451:"pub directors: super::directors::DirectorTable,",
               648:"let (result, updated) = with_game_rng(self.simulation_rng, || run(self));"})
    at(TICK, {68:"world.simulation_tick >= world.match_rules.cap_ticks() || !world.any_boss_alive()",
              87:"if world.is_network_paused || match_finished(world) {", 88:"return None;",
              90:"Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,",
              115:"world.simulation_tick += 1;", 116:"world.game_time = ticks_to_seconds(world.simulation_tick);",
              117:"let dt = FIXED_SIM_DT;", 120:"director::update_director(world, dt);",
              121:"if MatchRules::director_decision_due(world.simulation_tick) {",
              122:"director_decision(world, presentation);"})
    at(DECL, {4:"DirectorTable, DirectorState, DirectorRef, DirectorMut, DirectorIterMut {",
              5:"copy {", 25:"}", 26:"borrow {", 27:"}"})
    at(TABLE, {191:"pub fn iter_mut(&mut self) -> $iter_mut<'_> {",
               194:"$($copy: self.$copy.iter_mut(),)*", 236:"type Item = $row_mut<'a>;",
               240:"$first: self.$first.next()?,",241:"$($copy: self.$copy.next()?,)*"})
    at(FILE, {4:"for director in world.directors.iter_mut() {",
              6:"*director.time_since_last_spawn += dt;",
              9:"for cd in &mut *director.squad_cooldowns {",
              16:"if *director.altar_cooldown > 0.0 {",
              17:"*director.altar_cooldown = (*director.altar_cooldown - dt).max(0.0);",
              19:"for cooldown in &mut *director.altar_tier_cooldowns {",
              26:"if *director.wall_cooldown > 0.0 {",
              27:"*director.wall_cooldown = (*director.wall_cooldown - dt).max(0.0);",
              31:"*director.income_timer += dt;",32:"if *director.income_timer >= 2.0 {",
              33:"*director.income_timer -= 2.0;",
              35:"let altar_income = world.structures.structure_type.iter().zip(world.structures.health.iter())",
              36:".filter(|&(&kind, health)| crate::content::structures::is_altar_structure_type(kind) && health.is_alive())",
              37:".count() as f32 * 3.0;",38:"*director.points += *director.income_rate + altar_income;"})
    storage, = [r for r in data["physical_storage"] if r["storage_type"] == "DirectorTable"]
    columns = ["".join(s.partition("//")[0].split()).removesuffix(",")
               for s in texts[DECL].splitlines()[5:24]]
    require(storage["id"] == "storage.DirectorTable" and storage["owner_authority"] == WORLD+":451" and
            storage["current_family"] == OWNER and storage["physical_columns"] == len(set(columns)) == 19 and
            columns == ["".join(s.split()) for s in storage["column_root_types"]] and
            storage["order"] == "physical insertion order; do not infer id sorting", "wrong physical owner")
    require(all(field+":f32" in columns for _,_,_,field,*_ in SPEC), "not a scalar column")


def registry_contract(phases, resources, owners, data, registry):
    row = phases[PHASE]
    editions = registry["editions"]
    require(editions["command"] == "ordered positive commands applied before tick; wrapper also captures paused state before matching script command"
            and editions["now"] == "current same tick, honoring earlier writer order", "wrong edition")
    require(row["id"] == PHASE and row["checkpoint"] == "P1" and
            row["cfg"] == "stock_and_diagnostic" and row["parallelism"] == "serial" and
            row["source_refs"] == [TICK+":120",FILE+":4",FILE+":35"] and
            row["query"] == "packed Directors and aligned living altar type/HP" and
            row["source_epoch"] == "explicit before/current/active/derived/grant tags defined in phases and P1 editions" and
            row["order"] == "before callback" and row["apply"] == "cooldowns and earned points immediately" and
            row["reduction"] == "one cadence subtract, ordered f32 fold" and
            row["reads"] == [ENTRY,"st@command","rules@now"] and row["writes"] == ["di@now"],
            "wrong upkeep contract")
    for phase, ref in (("P1.entry.gate",TICK+":87"), ("P1.rng.lease",WORLD+":648"),
                       ("P1.dec.clock",TICK+":116"), ("P1.dec.callback",TICK+":121"),
                       ("P1.dec.callback",TICK+":122")):
        require(phases[phase]["source_refs"].count(ref) == 1, "missing tick anchor")
    require(phases["P1.dec.callback"]["order"] == "after upkeep before Boss loop" and
            phases["P1.dec.clock"]["writes"] == ["clock@now"], "changed clock/callback")
    for a,b,contract in (("P1.dec.clock", PHASE, "clock and ordinary gate before Director upkeep"),
                         (PHASE,"P1.dec.callback","same current Director, callback may no-op by role")):
        require(registry["fences"].count({"from":a,"to":b,"contract":contract}) == 1 and not any(
            (r["from"],r["to"]) == (b,a) for r in registry["fences"]), "lost or inverted fence")
    for key, owner, dataset in (("di","DirectorTable",OWNER), ("st","StructureTable","kernel.structures"),
                                ("rules","World","kernel.core.time-and-random")):
        res = resources[key]
        reverse, = [r for r in registry["dataset_system_join"] if r["dataset"] == dataset]
        require(res["id"] == key and res["owner"] == owner and res["dataset"] == dataset and
                row["resources"].count(dataset) == reverse["systems"].count(PHASE) == 1,
                "wrong resource/reciprocal join " + key)
    di = resources["di"]
    ds, = [r for r in data["datasets"] if r["id"] == OWNER]
    require(owners["directors"] == OWNER and owners["structures"] == "kernel.structures" and
            di["source"] == WORLD and di["line"] == 155 and
            di["type"] == "points/income_rate/income_timer/time_since_last_spawn/altar_cooldown/wall_cooldown:f32+squad:[f32;16]+altar_tier:[f32;15]" and
            ds["classification"] == "authoritative" and
            ds["owner_key_lifetime"] == "World.directors table, match role, not per-boss input" and
            ds["related_physical_storage_ids"] == ["storage.DirectorTable"], "authority/lifetime mismatch")


def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,records,linked):
    """Return TSV and Site -> {(phase,dataset)}. Prerequisites: checked upstream
    HIR, registry, check_links, masks and current residual pending reasons.
    """
    source_contract(texts, rules, data)
    registry_contract(phases, resources, owners, data, registry)
    require(tags == {f"N{i:02}" for i in range(64)}, "profiles")
    both = tags | {t.lower() for t in tags}
    lookup = {}
    for s in sites:
        if s.target == SIM and s.file in (FILE,TICK,WORLD,PROBE):
            lookup.setdefault((s.file,s.line,s.column), []).append(s)

    def exact(path,body,n,c,mode,place,call=""):
        hits = lookup.get((path,n,c), ())
        require(len(hits)==1, f"missing or ambiguous typed span {path}:{n}:{c}")
        s = hits[0]
        require(not s.expanded and (s.body,s.mode,s.place,s.call) == (body,mode,place,call)
                and sites[s] == both, f"typed mismatch {s}")
        return s

    tick = "ecs::systems::tick::"
    step = tick+"step_match_with_presentation"
    gate = tick+"match_finished"
    advance = tick+"advance_tick"
    lease = "ecs::world::World::run_authoritative"
    pause = exact(TICK,step,87,14,"read","is_network_paused")
    exact(TICK,step,87,50,"borrow","*",gate)
    exact(TICK,gate,68,11,"read","simulation_tick")
    exact(TICK,gate,68,36,"read","match_rules","core::time::MatchRules::cap_ticks")
    exact(TICK,gate,68,64,"borrow","*","ecs::world::World::any_boss_alive")
    exact(TICK,step,90,10,"borrow-mut","*",lease)
    exact(TICK,step+"::{closure#0}",90,35,"param-mut","*")
    exact(TICK,step+"::{closure#0}",90,69,"borrow-mut","*",advance)
    rng = exact(WORLD,lease,648,52,"read","simulation_rng","core::random::with_game_rng")
    exact(WORLD,lease+"::{closure#0}",648,75,"borrow-mut","*","<indirect>")
    exact(TICK,advance,109,5,"param-mut","*")
    exact(TICK,advance,115,11,"rmw","simulation_tick")
    clock = exact(TICK,advance,116,11,"write","game_time")
    direct = exact(TICK,advance,120,31,"borrow-mut","*",BODY)
    exact(TICK,advance,121,48,"read","simulation_tick","core::time::MatchRules::director_decision_due")
    exact(TICK,advance,122,27,"borrow-mut","*","<indirect>")
    # This other compiled caller loops 20 times with dt=2.0 on a seeded local
    # world. It is NOT an authority tick. Record its exclusion; never bind it.
    probe = exact(PROBE,"ai::fitness_audit_pairs::with_altar_income_probe",85,30,"borrow-mut","*",BODY)
    require({s for s in sites if s.target == SIM and s.call == BODY and sites[s] & tags} == {direct,probe},
            "review additional normal callers")
    for s,name in ((pause,"P1.entry.gate"), (rng,"P1.rng.lease"), (clock,"P1.dec.clock")):
        require(linked.get(s,[]).count(name) == 1, "missing upstream tick proof")

    param = exact(FILE,BODY,3,24,"param-mut","*")
    into = "std::iter::IntoIterator::into_iter"
    held = {exact(FILE,BODY,4,27,"borrow-mut","directors","ecs::directors::DirectorTable::iter_mut"),
            exact(FILE,BODY,9,25,"borrow-mut","~directors[].squad_cooldowns",into),
            exact(FILE,BODY,19,31,"borrow-mut","~directors[].altar_tier_cooldowns",into)}
    st = {exact(FILE,BODY,35,c,"borrow","structures."+field,"core::slice::<impl [T]>::iter")
          for c,field in ((38,"structure_type"), (81,"health"))}
    require(all(linked.get(s,[]).count(PHASE) == 1 for s in st), "prior altar-input anchors")
    lines = ["target\tfile\tbody\tline\tcolumn\tmode\tplace\tphase\tdataset\tcolumn_type\trow\tguard\tinput_value\toutput_mask\toperation"]
    links = {}
    for n,c,mode,field,guard,origin,operation in SPEC:
        s = exact(FILE,BODY,n,c,mode,"~directors[]."+field)
        direction = directions(s)
        expected = (PHASE,"di","di",OWNER,direction,"present",FILE)
        actual = [key for key, group in records.items() for site in group if site == s]
        require(actual == [expected] and resource_for(s) == "di" and not linked.get(s) and
                pending.get(s) == "mask-only" and s not in links, f"not uniquely pending: {s}")
        require((origin == T1) == (n in (32,33)) and (origin == "-") == ("R" not in direction)
                and (operation == "-") == ("W" not in direction), "wrong internal flow")
        links[s] = {(PHASE,OWNER)}
        output = "di@now" if "W" in direction else "-"
        lines.append("\t".join(map(str,(*s[:5],mode,s.place,PHASE,OWNER,"f32","each yielded DirectorMut",
                                       guard,origin,output,operation))))
    scope = {s for s in sites if s.target==SIM and s.file==FILE and s.body==BODY}
    require(len(links)==12 and scope == {param}|held|st|set(links), "unreviewed operation")
    require({s for s in scope if s in pending} == held|set(links) and
            all(pending[s] == "borrow-mut" for s in held), "borrow/anchor classification changed")
    return "\n".join(lines)+"\n", links
