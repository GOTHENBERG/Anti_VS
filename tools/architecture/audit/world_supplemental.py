"""Integrate separately reviewed World evidence slices.

The per-slice checks attest source, registry and typed paths. This adapter
checks that each approved report still matches and that new witnesses are
disjoint from each other and from earlier catalogue evidence.
"""
from collections import Counter
import csv
import json
import tomllib
from io import StringIO
from hashlib import sha256

from collect_world import APP, ROOT, SIM, require
import world_acid_values as acid
import world_diagnostics as qa
import world_director_read as director
import world_health as health
import world_focus as focus
import director_owner_adapter as director_owner
import world_primary_move as movement
import world_radial as radial
import world_altars as altars
import world_drop_identity as drop
import world_gem_motion as gem_motion
import world_boss_inventory as inventory
import world_observer_owners as observer
import world_director_actions as actions
import world_projectile_values as projectile
import world_player_input as player_input
import world_boss_dash as boss_dash
import world_boss_sensors as boss_sensors
import world_contact_values as contact_values
import world_qa_cardinality as qa_cardinality
import world_qa_structure_cardinality as qa_structure_cardinality
import world_qa_boss_roster_cardinality as qa_boss_roster_cardinality
import world_qa_clear_four as qa_clear_four
import world_secondary_contacts as secondary_contacts
import world_boss_decisions as boss_decisions
import world_tick_choices as tick_choices
import world_coop_environment as coop_environment
import world_personal_skills as personal_skills
import world_personal_mob_views as personal_mob_views
import world_personal_mob_local_views as personal_mob_local_views
import world_structure_credit_removal as structure_credit_removal
import world_structure_health_skills as structure_health_skills
import world_boss_reward_health as boss_reward_health
import world_altar_query as altar_query
import world_queued_structure as queued_structure
import world_personal_grid_queries as personal_grid_queries
import world_headless_terminals as headless_terminals
import world_scope_init
import world_core_init
import world_support_init
import world_health_alive_group as health_alive_group
import world_health_heal_group as health_heal_group
import world_damage_fifo_push as damage_fifo_push
import world_phylactery_four
import world_host_replication as host_replication
import world_wall_preview_two as wall_preview_two
import world_coop_revive as revive
import world_director_upkeep as upkeep

DOCS = ROOT / "docs/architecture"
SENSOR_AUDIT = "src/ai/sensor_audit.rs"
SENSOR_AUDIT_PIN = "f46bbd793b9f6a6d3ebb6a21a4a03ee9d6746c14fd74c97827d1a1325c41c83f"
KINDS = {
    "diagnostics": (APP, ("read", "write", "rmw")),
    "projectile_values": (SIM, ("read", "write")),
    "health": (SIM, ("borrow", "borrow-mut")),
    "director_reads": (SIM, ("read",)),
    "acid_values": (SIM, ("read", "rmw")),
    "director_focus": (SIM, ("read",)),
    "director_owner": (SIM, ("read",)),
    "primary_move": (SIM, ("read", "write")),
    "radial_grid": (SIM, ("borrow",)),
    "director_altars": (SIM, ("read",)),
    "drop_identity": (SIM, ("borrow", "borrow-mut")),
    "gem_motion": (SIM, ("read", "rmw")),
    "boss_inventory": (SIM, ("read", "write", "rmw", "borrow", "borrow-mut")),
    "observer": (SIM, ("read", "borrow")),
    "director_actions": (SIM, ("read", "write", "rmw")),
    "player_input": (APP, ("read",)),
    "coop_revive": (SIM, ("read", "write", "borrow")),
    "director_upkeep": (SIM, ("read", "write", "rmw")),
    "boss_dash": (SIM, ("read", "write", "rmw")),
    "boss_sensors": (SIM, ("read",)),
    "contact_values": (SIM, ("read",)),
    "qa_cardinality": (APP, ("borrow",)),
    "secondary_contacts": (SIM, ("read",)),
    "boss_decisions": (SIM, ("read", "write")),
    "tick_choices": (SIM, ("read", "rmw", "borrow-mut")),
    "coop_environment": (SIM, ("read", "write")),
    "personal_skills": (SIM, ("read", "write")),
    "personal_mob_views": (SIM, ("borrow",)),
    "personal_mob_local_views": (SIM, ("borrow",)),
    "structure_credit_removal": (SIM, ("borrow-mut",)),
    "structure_health_skills": (SIM, ("read", "write")),
    "boss_reward_health": (SIM, ("borrow-mut",)),
    "altar_query": (SIM, ("read",)),
    "queued_structure": (SIM, ("read",)),
    "personal_grid_queries": (SIM, ("borrow",)),
    "headless_terminals": (SIM, ("read", "write")),
    "world_scope_init": (SIM, ("init",)),
    "phylactery_four": (SIM, ("read", "write")),
    "host_replication": (SIM, ("read",)),
    "wall_preview_two": (SIM, ("read",)),
    "world_core_init": (SIM, ("init",)),
    "world_support_init": (SIM, ("init",)),
    "health_alive_group": (SIM, ("borrow",)),
    "qa_structure_cardinality": (APP, ("borrow",)),
    "health_heal_group": (SIM, ("borrow-mut",)),
    "damage_fifo_push": (SIM, ("borrow-mut",)),
    "qa_boss_roster_cardinality": (APP, ("borrow",)),
    "qa_clear_four": (APP, ("borrow-mut",)),
}


