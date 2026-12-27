"""S01.3: join every compiler World body to the evidence available for its sites.

world_driver.rs filters by the ADT anti_vs_sim::ecs::world::World, not by
spelling or filename. A function in a DTO module can still touch this ADT;
the V1 snapshot itself is not a World here. Preserve rustc closure identities.
N/n masks use bit i for profile i in collect_world.profiles(). An uppercase
profile means a normal compilation (not necessarily the stock game).

One row per (Cargo target, source, HIR body), including test-only bodies.
'containers' is root ownership, not ownership of every nested column.
R/W lists describe HIR effects (including the two recognized take operations);
an indirect view's conditional store is not an extra HIR assignment.
Phase evidence is per ordinary site. Neither matching the same line nor
matching a literal mask proves a phase. Even one phase per site cannot prove
all paths. The per-row digest keeps the exact binding, tags and coordinates.
"""
from collections import Counter, defaultdict
import csv
from hashlib import sha256
import json

from collect_world import LINUX, ROOT, SIM, WIN, profiles, require
from phase_masks import directions, resource_for
from world_phase_now import verify_phase_now
from world_structural import empty_init_expected, empty_init_ledger
from world_supplemental import KINDS as SUPPLEMENTAL_KINDS, attach as attach_supplemental
from world_supplemental import verify as verify_supplemental

DOCS = ROOT / "docs/architecture"
NAME = "world-functions.tsv"
PHASE_KEYS = ("anchors", "extra", "delegates", "views", "structural", "spatial", "phase_now",
              *SUPPLEMENTAL_KINDS)
COLUMNS = ("containers", "reads", "writes", *PHASE_KEYS, "standalone",
           "mask_candidates", "source_candidates")
HEADER = ("target", "source", "body", "platform", "first_site", "normal_cfg", "test_cfg",
          "sites", "modes", *COLUMNS, "review", "site_sha256")
# Short names for the remaining exact anchors in check_links. Not general
# defaults for table fields; a future untyped anchor must be reviewed.
ROOT_ANCHORS = {"pause_initiator": "pause", "spatial_grid": "grid", "mobs": "mi",
                "directors": "dp", "simulation_rng": "pcg"}
PROFILE_BITS = {f"N{i:02}": 1 << i for i, _ in enumerate(profiles())}


def joined(values):
    return ",".join(sorted(set(values))) or "-"


def counted(values):
    return joined(f"{name}:{n}" for name, n in Counter(values).items())


def normalized(site):
    # compare_masks merges renumbered closures. Only use this for looking
    # up its keys; never merge the raw compiler bodies in the catalogue.
    return site._replace(body=site.body.partition("::{closure#")[0])


def evidence(sites, phases, resources, datasets, linked, records, effects, helpers, views):
    """Consume the *current* already verified check_links/effects/helpers/view results.

    Reject ambiguous joins. In particular don't attach syn-only records to a
    nearby World borrow, or use a test-only closure as an ordinary witness.
    """
    ordinary = {s for s, tags in sites.items() if any(t.isupper() for t in tags)}
    positions, originals = defaultdict(list), defaultdict(list)
    for s in ordinary:
        originals[normalized(s)].append(s)
        if s.target == SIM and not s.expanded:
            positions[s.file, s.line, s.column].append(s)

    by_site = defaultdict(set)

    def add(s, kind, phase, dataset):
        require(s in ordinary and (phase in phases or kind == "standalone"), f"orphan {kind}: {s}")
        require(dataset in datasets, f"unknown dataset {dataset}")
        by_site[s].add((kind, phase, dataset))

    for site, ids in linked.items():
        for phase in ids:
            short = ROOT_ANCHORS.get(site.place, resource_for(site))
            require(short in resources, f"unknown exact anchor resource {site}")
            owner = resources[short]["dataset"]
            require(phase in phases and owner in phases[phase]["resources"],
                    f"exact anchor/owner mismatch {phase}: {site}")
            add(site, "anchors", phase, owner)

    pending = {}
    for key, group in records.items():
        phase, short, mask, dataset, direction, status, source = key
        for site in group:
            matches = originals[site]
            require(matches and source == site.file and direction == directions(site),
                    f"orphan mask {key} {site}")
            if short != "?":
                require(resources[short]["dataset"] == dataset, f"stale mask owner {key}")
            if status == "present":
                for s in matches:
                    add(s, "mask_candidates", phase, dataset)
                continue
            # The supplement also includes the standalone API with no tick phase.
            scope = "API.tick_coop_boss_timers" if phase == "-" else phase
            ref = (scope, source, site.line, site.column, site.place, site.mode, status)
            require(len(matches) == 1 and ref not in pending, f"ambiguous mask {ref}")
            pending[ref] = matches[0], dataset
    for row in effects:
        phase = row["scope"]
        ref = (phase, row["source"], int(row["line"]), int(row["column"]),
               row["place"], row["mode"], row["previous_status"])
        require(ref in pending, f"unmatched effect {ref}")
        site, expected = pending.pop(ref)
        require(expected in ("?", row["dataset"]), f"effect owner drift {ref}")
        kind = "standalone" if phase == "API.tick_coop_boss_timers" else "extra"
        add(site, kind, phase, row["dataset"])
    require(not pending, f"missing {len(pending)} World effects")

    for row in helpers:
        if row["evidence"] == "syn" or row["scope"] == "transfer":
            # No typed body for the former; the latter is lifetime, not a phase.
            continue
        pos = row["source"], int(row["line"]), int(row["column"])
        matches = positions[pos]
        require(row["evidence"] == "hir" and len(matches) == 1, f"ambiguous delegated effect {pos}")
        site = matches[0]
        # One reviewed model clone is a read through a shared receiver.
        clone = (site.place, site.mode, site.call, row["lane"]) == (
            "boss_model", "borrow", "std::clone::Clone::clone", "model@now")
        require(("R" if clone else directions(site)) == row["direction"], f"delegate direction {pos}")
        add(site, "delegates", row["scope"], row["dataset"])

    for view in views:
        # Bind only the HIR constructor, never a guessed HIR site for the
        # terminal store. Both P1 and P7 describe the same use of the view.
        path, line = view["borrow"].rsplit(":", 1)
        method = "ecs::mobs::MobTable::" + view["method"]
        matches = [s for s in ordinary if s.target == SIM and s.file == path and s.line == int(line)
                   and not s.expanded and s.place == "mobs" and s.mode == "borrow-mut" and s.call == method]
        require(len(matches) == 1, f"missing or ambiguous view {method}")
        for name in ("p1", "p7"):
            add(matches[0], "views", view[name], view["owner"])
    return by_site


