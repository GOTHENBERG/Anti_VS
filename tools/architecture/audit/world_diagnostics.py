"""S01.3: typed diagnostic World sites, with bounded offline QA ownership.

Run on checked rustc sites + units and the reciprocal registry, before catalog().
The input selector defines review queues, NOT phase evidence. An ordinary build
may compile a probe without ever invoking it. Only the pinned, private Lab
fixture's terminal R/W/RMW receives a P6 utility witness. No borrow, argument,
whole-World delegate, P1 tick, transitive effect, coverage or runtime credit.
"""
from collections import Counter, defaultdict
from hashlib import sha256
import json

from collect_world import APP, SIM, WIN, LINUX, ROOT, profiles, require

NAME = "world-diagnostics.tsv"
PHASE = "P6.Tool1.qa_owner"
DATASET = "qa.local.lab"
MASK = "tool.qa_owned_world"
ENTRY = "P2.tools.art_and_qa"
ADMIT = "P2.tools.qa_admit"
QA_DIR = "src/qa/"
LAB = QA_DIR + "lab.rs"
DASH = "-"
KINDS = {"read":"R", "write":"W", "rmw":"RW"}
# Source selection is only for the scope of this report. No owner or effect
# is inferred from a file name. The 6 non-QA queues always stay under review.
QUEUES = {
    "qa": (QA_DIR,),
    "bench": ("src/bench/", "src/bench.rs"),
    "observer": ("src/ecs/observer/",),
    "replay": ("src/replay_fixture",),
    "sensor": ("src/ai/sensor_audit",),
    "fitness": ("src/ai/fitness_audit",),
    "other": ("src/render/art_review", "src/balance_audit"),
}
PINS = {
    "src/main.rs": "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    "src/qa/mod.rs": "c690a8f1b40ebe5569dfbfcc521b015f4927a5d085e7e1077f6c4a40c2a3fb70",
    "src/qa/director.rs": "295e26ba13e812e382075cd48612f62cb7b9a451218d11f61762e202fea37dbe",
    "src/qa/panel.rs": "02e342251954e299fe8dcc79d46a70ca73f6ae35c8e6f2ac87f57ae4b0f53107",
    "src/qa/smoke.rs": "036725dd405521874e43ca931764c2cb7265db3bd345fda1508392be09b17eeb",
    LAB: "3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5",
    "src/ecs/world.rs": "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    "src/ecs/systems/tick.rs": "3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    "tools/architecture/audit/world_driver.rs":
        "4809ee4e916d1a31f0409e32da20de80f4119e46b057aaba6d0c7b336abec573",
    # Include the defining aliases, their packed expansion, and feature/target wiring.
    "Cargo.toml": "e747e4e7bc1c97ee4685d0876a43e7b5693a5f427e6892e318ab570275c46851",
    "sim/Cargo.toml": "876cd4aab849bf6b2711f9752b95066581414bb0b867ed83a442a6d6a0622c13",
    "rust-toolchain.toml": "515c80a149c1e927d497dbebc399e241822aa0197e8f778c21bf5c136c90afd2",
    "src/simulation_lib.rs": "5cc8ef33e06cc312b508e5fa86408fc90e6f2d15572290c77c5b9c55186c410e",
    "src/ecs/mod.rs": "bdb6324b94e1a7e026561ae9fa595f712d2008608cd5172d7f0b62ae2b7d758f",
    "src/ecs/components/mod.rs": "2aa1df7510cafae89cb12a0eab8237a954d4921385e5c6b80bad97e8ab8485f1",
    "src/ecs/components/inventory.rs": "3a666c98b28e886166577c01fa2c443f4a80ac6fc182504f4abb812b6d68ef9e",
    "src/ecs/table.rs": "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    "src/ecs/bosses.rs": "00acad76e868d78606bb9419a180945b7890fc07596ce8e05974f502d650cf30",
    "src/ecs/directors.rs": "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
    "src/ecs/mobs.rs": "33a05c6d1e6075386c85b3e311e3a5f81cb279a4c2e664b02b537c27aa3381dd",
    "src/ecs/structures.rs": "bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
}
# One reviewed set of complete Site tuples, incl. def-path, mode, place,
# column, expansion and callee. Never promote new QA sites by similarity.
# Copy of the borrowed row member &BossInventory, no payload read. Do not
# rewrite the recorded HIR mode; expose a separate uncredited review class.
CAPABILITY = (APP, "src/qa/panel.rs", "qa::panel::Tray::draw", 167, 19,
              False, "read", "~bosses[].boss_inventory", "")
