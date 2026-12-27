"""S01.3: scoped immutable observation through nine named fixture barriers.

The command-committed lane and separate Frame::capture callers are checked as
boundaries, never as phase witnesses. The observer only writes its sidecar.
A particular borrow is credited only when its pinned consumer reads the
named resource; an alias or aggregate capability does not imply payload access.
"""
import csv
from collections import Counter
from hashlib import sha256
from io import StringIO
import json

from check_world import Site
from collect_world import ROOT, SIM, require

NAME = "observer-owners.tsv"
MAIN, ENV, COM = FILES = tuple("src/ecs/observer"+s+".rs" for s in ("", "/environment","/combat_fields"))
SOURCE = dict(zip(FILES, (
    "af88cbe4b92989bed2bd03c42ea7122e98766339e5a5283ae4850145c389ad3f",
    "b93733a7237577724cdb6f39e0853f6096d20ff945e908f779469afce9ba29c3",
    "027f6b9cffd4843f52525ee8f992d5379a6d848c893404e63d669f0234cf95ad")))

TICK = "src/ecs/systems/tick.rs"
COOP = "src/ecs/systems/coop.rs"
REPLAY = "src/replay_fixture.rs"
WORLD = "src/ecs/world.rs"
GRID = "src/core/spatial_grid.rs"
CROWD = "src/core/crowd.rs"
RANDOM = "src/core/random.rs"
SOURCE.update({
    TICK: "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    COOP: "f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    REPLAY: "2b8a22d8948594a25c26469f85f87d0355fe180a1155303a5eef68a2a251fbe0",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    GRID: "14485ab4ba26ea58b73ad632e3c22ee0fd5d46b9f60b1b9ecc4bd4dafbf26092",
    CROWD: "56cb2de0084ab9611fa847f1b9ff963a95e28778c081aee367872d69e7cc5861",
    RANDOM: "2f124435beafa4bf455ae5a42c33fbbb8264cabfd56741265f5e81b43314efcf",
})
MASK = 0xf00000f0f00000f0
ACTIVE = {f"N{i:02}" for i in range(64) if MASK & (1 << i)}
TAGS = ACTIVE | {x.lower() for x in ACTIVE}
SITE_SHA = "c18268e5748a7c2f788426e804fa0c150d1c9fffbf6ad5636262e5ae1c6fc641"
PREFIX = "ecs::observer::Observer::<W>::"
BODY = "ecs::observer::Frame::capture_context"
DERIVED = "ecs::observer::environment::capture_derived"
AUTH = "P7.observer.authority_frame"
DER = "P7.observer.derived_frame"
WRITER = "P7.observer.own_writer"
PHASES = {"A": AUTH, "D": DER, "W": WRITER}

