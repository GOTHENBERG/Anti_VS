"""Structural-drift regressions; fixture compiles without gameplay dependencies."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import subprocess
import tempfile
import tomllib
import unittest

from check_world import DOCS, OWNERS
from collect_world import build_driver
from world_structural import (
    Operation, catalog, column_writers, context, kind, profiles, types_for_columns,
)


FIXTURE = """
#![allow(dead_code)]
mod ecs {
    pub mod gems {
        pub struct GemTable { keys: Vec<u32> }
        impl GemTable {
            pub fn push(&mut self, v: u32) { self.keys.push(v); }
            pub fn view(&mut self) -> &mut [u32] { &mut self.keys }
        }
    }
}
struct GemTable;
impl GemTable { fn push(&mut self, _: u32) {} }
use ecs::gems::GemTable as Rows;
fn frame(a: &mut Rows, other: &mut GemTable, mut detached: Rows) {
    let alias = a;
    alias.push(3);
    alias.view()[0] += 1;
    detached.push(4);
    *alias = detached;
    other.push(5);
}
"""


class StructuralTests(unittest.TestCase):
    def test_lowered_table_callee_alias_and_detached_table(self):
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory)
            _, env = build_driver(out)
            src = out / "structural.rs"
            src.write_text(FIXTURE, encoding="utf-8")
            subprocess.run([env["RUSTC_WORKSPACE_WRAPPER"], "rustc", "--edition=2024",
                            "--crate-name", "anti_vs_sim", "--crate-type", "lib", "--emit=metadata",
                            src, "-C", "extra-filename=-struct", "--out-dir", out], env=env, check=True)
            raw = (out / "anti_vs_sim-struct.structural.tsv").read_text(encoding="utf-8")
            events = [line.split("\t") for line in raw.splitlines()]
            self.assertTrue(all(row[6] == "::ecs::gems::GemTable" for row in events))
            self.assertCountEqual([(row[5], row[7], row[8].split("::")[-1]) for row in events], [
                ("receiver", "keys", "push"), ("expose", "keys", ""),
                ("receiver", "", "push"), ("receiver", "", "view"),
                ("receiver", "", "push"), ("assign", "", ""),
            ])

    def test_masks_retain_multiplicity_and_distinguish_test(self):
        self.assertEqual(profiles(Counter({"N00": 2, "n00": 1, "n63": 1})),
                         "0000000000000000/8000000000000001;0000000000000001/0000000000000000*2")

    def test_unregistered_member_is_not_a_payload_view(self):
        receiver = Operation("anti_vs_sim", "src/ecs/systems/other.rs", 41, 8, "other::f",
                             False, "receiver", "::ecs::gems::GemTable", "", "ecs::gems::GemTable::push")
        self.assertEqual(kind(receiver), "membership-api")
        self.assertEqual(context(receiver, kind(receiver), {"n00": 1}, {})[0], "test-only")
        with self.assertRaisesRegex(ValueError, "unrouted"):
            context(receiver, kind(receiver), {"N00": 1, "n00": 1}, {})
        self.assertEqual(kind(receiver._replace(call="ecs::gems::GemTable::row_mut")), "payload-view")
        self.assertEqual(kind(receiver._replace(mode="argument")), "delegate-or-view")
        with self.assertRaisesRegex(ValueError, "new table candidate"):
            kind(receiver._replace(call="ecs::gems::GemTable::other"))

    def test_moved_structural_primitive_is_rejected(self):
        op = Operation("anti_vs_sim", "src/ecs/gems.rs", 4, 1, "ecs::gems::GemTable::other",
                       True, "receiver", "::ecs::gems::GemTable", "id", "std::vec::Vec::<T, A>::push")
        data = tomllib.loads((DOCS / "data.toml").read_text(encoding="utf-8"))
        columns = {r["storage_type"]: {s.split(":")[0] for s in r["column_root_types"]}
                   for r in data["physical_storage"]}
        with self.assertRaisesRegex(ValueError, "physical writer drift"):
            column_writers({op: Counter(N00=1)}, columns, {"N00"})

    def test_guest_columns_cannot_be_substituted_for_authority(self):
        data = tomllib.loads((DOCS / "data.toml").read_text(encoding="utf-8"))
        registry = tomllib.loads((DOCS / "systems.toml").read_text(encoding="utf-8"))
        phases = {p["id"]: p for p in registry["systems"]}
        stores, columns = catalog(data, phases, OWNERS)
        self.assertEqual(len(stores), 9)
        self.assertEqual(len(types_for_columns(columns)["::ecs::mobs::SimulationColumns"]), 11)
        wrong = deepcopy(phases)
        wrong["P3.n2.table_replace"]["resources"].remove("net.guest.projected_world")
        with self.assertRaisesRegex(ValueError, "replace owner"):
            catalog(data, wrong, OWNERS)
        other = deepcopy(phases)
        rows = other["P8.N2.guest.columns.VisibleMobs"]["writes"]
        # Keep LHS and field order untouched; swap only the same-typed source locators.
        rows[3] = rows[3].replace(":412)", ":413)")
        rows[4] = rows[4].replace(":413)", ":412)")
        with self.assertRaisesRegex(ValueError, "guest RHS registry locator"):
            catalog(data, other, OWNERS)
        view = phases["P8.N2.guest.columns.VisibleMobs"]["writes"]
        view[1], view[2] = view[2], view[1]
        with self.assertRaisesRegex(ValueError, "projection schema"):
            catalog(data, phases, OWNERS)


if __name__ == "__main__":
    unittest.main()
