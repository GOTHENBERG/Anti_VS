"""Exact ordinary Host replication metadata reads; static caller-bounded proof."""
from collections.abc import Mapping
from hashlib import sha256
from itertools import product
from pathlib import Path
import json
from collect_world import APP, LINUX, SIM, WIN, require

NAME = "world-host-replication.tsv"
KIND = "host_replication"
PHASE = "P2.session.host_borrow"
PUBLISH = "P2.frame.host_publish"
WORLD, MAIN = "src/ecs/world.rs", "src/main.rs"
BODY = "ecs::world::World::replication_frame"
CALL = (APP, MAIN, "run_game::{closure#0}", 853, 49, False, "borrow", "*", SIM + "::" + BODY)
CLIENT = "src/network/client_projection.rs"
TEST_CALL = (APP, CLIENT,
             "network::client_projection::tests::draw_pose_clamps_only_the_rotated_local_slot_without_changing_the_roster",
             540, 57, False, "borrow", "*", SIM + "::" + BODY)
TIME, SCOPE = "kernel.core.time-and-random", "kernel.world.scope"
EPOCH = "host_publish_current"
EPOCH_RULE = "current authority after ordered commands and last successful commit if any, before frame paint; zero new ticks allowed"
ROUTES = (
    ("P2.host_director_due", "P2.frame.commit_view"),
    ("P2.host_paused_frame", "P2.frame.command_apply"),
)
SPECS = (
    (606, 35, "simulation_tick", "u32", "simulation_tick", "clock", TIME, 427),
    (607, 29, "game_time", "f32", "game_time", "clock", TIME, 428),
    (608, 31, "match_rules", "MatchRules", "match_rules", "rules", TIME, 429),
    (609, 29, "is_network_paused", "bool", "is_paused", "pause", SCOPE, 464),
)
ALL_PROFILES = tuple((f"{rel}-{route}-{a}{b}{c}", route)
                     for rel, route, a, b, c in product(("dev", "release"), ("stock", "lan", "net", "qa"), (0, 1), (0, 1), (0, 1)))
NORMAL = {f"N{i:02}" for i in range(64)}
BOTH = NORMAL | {k.lower() for k in NORMAL}
HOST_TAGS = tuple(f"N{i:02}" for i, (_, route) in enumerate(ALL_PROFILES) if route != "qa")
SOURCES = {
    MAIN: "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    CLIENT: "01802c4aa3b1e7bb82314d84145255ada937e1ee3496c8b45a04f37041e11883",
    WORLD: "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
    "src/network/session.rs": "23b4362843dd65e8588fbb17225b66def580e9d18b1722826dbaec8442893fc3",
    "src/network/window_service.rs": "a0d1a4e389e13ea833b18954841dbb00b3abe866ccb6f83bde9d1012af0a636f",
    "src/play_scene.rs": "003ace4a745bd386922e4980b17b09df4335a1165b3e01ad79ee73e429ade181",
    "src/authority.rs": "38f394ee2b6e2a7d1705e4ed9516a0ce8fe45eaa7792925af72adf12894e0cbe",
    "src/core/time.rs": "0a980ec843afb61eb3a9595e23238f876043166718e7ccff5de707b6baa1147d",
    "src/ecs/systems/tick.rs": "541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18",
}
SYSTEMS_SHA = "c1e12f559a218ebec047ff1a3b536c35cb6447d4b003ed1a66383b72c0a30068"
EFFECTS_SHA = "bac9519131d5dcb68968596dc1c3277a7fd26a546b8a39bfa4b9ee7256b64d5f"
DATA_SHA = "accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b"
BASE_REFS = [WORLD + ":" + str(i) for i in (399, 603, 605, 611, 612)]
READ_MASKS = tuple(k + "@" + EPOCH for k in ("clock", "rules", "pause"))
RESOURCES = ["kernel.world.scope", "net.snapshot.selector_work", TIME]
BASE_READ = "MatchView, tick/time/rules/paused and arcs borrow"
# The private marker prevents an ordinary dict of phase pairs from reaching the
# attach stage through this adapter. Unit admission is checked in resolve.
_READY = object()


