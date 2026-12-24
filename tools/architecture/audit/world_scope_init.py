"""Exact fresh World scalar initializers on three independently guarded ordinary routes."""
from hashlib import sha256

from collect_world import APP, SIM, profiles, require

NAME = "world-scope-init.tsv"
WORLD = "src/ecs/world.rs"
BODY = "ecs::world::World::with_rng"
PLAY = "src/play_scene.rs"
MAIN = "src/main.rs"
HEAD = "src/ai/simulation.rs"
LIB = "src/simulation_lib.rs"
OWNER = "kernel.world.scope"
OPEN, RESTART, HEADLESS = "P2.frame.open", "P2.frame.restart", "P2.ai.headless_init"
ROUTES = {
    OPEN: ("match boundary",
           "PlayScene::new:30>new_world:40>World::interactive:639>World::seeded:643>with_rng:680",
           "ordinary APP non-QA; !guest; fresh authority before setup and first frame"),
    RESTART: ("replace old owner with new epoch",
              "PlayScene::restart:63>new_world:40>World::interactive:639>World::seeded:643>with_rng:680",
              "ordinary APP non-QA; Authority only; fresh RHS after begin_match and before replace/rejoin"),
    HEADLESS: ("new seeded World before first authoritative tick",
               "simulation:127>run_headless_simulation_inner:162>World::seeded:643>with_rng:680",
               "ordinary SIM; no-op setup entry 127; before setup/first tick; exclude sensor-ablation 139"),
}
# Exact field stores, not aggregate pause or permission to change this data during a tick.
TERMS = (
    (710, 458, "boss_altars_destroyed_total", "usize", "boss_altars_destroyed_total: 0,", "altar_total", "0usize"),
    (711, 459, "boss_obelisks_deactivated_total", "usize", "boss_obelisks_deactivated_total: 0,", "obelisk_total", "0usize"),
    (713, 461, "obelisk_cycle_timer", "f32", "obelisk_cycle_timer: 60.0,", "obelisk_cycle", "60.0f32"),
    (716, 463, "is_headless", "bool", "is_headless,", "headless", None),
    (717, 464, "is_network_paused", "bool", "is_network_paused: false,", "pause.is_network_paused", "false"),
    (718, 465, "pause_initiator", "Option<String>", "pause_initiator: None,", "pause.pause_initiator", "None::<String>"),
)
PINS = {
    WORLD: "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
    PLAY: "003ace4a745bd386922e4980b17b09df4335a1165b3e01ad79ee73e429ade181",
    MAIN: "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    HEAD: "6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4",
    LIB: "309454f1ad1d8278bc86d76920c5cc090c8d72d373c5036188bb3ebae6055a7d",
}
NORM = {f"N{i:02}" for i in range(64)}
BOTH = NORM | {tag.lower() for tag in NORM}
RAW = "c14cc764f61b9f3c794522b544d0f91f64c6236e6dd746f7368ac9a6391434a3"
CONTEXT = (
    (APP, PLAY, "play_scene::PlayScene::new_world", 40, 25, False, "value", "*", ""),
    (APP, PLAY, "play_scene::PlayScene::restart", 63, 15, False, "write", "*", ""),
    (APP, PLAY, "play_scene::PlayScene::restart", 63, 77, False, "read", "match_rules", "play_scene::PlayScene::new_world"),
    (SIM, WORLD, "ecs::world::World::interactive", 639, 9, False, "value", "*", ""),
    (SIM, WORLD, "ecs::world::World::seeded", 643, 9, False, "value", "*", ""),
    (SIM, HEAD, "ai::simulation::run_headless_simulation_inner", 162, 21, False, "value", "*", ""),
)
PHASE_REFS = {OPEN: (PLAY, (28, 30, 31, 40, 45, 50)),
              RESTART: (PLAY, (40, 61, 62, 63, 64, 65)),
              HEADLESS: (HEAD, (153, 162, 195, 196))}


def mask(alias):
    return alias + "@fresh_world_rhs"


def values(n, fixed):
    return {phase: (("true" if phase == HEADLESS else "false") if n == 716 else fixed) for phase in ROUTES}


def contract():
    return {
        "schema": "anti-vs-world-scope-init/1", "source": WORLD, "body": BODY, "object_type": "anti_vs_sim::ecs::world::World",
        "routes": {phase: dict(epoch=epoch, route=route, guard=guard)
                   for phase, (epoch, route, guard) in ROUTES.items()},
        "terminals": {f"{n}:13": dict(field=f, declaration=f"{WORLD}:{loc}", physical_type=ty,
                                      operation="init", direction="W", dataset=OWNER, mask=mask(alias),
                                      values=values(n, fixed))
                      for n, loc, f, ty, _, alias, fixed in TERMS},
    }