def attach(sites, pending, phases, datasets, provenance, checked):
    require(set(checked) == set(KINDS), "missing reviewed supplemental slice")
    used = set()
    inventory_terms = inventory.approved()
    sensor_terms = boss_sensors.terminals()
    for kind, bindings in checked.items():
        target, modes = KINDS[kind]
        require(bool(bindings), f"empty supplemental slice: {kind}")
        if kind == "headless_terminals":
            require(bindings == headless_terminals.expected(), "non-exact headless terminal binding set")
        if kind == "world_scope_init":
            require(bindings == world_scope_init.expected(), "non-exact scope-init binding set")
        if kind == "world_core_init":
            require(bindings == world_core_init.expected(), "non-exact core-init binding set")
        if kind == "world_support_init":
            require(bindings == world_support_init.expected(), "non-exact support-init binding set")
        if kind == "health_alive_group":
            require(bindings == health_alive_group.expected(), "non-exact consumed HealthAlive group")
        if kind == "damage_fifo_push":
            damage_fifo_push.require_group(bindings, sites)
        if kind == "health_heal_group":
            require(bindings == health_heal_group.expected(), "non-exact consumed HealthHeal group")
        if kind == "phylactery_four":
            require(bindings == world_phylactery_four.expected(), "non-exact Phylactery4 binding set")
        if kind == "qa_structure_cardinality":
            qa_structure_cardinality.require_group(bindings, sites)
        if kind == "qa_boss_roster_cardinality":
            qa_boss_roster_cardinality.require_group(bindings, sites)
        if kind == "qa_clear_four":
            qa_clear_four.require_group(bindings, sites)
        if kind == "host_replication":
            host_replication.require_group(bindings, sites)
        if kind == "wall_preview_two":
            require(set(bindings) == set(wall_preview_two.TERMINALS) and
                    sites.get(wall_preview_two.CALL_KEY) == wall_preview_two.TAGS,
                    "non-exact Wall2 group or Authority preview carrier")
        for site, pairs in bindings.items():
            require(site in pending and site not in used and site in sites
                    and any(t.isupper() for t in sites[site]) and site.mode in modes
                    and site.target == target and not site.expanded and site.place != "*"
                    and bool(pairs), f"not a fresh {kind} witness: {site}")
            if kind == "radial_grid":
                point = (site.line, site.column)
                require(site.file == radial.COMBAT and point in radial.GRID_READS and
                        (site.body, site.mode, site.place, site.call) == radial.SITES[point] and
                        all(p in radial.GRID_PHASES and d == radial.GM for p, d in pairs),
                        f"radial receiver is a capability or wrong scope: {site}")
            if kind == "drop_identity":
                require_drop_binding(site, pairs)
            if kind == "boss_inventory":
                require_inventory_binding(site, pairs, inventory_terms)
            if kind == "observer":
                require_observer_binding(site, pairs)
            if kind == "player_input":
                require_player_input_binding(site, pairs)
            if kind == "coop_revive":
                require_revive_binding(site, pairs)
            if kind == "director_upkeep":
                require_upkeep_binding(site, pairs)
            if kind == "boss_dash":
                require_boss_dash_binding(site, pairs)
            if kind == "boss_sensors":
                require_boss_sensor_binding(site, pairs, sensor_terms)
            if kind == "contact_values":
                require_contact_value_binding(site, pairs)
            if kind == "qa_cardinality":
                qa_cardinality.require_binding(site, pairs)
            if kind == "secondary_contacts":
                secondary_contacts.require_binding(site, pairs)
            if kind == "boss_decisions":
                require_boss_decision_binding(site, pairs)
            if kind == "director_owner":
                require_director_owner_binding(site, pairs, "economy_strategy")
            if kind == "director_focus" and (site.line, site.column) in director_owner.TERMS:
                require_director_owner_binding(site, pairs, "focus")
            if kind == "tick_choices":
                require_tick_choice_binding(site, pairs)
            if kind == "coop_environment":
                coop_environment.require_binding(site, pairs)
            if kind == "personal_skills":
                require(pending[site] == "mask-only", f"stale Skills candidate: {site}")
                personal_skills.require_binding(site, pairs)
            if kind == "personal_mob_views":
                require(pending[site] == "borrow", f"stale personal Mob view receiver: {site}")
                personal_mob_views.require_binding(site, pairs, sites[site])
            if kind == "personal_mob_local_views":
                require(pending[site] == "borrow", f"stale local Mob view receiver: {site}")
                personal_mob_local_views.require_binding(site, pairs, sites[site])
            if kind == "structure_credit_removal":
                # Only the three typed HashMap::remove calls on the outer maps:
                # lookup + conditional deletion, not an effect of borrowing alone.
                require(pending[site] == "borrow-mut", f"stale credit removal: {site}")
                structure_credit_removal.require_binding(site, pairs)
            if kind == "structure_health_skills":
                require(pending[site] == "mask-only", f"stale Structure HP terminal: {site}")
                structure_health_skills.require_binding(site, pairs, sites[site])
            if kind == "boss_reward_health":
                require(pending[site] == "borrow-mut", f"stale boss reward heal receiver: {site}")
                boss_reward_health.require_binding(site, pairs, sites[site])
            if kind == "altar_query":
                require(pending[site] == "effect-no-phase", f"stale altar query field: {site}")
                altar_query.require_binding(site, pairs, sites[site])
            if kind == "queued_structure":
                require(pending[site] == "mask-only", f"stale queued Structure terminal: {site}")
                queued_structure.require_binding(site, pairs, sites[site])
            if kind == "personal_grid_queries":
                require(pending[site] == "borrow" and not provenance.get(site),
                        f"stale personal grid query receiver or prior provenance: {site}")
                personal_grid_queries.require_binding(site, pairs, sites[site])
            if kind == "headless_terminals":
                require(pending[site] == "effect-no-phase" and not provenance.get(site),
                        f"stale headless terminal effect or prior provenance: {site}")
                headless_terminals.require_binding(site, pairs, sites[site])
            if kind == "world_scope_init":
                require(pending[site] == "init" and not provenance.get(site),
                        f"stale scope-init or prior provenance: {site}")
                world_scope_init.require_binding(site, pairs, sites[site])
            if kind == "world_core_init":
                require(pending[site] == "init" and not provenance.get(site),
                        f"stale core-init or prior provenance: {site}")
                world_core_init.require_binding(site, pairs, sites[site])
            if kind == "world_support_init":
                require(pending[site] == "init" and not provenance.get(site),
                        f"stale support-init or prior provenance: {site}")
                world_support_init.require_binding(site, pairs, sites[site])
            if kind == "health_alive_group":
                require(pending[site] == "borrow" and not provenance.get(site),
                        f"prior or stale HealthAlive terminal: {site}")
                health_alive_group.require_binding(site, pairs, sites[site])
            if kind == "damage_fifo_push":
                require(pending[site] == "borrow-mut" and not provenance.get(site),
                        f"prior or stale damage FIFO append: {site}")
                damage_fifo_push.require_binding(site, pairs, sites[site])
            if kind == "health_heal_group":
                require(pending[site] == "borrow-mut" and not provenance.get(site),
                        f"prior or stale HealthHeal terminal: {site}")
                health_heal_group.require_binding(site, pairs, sites[site])
            if kind == "phylactery_four":
                require(pending[site] == "mask-only" and
                        {tag for tag, _, _ in provenance.get(site, ())} <= {"mask_candidates"},
                        f"stale Phylactery4 or prior phase provenance: {site}")
                world_phylactery_four.require_binding(site, pairs, sites[site])
            if kind == "host_replication":
                require(pending[site] == "effect-no-phase" and not provenance.get(site),
                        f"stale Host4 terminal or prior provenance: {site}")
                host_replication.require_binding(site, pairs, sites[site])
            if kind == "wall_preview_two":
                require(pending[site] == "effect-no-phase" and not provenance.get(site),
                        f"stale Wall2 terminal or prior provenance: {site}")
                wall_preview_two.require_binding(site, pairs, sites[site])
            if kind == "qa_structure_cardinality":
                require(pending[site] == "borrow" and not provenance.get(site),
                        f"prior or stale QA Structure12 terminal: {site}")
                qa_structure_cardinality.require_binding(site, pairs, sites[site])
            if kind == "qa_boss_roster_cardinality":
                require(pending[site] == "borrow" and not provenance.get(site),
                        f"prior or stale QA Roster4 terminal: {site}")
                qa_boss_roster_cardinality.require_binding(site, pairs, sites[site])
            if kind == "qa_clear_four":
                require(pending[site] == "borrow-mut" and not provenance.get(site),
                        f"prior or stale QA Clear4 terminal: {site}")
                qa_clear_four.require_binding(site, pairs, sites[site])
            for phase, dataset in pairs:
                require(phase in phases and dataset in phases[phase]["resources"] and dataset in datasets,
                        f"unregistered {kind} owner: {phase}/{dataset}")
                if kind in ("diagnostics", "qa_cardinality", "qa_structure_cardinality", "qa_boss_roster_cardinality", "qa_clear_four"):
                    require((phase, dataset) == (qa.PHASE, qa.DATASET), "invalid QA fixture scope")
                else:
                    require(dataset != qa.DATASET, f"fixture domain in game evidence: {kind}")
                provenance[site].add((kind, phase, dataset))
            used.add(site)