def key(term):
    return SIM, WORLD, BODY, term[0], term[1], False, "read", term[2], ""


def expected():
    return {key(term): {(PHASE, term[6])} for term in SPECS}


class BoundHostReads(Mapping):
    __slots__ = ("_tags", "_issuer", "_sites")

    def __init__(self, issuer, tags, sites):
        require(issuer is _READY and tags == HOST_TAGS, "unverified Host4 caller-scope proof")
        require(len(sites)==4 and set(sites)==set(expected()) and all(hasattr(s,"mode") for s in sites),
                "unverified Host4 typed reader keys")
        self._issuer, self._tags, self._sites = issuer, tags, sites

    def __iter__(self):
        return iter(self._sites)

    def __len__(self):
        return len(SPECS)

    def __getitem__(self, k):
        return expected()[k]


def _seal(sites, tags):
    require(tags == HOST_TAGS and sites.get(CALL) == BOTH, "Host4 exact ordinary caller/profile proof missing")
    readers=tuple(s for s in sites if s in expected())
    return BoundHostReads(_READY, tags, readers)


def require_group(bindings, sites):
    require(type(bindings) is BoundHostReads and bindings._issuer is _READY and bindings._tags == HOST_TAGS
            and dict(bindings) == expected() and sites.get(CALL) == BOTH, "non-exact authenticated Host4 group")


def require_binding(site, pairs, tags):
    require(site in expected() and pairs == expected()[site] and tags == BOTH,
            "Host4 wrong terminal, owner, phase or full enclosing cfg")


def sources(root):
    out = {}
    for name in SOURCES:
        p = root / name
        require(p.resolve() == p and p.is_file() and not p.is_symlink() and p.is_relative_to(root / "src"),
                "Host4 archived source escaped")
        out[name] = p.read_bytes()
    return out


def source_check(blobs):
    require({p: sha256(v).hexdigest() for p, v in blobs.items()} == SOURCES, "Host4 source pin drift")
    ts = {p: v.decode("utf8").splitlines() for p, v in blobs.items()}

    def line(p, n):
        return ts[p][n - 1]

    for i, c, place, ty, dto, _, _, decl in SPECS:
        x = line(WORLD, i)
        require(x.strip() == f"{dto}: self.{place}," and x[c-1:].startswith(place)
                and f"pub {place}: {ty}," in line(WORLD, decl), "Host4 exact field declaration or copy drift")
    require(line(WORLD, 603).strip() == "pub fn replication_frame(&self) -> ReplicationFrame<'_> {"
            and line(MAIN, 853)[48:].startswith("world.replication_frame()"), "Host4 exact body/call receiver drift")
    anchors = (
        (MAIN,79,'not(feature = "qa-panel")'),
        (MAIN,360,'PlayScene::new(net_driver.is_network_client()'),
        (MAIN,533,'PlayScene::new(net_driver.is_network_client()'),
        (MAIN,824,'!net_driver.is_networked() || !is_running'),
        (MAIN,825,'apply_pending_frame_commands_with_presentation'),
        (MAIN,830,'is_running && !is_paused && !world.is_network_paused'),
        (MAIN,833,'advance_runtime_frame_with_presentation'),
        (MAIN,835,'apply_pending_frame_commands_with_presentation'),
        (MAIN,839,'clock.sync(world)'),
        (MAIN,852,'net_driver.is_networked() && let PlayScene::Authority(world, _) = &scene'),
        (MAIN,853,'publish_snapshot(&world.replication_frame())'),
        (MAIN,866,'let frame = scene.render_frame().with_local_draw(local_draw);'),
        (MAIN,1656,'accumulator.advance_frame(elapsed_secs)'),
        (MAIN,1657,'before_tick(world, presentation)'),
        (MAIN,1660,'let Some(summary) = step_runtime_world_tick'),
        (MAIN,1667,'on_tick(world, presentation, summary)'),
        (MAIN,1691,'apply_match_pause(world, player_id, paused)'),
        (CLIENT,529,'#[test]'),
        (CLIENT,530,'fn draw_pose_clamps_only_the_rotated_local_slot_without_changing_the_roster()'),
        (CLIENT,540,'guest.accept(WorldSnapshot::from_frame(&host.replication_frame(), 1), 4, now)'),
        ('src/authority.rs',20,'world.is_network_paused = paused;'),
        ('src/network/window_service.rs',65,'self.worker.is_some()'),
        ('src/ecs/systems/tick.rs',115,'world.simulation_tick += 1;'),
        ('src/ecs/systems/tick.rs',116,'ticks_to_seconds(world.simulation_tick)'),
        ('src/core/time.rs',46,'Clone, Copy'),
        ('src/play_scene.rs',28,'Self::Guest'),
        ('src/play_scene.rs',31,'Self::Authority'),
        ('src/network/session.rs',1627,'if let SessionMode::Host'),
        ('src/network/session.rs',1631,'monitor.tick != Some(frame.simulation_tick)'),
        ('src/network/session.rs',1634,'host.capture(frame, now)'),
    )
    require(all(fragment in line(n, i) for n, i, fragment in anchors), "Host4 guard, host role, or command/commit transport order drift")
    return ts


