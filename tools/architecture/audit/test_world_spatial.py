"""Fast synthetic regressions for the bounded spatial phase proof."""
from copy import deepcopy
import unittest

from check_world import Site
from collect_world import SIM
from world_spatial import join_routes

FILE = "src/ecs/world.rs"
CALLER = "src/ecs/systems/combat.rs"
BODY = "ecs::world::World::rebuild_spatial_grid"
PHASE = "P1.combat.init"
EDGE = Site(SIM, CALLER, "run", 10, 5, False, "borrow-mut", "*", BODY)
GRID = Site(SIM, FILE, BODY, 2, 4, False, "borrow-mut", "spatial_grid",
            "core::spatial_grid::SpatialGrid::rebuild_from_positions")
POS = Site(SIM, FILE, BODY, 2, 12, False, "borrow", "mobs", "ecs::mobs::MobTable::visible")


def sig(s):
    return [s.file, s.line, s.column, s.body, s.place, s.mode, s.call]


class SpatialTests(unittest.TestCase):
    def setUp(self):
        self.sites = {s: {"N00", "N01", "n00"} for s in (EDGE, GRID, POS)}
        self.phases = {PHASE: {"cfg": "living_combat", "source_refs": [CALLER + ":10"],
                              "resources": ["grid", "mobs"], "reads": ["mv@active"],
                              "writes": ["grid@active"]}}
        self.res = {"grid": {"dataset": "grid"}, "mv": {"dataset": "mobs"}}
        self.owners = {"spatial_grid": "grid", "mobs": "mobs"}
        self.rules = {"sites": {"edge": sig(EDGE), "grid": sig(GRID), "mobs": sig(POS)},
                      "routes": [{"phase": PHASE, "anchor": CALLER + ":10", "via": ["edge"],
                                  "effects": [("grid", "rebuild", "grid@active"),
                                              ("mobs", "positions", "mv@active")],
                                  "credit_leaf_call": True}]}
        self.src = {CALLER: [""] * 10, FILE: ["", "world.spatial_grid.rebuild_from_positions(world.mobs.visible().positions());"]}

    def check(self):
        return join_routes(self.sites, self.phases, self.res, self.owners, {"N00", "N01"},
                           self.rules, self.src, {"active", "later"})

    def test_exact_effects_only_on_proven_leaf_and_leaf_call(self):
        self.sites[EDGE._replace(line=8)] = {"N00", "N01"}
        _, links = self.check()
        self.assertEqual(set(links), {EDGE, GRID, POS})
        self.assertEqual(links[EDGE], {(PHASE, "grid"), (PHASE, "mobs")})

    def test_match_wrong_callee_and_non_world_place_are_rejected(self):
        for edge in (EDGE._replace(call="<indirect>"), EDGE._replace(call="other"),
                     EDGE._replace(place="mobs"), EDGE._replace(expanded=True)):
            with self.subTest(edge=edge):
                self.sites = {s: {"N00", "N01"} for s in (edge, GRID, POS)}
                with self.assertRaises(ValueError):
                    self.check()

    def test_conditionally_absent_or_test_only_leaf_is_rejected(self):
        for tags in ({"N00", "n00"}, {"n00", "n01"}):
            self.sites[GRID] = tags
            with self.assertRaises(ValueError):
                self.check()

    def test_borrow_does_not_witness_extra_effects_or_unknown_output(self):
        self.sites[POS._replace(place="scratch", column=13)] = {"N00", "N01"}
        with self.assertRaises(ValueError):
            self.check()
        self.rules["routes"][0]["credit_leaf_call"] = False
        _, links = self.check()
        self.assertNotIn(EDGE, links)
        self.assertEqual(set(links), {GRID, POS})

    def test_same_line_is_not_connected(self):
        alien = POS._replace(body="unrelated")
        del self.sites[POS]
        self.sites[alien] = {"N00", "N01"}
        self.rules["sites"]["mobs"] = sig(alien)
        with self.assertRaises(ValueError):
            self.check()

    def test_wrong_physical_projection_rejected(self):
        self.src[FILE][1] = self.src[FILE][1].replace(".positions()", ".radii()")
        with self.assertRaises(ValueError):
            self.check()

    def test_mask_direction_epoch_and_owner_are_not_interchangeable(self):
        normal = self.phases[PHASE]
        for changed in (dict(normal, writes=["grid@later"]), dict(normal, reads=["grid@active"], writes=["mv@active"]),
                        dict(normal, writes=["grid@active", "grid@active"]), dict(normal, resources=["mobs"]),
                        dict(normal, cfg="all"), dict(normal, source_refs=[CALLER + ":11"])):
            self.phases[PHASE] = changed
            with self.subTest(changed=changed):
                with self.assertRaises(ValueError):
                    self.check()

    def test_query_receiver_is_read_only(self):
        query = GRID._replace(mode="borrow", call="core::spatial_grid::SpatialGrid::query_nearby_into")
        self.sites = {s: {"N00", "N01"} for s in (EDGE, query)}
        self.rules = {"sites": {"edge": sig(EDGE), "query": sig(query)},
                      "routes": [dict(self.rules["routes"][0],
                                      effects=[("query", "query", "grid@active")], credit_leaf_call=False)]}
        self.src[FILE][1] = "world.spatial_grid.query_nearby_into(pos,r,&mut local);"
        self.phases[PHASE]["reads"].append("grid@active")
        report, links = self.check()
        self.assertEqual(set(links), {query})
        self.assertIn("\tquery\tR\tgrid\t", report)
        self.phases[PHASE]["reads"].remove("grid@active")
        with self.assertRaises(ValueError):
            self.check()

    def test_lexical_block_cannot_supply_neighbor_phase(self):
        self.rules = deepcopy(self.rules)
        del self.rules["sites"]["edge"]
        route = self.rules["routes"][0]
        route.update(via=[], anchor=FILE + ":2", block=[FILE, BODY, 2, 2], credit_leaf_call=False)
        self.phases[PHASE]["source_refs"] = [FILE + ":2"]
        self.check()
        route["block"][2:] = [1, 1]
        with self.assertRaises(ValueError):
            self.check()


if __name__ == "__main__":
    unittest.main()