def check_report(name, text, out):
    expected, dest = DOCS / name, out / name
    require(dest.parent.resolve() != expected.parent.resolve() and not dest.is_symlink() and
            (not dest.exists() or not dest.samefile(expected)), f"invalid report destination: {name}")
    require(expected.read_text(encoding="utf-8") == text, f"review supplemental drift: {name}")
    dest.write_text(text, encoding="utf-8", newline="\n")


def health_schema(resources):
    # A generic World Health receiver cannot prove its kill-credit side effect.
    # The approved authority resource must explicitly include the typed field.
    require(resources["mh"]["type"] == "Health/StatusEffects/Resistances/last_hit_boss_id:Option<u8>",
            "review mob-health and kill-credit authority type")


def require_observer_binding(site, pairs):
    row = observer.tuple_site(site)
    reviewed = observer.TERMINALS.get((*row[:4], *row[5:]))
    require(reviewed is not None and pairs == {(reviewed[0], reviewed[1])},
            f"observer capability or wrong scope: {site}")


def require_director_owner_binding(site, pairs, group):
    key = site.line, site.column
    term = director_owner.TERMS.get(key)
    belongs = key in director_owner.FOCUS
    require(group in ("focus", "economy_strategy") and belongs == (group == "focus") and
            term is not None and key not in director_owner.HOLD and
            tuple(site) == (SIM, director_owner.SRC, director_owner.BODY, *key,
                            False, "read", term[0], term[1]) and pairs == {(term[2], term[3])},
            f"Director terminal, owner or HOLD drift: {site}")