def _read_sha(root, name):
    f = root / "docs/architecture" / name
    require(f.resolve() == f and f.is_file() and not f.is_symlink(), "Host4 metadata path escaped")
    return sha256(f.read_bytes()).hexdigest()


def verify_seals(root):
    require((_read_sha(root,"systems.toml"), _read_sha(root,"world-effects.toml"), _read_sha(root,"data.toml"))
            == (SYSTEMS_SHA, EFFECTS_SHA, DATA_SHA), "unapproved exact Host4 systems/effects/data seal")


def one(rows, field, value):
    a = [v for v in rows if v[field] == value]
    require(len(a) == 1, "Host4 missing/duplicate registry identity " + value)
    return a[0]


def registry_check(phases, resources, owners, data, registry, rules):
    require(rules.get("systems_sha256") == SYSTEMS_SHA and rules.get("data_sha256") ==
            registry.get("data_catalog_sha256") == DATA_SHA, "Host4 stale registry seal")
    p = one(registry["systems"], "id", PHASE)
    require(p == phases.get(PHASE) and p["checkpoint"] == "P2"
            and p["source_refs"] == BASE_REFS and p["cfg"] == "normal valid application source; no transport implementation path included"
            and p["source_epoch"] == "current frame authority after latest commit/possible ordinary commands"
            and p["order"] == "after caller ordered tick/commands, before frame paint"
            and p["reads"] == [BASE_READ, *READ_MASKS] and not any(m in p["writes"] for m in READ_MASKS)
            and p["resources"] == RESOURCES, "Host4 stale exact scope/mask or broad grant")
    if_ = one(registry["systems"], "id", PUBLISH)
    require(if_ == phases.get(PUBLISH) and if_["source_refs"] == [MAIN+":852",MAIN+":853",MAIN+":866"]
            and if_["query"] == "networked Authority branch before render", "Host4 exact caller phase mismatch")
    for name, pred in ROUTES:
        route = one(registry["route_examples"], "id", name)
        k = route["nodes"].index(PUBLISH)
        require(k > 0 and route["nodes"][k-1:k+3] == [pred,PUBLISH,PHASE,"P2.frame.borrow"] and
                all(route["order_edges"].count(a+" -> "+b)==1 for a,b in zip((pred,PUBLISH,PHASE),(PUBLISH,PHASE,"P2.frame.borrow"))) and
                route["guard"] == "scoped source-order route, not a runtime execution",
                "Host4 missing/wrong caller route or premature epoch")
    for ds in (TIME, SCOPE):
        one(data["datasets"], "id", ds)
        require(p["resources"].count(ds)==1 and one(registry["dataset_system_join"],"dataset",ds)["systems"].count(PHASE)==1,
                "Host4 missing exact reciprocal: "+ds)
    require(all(TIME not in phases[q]["resources"] and all(m not in phases[q]["reads"] for m in READ_MASKS)
                for q in (PUBLISH,"P4.N1.source_borrow")),
            "Host4 permission leaked to caller or downstream P4")
    rdecl = {"clock": 427, "rules": 429, "pause": 464}
    for _,_,field,_,_,token,ds,_ in SPECS:
        r = one(registry["authority_resources"], "id", token)
        require(resources.get(token) == r and (r["owner"],r["dataset"],r["source"],r["line"]) == ("World",ds,WORLD,rdecl[token])
                and owners.get(field) == ds, "Host4 wrong typed authority owner or declaration")


