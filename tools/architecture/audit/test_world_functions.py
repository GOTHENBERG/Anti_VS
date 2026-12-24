"""Small synthetic joins; the ADT filter itself is exercised in test_world.py."""
import csv
from io import StringIO
import unittest

from check_world import Site
from collect_world import LINUX, SIM, WIN
from world_functions import catalog, compare_catalog, normalized

PHASE = "P1.dec.clock"
FILE = "src/x.rs"
BASE = Site(SIM, FILE, "tick", 17, 4, False, "read", "simulation_tick", "")
ORACLE = BASE._replace(body="win::{closure#1}")


def sample(sites, **overrides):
    phases = {PHASE: dict(source_refs=[FILE + ":17"], resources=["time"]),
              "P7.view": dict(source_refs=[], resources=["table"], writes=["membership"])}
    options = dict(linked={}, records={}, effects=[], helpers=[], views=[], windows_test=ORACLE[:3])
    options.update(overrides)
    return catalog(sites, phases, {"clock": {"dataset": "time"}},
                   {"simulation_tick": "time", "mobs": "table", "boss_model": "weights"},
                   {"datasets": [{"id": d} for d in ("time", "table", "weights")]}, **options)


def rows(text):
    return list(csv.DictReader(StringIO(text), delimiter="\t"))


