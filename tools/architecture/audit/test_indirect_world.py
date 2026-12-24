"""Run after building --example check_indirect, with the same CARGO_TARGET_DIR."""
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib
import unittest

from check_world import Site, check_registry
from collect_world import EXE, ROOT, SIM
from indirect_world import COOP, DISPATCH, DOCS, TAGS, verify
from world_effects import read_registry


class IndirectWorldTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "tools/architecture/audit/target"))
        cls.exe = target / "debug/examples" / ("check_indirect" + EXE)
        if not cls.exe.is_file():
            raise FileNotFoundError(f"build --example check_indirect first: {cls.exe}")
        cls.proof = json.loads(subprocess.check_output([cls.exe, ROOT]))
        cls.direct = read_registry()
        cls.rules, cls.data, base = (tomllib.loads((DOCS / name).read_text(encoding="utf-8"))
                                     for name in ("world-indirect.toml", "data.toml", "systems.toml"))
        cls.phases, cls.resources = check_registry(cls.data, base)

    def setUp(self):
        # Only the four HIR edges are fixtures. The AST, declarations and
        # registry are real; normal reconcile uses the live compiler edges.
        self.sites = {}
        for method, row in self.rules["view"].items():
            body = row["body"]
            source = "src/ecs/systems/" + body.split("::")[2] + ".rs"
            self.sites[Site(SIM, COOP, DISPATCH, *row["caller"], False, "borrow-mut", "*", body)] = TAGS
            self.sites[Site(SIM, source, body, *row["borrow"], False, "borrow-mut", "mobs",
                            "ecs::mobs::MobTable::" + method)] = TAGS
        self.inputs = dict(sites=self.sites, phases=self.phases, resources=self.resources, proof=self.proof,
                           rules=self.rules, direct=self.direct, data=self.data)

    def test_two_conditional_stores_not_two_hp_stores(self):
        rows = verify(**self.inputs)
        self.assertEqual(len(rows), 8)
        self.assertCountEqual([(r["path"], r["conditional_store"], len(r["via"]))
                               for r in rows if "write" in r],
                              [("visible.health", [42, 9], 2), ("simulation.attack_timer", [1697, 13], 0)])

    def test_borrow_alone_and_wrong_target_do_not_prove_a_write(self):
        origin = next(s for s in self.sites if s.line == 1663)
        for replacement in [origin._replace(mode="write"), origin._replace(target="other"),
                            origin._replace(call="wrong::attack_columns"), origin._replace(expanded=True)]:
            sites = self.sites.copy()
            sites[replacement] = sites.pop(origin)
            with self.assertRaisesRegex(ValueError, "missing or conditional"):
                verify(**{**self.inputs, "sites": sites})
        self.sites[origin] = TAGS - {"N00"}
        with self.assertRaisesRegex(ValueError, "missing or conditional"):
            verify(**self.inputs)

    def test_epoch_and_write_masks_cannot_be_lost(self):
        for phase, mask in (("P1.skills.ranged", "mv@now"), ("P7.skills.link", "authority.mob.hp")):
            row = deepcopy(self.phases[phase])
            row["writes"].remove(mask)
            row["writes"].append("mv@after_move")
            with self.assertRaisesRegex(ValueError, "unbound store"):
                verify(**{**self.inputs, "phases": {**self.phases, phase: row}})

    def test_missing_or_duplicate_extensions_are_rejected(self):
        for field in ("join", "reads"):
            rules = deepcopy(self.rules)
            rules[field].pop(next(iter(rules[field])))
            with self.assertRaisesRegex(ValueError, "drift"):
                verify(**{**self.inputs, "rules": rules})
        direct = deepcopy(self.direct)
        direct["join"].setdefault("kernel.mobs", []).append("P7.skills.link")
        with self.assertRaisesRegex(ValueError, "join drift"):
            verify(**{**self.inputs, "direct": direct})

    def test_syn_requires_actual_store_and_filtered_xp_loop(self):
        with tempfile.TemporaryDirectory() as tmp:
            dst = Path(tmp) / "src/ecs"
            for name in ("world.rs", "mobs.rs", "systems/skills.rs", "systems/coop.rs",
                         "components/combat.rs", "components/inventory.rs"):
                file = dst / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes((ROOT / "src/ecs" / name).read_bytes())
            for name, old, new in (
                ("systems/skills.rs", "mobs.timers[slot] = cooldown;", "let _ = cooldown;"),
                ("components/combat.rs", "self.current = (before - amount).max(0.0);", "let _ = before;"),
                ("world.rs", "*player.pending_level_ups += player.boss_inventory.add_xp(share);",
                 "let _ = player.boss_inventory.add_xp(share);"),
                ("systems/coop.rs", "player.boss_resistances.flat_armor += 0.5;", "let _ = player;"),
            ):
                file = dst / name
                original = file.read_text(encoding="utf-8")
                self.assertIn(old, original)
                file.write_text(original.replace(old, new), encoding="utf-8")
                result = subprocess.run([self.exe, tmp], capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"review", result.stderr)
                file.write_text(original, encoding="utf-8")
            # On Windows the writes above also changed line endings.
            self.assertEqual(json.loads(subprocess.check_output([self.exe, tmp])), self.proof)


if __name__ == "__main__":
    unittest.main()