# Exact selected issuer, concrete wrapper and World/RNG input epochs.
TICK_PREFIX = "ecs::systems::tick::"
COOP_BODY = "ecs::systems::coop::update_post_effects_tick_inner"
HEADLESS = "replay_fixture::headless_journal_inner"
ISSUERS = (
    (REPLAY, HEADLESS, 181, 62, "Initial", "stored", "P1.replay.initial", "x@prior", "pcg@prior"),
    (TICK, TICK_PREFIX+"step_match_observed", 99, 21, "BeforeTick", "stored", "P1.entry.before", "x@command", "pcg@entry_stored"),
    (TICK, TICK_PREFIX+"advance_tick", 147, 61, "DecisionsDone", "active", "P1.dec.mark", "x@now", "rng@active"),
    (TICK, TICK_PREFIX+"advance_tick", 153, 61, "SkillsDone", "active", "P1.skills.mark", "x@now", "rng@active"),
    (COOP, COOP_BODY, 425, 61, "MovementDone", "active", "P1.move.mark", "x@after_move", "rng@active"),
    (COOP, COOP_BODY, 430, 61, "CombatDone", "active", "P1.combat.mark", "x@after_combat", "rng@active"),
    (COOP, COOP_BODY, 435, 46, "RevivesDone", "active", "P1.rev.mark", "x@after_revive", "rng@active"),
    (TICK, TICK_PREFIX+"step_match_observed", 103, 21, "TickCommitted", "stored", "P1.commit.mark", "x@committed", "pcg@committed"),
    (REPLAY, HEADLESS+"::{closure#0}", 191, 34, "BeforeCommand", "command", "P1.replay.command_before", "x@before_this_command", "pcg@before_this_command"),
    (REPLAY, HEADLESS, 202, 34, "CommandCommitted", "command", "P1.replay.command_after", "x@command", "pcg@command"),
)
TERMINALS = {
    ('src/ecs/observer.rs', 'ecs::observer::Frame::capture_context', 194, 46, 'borrow', 'damage_queue', 'std::vec::Vec::<T, A>::len'): ('P7.observer.authority_frame', 'sim.combat.damage_fifo', 'authority.damage_fifo'),
    ('src/ecs/observer.rs', 'ecs::observer::Frame::capture_context', 195, 37, 'borrow', 'damage_queue', 'core::slice::<impl [T]>::iter'): ('P7.observer.authority_frame', 'sim.combat.damage_fifo', 'authority.damage_fifo'),
    ('src/ecs/observer.rs', 'ecs::observer::Frame::capture_context', 218, 20, 'borrow', 'scratch', ''): ('P7.observer.authority_frame', 'sim.combat.queued_damage_heal', 'authority.damage_drain'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 115, 25, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::backend'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 121, 36, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::cols'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 122, 36, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::rows'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 123, 40, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::cell_size'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 124, 45, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::len'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 128, 59, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::covers_slice'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 130, 17, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::active_coords'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 137, 9, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::for_each_in_cell'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 150, 37, 'read', '~crowd_grid.cols', 'ecs::observer::Fields::index'): ('P7.observer.derived_frame', 'kernel.crowd-grid', 'authority.crowd_grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 151, 37, 'read', '~crowd_grid.rows', 'ecs::observer::Fields::index'): ('P7.observer.derived_frame', 'kernel.crowd-grid', 'authority.crowd_grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 152, 41, 'read', '~crowd_grid.cell_size', 'ecs::observer::Fields::bits'): ('P7.observer.derived_frame', 'kernel.crowd-grid', 'authority.crowd_grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 153, 38, 'borrow', '~crowd_grid', 'core::crowd::CrowdDensityGrid::is_active'): ('P7.observer.derived_frame', 'kernel.crowd-grid', 'authority.crowd_grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived', 154, 56, 'borrow', '~crowd_grid', 'core::crowd::CrowdDensityGrid::observer_logical_parts'): ('P7.observer.derived_frame', 'kernel.crowd-grid', 'authority.crowd_grid'),
    ('src/ecs/observer/environment.rs', 'ecs::observer::environment::capture_derived::{closure#1}::{closure#0}', 142, 65, 'borrow', '~spatial_grid', 'core::spatial_grid::SpatialGrid::get_cell_coords'): ('P7.observer.derived_frame', 'kernel.spatial-grid', 'authority.grid'),
}

def sources(root=ROOT):
    return {path: (root/path).read_text(encoding="utf8") for path in SOURCE}


def check_sources(src):
    require(set(src)==set(SOURCE), "observer source set drift")
    for name,digest in SOURCE.items():
        require(sha256(src[name].encode()).hexdigest()==digest, "observer implementation drift " + name)
    lines={name:text.splitlines() for name,text in src.items()}

    def line(name, n, exact):
        require(lines[name][n-1].strip()==exact, f"observer source role {name}:{n}")

    for file,_,n,_,barrier,wrapper,*_ in ISSUERS:
        statement=lines[file][n-1]
        require(f".{wrapper}(" in statement and f"Barrier::{barrier}" in statement, f"wrong barrier {file}:{n}")
    line(MAIN,194,'out.index("damage_fifo.count", world.damage_queue.len());')
    line(MAIN,195,'for (slot, packet) in world.damage_queue.iter().enumerate() {')
    line(MAIN,216,'let crate::ecs::world::TickScratch {')
    line(MAIN,217,'prev_mob_positions: _, homing_mobs: _, divinity_mobs: _, combat: _, skills: _, damage_drains,')
    line(MAIN,218,'} = &world.scratch;')
    line(MAIN,221,'out.index("damage_drains.count", damage_drains.len());')
    line(MAIN,222,'for (slot, drain) in damage_drains.iter().enumerate() {')
    line(MAIN,223,'let crate::ecs::world::QueuedDamageDrain { packets, owner, ratio, cap, healing } = drain;')
    line(MAIN,301,'if self.error.is_none() {')
    line(MAIN,308,'self.observe(world, barrier, world.observer_stored_rng(), None);')
    line(MAIN,311,'self.observe(world, barrier, game_rng_state(), None);')
    line(MAIN,314,'self.observe(world, barrier, world.observer_stored_rng(), Some((ordinal as u64, command)));')
    line(RANDOM,63,'RNG.with(Cell::get)')
    line(ENV,114,'let grid = &world.spatial_grid;')
    line(ENV,127,'if backend == 2 {')
    line(ENV,149,'let crowd = &world.crowd_grid;')


def tuple_site(site):
    return (site.file, site.body, site.line, site.column, site.expanded, site.mode, site.place, site.call)


def lookup(sites):
    def check(file, body, n, c, place, call):
        s = Site(SIM,file,body,n,c,False,"borrow",place,call)
        same = [x for x,t in sites.items() if x.target==SIM and (x.file,x.line,x.column)==(file,n,c)
                and any(k.isupper() for k in t) and not x.expanded]
        require(sites.get(s)==TAGS and same==[s], f"observer typed ingress {file}:{n}:{c}")
        return s
    return check


def check_units(units, tags):
    require({u["key"]["triple"] for u in units} <= {"x86_64-pc-windows-msvc","x86_64-unknown-linux-gnu"}
            and len({u["key"]["triple"] for u in units})==1, "observer mixed target")
    sim = [u for u in units if u["key"]["target"]==SIM]
    require(len(sim)==128, "observer missing cfg")
    seen=set()
    for row in sim:
        key=row["key"]
        label=tags[row["profile"]]
        tag=label.lower() if key["test"] else label
        require(tag not in seen and key["package"]==SIM and key["kind"]=="lib", "observer duplicate or alien unit")
        seen.add(tag)
        expected=label in ACTIVE
        require(("state-observer" in key["features"])==expected and
                all((f in row["files"]) == expected for f in FILES), f"observer gated source {tag}")
    require(seen == set(tags.values()) | {x.lower() for x in tags.values()}, "observer profile inventory")


def check_contracts(sites, phases, data, registry):
    require({n["id"] for n in registry["authority_cfg_profiles"] if n["observer"] and n["observer_feature"]}
            =={"fixture-headless-observed", "fixture-headless-observed-profiled"}, "observer runtime guard")
    phase_sites=set()
    check=lookup(sites)
    for file,body,n,c,barrier,wrapper,phase,era,rng in ISSUERS:
        node=phases[phase]
        rg={era,rng} | ({"cmd@command"} if wrapper=="command" else set())
        require(node["cfg"]==("stock_and_diagnostic" if barrier=="CommandCommitted" else "observed") and
                set(node["reads"])==rg and "mark@diag" in node["writes"] and
                node["source_refs"].count(f"{file}:{n}")==1, f"observer registry barrier {phase}")
        phase_sites.add(check(file,body,n,c,"*",PREFIX+wrapper))
    require({s for s,ts in sites.items() if s.target==SIM and any(t.isupper()for t in ts)
             and s.file not in FILES and s.call in {PREFIX+"stored",PREFIX+"active",PREFIX+"command"}}
            ==phase_sites, "observer unreviewed wrapper caller")
    for n,c,caller,place,callee in (
        (302,48,PREFIX+"observe","*",BODY),
        (308,22,PREFIX+"stored","*",PREFIX+"observe"),
        (308,38,PREFIX+"stored","*","ecs::world::World::observer_stored_rng"),
        (311,22,PREFIX+"active","*",PREFIX+"observe"),
        (314,22,PREFIX+"command","*",PREFIX+"observe"),
        (314,38,PREFIX+"command","*","ecs::world::World::observer_stored_rng"),
        (235,52,BODY,"*",DERIVED),
    ):
        check(MAIN,caller,n,c,place,callee)
    out={"observer.authority_payload":AUTH, "observer.derived_payload":DER}
    for key,name in out.items():
        require(phases[name]["writes"] == [key], "observer write domain")
    require(phases[WRITER]["writes"] == ["observer.local_writer","observer.error"], "observer writer domain")
    inventory={x["id"] for x in data["datasets"]}
    reverse={x["dataset"]: x["systems"] for x in registry["dataset_system_join"]}
    require(inventory==reverse.keys(), "observer catalogue reciprocity")
    for phase,owner,mask in set(TERMINALS.values()):
        require(phases[phase]["cfg"]=="ordinary authority shared sim crate, no external/codec branch"
                and phases[phase]["resources"].count(owner)==reverse[owner].count(phase)==1
                and phases[phase]["reads"].count(mask)==1, "observer owner or mask drift")
    # Frame::capture on its own is outside the issuer/wrapper contract.
    external={s for s,ts in sites.items() if s.target==SIM and any(t.isupper() for t in ts)
              and s.file not in FILES and s.call=="ecs::observer::Frame::capture"}
    require({(s.file,s.body,s.line,s.column) for s in external}==
            {("src/ecs/observer/effect_probe.rs","ecs::observer::effect_probe::write_effect_probe",n,c)
             for n,c in ((51,33),(52,33),(53,30))}, "observer Frame::capture boundary")
    return external


def classify(s):
    src,body,n,c,exp,mode,place,call=s
    require(not exp and mode in ("borrow","read"),"unknown observer effect")
    A,D,W="A","D","W"
    if src==MAIN:
        if n==159:
            return A,"outside-route","-","-","other typed callers; NOT a P1 root"
        if n==235:
            return D,"forward","-","-","immutable delegate to derived"
        if n in (237,238,239):
            return W,"forward","kernel.world.lightning" if n!=237 else "-","observer.visual.arc_snapshot" if n!=237 else "-","visual only, no consumption"
        if n>=300:
            if c==38 and n in (308,314):
                return W,"forward","-","-","stored PCG getter; copy feeds A only"
            return W,"forward","-","-","active TLS copy" if n==311 else "immutable delegate, no World write"
        if n in (174,190,191):
            return A,"forward","-","-","allocator accessor, copied IDs only" if n==174 else "immutable delegate"
        if n in (188,189):
            return A,"opaque","ai.weights" if n==188 else "kernel.boss.roster","-","option/roster access; no delegated-field credit"
        if n in (194,195):
            return A,"candidate","sim.combat.damage_fifo","authority.damage_fifo","length" if n==194 else "ordered packet iteration"
        if n==218:
            return A,"candidate","sim.combat.queued_damage_heal","authority.damage_drain","only damage_drains via exact TickScratch pattern; 221-230"
        if n in (167,168,232):
            return A,"delta","kernel.core.time-and-random","authority.clock","tick copy is the frame key, not a second field" if n==232 else "logical snapshot"
        if n==169:
            return A,"delta","kernel.core.time-and-random","authority.rules","cap_ticks"
        if n in (171,172):
            return A,"delta","kernel.world.scope","authority.pause","optional shared label" if n==172 else "pause flag"
        if n in (170,181,182,184):
            return A,"delta","kernel.world.scope","observer.sample.world_totals","scalar only; never x@whole"
        if n in (173,180,185,186):
            return A,"delta","kernel.world.identity-and-contributors","authority.identity" if n==173 else "observer.sample.contributors","totals/ledger, not a mutation"
        if n==183:
            return A,"delta","kernel.coop.soul-link-and-revive","observer.sample.soul_link","tension only"
    if src==COM:
        if n in (128,129):
            return A,"delta","kernel.mobs"+("|kernel.mob.health-status-resistance" if n==129 else ""),"observer.sample.mobs"+("|observer.sample.mob_combat" if n==129 else ""),"count only" if n==128 else "MobRef -> local typed walk"
        if n in (130,131):
            return A,"delta","kernel.projectiles","observer.sample.projectiles","count only" if n==130 else "ProjectileRef -> local typed walk"
    if src==ENV:
        if n==6:
            return A,"delta","kernel.core.time-and-random","authority.rules","boss_decision ticks, not cap_ticks"
        if n==7:
            return A,"delta","kernel.pools-and-holes","authority.acid.next_id","returned next id only"
        for first,d,m in [(8,"director","directors"),(38,"structures","structures"),(64,"gems","gems"),
                          (73,"pools-and-holes","pools"),(86,"pools-and-holes","pools")]:
            if n in (first,first+1):
                return A,"delta","kernel."+d,"observer.sample."+m,"count only" if n==first else "logical row walk, no spin_angle"
        if n in (104,105):
            return W,"delta","kernel.pools-and-holes","observer.visual.hole_spin","visual count" if n==104 else "visual id+spin_angle only"
        if n in (114,149):
            return D,"alias","-","-","immutable alias; not a payload read"
        if n in (125,140):
            return D,"delta","kernel.mobs","authority.mob.pos" if n==125 else "authority.mob.id_hp","current visible positions" if n==125 else "ID only; conditional get and local copy"
        if n in (115,121,122,123,124,128,130,137,142):
            return D,"candidate","kernel.spatial-grid","authority.grid",{128:"CSR only",137:"enumerate candidate slots only",142:"only when position exists"}.get(n,"actual stored index")
        if n in (150,151,152,153,154):
            return D,"candidate","kernel.crowd-grid","authority.crowd_grid","snapshot, not recomputation"
    raise ValueError(f"unclassified {s}")


def verify_observer(sites,pending,units,tags,phases,data,registry,src):
    check_sources(src)
    check_units(units,tags)
    external=check_contracts(sites,phases,data,registry)
    scope=[s for s,seen in sites.items() if s.file in FILES and any(t.isupper()for t in seen)]
    wrapped=sorted(tuple_site(s) for s in scope)
    require(len(scope)==len(set(scope))==80 and all(s.target==SIM and sites[s]==TAGS for s in scope)
            and sha256(json.dumps(wrapped,separators=(",",":")).encode()).hexdigest()==SITE_SHA,
            "observer full typed scope drift")
    selected=sorted((s for s in scope if s.mode!="param-ref"),key=tuple_site)
    require(len(selected)==70 and all(s in pending for s in selected) and len({s.body for s in scope})==12,
            "observer prior evidence overlap")
    stream=StringIO()
    writer=csv.writer(stream,delimiter="\t",lineterminator="\n")
    writer.writerow("source body line column expanded mode place call phase disposition dataset field_mask note".split())
    dispositions=Counter();result={}
    for site in selected:
        row=tuple_site(site)
        group,status,owner,mask,note=classify(row)
        phase=PHASES[group]
        key=(*row[:4],*row[5:])
        dispositions[status]+=1
        if status=="candidate":
            require(TERMINALS.get(key)==(phase,owner,mask), "unreviewed observer terminal")
            result[site]={(phase,owner)}
        else:
            require(key not in TERMINALS, "observer terminal lost")
        writer.writerow([*row,phase,status,owner,mask,note])
    require(dispositions==Counter(candidate=17,delta=35,alias=2,opaque=2,forward=13,**{"outside-route":1})
            and len(result)==17 and set(result).isdisjoint(external), "observer scope/capability drift")
    return stream.getvalue(),result