def key(n, f):
    return (SIM, WORLD, BODY, n, 13, False, "init", f, "")


def expected():
    return {key(n, f): {(phase, OWNER) for phase in ROUTES} for n, _, f, *_ in TERMS}


def require_binding(site, pairs, tags):
    require(expected().get(site) == pairs and tags == BOTH,
            f"scope-init wrong terminal, phase/owner set or cfg: {site}")


def sources(root):
    blobs = {}
    for f in PINS:
        path = (root / f).resolve()
        require(path.is_relative_to(root / "src"), "scope-init source escape")
        blobs[f] = path.read_bytes()
    return blobs


def source_check(blobs):
    require(set(blobs) == set(PINS) and all(sha256(b).hexdigest() == PINS[p] for p, b in blobs.items()),
            "scope-init source pin drift")
    lines = {p: b.decode("utf-8").splitlines() for p, b in blobs.items()}
    anchors = {
        WORLD: {639: "Self::seeded(seed, false)", 643: "Self::with_rng(Pcg32::new(seed), is_headless)",
                680: "fn with_rng(simulation_rng: Pcg32, is_headless: bool) -> Self"},
        PLAY: {27: "if guest", 28: "return Self::Guest", 30: "Self::new_world(", 31: "Self::Authority(",
               40: "World::interactive()", 45: "spawn_blood_altar_with_presentation(",
               50: "spawn_corner_obelisks(", 61: "if let Self::Authority(", 62: "driver.begin_match();",
               63: "(*world, *presentation) = Self::new_world(", 64: "driver.rejoin_commands()",
               65: "execute_command_with_presentation("},
        MAIN: {360: "PlayScene::new(net_driver.is_network_client()", 533: "PlayScene::new(net_driver.is_network_client()",
               1235: "Restart if !net_driver.is_network_client()", 1236: "scene.restart(",
               1279: "KeyCode::Space) && !net_driver.is_network_client()", 1280: "scene.restart("},
        HEAD: {127: "|_| {}, on_frame)", 130: 'feature = "sensor-ablation"', 139: "run_headless_simulation_inner(",
               162: "World::seeded(seed, true)", 163: "world.match_rules = rules", 195: "spawn_blood_altar(",
               196: "spawn_corner_obelisks(", 197: "setup(&mut world);", 199: "while !tick::match_finished"},
        LIB: {4: "pub mod ai;", 14: "pub mod ecs;"},
    }
    require(all(needle in lines[f][n - 1] for f, by_line in anchors.items() for n, needle in by_line.items()),
            "scope-init source caller/guard/order drift")
    for n, loc, f, ty, expr, *_ in TERMS:
        require(lines[WORLD][loc - 1].split("//", 1)[0].strip() == f"pub {f}: {ty}," and
                lines[WORLD][n - 1] == " " * 12 + expr, "scope-init source field/RHS drift " + f)
    return lines


def one(rows, field, value):
    result = [row for row in rows if row.get(field) == value]
    require(len(result) == 1, "scope-init missing/duplicate registry row: " + value)
    return result[0]


def registry_check(phases, resources, owners, data, registry, rules, fields):
    require(rules.get("world_scope_init") == contract(), "scope-init schema, mask, field, value or route drift")
    require(not set(ROUTES) & set(rules["phase"]) and "fresh_world_rhs" not in registry["editions"],
            "scope-init cannot use generic phase rules or global epochs")
    row = one(data["datasets"], "id", OWNER)
    require(row["classification"] == "resource facade/boundary" and
            "World owner every match" in row["owner_key_lifetime"], "scope-init physical owner lifetime drift")
    rev = one(registry["dataset_system_join"], "dataset", OWNER)
    pause = one(registry["authority_resources"], "id", "pause")
    require(resources["pause"] == pause and
            (pause["dataset"], pause["owner"], pause["source"], pause["line"], pause["type"]) ==
            (OWNER, "World", WORLD, 464, "is_network_paused:bool/pause_initiator:Option<String>"),
            "scope-init compound pause declaration drift")
    selected_masks = {mask(alias) for _, _, _, _, _, alias, _ in TERMS}
    require(all(not selected_masks.intersection(node[k]) for node in registry["systems"]
                for k in ("reads", "writes")), "scope-init initial masks must stay local")
    for phase, (epoch, _, _) in ROUTES.items():
        node = one(registry["systems"], "id", phase)
        r, ns = PHASE_REFS[phase]
        require(node == phases.get(phase) and node["checkpoint"] == "P2" and node["source_epoch"] == epoch and
                all(node["source_refs"].count(f"{r}:{n}") == 1 for n in ns),
                "scope-init registered phase/source/epoch drift " + phase)
        require(node["resources"].count(OWNER) == rev["systems"].count(phase) == 1 and
                phase not in rules["join"].get(OWNER, ()), "scope-init reciprocal owner drift " + phase)
        require(not {"authority.pause", "pause", "pause@now", "pause@fresh_world_rhs"}
                .intersection(node["reads"] + node["writes"]), "scope-init aggregate pause is forbidden " + phase)
    for _, loc, f, ty, _, alias, _ in TERMS:
        require(owners.get(f) == OWNER and fields.get(f) == [ty, loc], "scope-init physical field/type/owner drift " + f)
        if loc < 464:
            require(alias not in resources and rules["columns"].get(f) == [alias, ty, OWNER, f"{WORLD}:{loc}"],
                    "scope-init owner column drift " + f)
        else:
            require(f not in rules["columns"] and alias not in resources and alias == "pause." + f,
                    "scope-init pause leaf cannot become an aggregate owner")


