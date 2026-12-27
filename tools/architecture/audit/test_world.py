"""Run from the checkout with python -B tools/architecture/audit/test_world.py."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from collect_world import build_driver, dep_paths, profiles
from check_world import Site, check_registry, inventory, TAGS
from phase_masks import compare_masks, directions, mask_status
from world_effects import Routes, ordinary, transfer_events

# Real compiler lowering: overloaded indexing, mutable row, desugared for,
# shadowed local, different World, inactive feature and an expanding macro.
FIXTURE = """
#![allow(dead_code, unused_mut)]
mod wire { pub struct World { pub other: i32 } }
mod ecs {
    pub mod bosses {
        pub struct BossTable(pub Vec<Row>);
        pub struct Row { pub hp: i32 }
        impl BossTable {
            pub fn row_mut(&mut self, i: usize) -> &mut Row { &mut self.0[i] }
            pub fn first_mut(&mut self) -> Option<&mut Row> { self.0.first_mut() }
            pub fn iter_mut(&mut self) -> impl Iterator<Item=&mut Row> { self.0.iter_mut() }
        }
    }
    pub mod world {
        use super::bosses::BossTable;
        pub struct World { pub bosses: BossTable, pub a: Vec<i32>, pub b: usize }
    }
}
use ecs::world::World as Game;
macro_rules! change { ($w:ident) => { $w.b += 1 } }
fn step(x: &mut Game, wire: &mut wire::World) {
    x.a[x.b] = wire.other;
    let a = &mut x.a;
    a[0] += 1;
    let mut row = x.bosses.row_mut(0);
    row.hp = 8;
    x.bosses.row_mut(0).hp += 2;
    for v in x.a.iter_mut() { *v -= 1; }
    if let Some(first) = x.bosses.first_mut() { first.hp -= 2; }
    for row in x.bosses.iter_mut() { row.hp = 1; }
    let a = &mut vec![3];
    a[0] += x.a.len() as i32;
    change!(x);
    #[cfg(any())] { x.b = 4; }
}
"""


class WorldTests(unittest.TestCase):
    def test_compiler(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            _, env = build_driver(out)
            src = out / "case.rs"
            src.write_text(FIXTURE, encoding="utf-8")
            subprocess.run([env["RUSTC_WORKSPACE_WRAPPER"], "rustc", "--edition=2024",
                            "--crate-name", "anti_vs_sim", "--crate-type", "lib", "--emit=metadata",
                            src, "-C", "extra-filename=-test", "--out-dir", out], env=env, check=True)
            rows = (out / "anti_vs_sim-test.tsv").read_text(encoding="utf-8").splitlines()
            events = [tuple(r.split("\t")[4:7]) for r in rows]
            self.assertCountEqual(events, [
                ("false", "param-mut", "*"), ("false", "write", "a[]"),
                ("false", "read", "b"), ("false", "borrow-mut", "a"),
                ("false", "rmw", "~a[]"), ("false", "borrow", "a"),
                ("false", "borrow-mut", "bosses"), ("false", "write", "~bosses[].hp"),
                ("false", "borrow-mut", "bosses"), ("false", "rmw", "~bosses[].hp"),
                ("false", "borrow-mut", "a"), ("false", "rmw", "~a[]"),
                ("false", "borrow-mut", "bosses"), ("false", "rmw", "~bosses[].hp"),
                ("false", "borrow-mut", "bosses"), ("false", "write", "~bosses[].hp"),
                ("true", "rmw", "b"),
            ])

    def test_drift_with_identical_counts(self):
        s = Site("sim", "f", "step", 12, 1, False, "read", "a", "")
        baseline = inventory({s: {"A"}}, {}, {})
        for changed in [s._replace(mode="write"), s._replace(place="b"), s._replace(body="other"),
                        s._replace(call="foo"), s._replace(expanded=True), s._replace(column=2)]:
            self.assertNotEqual(baseline, inventory({changed: {"A"}}, {}, {}))
        self.assertNotEqual(baseline, inventory({s: {"a"}}, {}, {}))
        self.assertNotEqual(baseline, inventory({s: {"A"}}, {}, {"cfg": "test"}))
        self.assertNotEqual(baseline, inventory({s: {"A"}}, {}, {}, {"reads": []}))

    def test_mask_directions(self):
        row = dict(resources=["table"], reads=["other@now"], writes=["pr@now"])
        self.assertEqual(mask_status(row, "table", "pr", "W"), "present")
        self.assertEqual(mask_status(row, "table", "pr", "RW"), "missing-R")
        self.assertEqual(mask_status(row, "wrong", "pr", "RW"), "missing-owner+R")
        s = Site("anti_vs_sim", "src/ecs/systems/combat.rs", "ecs::systems::combat::expire_projectiles",
                 1193, 10, False, "rmw", "~projectiles.lifetime[]", "")
        self.assertEqual(directions(s._replace(mode="borrow-mut")), "")
        self.assertEqual(directions(s._replace(mode="borrow-mut", call="std::mem::take")), "RW")
        # A caller's test projection must not fill in a missing ordinary access.
        report, count = compare_masks({s: {"N00"}, s._replace(line=1195, mode="write"): {"n00"}},
                                      {"P1.combat.expire": row}, {"pr": {"dataset": "table"}}, {})
        self.assertEqual(count, 1)
        self.assertIn("missing-R", report)
        self.assertNotIn("1195", report)

    def test_profile_matrix(self):
        self.assertEqual(len(TAGS), 64)
        self.assertEqual(len(dict(profiles(rejected=True))), 32)
        for release in (True, False):
            sim, app = set(), set()
            for _, flags in profiles():
                if ("--release" in flags) != release:
                    continue
                names = set(flags[-1].split(",")) if "--features" in flags else set()
                if "--no-default-features" not in flags:
                    names.update(["default", "iroh-net"])
                app.add(frozenset(n for n in names if "/" not in n))
                sim.add(frozenset(n for n in names if "/" in n or n in ("allocation-profile", "sensor-ablation")))
                self.assertFalse({"qa-panel", "iroh-net"} <= names)
            self.assertEqual((len(app), len(sim)), (32, 16))

    def test_unbound_field_needs_a_reviewed_owner(self):
        s = Site("anti_vs_sim", "src/ecs/systems/skills.rs",
                 "ecs::systems::skills::update_heroes_and_clones_with_presentation",
                 2189, 10, False, "rmw", "~mobs[].attack_count", "")
        args = ({"P1.skills.heroes": {}}, {}, {"mobs": "kernel.mobs"})
        report, count = compare_masks({s: {"N07"}}, *args)
        self.assertEqual(count, 1)
        self.assertIn("column-review", report)
        self.assertIn("mobs.attack_count:u32=kernel.mobs", report)
        with self.assertRaisesRegex(ValueError, "unreviewed column"):
            compare_masks({s._replace(place="~mobs[].other"): {"N07"}}, *args)

    def test_reverse_owner_required(self):
        from check_world import CONTAINERS
        data = dict(datasets=[dict(id=k) for k in CONTAINERS])
        registry = dict(systems=[dict(id="P.x", checkpoint="P", resources=list(CONTAINERS))],
                        authority_resources=[],
                        dataset_system_join=[dict(dataset=k, systems=["P.x"]) for k in CONTAINERS])
        check_registry(data, registry)
        registry["dataset_system_join"][0]["systems"] = ["P.y"]
        with self.assertRaisesRegex(ValueError, "reverse join"):
            check_registry(data, registry)

    def test_world_route_requires_typed_profiled_edges(self):
        src = "src/ecs/systems/combat.rs"
        start = Site("anti_vs_sim", src, "tick", 422, 1, False, "borrow-mut", "*", "mob")
        edge = start._replace(body="mob", line=550, call="damage")
        rules = {"sources": {src: "pin"}}
        at = src + ":422"

        def routes(s):
            r = Routes(ordinary(s, {"N00", "N01"}), s, rules)
            return r.paths("phase", {"at": at}, {"source_refs": [at]})

        tags = {"N00", "N01"}
        valid = {start: tags, edge: tags}
        self.assertIn("damage", routes(valid))
        for changed, keys in [(edge, {"N00", "n01"}), (edge._replace(place="bosses"), tags),
                              (edge._replace(body="other"), tags), (edge._replace(expanded=True), tags)]:
            self.assertNotIn("damage", routes({start: tags, changed: keys}))
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            routes({**valid, start._replace(call="other"): tags})

    def test_scratch_lease_has_two_alternative_returns(self):
        slot = "scratch.skills.enemy_shots"
        take = Site("anti_vs_sim", "src/ecs/systems/skills.rs", "ranged", 1661, 53,
                    False, "borrow-mut", slot, "std::mem::take")
        empty = take._replace(mode="write", line=1704, call="")
        drained = empty._replace(line=1737)
        leases = {slot: ["skills", 1661, [1704, 1737], "empty-or-drained"]}
        self.assertEqual(len(transfer_events({take, empty, drained}, leases)), 3)
        for changed in (empty._replace(body="elsewhere"), empty._replace(mode="borrow-mut"),
                        empty._replace(line=1660), empty._replace(place="scratch.skills.hero")):
            with self.assertRaisesRegex(ValueError, "changed return"):
                transfer_events({take, changed, drained}, leases)

    def test_standalone_contract_rejects_a_new_caller(self):
        src = "src/ecs/systems/coop.rs"
        arg = Site("anti_vs_sim", src, "standalone", 301, 30, False, "param-mut", "*", "")
        caller = arg._replace(target="Anti_VS", body="client", line=10, call="standalone", mode="borrow-mut")
        rule = {"within": src + ":301", "body": "standalone"}
        for tag in ("n00", "N00"):
            paths = Routes({arg}, {caller: {tag}}, {"sources": {src: "pin"}})
            if tag.isupper():
                with self.assertRaisesRegex(ValueError, "standalone caller"):
                    paths.paths("-", rule, {})
            else:
                self.assertIn("standalone", paths.paths("-", rule, {}))

    def test_dep_info_must_agree(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta = Path(tmp) / "libsim.rmeta"
            dep = Path(tmp) / "sim.d"
            text = f"{dep}: src/main.rs\n{meta}: src/main.rs\nsrc/main.rs:\n"
            dep.write_text(text, encoding="utf-8")
            self.assertEqual(dep_paths(meta), {"src/main.rs"})
            dep.write_text(text.replace("src/main.rs", "sim/headless.rs", 1), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "inconsistent"):
                dep_paths(meta)


if __name__ == "__main__":
    unittest.main()
