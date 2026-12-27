import unittest
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from check_world import Site
from collect_world import SIM
import world_phase_now as now
import world_effects

FILE = "src/ecs/systems/boss_ai.rs"
CALLER = "src/ecs/systems/tick.rs"
PHASE = "P1.dec.ai"
BODY = "ecs::systems::boss_ai::heuristic"
CALL = Site(SIM,CALLER,"tick",165,60,False,"borrow-mut","*",BODY)
LEAF = Site(SIM,FILE,BODY,50,15,False,"rmw","bosses.boss_vel[]","")

class CurrentEpochTests(unittest.TestCase):
    def setUp(self):
        self.sites={CALL:{"N00","N01"},LEAF:{"N00","N01","n01"}}
        self.phases={PHASE:{"cfg":"ai_branch","source_refs":[CALLER+":165"],
                            "resources":["BossTable"],"reads":["bp@now"],"writes":["bp@now"]}}
        self.resources={}
        self.data={"physical_storage":[]}
        fields={}
        for short,(root,table,cols) in now.FAMILIES.items():
            owner=table if short!="pools" else "World.pool_and_hole_tables"
            self.resources[short]={"dataset":table,"owner":owner}
            fields.setdefault(table,set()).update(cols.split())
        for table,cols in fields.items():
            self.data["physical_storage"].append(dict(storage_type=table,current_family=table,
                                                     column_root_types=[c+": usize" for c in sorted(cols)]))
        self.records={(PHASE,"bp","bp","BossTable","RW","present",FILE):[LEAF]}
        self.rules={"sources":{FILE:"pinned",CALLER:"pinned"},"phase":{PHASE:{"at":CALLER+":165"}}}
        self.pending={LEAF:"mask-only"}

    def check(self):
        return now.promote(self.sites,self.pending,self.phases,self.resources,self.data,
                           self.records,self.rules,{"N00","N01"})

    def test_direct_typed_effect(self):
        witness,=self.check()
        self.assertEqual(witness[:6],(LEAF,PHASE,"BossTable","RW",("bp@now","bp@now"),(CALLER,165,60)))

    def test_same_line_wrong_body_or_a_nested_closure_is_not_the_effect(self):
        for body in ("other",BODY+"::{closure#0}"):
            other=LEAF._replace(body=body)
            self.pending={other:"mask-only"}
            self.sites[other]={"N00","N01"}
            self.records[next(iter(self.records))]=[other]
            self.assertEqual(self.check(),[])

    def test_invalid_epoch_ambiguous_edition_and_direction_do_not_match(self):
        baseline=deepcopy(self.phases[PHASE])
        for reads,writes in ([["bp@after_move"],["bp@now"]],
                            [["bp@now","bp@after_move"],["bp@now"]],
                            [["bp@now"],[]]):
            self.phases[PHASE]=dict(baseline,reads=reads,writes=writes)
            self.assertEqual(self.check(),[])

    def test_no_credit_without_reciprocal_dataset_or_source_pin(self):
        self.phases[PHASE]["resources"].clear()
        self.assertEqual(self.check(),[])
        self.phases[PHASE]["resources"].append("BossTable")
        del self.rules["sources"][FILE]
        self.assertEqual(self.check(),[])

    def test_conditional_site_or_macro_expansion_does_not_match(self):
        self.sites[LEAF]={"N01","n00"}
        self.assertEqual(self.check(),[])
        other=LEAF._replace(expanded=True)
        self.sites[other]={"N00","N01"}
        self.pending={other:"mask-only"}
        self.records[next(iter(self.records))]=[other]
        self.assertEqual(self.check(),[])

    def test_reachable_aliases_are_not_implicit_projection_fields(self):
        for place,mode in [("bosses.boss_vel","rmw"),("~bosses[].boss_vel[]","rmw"),
                           ("bosses.boss_vel[].x","rmw"),("bosses.boss_vel[]","borrow-mut")]:
            other=LEAF._replace(place=place,mode=mode)
            self.sites[other]={"N00","N01"}
            self.pending={other:"mask-only"}
            self.records[next(iter(self.records))]=[other]
            self.assertEqual(self.check(),[])

    def test_no_phase_seed_for_unverified_caller_or_ambiguous_receiver(self):
        for call in (CALL._replace(call="<indirect>"),CALL._replace(place="bosses"),
                     CALL._replace(expanded=True),CALL._replace(target="client")):
            self.sites={call:{"N00","N01"},LEAF:{"N00","N01"}}
            with self.subTest(call=call),self.assertRaises(ValueError):
                self.check()
        self.sites={CALL:{"N00","N01"},CALL._replace(column=61):{"N00","N01"},LEAF:{"N00","N01"}}
        with self.assertRaises(ValueError):
            self.check()

    def test_compound_or_wrong_owner_metadata_refused(self):
        spec=next(r for r in self.data["physical_storage"] if r["storage_type"]=="BossTable")
        spec["column_root_types"]=[v.replace("boss_vel: usize","boss_vel: Box<Other>")
                                   for v in spec["column_root_types"]]
        with self.assertRaises(ValueError):
            self.check()


class RegistryProofTests(unittest.TestCase):
    def test_same_type_row_remap_and_stale_hash_are_rejected(self):
        with TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            table = root / "src/ecs/table.rs"
            table.parent.mkdir(parents=True)
            source = (
                "struct Row<'a> { pos: &'a mut f32, vel: &'a mut f32 }\n"
                "fn row<'a>(p: &'a mut f32, v: &'a mut f32) -> Row<'a> { Row { pos: p, vel: v } }\n"
            )
            table.write_text(source, encoding="utf-8")
            docs = root / "docs/architecture"
            docs.mkdir(parents=True)
            empty = sha256(b"").hexdigest()
            for stem in ("data", "systems"):
                (docs / (stem + ".toml")).write_bytes(b"")
            metadata = (
                'schema = "anti-vs-world-effects/1"\n'
                f'data_sha256 = "{empty}"\nsystems_sha256 = "{empty}"\n'
                f'[sources]\n"src/ecs/table.rs" = "{sha256(source.encode()).hexdigest()}"\n'
            )
            (docs / "world-effects.toml").write_text(metadata, encoding="utf-8")
            with patch.multiple(world_effects, ROOT=root, DOCS=docs):
                self.assertIn("src/ecs/table.rs", world_effects.read_registry()["sources"])
                table.write_text(source.replace("pos: p, vel: v", "pos: v, vel: p"), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "review changed flow: src/ecs/table.rs"):
                    world_effects.read_registry()

    def test_absent_alias_pin_and_absent_reviewed_entries_are_not_valid(self):
        with self.assertRaisesRegex(ValueError, "missing reviewed row-alias"):
            now.verify_phase_now({}, {}, {}, {}, {}, {}, {"sources": {}}, set(), None)
        fixture = CurrentEpochTests()
        fixture.setUp()
        with self.assertRaisesRegex(ValueError, "missing reviewed current-epoch"):
            now.promote(fixture.sites, fixture.pending, fixture.phases, fixture.resources,
                        fixture.data, fixture.records, fixture.rules, {"N00", "N01"}, complete_entries=True)


if __name__=="__main__":
    unittest.main()