def scope_check(sites, units, tags):
    required = set(dict(profiles()))
    app_required = {p for p in required if p.split("-")[1] != "qa"}
    require(set(tags) == required and set(tags.values()) == NORM and
            all(tags[p] == f"N{i:02}" for i, (p, _) in enumerate(profiles())), "scope-init ordinary tags drift")
    selected = {}
    for target, names, modules, count in (
            (SIM, required, {WORLD, HEAD, LIB}, 40), (APP, app_required, {MAIN, PLAY}, 48)):
        use = [u for u in units if u["key"]["target"] == u["key"]["package"] == target and
               not u["key"]["test"] and (target == SIM or "qa-panel" not in u["key"]["features"])]
        ids = {u["profile"]: u for u in use}
        require(len(use) == len(ids) == len(names) and set(ids) == names, "scope-init caller cfg partition")
        require(len({u["ident"] for u in use}) == count and all(modules <= set(u["files"]) and
                u["key"]["kind"] == ("lib" if target == SIM else "bin") for u in use),
                "scope-init caller cfg module/journal scope")
        selected[target] = ids
    require(all(selected[SIM][p]["key"]["triple"] == u["key"]["triple"]
                for p, u in selected[APP].items()), "scope-init APP/SIM route platform drift")
    require(all(sites.get(k) == BOTH for k in CONTEXT), "scope-init typed caller/context drift")


def raw_body(sites):
    local = [s for s in sites if s[:3] == (SIM, WORLD, BODY)]
    require(len(local) == 31 and all(sites[s] == BOTH for s in local), "scope-init typed body/profile drift")
    rows = sorted("\t".join((r"sim\..\src\ecs\world.rs", str(s[3]), str(s[4]), s[2],
                             str(s[5]).lower(), *s[6:])) for s in local)
    require(sha256(("\n".join(rows) + "\n").encode()).hexdigest() == RAW, "scope-init exact typed body drift")


def report(lines):
    columns = ("target file body line column expanded mode place call phase dataset mask field "
               "value source_epoch route guard source_line_sha256 field_decl_sha256")
    rows = [columns.replace(" ", "\t")]
    for n, loc, f, ty, _, alias, fixed in TERMS:
        pins = tuple(sha256(lines[WORLD][i - 1].encode()).hexdigest() for i in (n, loc))
        for phase, (epoch, route, guard) in ROUTES.items():
            rows.append("\t".join(map(str, (*key(n, f), phase, OWNER, mask(alias), f"World.{f}:{ty}",
                                           values(n, fixed)[phase], epoch, route, guard, *pins))))
    return "\n".join(rows) + "\n"


def resolve(*, sites, pending, units, tags, blobs, phases, resources, owners, data, registry, rules,
            linked, used, fields):
    lines = source_check(blobs)
    registry_check(phases, resources, owners, data, registry, rules, fields)
    scope_check(sites, units, tags)
    raw_body(sites)
    approved = expected()
    witnesses = {s: approved[s] for s in sites if s in approved}
    require(witnesses == approved, "scope-init missing exact World initializer")
    for s, pairs in witnesses.items():
        require_binding(s, pairs, sites[s])
        require(pending.get(s) == "init" and s not in used and not linked.get(s),
                "scope-init stale, overlapping or not pending initializer")
    return report(lines), witnesses
