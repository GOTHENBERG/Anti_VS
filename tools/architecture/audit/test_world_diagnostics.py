"""No compiler. Synthetic tests of negative gates and bounded QA terminals."""
from copy import deepcopy
from pathlib import Path
import tempfile
import tomllib
import unittest

from check_world import Site, TAGS
from collect_world import APP, SIM, WIN, ROOT
import world_diagnostics as wd


def registry():
    def read(name):
        return tomllib.loads((ROOT / "docs/architecture" / (name+".toml")).read_text(encoding="utf8"))
    data, reg = read("data"), read("systems")
    phases = {x["id"]: x for x in reg["systems"]}
    return data, reg, phases


def sample_units():
    units = []
    for profile in TAGS:
        for t in (APP, SIM):
            qa = "-qa-" in profile and t == APP
            key = dict(target=t, package=t, test=False, triple=WIN,
                       features=["qa-panel"] if qa else [])
            files = [path for path in wd.PINS if path.startswith(wd.QA_DIR)] if qa else []
            units.append(dict(profile=profile, key=key, files=files))
    return units


class Diagnostics(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data,cls.registry,cls.phases = registry()
        cls.sources = wd.source_pins(ROOT)

    def test_owner_lifetime_reciprocal_and_scope(self):
        wd.check_owner(self.data, self.registry, self.phases)
        for kind in ("owner","reverse","direction","alias","source","phase","epoch"):
            data,reg = deepcopy((self.data,self.registry))
            phases = {x["id"]:x for x in reg["systems"]}
            if kind=="owner":
                ds = next(x for x in data["datasets"] if x["id"]==wd.DATASET)
                ds["owner_key_lifetime"]["owner_and_truth"]="live game"
            elif kind=="reverse":
                rel = next(x for x in reg["dataset_system_join"] if x["dataset"]==wd.DATASET)
                rel["systems"].remove(wd.PHASE)
            elif kind=="direction":
                phases[wd.PHASE]["reads"].remove(wd.MASK)
            elif kind=="alias":
                phases[wd.PHASE]["resources"].remove(wd.DATASET)
            elif kind=="source":
                phases[wd.ADMIT]["source_refs"].remove("src/qa/mod.rs:13")
            elif kind=="phase":
                phases[wd.PHASE]["cfg"]="normal"
            else:
                phases[wd.PHASE]["source_epoch"]="next-game-tick"
            with self.subTest(kind=kind), self.assertRaises(ValueError):
                wd.check_owner(data, reg, phases)

    def test_profiles(self):
        units=sample_units()
        _, qa = wd.compiler_lanes(units,TAGS)
        self.assertEqual(qa,{tag for name,tag in TAGS.items() if "-qa-" in name})
        self.assertEqual(len(qa),16)
        for kind in ("qa+iroh","stock-leak","missing-module","repeated-unit","wrong-cfg","mixed","test-only"):
            bad=deepcopy(units)
            sample = next(u for u in bad if u["key"]["target"]==APP and "qa-panel" in u["key"]["features"])
            if kind=="qa+iroh": sample["key"]["features"].append("iroh-net")
            if kind=="stock-leak": bad[0]["files"].append(wd.LAB)
            if kind=="missing-module": sample["files"].remove(wd.LAB)
            if kind=="repeated-unit": bad.append(sample)
            if kind=="wrong-cfg": sample["key"]["features"]=[]
            if kind=="mixed": bad[0]["key"]["triple"]="other"
            if kind=="test-only": sample["key"]["test"]=True
            with self.subTest(kind=kind), self.assertRaises(ValueError):
                wd.compiler_lanes(bad, TAGS)

    def test_rmw_requires_both(self):
        s=Site(APP,wd.LAB,wd.BODY+"run",939,23,False,"rmw","bosses.pending_relic_choices[]","")
        self.assertEqual(wd.qa_effect(s,[s],self.phases,self.sources),"Lab.world:561")
        for lane in ("reads","writes"):
            node=dict(self.phases[wd.PHASE])
            node[lane]=[m for m in node[lane] if m!=wd.MASK]
            with self.assertRaises(ValueError):
                wd.qa_effect(s,[s],{wd.PHASE:node},self.sources)

    def test_borrow_producer_not_a_write(self):
        use=Site(APP,wd.LAB,wd.BODY+"run",721,17,False,"write","~bosses.boss_health[].current","")
        origin=Site(APP,wd.LAB,wd.BODY+"run",720,32,False,"borrow-mut","bosses.boss_health[]","")
        self.assertTrue(wd.qa_effect(use,[origin,use],self.phases,self.sources).endswith("ref:720:32"))
        for by_body in ([use],[origin,origin],[origin._replace(mode="borrow")],
                        [origin._replace(place="bosses.boss_inventory[]")],
                        [origin._replace(line=719)],[origin._replace(expanded=True)]):
            with self.assertRaises(ValueError):
                wd.qa_effect(use,by_body,self.phases,self.sources)

    def test_wrong_receiver_body_or_field(self):
        read=Site(APP,wd.LAB,wd.BODY+"player",243,20,False,"read","bosses.human_controlled[]","")
        self.assertEqual(wd.qa_effect(read,[],self.phases,self.sources),"Lab.world")
        for bad in (read._replace(column=22),read._replace(body="unknown"),
                    read._replace(expanded=True),read._replace(place="mobs.id[]")):
            with self.assertRaises(ValueError):
                wd.qa_effect(bad,[],self.phases,self.sources)

    def test_alias_row_not_just_same_field(self):
        use=Site(APP,wd.LAB,wd.BODY+"run",794,31,False,"write","~mobs[].status","")
        origin=Site(APP,wd.LAB,wd.BODY+"run",785,31,False,"borrow-mut","mobs",
                    "anti_vs_sim::ecs::mobs::MobTable::row_mut")
        self.assertTrue(wd.qa_effect(use,[origin,use],self.phases,self.sources).endswith("ref:785:31"))
        for x in (origin._replace(call="detached::row_mut"),origin._replace(call=""),
                  origin._replace(mode="borrow")):
            with self.assertRaises(ValueError):
                wd.qa_effect(use,[x],self.phases,self.sources)

    def test_reject_source_drift(self):
        with tempfile.TemporaryDirectory() as temp:
            p=Path(temp)
            (p/"src").mkdir()
            (p/"src/main.rs").write_text("fn main() {}",encoding="utf8")
            with self.assertRaisesRegex(ValueError,"QA implementation"):
                wd.source_pins(p)

    def test_capability_not_payload(self):
        site=Site(*wd.CAPABILITY)
        source=Site(APP,"src/qa/panel.rs",site.body,166,22,False,"borrow","bosses",
                    "anti_vs_sim::ecs::world::BossRoster::row")
        self.assertEqual(wd.qa_alias(site,[source],"R"),"166:22")
        with self.assertRaisesRegex(ValueError,"does not read payload"):
            wd.qa_effect(site,[source],self.phases,self.sources)

    def test_reject_same_type_macro_remap(self):
        with tempfile.TemporaryDirectory() as temp:
            p=Path(temp)
            for f in wd.PINS:
                dest=p/f
                dest.parent.mkdir(parents=True,exist_ok=True)
                dest.write_bytes((ROOT/f).read_bytes())
            wd.source_pins(p)
            table=p/"src/ecs/table.rs"
            old=table.read_bytes()
            pattern=b"$($borrow: &self.$borrow[index],)*"
            self.assertEqual(old.count(pattern),1)
            # Equivalent type, different reviewed row.
            table.write_bytes(old.replace(pattern,b"$($borrow: &self.$borrow[0],)*"))
            with self.assertRaisesRegex(ValueError,"QA implementation changed src/ecs/table.rs"):
                wd.source_pins(p)

    def test_target_suffix_cannot_make_a_borrow_terminal(self):
        self.assertIsNone(wd.queue(Site(APP,"src/main.rs",wd.BODY+"run",1,1,False,"read","mobs","")))
        self.assertEqual(wd.ordinary({"N00","n00","n01"}), {"N00"})
        self.assertSetEqual(set(wd.KINDS), {"read","write","rmw"})


if __name__=="__main__":
    unittest.main()