def director_owner_report(preview):
    src = StringIO()
    w = csv.writer(src, delimiter="\t", lineterminator="\n")
    w.writerow(["target", "file", "body", "line", "column", "expanded", "mode", "place",
                "call", "phase", "dataset", "read_mask", "declaration", "type", "slot",
                "observations", "guard", "status"])
    known = preview.focus | preview.economy_strategy
    require(len(known) == 14 and len(preview.held) == 3 and set(known).isdisjoint(preview.held),
            "Director owner proof shape")
    for site in sorted(set(known) | set(preview.held)):
        key = site.line, site.column
        term = director_owner.TERMS[key]
        if site in known:
            require_director_owner_binding(site, known[site],
                                           "focus" if site in preview.focus else "economy_strategy")
            binding = term[2:5]
            status = "scoped-read"
        else:
            require(key in director_owner.HOLD, "Director hold mismatch")
            binding = ("-", "-", "-")
            status = "HOLD other callers; no-live gate excludes the named route"
        w.writerow([*site, *binding, *term[6:11], status])
    return src.getvalue()


def require_tick_choice_binding(site, pairs):
    # Only the two matched take() terminals can carry a typed mutable
    # receiver into this evidence kind. Other borrow-mut sites remain held.
    term = tick_choices.approved().get((site.line, site.column))
    require(term is not None and tuple(site) ==
            (SIM, tick_choices.FILE, term[0], site.line, site.column, False, *term[1:4])
            and pairs == {(term[4], term[5])},
            f"tick choice capability or wrong phase: {site}")


def require_boss_decision_binding(site, pairs):
    term = next((t for t in boss_decisions.terms()
                 if t[:3] == (site.body, site.line, site.column)), None)
    require(term is not None and tuple(site) ==
            (SIM, boss_decisions.FILE, *term[:3], False, *term[3:6]),
            f"decision capability or wrong terminal: {site}")
    owner = boss_decisions.RES[term[6]][0]
    expected = {(boss_decisions.PA, owner)}
    if site.body == boss_decisions.TIMERS:
        expected.add((boss_decisions.PP, owner))
    require(pairs == expected, f"wrong decision phase/owner: {site}")


def require_contact_value_binding(site, pairs):
    proof = next((r for r in contact_values.SPEC if r[:2] == (site.line, site.column)), None)
    require(proof is not None, f"contact capability or wrong terminal: {site}")
    n, c, key, _, _, call = proof
    owner, field, *_ = contact_values.FIELDS[key]
    table = "mobs" if owner == contact_values.DM else "structures"
    require(tuple(site) == (SIM, contact_values.COM, contact_values.BODY, n, c, False, "read",
                            f"~{table}[].{field}", call),
            f"contact capability or wrong terminal: {site}")
    require(pairs == {(contact_values.P1, owner), (contact_values.P7, owner)},
            f"contact terminal requires its exact owner in both phases: {site}")


def require_boss_dash_binding(site, pairs):
    n, c = site.line, site.column
    term = next((t for t in boss_dash.SPEC if (n, c) == t[:2]), None)
    body = {223: boss_dash.CALLBACK, 247: boss_dash.CLAMP}.get(n, boss_dash.DASH)
    call = "ecs::systems::arena::inside_arena" if (n, c) == (247, 69) else ""
    require(term is not None and
            tuple(site) == (SIM, boss_dash.FILE, body, n, c, False, term[2], term[3], call),
            f"dash capability or wrong terminal: {site}")
    owner = boss_dash.RES[term[4]][0]
    require(pairs == {(boss_dash.PA, owner), (boss_dash.PP, owner)},
            f"dash requires both exact phase routes: {site}")


def require_boss_sensor_binding(site, pairs, terms):
    term = terms.get((site.line, site.column))
    require(term is not None and not term[8] and
            tuple(site) == (SIM, boss_sensors.S, boss_sensors.BODY, site.line, site.column,
                            False, "read", term[0], term[2]) and
            pairs == {(term[3], term[4])},
            f"boss sensor HOLD or wrong terminal scope: {site}")


def require_sensor_ingress(sites, normal, audit_code):
    """Audit invokes the same extractor, not the ordinary AI decision phase."""
    require(sha256(audit_code.encode()).hexdigest() == SENSOR_AUDIT_PIN and
            "let boss = extract_boss_observations(world, slot);" in audit_code.splitlines()[168],
            "sensor alternate caller source drift")
    expected = {
        (SIM, boss_sensors.AI, boss_dash.AI, 44, 73, False, "borrow", "*", boss_sensors.ENTRY),
        (SIM, SENSOR_AUDIT, "ai::sensor_audit::append_world", 169, 50, False, "borrow", "*", boss_sensors.ENTRY),
        (SIM, boss_sensors.S, boss_sensors.ENTRY + "::{closure#0}", 123, 104,
         False, "borrow", "*", boss_sensors.BODY),
    }
    ordinary = {tuple(s): tags for s, tags in sites.items()
                if s.target == SIM and s.call in (boss_sensors.ENTRY, boss_sensors.BODY)
                and normal & tags}
    complete = normal | {tag.lower() for tag in normal}
    require(set(ordinary) == expected and all(tags == complete for tags in ordinary.values()),
            "sensor typed ordinary/alternate ingress drift")


def require_upkeep_binding(site, pairs):
    n, c = site.line, site.column
    term = next((t for t in upkeep.SPEC if (n, c) == t[:2]), None)
    require(term is not None and
            tuple(site) == (SIM, upkeep.FILE, upkeep.BODY, n, c, False, term[2],
                            "~directors[]." + term[3], "") and pairs == {(upkeep.PHASE, upkeep.OWNER)},
            f"upkeep capability or wrong scope: {site}")


