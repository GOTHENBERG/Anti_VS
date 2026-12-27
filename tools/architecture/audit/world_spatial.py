"""S01.3 spatial-index effects with a typed location and registered phase.

Only pinned, audited implementations are admitted. A World borrow can be
credited at a call edge only for a closed effect set in the called helper,
never from its exclusivity. Other helpers, caller edges and phases stay open.
This is a static may-effect witness, not an execution, ordering or dominance proof.
"""
from collections import defaultdict
from hashlib import sha256
import tomllib

from collect_world import ROOT, SIM, require

DOCS = ROOT / "docs/architecture"
NAME = "world-spatial.tsv"
RULES = "world-spatial.toml"
SPATIAL = "core::spatial_grid::SpatialGrid::"
# Each item spells out the physical use; a different receiver, operation,
# or terminal projection requires a new review, not a phase guess.
KINDS = {
    "query": ("spatial_grid", "borrow", SPATIAL + "query_nearby_into", "grid", "R",
              "authority.grid", "query_nearby_into("),
    "rebuild": ("spatial_grid", "borrow-mut", SPATIAL + "rebuild_from_positions", "grid", "W",
                "authority.grid", "rebuild_from_positions("),
    "positions": ("mobs", "borrow", "ecs::mobs::MobTable::visible", "mv", "R",
                  "authority.mob.pos", ".visible().positions()"),
    "arc-append": ("lightning_arcs", "borrow-mut", "std::vec::Vec::<T, A>::push", "arc", "W",
                   "authority.effects_arcs", ".lightning_arcs.push("),
}
P1_MOVE_CFG = "stock_and_diagnostic"
P1_COMBAT_CFG = "living_combat"
P7_CFG = "ordinary authority shared sim crate, no external/codec branch"


def read_rules(root):
    rules = tomllib.loads((root / "docs/architecture" / RULES).read_text(encoding="utf-8"))
    sources = rules["sources"]
    require(rules["schema"] == "anti-vs-world-spatial/1", "unsupported spatial contract")
    require(set(sources) == {"src/ecs/world.rs", "src/core/spatial_grid.rs", "src/ecs/mobs.rs",
                            "src/ecs/systems/movement.rs", "src/ecs/systems/combat.rs"},
            "missing or unexpected spatial source pin")
    texts = {}
    for leaf, digest in sources.items():
        p = (root / leaf).resolve()
        require(p.is_relative_to(root / "src"), f"unexpected path {p}")
        body = p.read_text(encoding="utf-8")
        require(sha256(body.encode()).hexdigest() == digest, f"review spatial implementation {leaf}")
        texts[leaf] = body.splitlines()
    return rules, texts


def ordinary(tags):
    return {tag for tag in tags if tag.isupper()}


