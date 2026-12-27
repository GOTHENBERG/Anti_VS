from collections import defaultdict
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from check_world import Site
from collect_world import APP, SIM
import world_supplemental as module


class SupplementalTests(TestCase):
    def setUp(self):
        self.sites = {}
        self.groups = {}
        self.phases = {}
        for i, (kind, (target, modes)) in enumerate(module.KINDS.items(), 1):
            scope = module.qa.PHASE if target == APP else "P1.fake_" + kind
            dataset = module.qa.DATASET if target == APP else "fake." + kind
            site = Site(target, "src/fake.rs", "body", i, 1, False, modes[0], "slot", "")
            if kind == "radial_grid":
                radial = module.radial
                scope, dataset = next(iter(radial.GRID_PHASES)), radial.GM
                body, mode, place, call = radial.SITES[346, 15]
                site = Site(target, radial.COMBAT, body, 346, 15, False, mode, place, call)
            if kind == "drop_identity":
                drop = module.drop
                scope, dataset = drop.P7, drop.IDENT
                site = Site(target, drop.WORLD, drop.ASSIGN + "::{closure#2}", 763, 26, False,
                            "borrow-mut", "~used_gem_ids", drop.HASH + "insert")
            if kind == "boss_inventory":
                inv = module.inventory
                scope, dataset = inv.PER, inv.OWNER
                site = next(Site(*key) for key, proof in inv.approved().items()
                            if proof.group == "scalar")
            if kind == "observer":
                key, (scope, dataset, _) = next(iter(module.observer.TERMINALS.items()))
                site = Site(target, *key[:4], False, *key[4:])
            if kind == "player_input":
                player = module.player_input
                scope, dataset = player.P3, player.OWNER
                line, (column, field, _) = next(iter(player.READS.items()))
                site = Site(target, player.MAIN, player.BODY, line, column,
                            False, "read", "~directors[]." + field, "")
            if kind == "director_upkeep":
                u = module.upkeep
                scope, dataset = u.PHASE, u.OWNER
                line, column, mode, field, *_ = u.SPEC[0]
                site = Site(target, u.FILE, u.BODY, line, column, False, mode,
                            "~directors[]." + field, "")
            if kind == "coop_revive":
                r = module.revive
                line, column = 488, 12
                mode, place, call = r.SPEC[line, column]
                site = Site(target, r.COOP, r.MAIN, line, column, False, mode, place, call)
                scope, dataset = r.binding(site)
            if kind == "boss_dash":
                dash = module.boss_dash
                line, column, mode, place, short, *_ = dash.SPEC[0]
                scope, dataset = dash.PA, dash.RES[short][0]
                site = Site(target, dash.FILE, dash.DASH, line, column, False, mode, place, "")
                self.phases[dash.PP] = {"resources": [dataset]}
            if kind == "boss_sensors":
                sensor = module.boss_sensors
                (line, column), term = next((k, t) for k, t in sensor.terminals().items() if not t[8])
                scope, dataset = term[3:5]
                site = Site(target, sensor.S, sensor.BODY, line, column, False, "read", term[0], term[2])
            if kind == "contact_values":
                v = module.contact_values
                line, column, key, _, _, call = v.SPEC[0]
                dataset, field, *_ = v.FIELDS[key]
                scope = v.P1
                site = Site(target, v.COM, v.BODY, line, column, False, "read", "~mobs[]." + field, call)
                self.phases[v.P7] = {"resources": [dataset]}
            if kind == "qa_cardinality":
                c = module.qa_cardinality
                scope, dataset = c.PHASE, c.DATASET
                site = Site(*next(iter(c.TERMINALS)))
            if kind == "qa_boss_roster_cardinality":
                e = module.qa_boss_roster_cardinality
                self.phases.setdefault(e.PHASE, {"resources": [e.DATASET]})
                labels = tuple(sorted(Site(*key) for key in e.expected()))
                self.sites.update({s: e.BOTH for s in labels})
                self.groups[kind] = e.BoundRosterFour(e._TOKEN, labels)
                continue
            if kind == "qa_clear_four":
                e = module.qa_clear_four
                self.phases.setdefault(e.PHASE, {"resources": [e.DATASET]})
                sites = tuple(sorted(Site(*key) for key in e.expected()))
                self.sites.update({site: e.BOTH for site in sites})
                self.groups[kind] = e.BoundClearFour(e._TOKEN, sites)
                continue
            if kind == "qa_structure_cardinality":
                e = module.qa_structure_cardinality
                self.phases.setdefault(e.PHASE, {"resources": [e.DATASET]})
                self.sites.update({Site(*key): e.BOTH for key in e.expected()})
                self.groups[kind] = e._bound(self.sites)
                continue
            if kind == "secondary_contacts":
                x = module.secondary_contacts
                scope, dataset = x.MP, x.MO
                site = next(Site(*s) for s, p in x.expected().items() if p == {(scope, dataset), (x.MQ, dataset)})
            if kind == "boss_decisions":
                d = module.boss_decisions
                body, line, column, mode, place, call, *_ = next(t for t in d.terms() if t[:3] == (d.AI,37,79))
                scope, dataset = d.PA, d.NET
                site = Site(target, d.FILE, body, line, column, False, mode, place, call)
            if kind == "tick_choices":
                t = module.tick_choices
                (n, c), (b, m, place, call, scope, dataset) = next(
                    (point, term) for point, term in t.approved().items() if point == (135, 28))
                site = Site(target, t.FILE, b, n, c, False, m, place, call)
            if kind == "personal_mob_local_views":
                x = module.personal_mob_local_views
                site = Site(*x.key(66, 22))
                scope, dataset = x.PHASE, x.direct.M
            if kind in ("coop_environment", "personal_skills", "personal_mob_views", "structure_credit_removal", "structure_health_skills", "boss_reward_health"):
                e = getattr(module, kind)
                key, values = next(iter(e.expected().items()))
                site = Site(*key)
                (scope, dataset), = values
            if kind == "director_owner":
                o = module.director_owner
                c = o.TERMS[1359, 27]
                scope, dataset = o.E, o.CLOCK
                site = Site(target, o.SRC, o.BODY, 1359, 27, False, "read", c[0], c[1])
            if kind == "damage_fifo_push":
                e = module.damage_fifo_push
                for phase in (e.PHASE, e.MOVE_PHASE):
                    refs = self.phases.setdefault(phase, {"resources": []})["resources"]
                    if e.DATASET not in refs:
                        refs.append(e.DATASET)
                self.sites.update({Site(*key): e.ALL for key in e.BINDINGS})
                self.groups[kind] = e._bound(self.sites)
                continue
            if kind == "health_heal_group":
                e = module.health_heal_group
                self.groups[kind] = {Site(*key): pairs for key, pairs in e.expected().items()}
                self.sites.update({site: e.ALL for site in self.groups[kind]})
                for pairs in self.groups[kind].values():
                    for phase, dataset in pairs:
                        refs = self.phases.setdefault(phase, {"resources": []})["resources"]
                        if dataset not in refs:
                            refs.append(dataset)
                continue
            if kind == "health_alive_group":
                e = module.health_alive_group
                self.groups[kind] = {Site(*key): pairs for key, pairs in e.expected().items()}
                self.sites.update({site: e.ALL for site in self.groups[kind]})
                for pairs in self.groups[kind].values():
                    for phase, dataset in pairs:
                        refs = self.phases.setdefault(phase, {"resources": []})["resources"]
                        if dataset not in refs:
                            refs.append(dataset)
                continue
            if kind == "wall_preview_two":
                e = module.wall_preview_two
                self.sites.update({Site(*key): e.TAGS for key in (*e.TERMINALS, e.RADIUS, e.CALL_KEY)})
                self.phases.setdefault(e.PHASE, {"resources": [e.DATASET]})
                self.groups[kind] = {Site(*key): {(e.PHASE, e.DATASET)} for key in e.TERMINALS}
                continue
            if kind == "host_replication":
                e = module.host_replication
                self.sites[Site(*e.CALL)] = e.BOTH
                for k, pairs in e.expected().items():
                    self.sites[Site(*k)] = e.BOTH
                    for phase, owner in pairs:
                        refs = self.phases.setdefault(phase, {"resources": []})["resources"]
                        if owner not in refs:
                            refs.append(owner)
                self.groups[kind] = e._seal(self.sites, e.HOST_TAGS)
                continue
            if kind in ("headless_terminals", "world_scope_init", "phylactery_four", "world_core_init", "world_support_init"):
                e = module.world_phylactery_four if kind == "phylactery_four" else getattr(module, kind)
                self.groups[kind] = {Site(*key): pairs for key, pairs in e.expected().items()}
                for s, pairs in self.groups[kind].items():
                    self.sites[s] = e.BOTH
                    for phase, owner in pairs:
                        refs = self.phases.setdefault(phase, {"resources": []})["resources"]
                        if owner not in refs:
                            refs.append(owner)
                continue
            if kind == "personal_grid_queries":
                e = module.personal_grid_queries
                self.phases[e.P1]["resources"].append(e.OWNER)
                self.groups[kind] = {Site(*key): pairs for key, pairs in e.expected().items()}
                self.sites.update({site: e.BOTH for site in self.groups[kind]})
                continue
            if kind == "queued_structure":
                e = module.queued_structure
                self.phases.setdefault(e.P7, {"resources": []})
                if e.OWNER not in self.phases[e.P7]["resources"]:
                    self.phases[e.P7]["resources"].append(e.OWNER)
                self.groups[kind] = {Site(*key): pairs for key, pairs in e.expected().items()}
                self.sites.update({site: e.BOTH for site in self.groups[kind]})
                continue
            if kind == "altar_query":
                e = module.altar_query
                key, pairs = next(iter(e.expected().items()))
                site = Site(*key)
                for phase, ds in pairs:
                    self.phases[phase] = {"resources": [ds]}
                self.sites[site] = e.BOTH
                self.groups[kind] = {site: pairs}
                continue
            entry = self.phases.setdefault(scope, {"resources": []})
            if dataset not in entry["resources"]:
                entry["resources"].append(dataset)
            self.sites[site] = (module.personal_mob_views.BOTH.copy()
                                if kind in ("personal_mob_views", "personal_mob_local_views", "structure_health_skills", "boss_reward_health") else {"N00"})
            self.groups[kind] = {site: {(scope, dataset)}}
            if kind == "personal_mob_local_views":
                self.phases[scope]["resources"].append(module.personal_mob_views.H)
                self.groups[kind][site].add((scope, module.personal_mob_views.H))
            if kind == "boss_dash":
                self.groups[kind][site].add((module.boss_dash.PP, dataset))
            if kind == "contact_values":
                self.groups[kind][site].add((module.contact_values.P7, dataset))
            if kind == "secondary_contacts":
                self.phases[module.secondary_contacts.MQ] = {"resources": [dataset]}
                self.groups[kind][site].add((module.secondary_contacts.MQ, dataset))
        self.datasets = {dataset for r in self.phases.values() for dataset in r["resources"]}
        self.pending = {site: site.mode for site in self.sites}
        self.pending.update({site: "effect-no-phase" for site in self.groups["altar_query"] | self.groups["headless_terminals"]})
        self.pending.update({site: "effect-no-phase" for site in self.groups["host_replication"]})
        self.pending.update({site: "effect-no-phase" for site in self.groups["wall_preview_two"]})
        for site in (self.groups["personal_skills"] | self.groups["structure_health_skills"] |
                     self.groups["queued_structure"] | self.groups["phylactery_four"]):
            self.pending[site] = "mask-only"

    def run_check(self):
        provenance = defaultdict(set)
        module.attach(self.sites, self.pending, self.phases, self.datasets, provenance, self.groups)
        return provenance

    def test_disjoint_exact_new_bindings(self):
        # QA Roster4 and Clear4 each add three Sites beyond a singleton.
        self.assertEqual(len(self.run_check()), len(module.KINDS) + 95)
        self.assertEqual(sorted(map(len, self.run_check().values())),
                         [1] * (len(module.KINDS) + 69) + [2] * 5 + [3] * 21)

    def test_damage_fifo_fourteen_skills_and_one_acid(self):
        e = module.damage_fifo_push
        seen = self.run_check()
        self.assertEqual({tuple(s) for s, pairs in seen.items() if (e.KIND, e.PHASE, e.DATASET) in pairs}, set(e.PROPOSAL))
        self.assertTrue(all(e.BOUNDARY[k][0] == "CANDIDATE" for k in e.PROPOSAL))
        self.assertEqual(e.ROLE, {(e.PHASE, e.DATASET)})
        self.assertEqual({tuple(site) for site, pairs in seen.items()
                          if (e.KIND, e.MOVE_PHASE, e.DATASET) in pairs}, {e.MOVE_KEY})
        self.assertEqual(seen[Site(*e.MOVE_KEY)], {(e.KIND, e.MOVE_PHASE, e.DATASET)})

    def test_acid_fifo_rejects_legacy_witness_profile_and_wrong_roles(self):
        e = module.damage_fifo_push
        acid = Site(*e.MOVE_KEY)
        for pairs, tags in ((e.ROLE, e.ALL), ({("P7.movement.arcs_acid", e.DATASET)}, e.ALL),
                            ({(e.MOVE_PHASE, "kernel.pools-and-holes")}, e.ALL),
                            (e.MOVE_ROLE, e.ALL - {"n00"})):
            with self.assertRaisesRegex(ValueError, "unapproved FIFO"):
                e.require_binding(acid, pairs, tags)
        for field, value in (("column", 24), ("place", "~damage_queue"),
                             ("call", "std::vec::Vec::<T, A>::clear"), ("expanded", True)):
            with self.assertRaisesRegex(ValueError, "unapproved FIFO"):
                e.require_binding(acid._replace(**{field:value}), e.MOVE_ROLE, e.ALL)
        p = defaultdict(set, {acid: {("prior_mark", e.MOVE_PHASE, e.DATASET)}})
        with self.assertRaisesRegex(ValueError, "prior or stale damage FIFO"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, p, self.groups)

    def test_damage_fifo_disallows_plain_mapping_and_prior_credit(self):
        e = module.damage_fifo_push
        sealed = self.groups[e.KIND]
        self.groups[e.KIND] = dict(sealed)
        with self.assertRaisesRegex(ValueError, "non-authenticated exact FIFO"):
            self.run_check()
        self.groups[e.KIND] = sealed
        s = next(iter(sealed))
        prior = defaultdict(set, {s: {("prior_mark", e.PHASE, e.DATASET)}})
        with self.assertRaisesRegex(ValueError, "prior or stale damage FIFO"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prior, self.groups)

    def test_damage_fifo_disallows_p7_and_old_and_held(self):
        e = module.damage_fifo_push
        for k in e.BOUNDARY:
            if k in e.PROPOSAL:
                with self.assertRaisesRegex(ValueError, "unapproved FIFO"):
                    e.require_binding(Site(*k), frozenset({("P7.skills.weapon_scratch", e.DATASET)}), e.ALL)
            else:
                with self.assertRaisesRegex(ValueError, "unapproved FIFO"):
                    e.require_binding(Site(*k), e.ROLE, e.BOUNDARY[k][1])

    def test_health_heal_group_consumes_exact_seven_disjoint_bindings(self):
        e = module.health_heal_group
        seen = self.run_check()
        self.assertEqual({s for s, xs in seen.items() if any(k == e.KIND for k, _, _ in xs)}, set(e.expected()))
        for s, links in e.expected().items():
            self.assertEqual(seen[s], {(e.KIND, phase, ds) for phase, ds in links})

    def test_health_heal_group_cannot_promote_old_or_held_receiver(self):
        e = module.health_heal_group
        receiver = next(iter(self.groups[e.KIND]))
        phase, ds = next(iter(self.groups[e.KIND][receiver]))
        prov = defaultdict(set, {receiver: {("prior_mark", phase, ds)}})
        with self.assertRaisesRegex(ValueError, "prior or stale HealthHeal"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prov, self.groups)
        held = next(Site(*k) for k, row in e.BOUNDARY.items() if k[3] == 1937 and row[0] == "HOLD")
        self.groups[e.KIND][held] = {(phase, ds)}
        with self.assertRaisesRegex(ValueError, "non-exact consumed HealthHeal"):
            self.run_check()

    def test_health_heal_group_writes_current_only_when_reached(self):
        e = module.health_heal_group
        k = next(iter(e.PROPOSAL))
        self.assertEqual(e.PROPOSAL[k]["leaves"], (("R", "current"), ("R", "max"), ("W", "current")))
        with self.assertRaisesRegex(ValueError, "same physical row"):
            e.check_access(k, e.PROPOSAL[k] | {"leaves": e.LEAVES + (("W", "max"),)})
        with self.assertRaisesRegex(ValueError, "non-exact HealthHeal"):
            e.require_binding(Site(*k), self.groups[e.KIND][Site(*k)], e.ALL - {"N00"})

    def test_health_alive_group_exact_consumed_sites_only(self):
        e = module.health_alive_group
        seen = self.run_check()
        self.assertEqual({s for s, xs in seen.items() if any(k == e.KIND for k, _, _ in xs)}, set(e.expected()))
        for s, links in e.expected().items():
            self.assertEqual(seen[s], {(e.KIND, phase, ds) for phase, ds in links})

    def test_health_alive_group_rejects_prior_and_diagnostic_credit(self):
        e = module.health_alive_group
        prior = next(iter(self.groups[e.KIND]))
        phase, ds = next(iter(self.groups[e.KIND][prior]))
        prov = defaultdict(set, {prior: {("prior_mark", phase, ds)}})
        with self.assertRaisesRegex(ValueError, "prior or stale HealthAlive"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prov, self.groups)
        qa = next(Site(*k) for k, row in e.BOUNDARY.items() if row[0] == "DIAGNOSTIC_ONLY")
        self.groups[e.KIND][qa] = {(phase, ds)}
        with self.assertRaisesRegex(ValueError, "non-exact consumed HealthAlive"):
            self.run_check()

    def test_health_alive_group_rejects_wrong_row_column_or_profile(self):
        e = module.health_alive_group
        leaf = next(iter(self.groups[e.KIND]))
        with self.assertRaisesRegex(ValueError, "non-exact HealthAlive"):
            e.require_binding(leaf._replace(place="~bosses[].boss_health.max"), self.groups[e.KIND][leaf], e.ALL)
        with self.assertRaisesRegex(ValueError, "non-exact HealthAlive"):
            e.require_binding(leaf, self.groups[e.KIND][leaf], e.ALL - {"N00"})

    def test_wall_two_attaches_exact_reads_not_radius_or_carrier(self):
        e = module.wall_preview_two
        p = self.run_check()
        self.assertEqual({site for site, links in p.items() if any(k == e.KIND for k, _, _ in links)}, set(e.TERMINALS))
        self.assertNotIn(Site(*e.CALL_KEY), p)
        self.assertNotIn(Site(*e.RADIUS), p)

    def test_wall_two_refuses_click_substitute_and_radius(self):
        e = module.wall_preview_two
        c, r = Site(*e.CALL_KEY), Site(*e.RADIUS)
        original = self.sites.pop(c)
        self.sites[Site(*e.CLICK_KEY)] = original
        with self.assertRaisesRegex(ValueError, "Authority preview carrier"):
            self.run_check()
        self.sites[c] = original
        self.groups[e.KIND][r] = {(e.PHASE, e.DATASET)}
        with self.assertRaisesRegex(ValueError, "non-exact Wall2 group"):
            self.run_check()

    def test_wall_two_refuses_wrong_owner_and_existing_credit(self):
        e = module.wall_preview_two
        leaf = Site(*e.TERMINALS[0])
        orig = self.groups[e.KIND][leaf]
        self.groups[e.KIND][leaf] = {(e.PHASE, "kernel.foreign")}
        with self.assertRaisesRegex(ValueError, "non-exact Wall2 attach"):
            self.run_check()
        self.groups[e.KIND][leaf] = orig
        p = defaultdict(set, {leaf: {("prior", e.PHASE, e.DATASET)}})
        with self.assertRaisesRegex(ValueError, "stale Wall2 terminal"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, p, self.groups)

    def test_host_replication_rejects_unscoped_dict_and_duplicate(self):
        e = module.host_replication
        saved = self.groups["host_replication"]
        self.groups["host_replication"] = dict(saved)
        with self.assertRaisesRegex(ValueError, "authenticated Host4"):
            self.run_check()
        self.groups["host_replication"] = saved
        s = next(iter(saved))
        prior = defaultdict(set, {s: {("anchor", e.PHASE, e.TIME)}})
        with self.assertRaisesRegex(ValueError, "stale Host4"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prior, self.groups)

    def test_host_replication_rejects_caller_relabel_and_wrong_owner(self):
        e = module.host_replication
        site = Site(*e.CALL)
        tags = self.sites.pop(site)
        self.sites[site._replace(column=55)] = tags
        with self.assertRaisesRegex(ValueError, "authenticated Host4"):
            self.run_check()
        first = next(iter(e.expected()))
        with self.assertRaisesRegex(ValueError, "wrong terminal, owner, phase or"):
            e.require_binding(first, {(e.PHASE, e.SCOPE)}, e.BOTH)

    def test_headless_rejects_pending_mask_and_missing_site(self):
        site = next(iter(self.groups["headless_terminals"]))
        self.pending[site] = "mask-only"
        with self.assertRaisesRegex(ValueError, "stale headless terminal"):
            self.run_check()
        self.pending[site] = "effect-no-phase"
        del self.groups["headless_terminals"][site]
        with self.assertRaisesRegex(ValueError, "non-exact headless terminal"):
            self.run_check()

    def test_headless_exact_prior_and_new_terminals(self):
        e = module.headless_terminals
        got = self.groups["headless_terminals"]
        self.assertEqual({(s.line, s.column, s.mode) for s in got}, {
            (163, 11, "write"), (173, 15, "write"), (225, 30, "read"), (228, 29, "read"),
            (243, 30, "read"), (247, 32, "read"), (249, 33, "read"), (250, 37, "read"),
        })
        site = next(s for s in got if s.line == 247)
        for bad in (site._replace(column=66, mode="borrow", place="bosses"),
                    site._replace(place="bosses.boss_health[].current"),
                    site._replace(mode="borrow")):
            with self.assertRaisesRegex(ValueError, "wrong headless terminal"):
                e.require_binding(bad, got[site], e.BOTH)
        site = next(s for s in got if s.line == 163)
        with self.assertRaisesRegex(ValueError, "wrong headless terminal"):
            e.require_binding(site._replace(place="simulation_rng"), got[site], e.BOTH)

    def test_scope_init_credits_exact_six_sites_on_three_routes(self):
        scope = module.world_scope_init
        group = self.groups["world_scope_init"]
        actual = self.run_check()
        self.assertEqual({s.line for s in group}, {710, 711, 713, 716, 717, 718})
        for site, pairs in group.items():
            self.assertEqual(actual[site], {("world_scope_init", phase, ds) for phase, ds in pairs})
            self.assertEqual(pairs, {(phase, scope.OWNER) for phase in scope.ROUTES})

    def test_scope_init_rejects_stale_or_prior_witness(self):
        site = next(iter(self.groups["world_scope_init"]))
        self.pending[site] = "effect-no-phase"
        with self.assertRaisesRegex(ValueError, "stale scope-init"):
            self.run_check()
        self.pending[site] = "init"
        seen = defaultdict(set, {site: {("structural", module.world_scope_init.OPEN, module.world_scope_init.OWNER)}})
        with self.assertRaisesRegex(ValueError, "prior provenance"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, seen, self.groups)

    def test_scope_init_rejects_incomplete_route_or_cfg(self):
        group = self.groups["world_scope_init"]
        site = next(iter(group))
        keep = group[site].copy()
        group[site].pop()
        with self.assertRaisesRegex(ValueError, "non-exact scope-init"):
            self.run_check()
        group[site] = keep
        self.sites[site] = {"N00"}
        with self.assertRaisesRegex(ValueError, "scope-init wrong terminal"):
            self.run_check()

    def test_phylactery_four_exact_mask_only_scope(self):
        p = module.world_phylactery_four
        group = self.groups["phylactery_four"]
        actual = self.run_check()
        self.assertEqual({(s.line, s.column, s.mode) for s in group}, {
            (1547, 17, "read"), (1550, 42, "read"), (1550, 13, "write"), (1551, 14, "write"),
        })
        self.assertEqual([(t[0], t[1]) for t in p.TERMS], [(1547, 17), (1550, 42), (1550, 13), (1551, 14)])
        for site, pairs in group.items():
            self.assertEqual(actual[site], {("phylactery_four", phase, ds) for phase, ds in pairs})

    def test_phylactery_four_disallows_stale_or_prior_effect(self):
        site = next(iter(self.groups["phylactery_four"]))
        self.pending[site] = "effect-no-phase"
        with self.assertRaisesRegex(ValueError, "stale Phylactery4"):
            self.run_check()
        self.pending[site] = "mask-only"
        prior = defaultdict(set, {site: {("extra", "P1.combat.phylactery", "kernel.boss.inventory")}})
        with self.assertRaisesRegex(ValueError, "prior phase provenance"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prior, self.groups)
        candidate = defaultdict(set, {site: {("mask_candidates", "P1.combat.phylactery", "kernel.boss.inventory")}})
        module.attach(self.sites, self.pending, self.phases, self.datasets, candidate, self.groups)

    def test_phylactery_four_rejects_wrong_phase_or_incomplete_profile(self):
        p = module.world_phylactery_four
        got = self.groups["phylactery_four"]
        site = next(iter(got))
        phase, ds = next(iter(got[site]))
        with self.assertRaisesRegex(ValueError, "wrong Phylactery4 terminal"):
            p.require_binding(site, {("P7.combat.phylactery", ds)}, p.BOTH)
        with self.assertRaisesRegex(ValueError, "wrong Phylactery4 terminal"):
            p.require_binding(site, {(phase, ds)}, {"N00"})
        del got[site]
        with self.assertRaisesRegex(ValueError, "non-exact Phylactery4 binding"):
            self.run_check()

    def test_core_init_attaches_ten_disjoint_exact_fields_to_three_routes(self):
        core = module.world_core_init
        by_site = self.groups["world_core_init"]
        actual = self.run_check()
        self.assertEqual({s.line for s in by_site}, {688, 689, 690, 691, 692, 693, 701, 702, 708, 709})
        for site, pairs in by_site.items():
            self.assertEqual({p for p, _ in pairs}, set(core.ROUTES))
            self.assertEqual(actual[site], {("world_core_init", p, ds) for p, ds in pairs})

    def test_core_init_rejects_overlap_stale_partial_cfg_and_wrong_phase(self):
        core = module.world_core_init
        terminals = self.groups["world_core_init"]
        site, exact = next(iter(terminals.items()))
        self.pending[site] = "effect-no-phase"
        with self.assertRaisesRegex(ValueError, "stale core-init"):
            self.run_check()
        self.pending[site] = "init"
        seen = defaultdict(set, {site: {("structural", core.OPEN, core.IDENTITY)}})
        with self.assertRaisesRegex(ValueError, "prior provenance"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, seen, self.groups)
        self.sites[site] = core.BOTH - {"N00"}
        with self.assertRaisesRegex(ValueError, "core-init wrong typed terminal"):
            self.run_check()
        self.sites[site] = core.BOTH
        terminals[site] = exact | {("P2.frame.command_apply", core.IDENTITY)}
        with self.assertRaisesRegex(ValueError, "non-exact core-init binding set"):
            self.run_check()

    def test_support_init_attaches_five_exact_fresh_fields_and_not_held_roots(self):
        m = module.world_support_init
        exact = self.groups["world_support_init"]
        actual = self.run_check()
        self.assertEqual({s.line for s in exact}, {694, 695, 697, 707, 712})
        self.assertTrue({696, 715}.isdisjoint(s.line for s in exact))
        for site, pairs in exact.items():
            self.assertEqual({p for p, _ in pairs}, set(m.ROUTES))
            self.assertEqual(actual[site], {("world_support_init", p, ds) for p, ds in pairs})

    def test_support_init_rejects_missing_route_old_provenance_and_wrong_context(self):
        m = module.world_support_init
        exact = self.groups["world_support_init"]
        site, pairs = next(iter(exact.items()))
        exact[site] = pairs - {next(iter(pairs))}
        with self.assertRaisesRegex(ValueError, "non-exact support-init binding set"):
            self.run_check()
        exact[site] = pairs
        seen = defaultdict(set, {site: {("structural", next(iter(m.ROUTES)), m.GRID)}})
        with self.assertRaisesRegex(ValueError, "prior provenance"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, seen, self.groups)
        self.sites[site] = m.BOTH - {"N00"}
        with self.assertRaisesRegex(ValueError, "support-init wrong exact"):
            self.run_check()

    def test_no_credit_twice_or_to_prior_witness(self):
        site = next(iter(self.groups["director_reads"]))
        self.groups["projectile_values"][site] = next(iter(self.groups["projectile_values"].values()))
        with self.assertRaisesRegex(ValueError, "not a fresh"):
            self.run_check()
        del self.groups["projectile_values"][site]
        del self.pending[site]
        with self.assertRaisesRegex(ValueError, "not a fresh"):
            self.run_check()

    def test_no_whole_or_expanded_or_test_only(self):
        for field, value in (("place", "*"), ("expanded", True), ("target", APP), ("mode", "borrow")):
            old = next(iter(self.groups["director_reads"]))
            new = old._replace(**{field: value})
            self.groups["director_reads"][new] = self.groups["director_reads"].pop(old)
            self.sites[new] = self.sites[old]
            self.pending[new] = "not-verified"
            with self.assertRaisesRegex(ValueError, "not a fresh"):
                self.run_check()
            self.groups["director_reads"][old] = self.groups["director_reads"].pop(new)
            del self.sites[new], self.pending[new]
        self.sites[next(iter(self.groups["director_reads"]))] = {"n00"}
        with self.assertRaisesRegex(ValueError, "not a fresh"):
            self.run_check()

    def test_no_qa_credit_in_game_phase(self):
        qa = next(iter(self.groups["diagnostics"]))
        self.groups["diagnostics"][qa] = next(iter(self.groups["director_reads"].values()))
        with self.assertRaisesRegex(ValueError, "invalid QA fixture"):
            self.run_check()

    def test_health_registry_requires_explicit_credit_field(self):
        valid = {"mh": {"type": "Health/StatusEffects/Resistances/last_hit_boss_id:Option<u8>"}}
        module.health_schema(valid)
        for malformed in ("Health/StatusEffects/Resistances", "last_hit_boss_id:u8"):
            bad = deepcopy(valid)
            bad["mh"]["type"] = malformed
            with self.assertRaisesRegex(ValueError, "kill-credit"):
                module.health_schema(bad)


    def test_radial_receiver_not_arbitrary_borrow(self):
        old = next(iter(self.groups["radial_grid"]))
        for new in (old._replace(line=348, column=35, call=""), old._replace(call="wrong_method"),
                    old._replace(place="mobs")):
            self.groups["radial_grid"][new] = self.groups["radial_grid"].pop(old)
            self.sites[new] = {"N00"}
            self.pending[new] = new.mode
            with self.assertRaisesRegex(ValueError, "capability or wrong scope"):
                self.run_check()
            self.groups["radial_grid"][old] = self.groups["radial_grid"].pop(new)
            del self.sites[new], self.pending[new]

    def test_structural_preview_rejects_provenance_shape_drift(self):
        with TemporaryDirectory() as scratch:
            out = Path(scratch)
            report = out / "world-structural.tsv"
            header = ("target\tfile\tline\tcolumn\tbody\texpanded\tmode\ttable\tfield\tcall\tnormal/test"
                      "\tstorage\teffect\tcontext\tlinks\twriter_anchors\n")
            row = ["SIM", "file", "1", "1", "body", "False", "argument", "table", "", "call", "mask"]
            report.write_text(header + "\t".join(row + [""] * 5) + "\n", encoding="utf-8")
            self.assertEqual(module.structural_preview(out), [row])
            report.write_text(header.replace("call", "callee"), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "report shape"):
                module.structural_preview(out)
            report.write_text(header + "\t".join(row) + "\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "malformed"):
                module.structural_preview(out)

    def test_drop_capability_or_wrong_phase_is_not_a_terminal(self):
        old = next(iter(self.groups["drop_identity"]))
        for new in (old._replace(line=748, call=""), old._replace(body=old.body + "::{closure#0}"),
                    old._replace(call=module.drop.HASH + "reserve"), old._replace(place="gems")):
            self.groups["drop_identity"][new] = self.groups["drop_identity"].pop(old)
            self.sites[new] = {"N00"}
            self.pending[new] = new.mode
            with self.assertRaisesRegex(ValueError, "capability or wrong"):
                self.run_check()
            self.groups["drop_identity"][old] = self.groups["drop_identity"].pop(new)
            del self.sites[new], self.pending[new]

        wrong = next(iter(self.groups["gem_motion"].values()))
        self.groups["drop_identity"][old] = wrong
        with self.assertRaisesRegex(ValueError, "capability or wrong scope"):
            self.run_check()

    def test_inventory_pins_terminal_and_excludes_lease_sites(self):
        inv = module.inventory
        terms = inv.approved()
        branch = next(Site(*s) for s, p in terms.items() if p.group == "slot-conditional")
        approved = {(inv.LEV, inv.OWNER), (inv.CMD, inv.OWNER)}
        module.require_inventory_binding(branch, approved, terms)
        with self.assertRaisesRegex(ValueError, "route or owner"):
            module.require_inventory_binding(branch, {(inv.LEV, inv.OWNER)}, terms)
        with self.assertRaisesRegex(ValueError, "capability"):
            module.require_inventory_binding(branch._replace(call=""), approved, terms)
        for key, p in terms.items():
            if p.group == "transfer-excluded":
                with self.assertRaisesRegex(ValueError, "previous lease"):
                    module.require_inventory_binding(Site(*key), approved, terms)

    def test_observer_scratch_binding_is_only_the_consumed_lane(self):
        obs = module.observer
        key, (phase, dataset, _) = next((k, t) for k, t in obs.TERMINALS.items() if k[2] == 218)
        terminal = Site(SIM, *key[:4], False, *key[4:])
        module.require_observer_binding(terminal, {(phase, dataset)})
        for mutated in (terminal._replace(line=217), terminal._replace(place="*"),
                        terminal._replace(call="another_getter")):
            with self.assertRaisesRegex(ValueError, "capability or wrong scope"):
                module.require_observer_binding(mutated, {(phase, dataset)})
        with self.assertRaisesRegex(ValueError, "capability or wrong scope"):
            module.require_observer_binding(terminal, {(phase, "kernel.world.scope")})

    def test_observer_rng_and_index_getter_implementations_are_pinned(self):
        obs = module.observer
        sources = obs.sources()
        obs.check_sources(sources)
        for leaf in (obs.RANDOM, obs.GRID, obs.CROWD, obs.TICK, obs.COOP, obs.REPLAY, obs.MAIN):
            with self.assertRaisesRegex(ValueError, "observer implementation drift"):
                obs.check_sources(sources | {leaf: sources[leaf] + "\n"})


    def test_player_intent_requires_exact_app_leaf_and_phase(self):
        player = module.player_input
        (s, pairs), = self.groups["player_input"].items()
        module.require_player_input_binding(s, pairs)
        for bad in (s._replace(target=SIM), s._replace(body=player.CALLER),
                    s._replace(column=s.column + 1), s._replace(expanded=True),
                    s._replace(mode="write"), s._replace(place="~directors[]"),
                    s._replace(line=1519, column=30, place="~directors[].mob_page"),
                    s._replace(line=1546, column=35, mode="borrow",
                               place="directors", call=player.FIRST),
                    s._replace(line=1579, column=46, place="~directors[]",
                               call="try_summon_squad")):
            with self.assertRaisesRegex(ValueError, "player-input capability or wrong scope"):
                module.require_player_input_binding(bad, pairs)
        # The current source guard rejects the old pause and physical-key contracts
        # before any registry/phase fixture participates. No input module is run.
        root = Path(__file__).resolve().parents[3]
        texts = player.sources(root)
        def altered(path, old, new):
            self.assertEqual(texts[path].count(old), 1)
            return texts | {path: texts[path].replace(old, new)}
        sources = {"sources": {k: v for k, v in player.SOURCE_PINS.items() if k != player.MAIN}}
        for path, old, new, failure in (
                (player.MAIN, "let allow_play_input = is_running && !pause_open;",
                 "let allow_play_input = is_running;", "source drift"),
                (player.PREFS, "is_key_pressed(self.hotkey(action))",
                 "is_key_pressed(action.default_key())", "input configuration drift"),
                (player.PREFS, "if key != action.default_key() { return None; }",
                 "if false { return None; }", "input configuration drift")):
            with self.subTest(path=path, change=new), self.assertRaisesRegex(ValueError, failure):
                player.check_contract(altered(path, old, new), {}, {}, {}, {}, sources)
        for wrong in ({(player.P2, player.OWNER)}, {(player.P3, player.QUEUE)}):
            with self.assertRaisesRegex(ValueError, "player-input capability or wrong scope"):
                module.require_player_input_binding(s, wrong)


    def test_director_upkeep_rejects_iterator_and_probe(self):
        u = module.upkeep
        (s, pairs), = self.groups["director_upkeep"].items()
        module.require_upkeep_binding(s, pairs)
        for bad in (s._replace(file=u.PROBE),
                    s._replace(line=4, column=27, mode="borrow-mut",
                               place="directors", call="ecs::directors::DirectorTable::iter_mut"),
                    s._replace(line=32, column=13, mode="write", place="~directors[].income_timer")):
            with self.assertRaisesRegex(ValueError, "upkeep capability or wrong scope"):
                module.require_upkeep_binding(bad, pairs)
        with self.assertRaisesRegex(ValueError, "upkeep capability or wrong scope"):
            module.require_upkeep_binding(s, {(u.PHASE, "kernel.structures")})


    def test_coop_revive_rejects_lease_or_other_health_call(self):
        r = module.revive
        (s, pairs), = self.groups["coop_revive"].items()
        module.require_revive_binding(s, pairs)
        for bad in (s._replace(line=487, column=28, mode="borrow-mut", place="bosses",
                               call=r.BT + "row_mut"), s._replace(call=""), s._replace(body=r.CLOSURE)):
            with self.assertRaisesRegex(ValueError, "not a revive terminal"):
                module.require_revive_binding(bad, pairs)
        with self.assertRaisesRegex(ValueError, "revive terminal or owner mismatch"):
            module.require_revive_binding(s, {(r.S, r.ROSTER)})


    def test_boss_dash_tracks_both_routes_and_exact_closure(self):
        dash = module.boss_dash
        (site, pairs), = self.groups["boss_dash"].items()
        module.require_boss_dash_binding(site, pairs)
        with self.assertRaisesRegex(ValueError, "both exact phase routes"):
            module.require_boss_dash_binding(site, {(dash.PA, dash.ROSTER)})
        row = next(term for term in dash.SPEC if term[0] == 223)
        s = Site(SIM, dash.FILE, dash.CALLBACK, row[0], row[1], False, row[2], row[3], "")
        known = {(dash.PA, dash.MOBS), (dash.PP, dash.MOBS)}
        module.require_boss_dash_binding(s, known)
        for bad in (s._replace(body=dash.DASH), s._replace(column=13, line=221, mode="borrow-mut"),
                    s._replace(body=dash.CALLBACK.removesuffix("#0}")+"#1}")):
            with self.assertRaisesRegex(ValueError, "dash capability or wrong terminal"):
                module.require_boss_dash_binding(bad, known)

    def test_sensor_holds_and_audit_route_do_not_receive_credit(self):
        sensor = module.boss_sensors
        terms = sensor.terminals()
        (site, pairs), = self.groups["boss_sensors"].items()
        module.require_boss_sensor_binding(site, pairs, terms)
        held = {point for point, term in terms.items() if term[8]}
        self.assertEqual(held, {(198, 46), (417, 27), (418, 23), (632, 16), (633, 16)})
        for n, c in held:
            t = terms[n, c]
            s = Site(SIM, sensor.S, sensor.BODY, n, c, False, "read", t[0], t[2])
            with self.assertRaisesRegex(ValueError, "boss sensor HOLD"):
                module.require_boss_sensor_binding(s, {(t[3], t[4])}, terms)
        for bad in (site._replace(file=module.SENSOR_AUDIT, body="ai::sensor_audit::append_world"),
                    site._replace(body=sensor.ENTRY + "::{closure#0}"),
                    site._replace(mode="borrow")):
            with self.assertRaisesRegex(ValueError, "boss sensor HOLD"):
                module.require_boss_sensor_binding(bad, pairs, terms)

    def test_sensor_ingress_rejects_unreviewed_diagnostic_and_optimistic_cfg(self):
        sensor = module.boss_sensors
        normal = {"N00", "N48"}
        tags = normal | {"n00", "n48"}
        entry = Site(SIM, sensor.AI, module.boss_dash.AI, 44, 73, False, "borrow", "*", sensor.ENTRY)
        audit = Site(SIM, module.SENSOR_AUDIT, "ai::sensor_audit::append_world", 169, 50,
                     False, "borrow", "*", sensor.ENTRY)
        relay = Site(SIM, sensor.S, sensor.ENTRY+"::{closure#0}", 123, 104,
                     False, "borrow", "*", sensor.BODY)
        sites = {s: tags for s in (entry, audit, relay)}
        from collect_world import ROOT
        source = (ROOT / module.SENSOR_AUDIT).read_text(encoding="utf-8")
        module.require_sensor_ingress(sites, normal, source)
        with self.assertRaisesRegex(ValueError, "alternate caller source drift"):
            module.require_sensor_ingress(sites, normal, source+"\n")
        for bad in ({entry: tags, relay: tags}, sites | {audit: {"n00", "n48"}},
                    sites | {audit._replace(body="ai::sensor_audit::test_probe"): tags}):
            with self.assertRaisesRegex(ValueError, "typed ordinary/alternate ingress drift"):
                module.require_sensor_ingress(bad, normal, source)


    def test_contact_keeps_mob_copy_and_structure_ref_with_both_owners(self):
        v = module.contact_values
        (mob, owners), = self.groups["contact_values"].items()
        module.require_contact_value_binding(mob, owners)
        with self.assertRaisesRegex(ValueError, "both phases"):
            module.require_contact_value_binding(mob, {(v.P1, v.DM)})
        st = Site(SIM, v.COM, v.BODY, 996, 34, False, "read", "~structures[].id", v.DAMAGE+"structure")
        dual_structure = {(v.P1, v.DS), (v.P7, v.DS)}
        module.require_contact_value_binding(st, dual_structure)
        with self.assertRaisesRegex(ValueError, "exact owner"):
            module.require_contact_value_binding(st, {(v.P1, v.DS), (v.P7, v.DM)})
        for bad in (st._replace(place="~mobs[].id"), st._replace(call=v.DAMAGE+"mob"),
                    st._replace(line=993, column=38, mode="borrow-mut", place="~structures",
                                call=v.ST+"row_mut"),
                    mob._replace(line=961, column=34, mode="rmw", place="~mobs[].knockback_vel", call="")):
            with self.assertRaisesRegex(ValueError, "contact capability or wrong terminal"):
                module.require_contact_value_binding(bad, owners)


    def test_qa_cardinality_budget_is_exact_and_fixture_only(self):
        c = module.qa_cardinality
        (s, pairs), = self.groups["qa_cardinality"].items()
        c.require_binding(s, pairs)
        self.assertEqual(len(c.TERMINALS), 22)
        for k in c.EXCLUDED:
            with self.assertRaisesRegex(ValueError, "unapproved QA count binding"):
                c.require_binding(Site(*k), pairs)
        with self.assertRaisesRegex(ValueError, "unapproved QA count binding"):
            c.require_binding(s, {("P1.combat.mob", "kernel.mobs")})
        with self.assertRaisesRegex(ValueError, "unapproved QA count binding"):
            c.require_binding(s._replace(call=c.M+"row_mut"), pairs)
        self.sites[s] = {"n24"}
        with self.assertRaisesRegex(ValueError, "not a fresh"):
            self.run_check()

    def test_qa_boss_roster_four_exact_group_and_qa_read_owner(self):
        e = module.qa_boss_roster_cardinality
        group = self.groups[e.KIND]
        grant = (e.KIND, e.PHASE, e.DATASET)
        actual = self.run_check()
        self.assertEqual({s for s, links in actual.items() if grant in links}, set(e.expected()))
        squad, = [s for s in self.groups["qa_cardinality"] if s.line == 381]
        self.assertNotIn(grant, actual[squad])
        self.groups[e.KIND] = dict(group)
        with self.assertRaisesRegex(ValueError, "non-exact authenticated group"):
            self.run_check()
        self.groups[e.KIND] = group
        roster = next(iter(group))
        self.pending[roster] = "borrow-mut"
        with self.assertRaisesRegex(ValueError, "prior or stale QA Roster4"):
            self.run_check()

    def test_qa_clear_four_exact_authenticated_mutable_fixture_group(self):
        e = module.qa_clear_four
        group = self.groups[e.KIND]
        grant = (e.KIND, e.PHASE, e.DATASET)
        actual = self.run_check()
        self.assertEqual({s for s, links in actual.items() if grant in links}, set(e.expected()))
        site = next(iter(group))
        for wrong in ({site: e.PAIRS}, dict(group)):
            self.groups[e.KIND] = wrong
            with self.assertRaisesRegex(ValueError, "non-exact authenticated group"):
                self.run_check()
        self.groups[e.KIND] = group
        self.pending[site] = "borrow"
        with self.assertRaisesRegex(ValueError, "prior or stale QA Clear4"):
            self.run_check()
        self.pending[site] = "borrow-mut"
        self.sites[site] = frozenset(x.lower() for x in e.BOTH)
        with self.assertRaisesRegex(ValueError, "non-exact authenticated group"):
            self.run_check()

    def test_qa_structure_cardinality_requires_bound_fresh_group(self):
        e = module.qa_structure_cardinality
        g = self.groups[e.KIND]
        self.assertEqual({s for s, v in self.run_check().items() if any(k == e.KIND for k, _, _ in v)}, set(e.expected()))
        self.groups[e.KIND] = dict(g)
        with self.assertRaisesRegex(ValueError, "authenticated QA Structure12 group"):
            self.run_check()
        self.groups[e.KIND] = g
        site = next(iter(g))
        prior = defaultdict(set, {site: {("prior", e.PHASE, e.DATASET)}})
        with self.assertRaisesRegex(ValueError, "prior or stale QA Structure12"):
            module.attach(self.sites, self.pending, self.phases, self.datasets, prior, self.groups)
        self.sites[site] = {t.lower() for t in e.UPPER}
        with self.assertRaisesRegex(ValueError, "authenticated QA Structure12 group"):
            self.run_check()

    def test_secondary_contacts_requires_scoped_p7_mob_route(self):
        x = module.secondary_contacts
        (s, pairs), = self.groups["secondary_contacts"].items()
        x.require_binding(s, pairs)
        with self.assertRaisesRegex(ValueError, "nonterminal/route mismatch"):
            x.require_binding(s, {(x.MP, x.MO)})
        with self.assertRaisesRegex(ValueError, "nonterminal/route mismatch"):
            x.require_binding(s, {(x.MP, x.MO), (x.SQ, x.MO)})
        for wrong in (s._replace(mode="rmw"), s._replace(place="~mobs[].health")):
            with self.assertRaisesRegex(ValueError, "nonterminal/route mismatch"):
                x.require_binding(wrong, pairs)
        s2 = next(Site(*s) for s,v in x.expected().items() if v == {(x.SP,x.SO),(x.SQ,x.SO)})
        x.require_binding(s2, {(x.SP,x.SO),(x.SQ,x.SO)})
        with self.assertRaisesRegex(ValueError, "nonterminal/route mismatch"):
            x.require_binding(s2._replace(mode="borrow-mut"), {(x.SP,x.SO),(x.SQ,x.SO)})
        with self.assertRaisesRegex(ValueError, "nonterminal/route mismatch"):
            x.require_binding(s2, {(x.SP,x.SO)})


    def test_boss_decisions_guard_phase_sets_and_model_discriminant(self):
        d = module.boss_decisions
        (site, pairs), = self.groups["boss_decisions"].items()
        module.require_boss_decision_binding(site, pairs)
        with self.assertRaisesRegex(ValueError, "wrong decision phase/owner"):
            module.require_boss_decision_binding(site, {(d.PA,d.NET), (d.PP,d.NET)})
        with self.assertRaisesRegex(ValueError, "wrong terminal"):
            module.require_boss_decision_binding(site._replace(place="boss_model.weights"), pairs)
        b,n,c,m,p,call,short,*_ = next(d.terms())
        owner = d.RES[short][0]
        s = Site(SIM,d.FILE,b,n,c,False,m,p,call)
        module.require_boss_decision_binding(s,{(d.PA,owner),(d.PP,owner)})
        with self.assertRaisesRegex(ValueError, "wrong decision phase/owner"):
            module.require_boss_decision_binding(s,{(d.PA,owner)})


    def test_tick_borrow_credit_requires_precise_take_semantics_and_body(self):
        t = module.tick_choices
        (option, owner), = self.groups["tick_choices"].items()
        module.require_tick_choice_binding(option, owner)
        b,m,p,call,phase,ds = t.approved()[133,44]
        boolean = Site(SIM,t.FILE,b,133,44,False,m,p,call)
        module.require_tick_choice_binding(boolean, {(phase,ds)})
        for bad in (boolean._replace(body=t.ADV), boolean._replace(call=option.call),
                    option._replace(call="another::take"), option._replace(place="bosses"),
                    option._replace(line=127, column=28, place="bosses",
                                    call="ecs::bosses::BossTable::row_mut")):
            with self.assertRaisesRegex(ValueError, "tick choice capability"):
                module.require_tick_choice_binding(bad, owner)
        with self.assertRaisesRegex(ValueError, "wrong phase"):
            module.require_tick_choice_binding(option, {(t.LOG,t.ROSTER)})

    def test_personal_skills_excludes_weapons_lease_and_wrong_routes(self):
        p = module.personal_skills
        self.assertEqual(len(p.expected()), 9)
        for key, pairs in p.expected().items():
            site = Site(*key)
            p.require_binding(site, pairs)
            for bad in (site._replace(body=site.body + "::{closure#0}"),
                        site._replace(mode="borrow-mut"), site._replace(place="*"),
                        site._replace(expanded=True), site._replace(column=site.column + 1)):
                with self.assertRaises(ValueError):
                    p.require_binding(bad, pairs)
            with self.assertRaises(ValueError):
                p.require_binding(site, {(p.P7, p.S)})
        for row in p.HOLD:
            with self.assertRaises(ValueError):
                p.require_binding(Site(*p.key(row)), {(p.PHASE, p.I)})

    def test_personal_mob_view_routes_require_exact_borrow_and_owner(self):
        v = module.personal_mob_views
        self.assertEqual(len(v.expected()), 15)
        for key, pairs in v.expected().items():
            site = Site(*key)
            v.require_binding(site, pairs, v.BOTH)
            self.assertEqual(site.mode, "borrow")
            wrong = [
                (site._replace(column=site.column + 1), pairs, v.BOTH),
                (site._replace(expanded=True), pairs, v.BOTH),
                (site._replace(mode="read"), pairs, v.BOTH),
                (site._replace(place="~mobs"), pairs, v.BOTH),
                (site._replace(call="ecs::mobs::MobTable::row_mut"), pairs, v.BOTH),
                (site._replace(line=1314), pairs, v.BOTH),
                (site, pairs, {"N00"}),
                (site, {("P7.skills.weapon_scratch", v.M)}, v.BOTH),
            ]
            for bad, scopes, tags in wrong:
                with self.assertRaisesRegex(ValueError, "wrong personal Mob view"):
                    v.require_binding(bad, scopes, tags)
        hp = Site(*v.key(1474,51))
        with self.assertRaisesRegex(ValueError, "wrong personal Mob view"):
            v.require_binding(hp, {(v.PHASE, v.M)}, v.BOTH)
        for bad in (hp._replace(line=1477), hp._replace(line=1548)):
            with self.assertRaisesRegex(ValueError, "wrong personal Mob view"):
                v.require_binding(bad, {(v.PHASE, v.H)}, v.BOTH)

    def test_personal_mob_view_attach_refuses_stale_reason(self):
        site, = self.groups["personal_mob_views"]
        self.pending[site] = "mask-only"
        with self.assertRaisesRegex(ValueError, "stale personal Mob view receiver"):
            self.run_check()

    def test_local_mob_view_requires_the_complete_owner_set(self):
        x = module.personal_mob_local_views
        for key, pairs in x.expected().items():
            site = Site(*key)
            x.require_binding(site, pairs, x.BOTH)
            for bad, scope, tags in [
                (site._replace(column=site.column+1), pairs, x.BOTH),
                (site._replace(body=x.SKILLS if site.body != x.SKILLS else x.CLUSTER), pairs, x.BOTH),
                (site._replace(call="ecs::mobs::MobTable::row_mut"), pairs, x.BOTH),
                (site._replace(mode="read"), pairs, x.BOTH),
                (site._replace(expanded=True), pairs, x.BOTH),
                (site, pairs, {"N00"}),
                (site, {("P7.skills.weapon_scratch", x.direct.M)}, x.BOTH),
                (site, {(x.PHASE, "kernel.crowd-grid")}, x.BOTH),
                (site, pairs ^ {(x.PHASE, x.direct.H)}, x.BOTH),
            ]:
                with self.assertRaisesRegex(ValueError, "wrong local Mob view"):
                    x.require_binding(bad, scope, tags)

    def test_local_mob_view_must_still_be_a_pending_borrow(self):
        site, = self.groups["personal_mob_local_views"]
        self.pending[site] = "mask-only"
        with self.assertRaisesRegex(ValueError, "stale local Mob view receiver"):
            self.run_check()

    def test_structure_health_rejects_alias_wrong_mode_and_phase(self):
        hp = module.structure_health_skills
        for key, pairs in hp.expected().items():
            site = Site(*key)
            hp.require_binding(site, pairs, hp.BOTH)
            for bad, link, tags in (
                (site._replace(column=site.column+1), pairs, hp.BOTH),
                (site._replace(mode="rmw"), pairs, hp.BOTH),
                (site._replace(mode="borrow-mut"), pairs, hp.BOTH),
                (site._replace(expanded=True), pairs, hp.BOTH),
                (site, {("P7.combat.structure_death", hp.DATASET)}, hp.BOTH),
                (site, {(hp.PHASE,"kernel.mob.health-status-resistance")}, hp.BOTH),
                (site, pairs, hp.NORM),
            ):
                with self.assertRaisesRegex(ValueError, "wrong Structure HP terminal"):
                    hp.require_binding(bad, link, tags)

    def test_boss_reward_is_not_other_heal_call_or_epoch(self):
        x = module.boss_reward_health
        for k, link in x.expected().items():
            s = Site(*k)
            x.require_binding(s, link, x.BOTH)
            for bad, pairs, tags in (
                (s._replace(column=49), link, x.BOTH),
                (s._replace(mode="read"), link, x.BOTH),
                (s._replace(call=x.ALIVE), link, x.BOTH),
                (s._replace(body=x.RELIC if s.body == x.DEATH else x.DEATH), link, x.BOTH),
                (s, {("P7.combat.structure_death", x.DATASET)}, x.BOTH),
                (s, {(x.PHASE, "kernel.structures")}, x.BOTH),
                (s, link, x.NORM),
            ):
                with self.assertRaisesRegex(ValueError, "wrong boss reward heal terminal"):
                    x.require_binding(bad, pairs, tags)

    def test_queued_structure_rejects_other_modes_epochs_and_terminals(self):
        e = module.queued_structure
        for s, pairs in self.groups["queued_structure"].items():
            e.require_binding(s, pairs, e.BOTH)
            for site, links, tags in (
                (s, {(e.P1,e.OWNER)}, e.BOTH),
                (s, pairs | {(e.P1,e.OWNER)}, e.BOTH),
                (s, {("P9.sim.combat.scratch.structure_hits",e.OWNER)}, e.BOTH),
                (s, {(e.P7,"sim.combat.scratch.structure_hits")}, e.BOTH),
                (s, pairs, {"N00"}),
                (s, pairs, e.BOTH - e.NORM),
                (s._replace(expanded=True), pairs, e.BOTH),
                (s._replace(mode="write"), pairs, e.BOTH),
                (s._replace(mode="rmw"), pairs, e.BOTH),
                (s._replace(mode="borrow-mut"), pairs, e.BOTH),
                (s._replace(line=718, column=35, mode="borrow-mut", place="~structures[].health"), pairs, e.BOTH),
                (s._replace(place="~structures.id[]"), pairs, e.BOTH),
                (s._replace(column=1), pairs, e.BOTH),
                (s._replace(body=s.body+"::{closure#1}"), pairs, e.BOTH),
            ):
                with self.assertRaisesRegex(ValueError, "wrong queued Structure terminal"):
                    e.require_binding(site, links, tags)

    def test_personal_grid_query_rejects_p7_borrow_mut_wrong_callee_and_cfg(self):
        e = module.personal_grid_queries
        site = next(iter(self.groups["personal_grid_queries"]))
        ok = {(e.P1, e.OWNER)}
        e.require_binding(site, ok, e.BOTH)
        for witness, pairs, tags in (
            (site, {(e.P7, e.OWNER)}, e.BOTH),
            (site, ok | {(e.P7, e.OWNER)}, e.BOTH),
            (site._replace(mode="borrow-mut"), ok, e.BOTH),
            (site._replace(call="core::spatial_grid::SpatialGrid::is_empty"), ok, e.BOTH),
            (site._replace(expanded=True), ok, e.BOTH),
            (site, ok, e.BOTH-e.NORM),
        ):
            with self.assertRaisesRegex(ValueError, "wrong personal grid query"):
                e.require_binding(witness, pairs, tags)

    def test_personal_grid_query_requires_fresh_ordinary_shared_receiver(self):
        site = next(iter(self.groups["personal_grid_queries"]))
        self.pending[site] = "mask-only"
        with self.assertRaisesRegex(ValueError, "stale personal grid query"):
            self.run_check()

    def test_queued_structure_rejects_stale_terminal(self):
        site = next(iter(self.groups["queued_structure"]))
        self.pending[site] = "effect-no-phase"
        with self.assertRaisesRegex(ValueError, "stale queued Structure terminal"):
            self.run_check()

    def test_altar_query_requires_exact_read_and_both_routes(self):
        x = module.altar_query
        for key, pairs in x.expected().items():
            s = Site(*key)
            x.require_binding(s, pairs, x.BOTH)
            for bad, links, tags in (
                (s._replace(line=166, column=19, place="~structures.radius[]"), pairs, x.BOTH),
                (s._replace(line=166, column=79, place="~structures.radius[]"), pairs, x.BOTH),
                (s._replace(mode="borrow"), pairs, x.BOTH),
                (s._replace(place="~structures.health"), pairs, x.BOTH),
                (s._replace(call="ecs::world::World::alloc_id"), pairs, x.BOTH),
                (s, {(x.NEURAL, x.OWNER)}, x.BOTH),
                (s, {(x.FALLBACK, x.OWNER), ("P7.command", x.OWNER)}, x.BOTH),
                (s, pairs, x.QA),
            ):
                with self.assertRaisesRegex(ValueError, "wrong altar query terminal"):
                    x.require_binding(bad, links, tags)

    def test_altar_query_rejects_stale_terminal(self):
        site, = self.groups["altar_query"]
        self.pending[site] = "mask-only"
        with self.assertRaisesRegex(ValueError, "stale altar query field"):
            self.run_check()

    def test_boss_reward_rejects_stale_terminal(self):
        site, = self.groups["boss_reward_health"]
        self.pending[site] = "borrow"
        with self.assertRaisesRegex(ValueError, "stale boss reward heal receiver"):
            self.run_check()

    def test_structure_health_rejects_stale_terminal(self):
        site, = self.groups["structure_health_skills"]
        self.pending[site] = site.mode
        with self.assertRaisesRegex(ValueError, "stale Structure HP terminal"):
            self.run_check()

    def test_structure_removal_is_not_a_receiver_capability(self):
        d = module.structure_credit_removal
        self.assertEqual(len(d.expected()), 3)
        for key, pairs in d.expected().items():
            site = Site(*key)
            d.require_binding(site, pairs)
            for bad in (site._replace(call=d.REMOVE.replace("remove", "get_mut")),
                        site._replace(body=d.MAIN), site._replace(place="*"),
                        site._replace(mode="write"), site._replace(expanded=True),
                        site._replace(place="obelisk_contributors" if site.line != 1407
                                      else "structure_contributors")):
                with self.assertRaises(ValueError):
                    d.require_binding(bad, pairs)
            with self.assertRaises(ValueError):
                d.require_binding(site, {("P1.combat.structure_deaths", d.OWNER)})

    def test_skills_and_removal_reject_stale_pending_and_unreviewed_pairs(self):
        for kind in ("personal_skills", "structure_credit_removal"):
            (site, pairs), = self.groups[kind].items()
            reason = self.pending[site]
            self.pending[site] = "borrow"
            with self.assertRaisesRegex(ValueError, "stale"):
                self.run_check()
            self.pending[site] = reason
            # Use a registered phase/owner to ensure exact binding rejects it.
            self.groups[kind][site] = next(iter(self.groups["director_reads"].values()))
            with self.assertRaisesRegex(ValueError, "wrong terminal|unapproved route"):
                self.run_check()
            self.groups[kind][site] = pairs

    def test_environment_is_exact_nonprimary_p1_terminal(self):
        e = module.coop_environment
        (site, owner), = self.groups["coop_environment"].items()
        e.require_binding(site, owner)
        for bad in (site._replace(mode="rmw"), site._replace(body=e.BODY+"::{closure#0}"),
                    site._replace(line=443, column=29, place="bosses", mode="borrow-mut",
                                   call="ecs::bosses::BossTable::others_mut")):
            with self.assertRaisesRegex(ValueError, "nonterminal or route mismatch"):
                e.require_binding(bad, owner)
        with self.assertRaisesRegex(ValueError, "nonterminal or route mismatch"):
            e.require_binding(site, owner | {("P7.movement.coop_hazards",e.OWNER)})


    def test_director_inventory_requires_living_focus_exact_site(self):
        o = module.director_owner
        b = o.TERMS[1164, 13]
        s = Site(SIM, o.SRC, o.BODY, 1164, 13, False, "read", b[0], b[1])
        pairs = {(o.F, o.INVENTORY)}
        module.require_director_owner_binding(s, pairs, "focus")
        for held in sorted(o.HOLD):
            leaf = o.TERMS[held]
            x = s._replace(line=held[0], column=held[1], place=leaf[0], call=leaf[1])
            with self.assertRaisesRegex(ValueError, "HOLD drift"):
                module.require_director_owner_binding(x, pairs, "focus")
        with self.assertRaisesRegex(ValueError, "HOLD drift"):
            module.require_director_owner_binding(s._replace(mode="borrow", call=""), pairs, "focus")

    def test_director_rules_are_not_rng_or_followup_strategy_read(self):
        o = module.director_owner
        (s, pairs), = self.groups["director_owner"].items()
        module.require_director_owner_binding(s, pairs, "economy_strategy")
        for bad in (s._replace(place="game_time"), s._replace(place="simulation_rng"),
                    s._replace(call="core::time::MatchRules::cap_ticks")):
            with self.assertRaisesRegex(ValueError, "HOLD drift"):
                module.require_director_owner_binding(bad, pairs, "economy_strategy")
        with self.assertRaisesRegex(ValueError, "HOLD drift"):
            module.require_director_owner_binding(s, {(o.G, o.CLOCK)}, "economy_strategy")