def pending_reason(s, kinds):
    """One reason per ordinary site without a registered phase witness."""
    if kinds.intersection(PHASE_KEYS):
        return None
    if "standalone" in kinds:
        return "api-no-tick"
    if s.mode.startswith("param-") or s.mode == "shape":
        return None  # formal argument or ignored field, not a body effect
    if "mask_candidates" in kinds:
        return "mask-only"
    if s.place == "*":
        return "whole-" + s.mode
    if directions(s):
        return "effect-no-phase"
    return s.mode


def catalog(sites, phases, resources, owners, data, linked, records, effects, helpers, views, windows_test,
            structural=None, spatial=None, current_epoch=None, supplemental=None):
    datasets = {d["id"] for d in data["datasets"]}
    require(set(owners.values()) <= datasets, "unknown World container")
    links = evidence(sites, phases, resources, datasets, linked, records, effects, helpers, views)
    # Only the rustc-matched receivers and explicitly masked initializers
    # can earn a phase here. No same-line inference or proxy anchors.
    for site, pairs in (structural or {}).items():
        require(site in sites and site.target == SIM and not site.expanded and
                any(t.isupper() for t in sites[site]) and site.mode in {"borrow-mut", "init"} and
                site.place.removeprefix("~") in owners and pairs, f"orphan structural site {site}")
        dataset = owners[site.root()]
        local = empty_init_expected().get(site)
        if local is not None:
            require(empty_init_ledger(site, pairs) and not links.get(site), f"invalid/duplicate exact empty-init binding {site}")
            for phase, mask in pairs:
                require(phase in phases and phases[phase]["resources"].count(dataset) == 1 and
                        mask not in phases[phase]["writes"], f"empty-init owner/global grant drift {site}: {phase}")
                links[site].add(("structural", phase, dataset))
            continue
        for phase, mask in pairs:
            require(phase in phases and dataset in phases[phase]["resources"] and
                    mask in phases[phase]["writes"], f"unregistered structural effect {site}: {phase}")
            links[site].add(("structural", phase, dataset))
    for site, pairs in (spatial or {}).items():
        require(site in sites and site.target == SIM and not site.expanded and
                any(t.isupper() for t in sites[site]) and pairs, f"orphan spatial site {site}")
        for phase, dataset in pairs:
            require(phase in phases and dataset in phases[phase]["resources"] and dataset in datasets,
                    f"unregistered spatial effect {site}: {phase}")
            links[site].add(("spatial", phase, dataset))
    if current_epoch is not None:
        pending = {site: "mask-only" for site, bindings in links.items()
                   if pending_reason(site, {kind for kind, _, _ in bindings}) == "mask-only"}
        for site, phase, dataset, direction, masks, _call, _ty in current_epoch(pending):
            require(site in pending and site.mode in {"read", "write", "rmw"} and
                    direction == directions(site), f"orphan current-epoch effect {site}")
            node = phases[phase]
            require(dataset in node["resources"] and dataset in datasets and
                    all((mask in node[k] if code in direction else mask == "-")
                        for mask, k, code in zip(masks, ("reads", "writes"), "RW")),
                    f"unregistered current-epoch effect {site}: {phase}")
            links[site].add(("phase_now", phase, dataset))
    if supplemental is not None:
        pending = {}
        for site, tags in sites.items():
            if any(t.isupper() for t in tags):
                reason = pending_reason(site, {kind for kind, _, _ in links.get(site, ())})
                if reason is not None:
                    pending[site] = reason
        attach_supplemental(sites, pending, phases, datasets, links, supplemental(pending))
    refs = defaultdict(set)
    for name, phase in phases.items():
        for ref in phase["source_refs"]:
            refs[ref].add(name)
    bodies = defaultdict(list)
    for site in sorted(sites):
        bodies[site[:3]].append(site)

    lines = ["\t".join(HEADER)]
    ordinary = candidates = witnessed = pending = n_review = formal_only = 0
    for key, members in bodies.items():
        normal, test = 0, 0
        columns, provenance = defaultdict(set), []
        reasons = Counter()
        for site in members:
            tags = sites[site]
            require(bool(tags), f"empty cfg on {site}")
            for tag in tags:
                require(tag.upper() in PROFILE_BITS, f"unknown cfg {tag}")
                if tag.isupper():
                    normal |= PROFILE_BITS[tag]
                else:
                    test |= PROFILE_BITS[tag.upper()]
            if site.place != "*":
                root = site.root()
                columns["containers"].add(f"{root}={owners[root]}")
            for code, col in (("R", "reads"), ("W", "writes")):
                if code in directions(site):
                    columns[col].add(site.place)
            bindings = links.get(site, set())
            for kind, phase, ds in bindings:
                columns[kind].add(f"{phase}={ds}")
            if any(t.isupper() for t in tags):
                columns["source_candidates"].update(refs.get(f"{site.file}:{site.line}", ()))
                reason = pending_reason(site, {kind for kind, _, _ in bindings})
                if reason:
                    reasons[reason] += 1
            provenance.append((site[3:], sorted(tags), sorted(bindings)))
        require(key != windows_test or not normal, "Windows-only oracle has ordinary accesses")
        ordinary += bool(normal)
        candidates += bool(columns["source_candidates"])
        has_witness = any(columns[k] for k in PHASE_KEYS)
        witnessed += has_witness
        pending += bool(reasons)
        n_review += reasons.total()
        digest = sha256(json.dumps(provenance, separators=(",", ":")).encode()).hexdigest()
        if not normal:
            review = "test-only"
        elif reasons:
            review = counted(reasons)
        elif has_witness:
            review = "site-witnesses-only"
        else:
            formal_only += 1
            review = "formal-or-shape-only"
        first = members[0]
        row = [*key, "msvc" if key == windows_test else "both", f"{first.line}:{first.column}",
               f"{normal:016x}", f"{test:016x}", str(len(members)), counted(s.mode for s in members),
               *(joined(columns[k]) for k in COLUMNS), review, digest]
        lines.append("\t".join(row))
    return "\n".join(lines) + "\n", dict(
        bodies=len(bodies), ordinary=ordinary, test_only=len(bodies)-ordinary,
        ordinary_source_candidates=candidates, with_phase_witness=witnessed,
        review_bodies=pending, review_sites=n_review, formal_or_shape_only=formal_only)