QA_HIR = "dc5a58eb847d13dcf625f49c0615abede45401af9208a47cb330cc24f4fb2221"
BODY = "qa::lab::Lab::"
# Owner chains within pinned bodies. These labels describe static may-effects,
# not unconditional execution or an assertion about gameplay outside the Lab.
ROOTS = {
    BODY+"player": "Lab.world",
    BODY+"tracked": "Lab.world",
    BODY+"reset": "Lab.world:263",
    BODY+"reset::{closure#0}": "Lab.world:263>run_authoritative:265>reset-callback",
    BODY+"step": "Lab.world",
    BODY+"step::{closure#0}": "Lab.world:354>step_match>advance_tick:122>director-callback",
    BODY+"run": "Lab.world:561",
    BODY+"shot": "Lab.world:424",
    BODY+"squad": "Lab.world:475",
    BODY+"build_at": "Lab.world:520",
    "qa::Room::frame": "Room.lab:257>Lab.world",
    "qa::panel::Tray::draw": "Lab:157>Lab.world:165",
    "qa::director::<impl qa::Room>::director_key": "Room.lab.world",
    "qa::director::<impl qa::lab::Lab>::available": "Lab.world",
    "qa::director::<impl qa::lab::Lab>::change_page": "Lab.world",
    "qa::smoke::director_path::{closure#0}": "Room:294>Room.lab.world",
    "qa::smoke::run::{closure#0}": "Room:13>Room.lab.world",
}
# For a row or reference use, require the specific HIR producer in the same
# body, not just a similarly named variable. Binding resolution is rustc's.
# terminal lines -> (producer line, original place, method or direct borrow)
ROW = "anti_vs_sim::ecs::directors::DirectorTable::row"
ALIASES = {
    "src/qa/director.rs": {
        195:(195,"directors",ROW), 78:(78,"directors",ROW),
        **{n:(54,"directors",ROW) for n in (56,58,68)}},
    "src/qa/panel.rs": {
        **{n:(166,"bosses","anti_vs_sim::ecs::world::BossRoster::row") for n in (167,508,593)},
        **{n:(168,"directors",ROW) for n in (349,350,351)}},
    LAB: {
        **{n:(479,"directors",ROW) for n in (481,484,490,502,507)},
        525:(525,"directors",ROW), 844:(844,"directors",ROW),
        721:(720,"bosses.boss_health[]",""),
        726:(725,"bosses.boss_resistances[].flat_armor",""),
        731:(730,"bosses.boss_inventory[].astral_cloak_charges",""),
        **{n:(785,"mobs","anti_vs_sim::ecs::mobs::MobTable::row_mut") for n in (786,794)},
        826:(825,"directors.points[]",""), 831:(830,"directors.income_rate[]",""),
        836:(835,"directors.total_points_spent[]",""),
        **{n:(923,"structures","anti_vs_sim::ecs::structures::StructureTable::iter_mut")
           for n in (924,925)},
        936:(935,"bosses.boss_inventory[]",""),
        **{n:(1032,"~bosses.boss_inventory[].weapons[]","") for n in (1033,1034)}},
}

def digest(row):
    payload = json.dumps(row,sort_keys=True,separators=(",",":"),ensure_ascii=False)
    return sha256(payload.encode()).hexdigest()


def queue(site):
    return next((name for name, paths in QUEUES.items() if site.file.startswith(paths)), None)


def ordinary(tags):
    return frozenset(t for t in tags if t.isupper())


def source_pins(root):
    root = root.resolve()
    texts = {}
    for path, expected in PINS.items():
        source = (root / path).resolve()
        require(source.is_relative_to(root), f"invalid fixture path {path}")
        require(source.is_file(), f"missing QA implementation {path}")
        payload = source.read_bytes().replace(b"\r\n",b"\n")
        require(b"\r" not in payload, f"invalid QA input line endings {path}")
        raw = payload.decode("utf8")
        require(sha256(raw.encode()).hexdigest() == expected, f"QA implementation changed {path}")
        texts[path] = raw.splitlines()
    return texts