def profile_gate(units, tags, sites):
    require(tags == {name:f"N{i:02}" for i,(name,_) in enumerate(ALL_PROFILES)}, "Host4 compiled profile indexing drift")
    triples = {u["key"]["triple"] for u in units}
    require(len(triples) == 1 and triples <= {WIN,LINUX} and len(units) == 704, "Host4 paired target unit closure mismatch")
    apps, sims = {}, {}
    for row in units:
        k = row["key"]
        if k["test"]:
            continue
        name = row["profile"]
        if (k["package"],k["target"],k["kind"]) == (APP,APP,"bin"):
            require(name not in apps and MAIN in row["files"], "Host4 duplicate or non-ordinary APP unit")
            apps[name]=k
        if (k["package"],k["target"],k["kind"]) == (SIM,SIM,"lib"):
            require(name not in sims and WORLD in row["files"], "Host4 duplicate or non-ordinary SIM unit")
            sims[name]=k
    require(set(apps)==set(sims)==set(tags), "Host4 incomplete matching APP/SIM unit profiles")
    eligible=[]
    for name,route in ALL_PROFILES:
        k=apps[name]; feats=set(k["features"])
        require(("qa-panel" in feats)==(route=="qa") and ("iroh-net" in feats)==(route in ("stock","net")) and
                ("default" in feats)==(route=="stock") and k["debug_assertions"]==sims[name]["debug_assertions"]==name.startswith("dev-"),
                "Host4 QA, network, or ordinary profile drift")
        if route!="qa":
            eligible.append(tags[name])
    proof=tuple(eligible)
    require(proof==HOST_TAGS and len(eligible)==48 and sites.get(CALL)==BOTH,
            "Host4 exact current profile-bound caller not proved")
    return proof


def report(lines, proof):
    title = ("target file body line column expanded mode place call reader_phase dataset mask value_type "
             "caller_key source_epoch route_examples admitted_profiles caller_line_sha256 source_line_sha256").replace(" ","\t")
    out=[title]
    caller="APP:"+MAIN+":853:49:"+CALL[2]+"->"+CALL[8]
    for t in SPECS:
        ln,_,_,ty,_,short,ds,_=t
        digest=lambda f,i:sha256(lines[f][i-1].encode()).hexdigest()
        vals=(*key(t),PHASE,ds,short+"@"+EPOCH,ty,caller,EPOCH_RULE,
              ",".join(n for n,_ in ROUTES),",".join(proof),digest(MAIN,853),digest(WORLD,ln))
        out.append("\t".join(map(str,vals)))
    return "\n".join(out)+"\n"


def resolve(*, root, sites, pending, units, tags, blobs, phases, resources, owners,
            data, registry, rules, linked, used):
    verify_seals(root)
    lines=source_check(blobs)
    registry_check(phases,resources,owners,data,registry,rules)
    proof=profile_gate(units,tags,sites)
    callers = {s for s in sites if s[8] in (CALL[8],BODY)}
    # One additional cfg(test) carrier, never an ordinary Host route or a credited terminal.
    require(len({s for s in sites if s[:3]==(SIM,WORLD,BODY)})==8 and
            TEST_CALL in callers and sites.get(TEST_CALL)=={t.lower() for t in NORMAL} and
            len(callers - {TEST_CALL})==78, "Host4 typed body/APP caller universe drift")
    for term in SPECS:
        s=key(term)
        require_binding(s,expected()[s],sites.get(s))
        require(pending.get(s)=="effect-no-phase" and not linked.get(s) and s not in used,
                "Host4 prior, duplicate, or cross-route credit")
    return report(lines,proof), _seal(sites,proof)