def compare_catalog(expected, actual, triple, windows_test):
    """Filter just the registered Windows-only oracle from the Linux baseline."""
    require(triple in (WIN, LINUX), "unsupported World catalogue target")
    lines = expected.splitlines()
    marked = [i for i, line in enumerate(lines) if line.split("\t", 4)[3:4] == ["msvc"]]
    require(len(marked) == 1 and tuple(lines[marked[0]].split("\t", 3)[:3]) == windows_test,
            "unexpected platform-specific World body")
    if triple == LINUX:
        lines.pop(marked[0])
    require("\n".join(lines) + "\n" == actual, f"World function drift: review {NAME}")


def verify_functions(sites, phases, resources, owners, data, linked, records, out, windows_test, structural,
                     spatial, *, rules, tags, registry):
    """Run after the exact effect/indirect/helper checks, never on a prior export."""
    units = json.loads((out / "units.json").read_bytes())
    triple, = {u["key"]["triple"] for u in units}

    def read_rows(name):
        with (out / name).open(encoding="utf-8", newline="") as src:
            return list(csv.DictReader(src, delimiter="\t"))

    def checked_current_epoch(pending):
        nonlocal now_stats
        rows, now_stats = verify_phase_now(sites, pending, phases, resources, data, records,
                                           rules, set(tags.values()), out)
        return rows

    effect_rows = read_rows("world-effects.tsv")

    def checked_supplemental(pending):
        nonlocal supplemental_stats
        bindings, supplemental_stats = verify_supplemental(
            sites, pending, units, tags, phases, resources, owners, data, registry,
            rules, linked, records, effect_rows, structural, out)
        return bindings

    now_stats = supplemental_stats = None
    text, stats = catalog(sites, phases, resources, owners, data, linked, records,
                          effect_rows, read_rows("world-helpers.tsv"),
                          json.loads((out / "world-indirect.json").read_bytes()), windows_test,
                          structural, spatial, checked_current_epoch, checked_supplemental)
    approved, dest = DOCS / NAME, out / NAME
    expected = approved.read_text(encoding="utf-8")
    require(not dest.is_symlink() and (not dest.exists() or not dest.samefile(approved)),
            "approved World body catalog cannot be an output")
    dest.write_text(text, encoding="utf-8", newline="\n")
    compare_catalog(expected, text, triple, windows_test)
    return stats, now_stats, supplemental_stats