def join_routes(sites, phases, resources, owners, normal_tags, rules, sources, editions):
    """Return the report and exact HIR Site -> {(phase, dataset), ...} links."""
    at, bodies = defaultdict(list), defaultdict(set)
    for site, tags in sites.items():
        if site.target == SIM and ordinary(tags):
            at[site.file, site.line, site.column, site.body, site.place, site.mode, site.call].append(site)
            if not site.mode.startswith("param-") and site.mode != "shape":
                bodies[site.body].add(site)
    used = set()

    def match(label, *, terminal=False):
        file, line, column, body, place, mode, call = rules["sites"][label]
        items = at[file, line, column, body, place, mode, call]
        require(len(items) == 1 and not items[0].expanded and
                ordinary(sites[items[0]]) == normal_tags, f"ambiguous or conditional spatial site {label}")
        require(file in sources and 0 < line <= len(sources[file]), f"unpinned spatial site {label}")
        if not terminal:
            require(place == "*" and mode == "borrow-mut" and call != "<indirect>",
                    f"not a resolved World delegate {label}")
        used.add(label)
        return items[0]

    def ref(s):
        return f"{s.file}:{s.line}"

    def check_phase(phase, node, site, effect, mask):
        place, mode, call, short, direction, p7_mask, syntax = KINDS[effect]
        require((site.place, site.mode, site.call) == (place, mode, call)
                and syntax in sources[site.file][site.line-1], f"spatial effect differs {effect}: {site}")
        dataset = resources[short]["dataset"]
        require(owners[site.root()] == dataset and dataset in node["resources"],
                f"unregistered spatial owner {phase} {dataset}")
        lane = "reads" if direction == "R" else "writes"
        if phase.startswith(("P1.move.", "P1.combat.")):
            cfg = P1_MOVE_CFG if phase.startswith("P1.move.") else P1_COMBAT_CFG
            resource, sep, edition = mask.partition("@")
            require(sep and short == resource and edition in editions
                    and node["cfg"] == cfg, f"invalid spatial edition {phase} {mask}")
        else:
            require(phase.startswith("P7.") and mask == p7_mask and node["cfg"] == P7_CFG,
                    f"invalid authority spatial mask {phase} {mask}")
        require(node[lane].count(mask) == 1, f"missing exact spatial direction/epoch {phase} {mask}")
        return dataset, direction

    def certify_anchor(route, phase, node, chain, terminals):
        anchor = route["anchor"]
        require(anchor in node["source_refs"], f"unregistered spatial anchor {phase}: {anchor}")
        if "block" not in route:
            require(anchor in {ref(s) for s in (*chain, *terminals)}, f"detached spatial anchor {anchor}")
            return
        file, body, start, end = route["block"]
        # The enclosing statement/loop for these two multi-stage Movement
        # chunks was reviewed in the source pin. A sibling cannot inherit it.
        require(not chain and file in sources and start <= end and
                all(s.file == file and s.body == body and start <= s.line <= end for s in terminals) and
                anchor.rsplit(":", 1)[0] == file and start <= int(anchor.rsplit(":", 1)[1]) <= end,
                f"spatial sites cross pinned block {phase}")

    report, bindings = [], defaultdict(set)
    for route in rules["routes"]:
        edges = [match(label) for label in route.get("via", ())]
        require(not any(e.call != nxt.body for e, nxt in zip(edges, edges[1:])),
                f"disconnected spatial call chain {route['via']}")
        named = [(match(label, terminal=True), kind, mask) for label, kind, mask in route["effects"]]
        terminals = {s for s, _, _ in named}
        require(terminals and len(terminals) == len(named) and len({s.body for s in terminals}) == 1 and
                (not edges or all(edges[-1].call == s.body for s in terminals)),
                "ambiguous or disconnected terminal spatial effect set")
        grant = route.get("credit_leaf_call", False)
        if grant:
            require(edges and bodies[edges[-1].call] == terminals,
                    f"not an exhaustive typed leaf: {edges[-1:]}")
        phase = route["phase"]
        node = phases[phase]
        certify_anchor(route, phase, node, edges, terminals)
        for s, kind, mask in named:
            dataset, direction = check_phase(phase, node, s, kind, mask)
            bindings[s].add((phase, dataset))
            if grant:
                bindings[edges[-1]].add((phase, dataset))
            report.append((phase, s.file, s.line, s.column, s.body, kind, direction, dataset, mask,
                           ">".join(map(ref, edges)) or "-", "leaf-effect-delegate" if grant else "-"))
    require(used == rules["sites"].keys(), "unused spatial witness")
    require(len(report) == len(set(report)), "duplicate spatial route")
    header = "phase source line column rustc_body proof effect dataset mask via leaf_call"
    text = "\t".join(header.split()) + "\n"
    text += "".join("\t".join(map(str, row)) + "\n" for row in sorted(report))
    return text, bindings


def verify_spatial(sites, phases, resources, owners, normal_tags, out, editions):
    rules, sources = read_rules(ROOT)
    text, bindings = join_routes(sites, phases, resources, owners, normal_tags, rules, sources, editions)
    approved, dest = DOCS / NAME, out / NAME
    expected = approved.read_text(encoding="utf-8")
    require(not dest.is_symlink() and (not dest.exists() or not dest.samefile(approved)),
            "approved spatial report cannot be an output")
    dest.write_text(text, encoding="utf-8", newline="\n")
    require(text == expected, f"spatial evidence drift: review {dest}")
    return bindings