def check_owner(data, registry, phases):
    def one(rows, key, value):
        matches = [r for r in rows if r[key] == value]
        require(len(matches) == 1, f"ambiguous QA registry object {value}")
        return matches[0]
    dataset = one(data["datasets"], "id", DATASET)
    reverse = one(registry["dataset_system_join"], "dataset", DATASET)["systems"]
    require(sorted(reverse) == sorted([ENTRY, ADMIT, PHASE]), "QA reciprocal owner drift")
    require(digest(dataset) == "7773aedcf54b6d55751a411f269b7c7007f1e42603ea8ed7e9fca35c3992d6f0",
            "QA local ownership/lifetime changed")
    for phase, anchors, expected in (
        (ENTRY,["src/main.rs:76"],"71934343aa65deebdd2efb823a51eed2ccbb5b108ee5ffdd9e8e113052cfdab2"),
        (ADMIT,["src/qa/mod.rs:13","src/qa/mod.rs:20"],"f79105e444e82bd9f9b9ff5433d675ba29f22a3c7214fe3147bf8e654505743f"),
        (PHASE,[f"src/qa/mod.rs:{n}" for n in (236,369,377,389,401)],
         "993ad40421fe4c00ee2f9337a46f646171fc3ce0185feb9ee906f19cc1ed86df"),
    ):
        node = one(registry["systems"], "id", phase)
        require(phases[phase] == node and node["resources"].count(DATASET) == 1 and
                set(anchors) <= set(node["source_refs"]), f"missing QA owner/entry {phase}")
        if phase == PHASE:
            require(node["reads"].count(MASK) == node["writes"].count(MASK) == 1,
                    "invalid offline fixture direction")
        require(digest(node) == expected, f"review QA registry {phase}")


def compiler_lanes(units, tags):
    require(len({u["key"]["triple"] for u in units}) == 1 and
            units[0]["key"]["triple"] in (WIN, LINUX), "mixed/unsupported target")
    expected = {name:f"N{i:02}" for i,(name,_) in enumerate(profiles())}
    require(tags == expected, "unexpected compiler profile mapping")
    files = {}
    qa = set()
    for u in units:
        k = u["key"]
        target = k["target"]
        if k["test"] or target not in (APP, SIM):
            continue
        label = tags[u["profile"]]
        require((target, label) not in files and k["package"] == target, "duplicate or alien unit")
        files[target,label] = set(u["files"])
        if target == APP:
            flags = set(k["features"])
            gated = "qa-panel" in flags
            require(gated == ("-qa-" in u["profile"]) and
                    not (gated and flags & {"iroh-net", "default"}), "invalid QA configuration")
            if gated:
                qa.add(label)
            for path in PINS:
                if path.startswith(QA_DIR):
                    require((path in files[target,label]) == gated, f"QA module leak {path}")
    require(len(qa) == 16 and len(files) == 128, "compiler profile coverage")
    return files, qa


def callback_edges(sites, qa):
    # Typed outer calls + pinned closure and FnOnce sites. Do not treat
    # rustc <indirect> as a unique call path without its parent proof.
    t = "ecs::systems::tick::"
    cases = [
        (APP, LAB, BODY+"reset",265,9,"borrow-mut","anti_vs_sim::ecs::world::World::run_authoritative"),
        (APP, LAB, BODY+"reset::{closure#0}",265,30,"param-mut",""),
        (APP, LAB, BODY+"step",354,67,"borrow-mut","anti_vs_sim::"+t+"step_match_with_presentation"),
        (APP, LAB, BODY+"step::{closure#0}",354,87,"param-mut",""),
        (SIM,"src/ecs/world.rs","ecs::world::World::run_authoritative::{closure#0}",
         648,75,"borrow-mut","<indirect>"),
        (SIM,"src/ecs/systems/tick.rs",t+"step_match_with_presentation",
         90,10,"borrow-mut","ecs::world::World::run_authoritative"),
        (SIM,"src/ecs/systems/tick.rs",t+"step_match_with_presentation::{closure#0}",
         90,69,"borrow-mut",t+"advance_tick"),
        (SIM,"src/ecs/systems/tick.rs",t+"advance_tick",122,27,"borrow-mut","<indirect>"),
    ]
    for target,file,body,line,col,mode,call in cases:
        key = (target,file,body,line,col,False,mode,"*",call)
        require(key in sites and qa <= ordinary(sites[key]), f"missing QA callback carrier {key}")