def require_revive_binding(site, pairs):
    require(pairs == {revive.binding(site)}, f"revive terminal or owner mismatch: {site}")


def require_player_input_binding(site, pairs):
    term = player_input.READS.get(site.line)
    require(term is not None and
            tuple(site) == (APP, player_input.MAIN, player_input.BODY,
                            site.line, term[0], False, "read", "~directors[]." + term[1], "")
            and pairs == {(player_input.P3, player_input.OWNER)},
            f"player-input capability or wrong scope: {site}")


def require_inventory_binding(site, pairs, terms):
    proof = terms.get(site)
    require(proof is not None and proof.group != "transfer-excluded" and
            proof.direction in ("R", "W", "RW"), f"inventory capability or previous lease: {site}")
    expected = {inventory.SKILL: inventory.PER, inventory.MEDITATE: inventory.MED,
                inventory.PENDING: inventory.LEV, inventory.HANDLE: inventory.LEV,
                inventory.APPLY: inventory.LEV}
    scopes = {(expected[site.body], inventory.OWNER)}
    if site.body == inventory.APPLY:
        scopes.add((inventory.CMD, inventory.OWNER))
    require(pairs == scopes, f"inventory route or owner drift: {site}")


def require_drop_binding(site, pairs):
    # A borrow can carry credit only for these exact, independently checked
    # terminal container operations. Never treat slice/ledger handles as a write.
    n, c = site.line, site.column
    table = {
        (757, 64): (drop.ASSIGN + "::{closure#1}::{closure#0}", "borrow", "~used_gem_ids",
                    drop.HASH + "contains", drop.P7, drop.IDENT),
        (762, 52): (drop.ASSIGN + "::{closure#2}::{closure#0}", "borrow", "~gems.id[]",
                    drop.SLICE + "contains", drop.P1, drop.GEM),
        (763, 26): (drop.ASSIGN + "::{closure#2}", "borrow-mut", "~used_gem_ids",
                    drop.HASH + "insert", drop.P7, drop.IDENT),
    }
    require(site.file == drop.WORLD and (n, c) in table, f"drop capability or wrong span: {site}")
    body, mode, place, call, phase, dataset = table[n, c]
    require((site.body, site.mode, site.place, site.call) == (body, mode, place, call) and
            pairs == {(phase, dataset)}, f"drop capability or wrong scope: {site}")


def structural_preview(out):
    # This is the current output of verify_structural, not a separately
    # frozen compiler export. The raw typed columns precede annotations.
    with (out / "world-structural.tsv").open(encoding="utf-8", newline="") as src:
        rows = csv.reader(src, delimiter="\t")
        header = next(rows)
        require(header[:11] == ["target", "file", "line", "column", "body", "expanded", "mode",
                                "table", "field", "call", "normal/test"], "radial structural report shape")
        restored = []
        for row in rows:
            require(len(row) == len(header), "malformed radial structural report row")
            restored.append(row[:11])
        return restored