class Functions(unittest.TestCase):
    def test_structural_receiver_does_not_cover_an_adjacent_borrow(self):
        event = BASE._replace(place="~mobs", mode="borrow-mut", call="ecs::mobs::MobTable::push")
        other = event._replace(column=23, call="")
        proof = {event: (("P7.view", "membership"),)}
        text, stats = sample({event: {"N00"}, other: {"N00"}}, structural=proof)
        self.assertEqual(rows(text)[0]["structural"], "P7.view=table")
        self.assertEqual((stats["with_phase_witness"], stats["review_sites"]), (1, 1))
        with self.assertRaisesRegex(ValueError, "orphan structural"):
            sample({event: {"n00"}}, structural=proof)
        with self.assertRaisesRegex(ValueError, "unregistered structural"):
            sample({event: {"N00"}}, structural={event: (("P7.view", "other"),)})

    def test_closures_targets_and_test_only_are_preserved(self):
        # The module name cannot decide the ADT. Even a caller working on
        # snapshots can have a rustc-confirmed access to the simulation World.
        caller = BASE._replace(target="Anti_VS", file="src/snapshot.rs")
        text, stats = sample({BASE: {"N00", "n01"}, ORACLE: {"n02"}, caller: {"N01"}})
        self.assertEqual((stats["bodies"], stats["ordinary"], stats["test_only"]), (3, 2, 1))
        by_name = {(r["target"], r["body"]): r for r in rows(text)}
        self.assertEqual(by_name[SIM, ORACLE.body]["review"], "test-only")
        tick = by_name[SIM, BASE.body]
        self.assertEqual((int(tick["normal_cfg"], 16), int(tick["test_cfg"], 16)), (1, 2))
        self.assertEqual(by_name[caller.target, caller.body]["reads"], BASE.place)

    def test_only_the_registered_windows_test_can_disappear(self):
        win, _ = sample({BASE: {"N00"}, ORACLE: {"n00"}})
        linux, _ = sample({BASE: {"N00"}})
        compare_catalog(win, linux, LINUX, ORACLE[:3])
        for actual, triple in [(linux, WIN), (win, LINUX), ("", LINUX)]:
            with self.assertRaises(ValueError):
                compare_catalog(win, actual, triple, ORACLE[:3])
        with self.assertRaises(ValueError):
            compare_catalog(win, linux, LINUX, BASE[:3])
        with self.assertRaises(ValueError):
            sample({ORACLE: {"N00"}})

    def test_coordinates_and_cfg_survive_aggregation(self):
        other = BASE._replace(line=18)
        first, _ = sample({BASE: {"N00"}, other: {"N01"}})
        for changed in [{BASE: {"N01"}, other: {"N00"}},
                        {BASE: {"N00"}, other._replace(column=5): {"N01"}}]:
            second, _ = sample(changed)
            self.assertNotEqual(rows(first)[0]["site_sha256"], rows(second)[0]["site_sha256"])

    def test_mask_or_line_is_not_a_phase_witness(self):
        site = BASE._replace(body="tick::{closure#1}")
        key = PHASE, "clock", "clock", "time", "R", "present", FILE
        text, stats = sample({site: {"N01"}}, records={key: [normalized(site)]})
        self.assertEqual(stats["with_phase_witness"], 0)
        row, = rows(text)
        self.assertEqual(row["mask_candidates"], PHASE + "=time")
        self.assertEqual(row["source_candidates"], PHASE)
        self.assertEqual(row["review"], "mask-only:1")

    def test_anchor_does_not_cover_whole_body(self):
        unbound = BASE._replace(line=20, mode="borrow-mut", place="*")
        text, stats = sample({BASE: {"N00"}, unbound: {"N00"}}, linked={BASE: [PHASE]})
        row, = rows(text)
        self.assertEqual(row["anchors"], PHASE + "=time")
        self.assertEqual(row["review"], "whole-borrow-mut:1")
        self.assertEqual((stats["with_phase_witness"], stats["review_sites"]), (1, 1))
        with self.assertRaises(ValueError):
            sample({BASE: {"n01"}}, linked={BASE: [PHASE]})
        with self.assertRaises(ValueError):
            sample({BASE: {"N01"}}, linked={BASE: ["P7.view"]})

    def test_borrow_is_not_a_write_but_take_is_a_transfer(self):
        borrow = BASE._replace(place="mobs", mode="borrow-mut")
        text, _ = sample({borrow: {"N00"}})
        self.assertEqual(rows(text)[0]["writes"], "-")
        take = borrow._replace(call="std::mem::take")
        text, _ = sample({take: {"N00"}})
        self.assertEqual((rows(text)[0]["reads"], rows(text)[0]["writes"]), ("mobs", "mobs"))

    def test_missing_or_ambiguous_supplement_fails_closed(self):
        key = PHASE, "clock", "clock", "time", "R", "missing-R", FILE
        item = dict(scope=PHASE, source=FILE, line="17", column="4", place=BASE.place,
                    mode="read", previous_status="missing-R", dataset="time")
        a, b = (BASE._replace(body=f"tick::{{closure#{i}}}") for i in (0, 1))
        text, _ = sample({a: {"N00"}}, records={key: [BASE]}, effects=[item])
        self.assertEqual(rows(text)[0]["extra"], PHASE + "=time")
        for bad in [[], [dict(item, column="5")], [dict(item, dataset="table")], [item, item]]:
            with self.assertRaises(ValueError):
                sample({a: {"N00"}}, records={key: [BASE]}, effects=bad)
        with self.assertRaises(ValueError):
            sample({a: {"N00"}, b: {"N01"}}, records={key: [BASE]}, effects=[item])

    def test_ambiguous_or_wrong_direction_delegate_fails(self):
        helper = dict(scope=PHASE, evidence="hir", source=FILE, line="17", column="4",
                      lane="clock@now", direction="R", dataset="time")
        text, _ = sample({BASE: {"N00"}}, helpers=[helper])
        self.assertEqual(rows(text)[0]["delegates"], PHASE + "=time")
        with self.assertRaises(ValueError):
            sample({BASE: {"N00"}}, helpers=[dict(helper, direction="W")])
        with self.assertRaises(ValueError):
            sample({BASE: {"N00"}, BASE._replace(body="other"): {"N00"}}, helpers=[helper])
        text, _ = sample({BASE: {"N00"}}, helpers=[dict(helper, evidence="syn")])
        self.assertEqual(rows(text)[0]["delegates"], "-")

    def test_view_needs_a_typed_constructor_not_a_matching_line(self):
        view = dict(borrow=FILE + ":17", method="attack_columns", p1=PHASE, p7="P7.view", owner="table")
        call = BASE._replace(mode="borrow-mut", place="mobs", call="ecs::mobs::MobTable::attack_columns")
        text, _ = sample({call: {"N00"}}, views=[view])
        row, = rows(text)
        self.assertEqual(row["views"], PHASE + "=table,P7.view=table")
        self.assertEqual(row["writes"], "-")
        for bad in [BASE, call._replace(call="other"), call._replace(expanded=True)]:
            with self.assertRaises(ValueError):
                sample({bad: {"N00"}}, views=[view])


if __name__ == "__main__":
    unittest.main()