def qa_effect(site, same_body, phases, sources):
    require(site != CAPABILITY, "QA capability does not read payload")
    require(site.body in ROOTS and not site.expanded, f"unreviewed QA effect {site}")
    direction = KINDS[site.mode]
    node = phases[PHASE]
    for code, masks in (("R","reads"),("W","writes")):
        if code in direction:
            require(node[masks].count(MASK) == 1, f"missing {code} QA permission")
    route = ROOTS[site.body]
    if not site.place.startswith("~"):
        line = sources[site.file][site.line-1]
        require(line[site.column-1:].startswith(site.root()), f"invalid QA field coordinate {site}")
        return route
    return f"{route}>ref:{qa_alias(site,same_body,direction)}"


def qa_alias(site,same_body,direction):
    origin = ALIASES.get(site.file, {}).get(site.line)
    require(origin is not None, f"unreviewed QA alias {site}")
    producer = [p for p in same_body if (p.line,p.place,p.call)==origin and p.root()==site.root() and
                p.mode in ("borrow","borrow-mut") and not p.expanded]
    require(len(producer)==1 and ("W" not in direction or producer[0].mode=="borrow-mut"),
            f"missing QA alias/row {site}")
    return f"{producer[0].line}:{producer[0].column}"


def summarize(sites, units, tags, phases, data, registry, root=ROOT):
    check_owner(data,registry,phases)
    files, qa = compiler_lanes(units,tags)
    sources = source_pins(root)
    callback_edges(sites,qa)
    selected = {}
    by_body = defaultdict(list)
    for site, profiles_ in sites.items():
        kind = queue(site)
        active = ordinary(profiles_)
        if not kind or not active or site.mode.startswith("param-") or site.mode=="shape":
            continue
        require(all(site.file in files[site.target,t] for t in active), f"orphan profile {site}")
        if kind=="qa":
            require(site.target==APP and active==qa and not site.expanded, f"non-QA use {site}")
            by_body[site[:3]].append(site)
        selected[site] = kind
    reviewed = sorted(s for s,k in selected.items() if k=="qa")
    require(digest(reviewed) == QA_HIR, "review exact QA body, access, span or callee drift")
    targets = defaultdict(set)
    for s,p in sites.items():
        if s.target==SIM:
            targets[s.body].update(ordinary(p))
    result = []
    links = {}
    status_count = Counter()
    for site in sorted(selected):
        kind = selected[site]
        active = ordinary(sites[site])
        route = DASH
        if site.place=="*":
            callee = site.call.removeprefix("anti_vs_sim::") if site.target==APP else site.call
            resolved = (site.target==SIM or site.call.startswith("anti_vs_sim::"))
            status = ("review-sim-edge" if resolved and callee and active <= targets.get(callee,set())
                      else "review-whole")
        elif site == CAPABILITY:
            require(kind == "qa" and qa_alias(site,by_body[site[:3]],"R") == "166:22",
                    "wrong producer for QA capability")
            status = "review-capability"
        elif site.mode in KINDS and kind=="qa":
            route = qa_effect(site,by_body[site[:3]],phases,sources)
            status = "qa-fixture-only"
            links[site] = {(PHASE,DATASET)}
        elif site.mode in KINDS:
            status = "review-terminal"
        else:
            require(site.mode in ("borrow","borrow-mut"), f"unexpected utility mode {site}")
            status = "review-"+site.mode
        status_count[status] += 1
        bits = sum(1 << int(t[1:]) for t in active)
        effect = (KINDS[site.mode],PHASE,DATASET,MASK,route) if site in links else (DASH,)*5
        result.append("\t".join(map(str,(*site, f"{bits:016x}", kind, status, *effect))))
    header = "target file body line column expanded mode place callee normal_cfg queue status direction phase owner mask origin"
    text = "\t".join(header.split()) + "\n" + "\n".join(result) + "\n"
    return text, links, dict(status_count)


def verify_diagnostics(sites, units, tags, phases, data, registry, out):
    text, links, statuses = summarize(sites,units,tags,phases,data,registry)
    expected, dest = ROOT/"docs/architecture"/NAME, out/NAME
    require(dest.parent.resolve()!=expected.parent.resolve() and not dest.is_symlink() and
            (not dest.exists() or not dest.samefile(expected)), "invalid diagnostic report destination")
    require(expected.read_text(encoding="utf8")==text, "review diagnostic inventory drift")
    dest.write_text(text,encoding="utf8",newline="\n")
    return links, statuses