def verify(sites, pending, units, tags, phases, resources, owners, data, registry,
           rules, upstream_links, masks, effects, structural, out):
    normal = set(tags.values())
    q, diag_status = qa.verify_diagnostics(sites, units, tags, phases, data, registry, out)
    cardinality_tsv, cardinality_links = qa_cardinality.resolve(
        sites=sites, pending=pending, units=units, tags=tags, phases=phases, data=data,
        registry=registry, fixtures=q, texts=qa_cardinality.sources(ROOT))
    p_tsv, p = projectile.resolve(sites, phases, resources, owners, data, registry, rules,
                                  projectile.load_sources(ROOT), pending, upstream_links, masks, effects, normal)
    health_schema(resources)
    h_tsv, h = health.verify_health(sites, phases, resources, owners, data, registry, normal,
                                   {key: (ROOT / key).read_text(encoding="utf-8") for key in health.SOURCES})
    d_tsv, d = director.verify_director(sites, phases, owners, data, registry, rules, normal, director.sources(ROOT))
    a_tsv, a = acid.resolve(sites=sites, pending=pending, tags=normal, texts=acid.read_sources(ROOT),
                           phases=phases, resources=resources, owners=owners, data=data, registry=registry,
                           rules=rules, records=masks, structural=structural, effects=effects)
    focus_sources = focus.sources(ROOT)
    _, prior_focus = focus.verify_focus(sites, phases, owners, data, registry, rules,
                                       normal, focus_sources)
    move_tsv, move_links = movement.resolve(
        sites=sites, pending=pending, tags=normal, texts=movement.read_sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules, records=masks,
        linked=upstream_links)
    radial_sites, radial_routes, radial_leaves, radial_links = radial.verify_radial(
        sites, data, registry, {key: (ROOT / key).read_text(encoding="utf-8") for key in radial.PINS},
        structural_preview(out))
    altar_tsv, altar_links = altars.verify_altars(sites, phases, owners, data, registry, rules,
                                                normal, altars.sources(ROOT), pending)
    # Read the approved constants from Focus's independently reviewed lock,
    # never lift the actual registry's found hash into its own approval.
    freeze = director_owner.ApprovedFreeze(focus.RULES["systems_sha256"], focus.RULES["data_sha256"])
    preview = director_owner.preview(
        sites, normal, {key: (ROOT / key).read_text(encoding="utf-8") for key in director_owner.PINS},
        (DOCS / "systems.toml").read_text(encoding="utf-8"),
        (DOCS / "data.toml").read_text(encoding="utf-8"), rules, freeze, pending,
        {director_owner.F: prior_focus, director_owner.E: d,
         director_owner.PRE + "altars": altar_links})
    focus_tsv, focus_links = focus.verify_focus(
        sites, phases, owners, data, registry, rules, normal, focus_sources, preview=preview)
    require(focus_links == prior_focus | preview.focus and not set(prior_focus) & set(preview.focus),
            "Director historical focus witnesses changed")
    owner_tsv = director_owner_report(preview)
    drop_links, drop_tsv = drop.assess(sites, pending, drop.approved_inputs(ROOT, out, rules))
    gem_tsv, gem_links = gem_motion.resolve(
        sites=sites, pending=pending, tags=normal, texts=gem_motion.read_sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules, records=masks,
        linked=upstream_links)
    # Use the current compiler and checked-helper reports, never a prior
    # backlog export. resolve() retains the proof distinction for mutable rows.
    with (out / "world-masks.tsv").open(encoding="utf-8", newline="") as src:
        mask_rows = list(csv.DictReader(src, delimiter="\t"))
    with (out / "world-helpers.tsv").open(encoding="utf-8", newline="") as src:
        helper_rows = list(csv.DictReader(src, delimiter="\t"))
    inv_tsv, inv_links = inventory.resolve(
        sites=sites, pending=pending, data=data, registry=registry, phases=phases, resources=resources,
        rules=rules, profiles=normal, texts=inventory.sources(ROOT), masks=mask_rows, helpers=helper_rows)
    obs_tsv, obs_links = observer.verify_observer(
        sites, pending, units, tags, phases, data, registry, observer.sources(ROOT))
    actions_tsv, action_links = actions.verify_actions(
        sites, phases, owners, data, registry, rules, normal, actions.sources(ROOT))
    input_tsv, input_links = player_input.verify_player_input(
        sites, phases, owners, data, registry, rules, normal, player_input.sources(ROOT))
    revive_tsv, revive_links = revive.resolve(
        sites=sites, pending=pending, tags=normal, texts=revive.sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules,
        records=masks, linked=upstream_links)
    upkeep_tsv, upkeep_links = upkeep.resolve(
        sites=sites, pending=pending, tags=normal, texts=upkeep.sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules,
        records=masks, linked=upstream_links)
    dash_tsv, dash_links = boss_dash.resolve(
        sites=sites, pending=pending, tags=normal, texts=boss_dash.sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules,
        records=masks, linked=upstream_links)
    require_sensor_ingress(sites, normal, (ROOT / SENSOR_AUDIT).read_text(encoding="utf-8"))
    sensors_tsv, sensors_links = boss_sensors.verify_boss_sensors(
        sites, phases, owners, data, registry, rules, normal, boss_sensors.sources(ROOT), pending)
    contact_tsv, contact_links = contact_values.resolve(
        sites=sites, pending=pending, tags=normal, texts=contact_values.sources(ROOT), phases=phases,
        resources=resources, owners=owners, data=data, registry=registry, rules=rules,
        records=masks, linked=upstream_links)
    secondary_tsv, secondary_links = secondary_contacts.resolve(
        sites=sites, pending=pending, tags=normal, texts=secondary_contacts.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links)
    decisions_tsv, decision_links = boss_decisions.resolve(
        sites=sites, pending=pending, tags=normal, texts=boss_decisions.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links)
    tick_tsv, tick_links = tick_choices.resolve(
        sites=sites, pending=pending, tags=normal, texts=tick_choices.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links)
    environment_tsv, environment_links = coop_environment.resolve(
        sites=sites, pending=pending, tags=normal, texts=coop_environment.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links)
    for name, text in ((projectile.NAME, p_tsv), ("world-health.tsv", h_tsv),
                       ("world-director-read.tsv", d_tsv), (acid.NAME, a_tsv),
                       ("world-focus.tsv", focus_tsv), ("world-director-owner.tsv", owner_tsv), (movement.NAME, move_tsv),
                       ("world-radial-sites.tsv", radial_sites), ("world-radial-routes.tsv", radial_routes),
                       ("world-radial-leaves.tsv", radial_leaves), ("world-altars.tsv", altar_tsv),
                       (drop.NAME, drop_tsv.decode("utf-8")), (gem_motion.NAME, gem_tsv),
                       (inventory.NAME, inv_tsv), (observer.NAME, obs_tsv),
                       ("world-director-actions.tsv", actions_tsv), ("world-player-input.tsv", input_tsv), (revive.NAME, revive_tsv),
                       (upkeep.NAME, upkeep_tsv), (boss_dash.NAME, dash_tsv),
                       ("world-boss-sensors.tsv", sensors_tsv), (contact_values.NAME, contact_tsv),
                       (qa_cardinality.NAME, cardinality_tsv), (secondary_contacts.NAME, secondary_tsv),
                       (boss_decisions.NAME, decisions_tsv),
                       (tick_choices.NAME, tick_tsv), (coop_environment.NAME, environment_tsv)):
        check_report(name, text, out)
    checked = {
        "diagnostics": q, "projectile_values": {s: {pair} for s, pair in p.items()},
        "health": {s: {(b.phase, b.dataset) for b in entries} for s, entries in h.items()},
        "director_reads": d, "acid_values": {s: {pair} for s, pair in a.items()},
        "director_focus": focus_links, "director_owner": preview.economy_strategy,
        "primary_move": {s: {pair} for s, pair in move_links.items()},
        "radial_grid": radial_links, "director_altars": altar_links,
        "drop_identity": {s: {(phase, dataset)} for s, (phase, dataset, _) in drop_links.items()},
        "gem_motion": {s: {pair} for s, pair in gem_links.items()},
        "boss_inventory": inv_links, "observer": obs_links, "director_actions": action_links,
        "player_input": input_links, "coop_revive": revive_links, "director_upkeep": upkeep_links,
        "boss_dash": dash_links, "boss_sensors": sensors_links, "contact_values": contact_links,
        "qa_cardinality": cardinality_links, "secondary_contacts": secondary_links, "boss_decisions": decision_links,
        "tick_choices": tick_links, "coop_environment": environment_links,
    }

    # A literal mask can already carry inventory evidence. Exclude all earlier
    # slices before resolving these two, then attach() repeats the uniqueness
    # and exact binding checks over the complete result.
    used = {site for group in checked.values() for site in group}
    skill_tsv, skill_links = personal_skills.resolve(
        sites=sites, pending=pending, tags=normal, texts=personal_skills.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links,
        leaves=tomllib.loads((DOCS / "world-types.toml").read_text(encoding="utf-8"))["leaves"],
        used=used)
    credit_tsv, credit_links = structure_credit_removal.resolve(
        sites=sites, pending=pending, texts=structure_credit_removal.sources(ROOT),
        phases=phases, owners=owners, data=data, registry=registry, rules=rules, linked=upstream_links)
    require(used.isdisjoint(skill_links) and (used | set(skill_links)).isdisjoint(credit_links),
            "Skills/structure credit witness already used")
    view_tsv, view_links = personal_mob_views.resolve(
        sites=sites, pending=pending, tags=normal, texts=personal_mob_views.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links,
        leaves=tomllib.loads((DOCS / "world-types.toml").read_text(encoding="utf-8"))["leaves"],
        used=used | set(skill_links) | set(credit_links))
    local_tsv, local_links = personal_mob_local_views.resolve(
        sites=sites, pending=pending, tags=normal, texts=personal_mob_views.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links,
        leaves=tomllib.loads((DOCS / "world-types.toml").read_text(encoding="utf-8"))["leaves"],
        used=used | set(skill_links) | set(credit_links) | set(view_links))
    check_report(personal_mob_local_views.NAME, local_tsv, out)
    check_report(personal_mob_views.NAME, view_tsv, out)
    check_report(personal_skills.NAME, skill_tsv, out)
    check_report(structure_credit_removal.NAME, credit_tsv, out)
    checked["personal_skills"] = skill_links
    checked["personal_mob_views"] = view_links
    checked["personal_mob_local_views"] = local_links
    checked["structure_credit_removal"] = credit_links
    structure_hp_tsv, structure_hp_links = structure_health_skills.resolve(
        sites=sites, pending=pending, tags=normal, texts=structure_health_skills.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links,
        leaves=tomllib.loads((DOCS / "world-types.toml").read_text(encoding="utf-8"))["leaves"],
        used={site for group in checked.values() for site in group})
    check_report(structure_health_skills.NAME, structure_hp_tsv, out)
    checked["structure_health_skills"] = structure_hp_links
    reward_tsv, reward_links = boss_reward_health.resolve(
        sites=sites, pending=pending, tags=normal, texts=boss_reward_health.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, effects=effects, linked=upstream_links,
        leaves=tomllib.loads((DOCS / "world-types.toml").read_text(encoding="utf-8"))["leaves"],
        used={site for group in checked.values() for site in group})
    check_report(boss_reward_health.NAME, reward_tsv, out)
    checked["boss_reward_health"] = reward_links
    altar_query_tsv, altar_query_links = altar_query.resolve(
        sites=sites, pending=pending, tags=normal, texts=altar_query.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links, used={site for group in checked.values() for site in group})
    check_report(altar_query.NAME, altar_query_tsv, out)
    checked["altar_query"] = altar_query_links
    queued_structure_tsv, queued_structure_links = queued_structure.resolve(
        sites=sites, pending=pending, tags=normal, texts=queued_structure.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links,
        used={site for group in checked.values() for site in group})
    check_report(queued_structure.NAME, queued_structure_tsv, out)
    checked["queued_structure"] = queued_structure_links
    personal_grid_tsv, personal_grid_links = personal_grid_queries.resolve(
        sites=sites, pending=pending, tags=normal, blobs=personal_grid_queries.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        linked=upstream_links, used={site for group in checked.values() for site in group})
    check_report(personal_grid_queries.NAME, personal_grid_tsv, out)
    checked["personal_grid_queries"] = personal_grid_links
    headless_tsv, headless_links = headless_terminals.resolve(
        sites=sites, pending=pending, tags=normal, blobs=headless_terminals.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links, used={site for group in checked.values() for site in group})
    check_report(headless_terminals.NAME, headless_tsv, out)
    checked["headless_terminals"] = headless_links
    scope_tsv, scope_links = world_scope_init.resolve(
        sites=sites, pending=pending, units=units, tags=tags, blobs=world_scope_init.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links, used={site for group in checked.values() for site in group},
        fields=json.loads((out / "indirect-views.json").read_bytes())["world_fields"])
    check_report(world_scope_init.NAME, scope_tsv, out)
    checked["world_scope_init"] = scope_links
    phyl_tsv, phyl_links = world_phylactery_four.resolve(
        sites=sites, pending=pending, tags=normal, blobs=world_phylactery_four.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, records=masks, linked=upstream_links, used={site for group in checked.values() for site in group})
    check_report(world_phylactery_four.NAME, phyl_tsv, out)
    checked["phylactery_four"] = phyl_links
    host_tsv, host_links = host_replication.resolve(
        root=ROOT, sites=sites, pending=pending, units=units, tags=tags, blobs=host_replication.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry, rules=rules,
        linked=upstream_links, used={site for group in checked.values() for site in group})
    check_report(host_replication.NAME, host_tsv, out)
    checked["host_replication"] = host_links
    wall_tsv, wall_links = wall_preview_two.resolve(
        sites=sites, pending=pending, linked=upstream_links,
        used={site for group in checked.values() for site in group},
        blobs={name: (ROOT / name).read_bytes() for name in wall_preview_two.PINS_LF},
        systems=registry, data=data,
        mask_bytes=(out / "world-masks.tsv").read_bytes())
    check_report(wall_preview_two.NAME, wall_tsv, out)
    checked["wall_preview_two"] = wall_links
    core_tsv, core_links = world_core_init.resolve(
        sites=sites, pending=pending, units=units, tags=tags, blobs=world_core_init.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links, used={site for group in checked.values() for site in group},
        fields=json.loads((out / "indirect-views.json").read_bytes())["world_fields"])
    check_report(world_core_init.NAME, core_tsv, out)
    checked["world_core_init"] = core_links
    support_tsv, support_links = world_support_init.resolve(
        sites=sites, pending=pending, units=units, tags=tags, blobs=world_support_init.sources(ROOT),
        phases=phases, resources=resources, owners=owners, data=data, registry=registry,
        rules=rules, linked=upstream_links, used={site for group in checked.values() for site in group},
        fields=json.loads((out / "indirect-views.json").read_bytes())["world_fields"])
    check_report(world_support_init.NAME, support_tsv, out)
    checked["world_support_init"] = support_links
    alive_tsv, alive_links = health_alive_group.resolve(
        sites=sites, pending=pending, units=units, tags=tags, blobs=health_alive_group.src(ROOT),
        registry=registry, phases=phases, resources=resources, owners=owners, data=data,
        linked=upstream_links, previous=checked)
    check_report(health_alive_group.NAME, alive_tsv, out)
    checked["health_alive_group"] = alive_links
    shape_report, shape_sites = qa_structure_cardinality.resolve(
        sites=sites, pending=pending, units=units, tags=tags, phases=phases, data=data, registry=registry,
        linked=upstream_links, previous=checked, blobs=qa_structure_cardinality.sources(ROOT),
        diagnostics=(out / qa.NAME).read_bytes(), mob22=(out / qa_cardinality.NAME).read_bytes(),
        approved=(DOCS / qa_structure_cardinality.NAME).read_bytes())
    check_report(qa_structure_cardinality.NAME, shape_report, out)
    checked["qa_structure_cardinality"] = shape_sites
    heal_tsv, heal_links = health_heal_group.resolve(
        sites=sites, pending=pending, units=units, tags=tags, blobs=health_heal_group.src(ROOT),
        registry=registry, phases=phases, resources=resources, owners=owners, data=data,
        linked=upstream_links, previous=checked)
    check_report(health_heal_group.NAME, heal_tsv, out)
    checked["health_heal_group"] = heal_links
    fifo_tsv, fifo_links = damage_fifo_push.resolve(
        sites=sites, pending=pending, units=units, tags=tags, phases=phases, resources=resources,
        owners=owners, data=data, registry=registry, linked=upstream_links, previous=checked,
        diagnostics=(out / qa.NAME).read_bytes(), blobs=damage_fifo_push.sources(ROOT),
        approved=(DOCS / damage_fifo_push.NAME).read_bytes())
    check_report(damage_fifo_push.NAME, fifo_tsv, out)
    checked["damage_fifo_push"] = fifo_links
    roster_tsv, roster_links = qa_boss_roster_cardinality.resolve(
        sites=sites, pending=pending, units=units, tags=tags, phases=phases, data=data, registry=registry,
        linked=upstream_links, previous=checked, blobs=qa_boss_roster_cardinality.sources(ROOT),
        reports={n: (out / n).read_bytes() for n in qa_boss_roster_cardinality.PRIOR},
        approved=(DOCS / qa_boss_roster_cardinality.NAME).read_bytes())
    check_report(qa_boss_roster_cardinality.NAME, roster_tsv, out)
    checked["qa_boss_roster_cardinality"] = roster_links
    clear_tsv, clear_links = qa_clear_four.resolve(
        sites=sites, pending=pending, units=units, tags=tags, phases=phases, data=data, registry=registry,
        linked=upstream_links, previous=checked, blobs=qa_clear_four.sources(ROOT),
        reports={n: (out / n).read_bytes() for n in qa_clear_four.PRIOR},
        structural=(out / qa_clear_four.STRUCTURAL).read_bytes(),
        approved=(DOCS / qa_clear_four.NAME).read_bytes())
    check_report(qa_clear_four.NAME, clear_tsv, out)
    checked["qa_clear_four"] = clear_links
    counts = {kind: {"sites": len(bindings), "phase_links": sum(map(len, bindings.values()))}
              for kind, bindings in checked.items()}
    counts["diagnostics"]["inventory"] = diag_status
    counts["diagnostics"]["fixture_modes"] = Counter(site.mode for site in q)
    return checked, counts
