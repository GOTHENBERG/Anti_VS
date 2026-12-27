"""Exact four authored QA current-World packed-table clears; no game writer admission."""
from collections import Counter
from collections.abc import Mapping
import csv
from dataclasses import dataclass
from hashlib import sha256
from io import StringIO
import stat

from collect_world import APP, ROOT, require
import world_diagnostics as qa
import world_qa_cardinality as mob
import world_qa_structure_cardinality as shape
import world_qa_boss_roster_cardinality as roster

NAME = "world-qa-clear-four.tsv"
KIND = "qa_clear_four"
PHASE, DATASET, MASK = "P6.Tool1.qa_owner", "qa.local.lab", "tool.qa_owned_world"
NORMAL = "ff000000ff000000"
EPOCH = "owned Lab/Room has authored current scenario plus view feedback and operations"
BOTH = roster.BOTH
LAB, BODY, WORLD, TABLE = "src/qa/lab.rs", "qa::lab::Lab::clean", "src/ecs/world.rs", "src/ecs/table.rs"
MOD, PANEL, TESTS, SMOKE = ("src/qa/" + n + ".rs" for n in ("mod", "panel", "tests", "smoke"))
STRUCTURAL = "world-structural.tsv"
STRUCTURAL_PIN = "b1ce1f067bb79806f9b5cd927c53ad48b60cb28573003005de237ab430ba7ac5"
PINS = {'src/ecs/acid_pools.rs': '27ff1c029446f6e8a4ec573ec69a0bedd153a6399cafba181d57bde6121e47e7',
 'src/ecs/black_holes.rs': 'bc39bc0b039af10f45e9ec61d7028b5510724e1e71e50cb667fe7f9c57d1f452',
 'src/ecs/gems.rs': '2eb0660af48842502c41504df204da67ab6f2cdb2b12b8ff8c851f05a8fa8f2c',
 'src/ecs/projectiles.rs': '2b0e59ad1947fa63a0e1b8efc5f67b609a863bc1496151e7131c68c77205f9c1',
 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff',
 'src/main.rs': '0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d',
 'src/qa/lab.rs': '3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5',
 'src/qa/mod.rs': 'c690a8f1b40ebe5569dfbfcc521b015f4927a5d085e7e1077f6c4a40c2a3fb70',
 'src/qa/panel.rs': '02e342251954e299fe8dcc79d46a70ca73f6ae35c8e6f2ac87f57ae4b0f53107',
 'src/qa/smoke.rs': '036725dd405521874e43ca931764c2cb7265db3bd345fda1508392be09b17eeb',
 'src/qa/tests.rs': '59e1faee8daabcd88eca59f6aa136afdde614f3953592d09923ccabbdc0e173e'}
PHYSICAL = ((465,
  'projectiles',
  442,
  'ProjectileTable',
  ('id',
   'pos',
   'prev_pos',
   'vel',
   'damage',
   'damage_type',
   'armor_penetration',
   'lifetime',
   'radius',
   'pierce',
   'faction',
   'owner_boss_id',
   'source_weapon',
   'homing_strength'),
  '3a605fcf19bfb32c22cf98ff8c17bb6fa7a1efcbfbbe1849e958e476e79dd600',
  'all other World resources'),
 (466,
  'black_holes',
  448,
  'BlackHoleTable',
  ('id',
   'owner_id',
   'center_pos',
   'radius',
   'orbit_angle',
   'orbit_dist',
   'orbit_speed',
   'duration',
   'is_active',
   'spin_angle'),
  'bac52aa1631332c57492901d720ceb59c717843afb23485ec2ba640c13511883',
  'all other World resources'),
 (467,
  'acid_pools',
  447,
  'AcidPoolTable',
  ('id', 'pos', 'radius', 'lifetime', 'dps', 'corrosive', 'is_director_source', 'owner_boss_id'),
  '0b3efb8ebe11d004e5c93ec6da916e27971365a57fb57018175b366d57ee2e71',
  'AcidPoolTable.next_id'),
 (468,
  'gems',
  443,
  'GemTable',
  ('id', 'pos', 'xp_value', 'is_magnet'),
  'aa49b64de6803abc79d551d299e7e70514375ccb694667762cafe14ae8dc19e7',
  'World.used_gem_ids and entity/reward ID cursors'))
TYPED = {(APP, LAB, BODY, n, 11, False, "borrow-mut", field,
          f"anti_vs_sim::ecs::{field}::{table}::clear"): (decl, table, cols, line, omit)
         for n, field, decl, table, cols, line, omit in PHYSICAL}
HOLD = {
    (APP, LAB, BODY, 464, 22, False, "borrow-mut", "*", ""): "review-whole",
    (APP, LAB, BODY, 469, 9, False, "borrow-mut", "*",
     "anti_vs_sim::ecs::world::World::replace_replicated_arcs"): "review-sim-edge",
    (APP, LAB, BODY, 470, 11, False, "borrow-mut", "bosses.death_ray_active",
     "core::slice::<impl [T]>::fill"): "review-borrow-mut",
}
PRIOR = {
    qa.NAME: "7a8f401e95eeafee8c2c33318f657f25ef68377c0ef651fde7c7b7f52518ccc1",
    mob.NAME: "2803afc5a983408a3ed4ddcf94eb402fb4ebb23a28a045566ff70e647c2cbfd7",
    shape.NAME: "38fb455891b4d8b8052bb5b78237fd3fa1eab232bfb08148cd7d4de235174adc",
    roster.NAME: "46a3de42b8ce9e55edd8f6ab8eb9e8d25c0dba7d5f62eaa4d2c72bea7d4ee34a",
}
PAIRS = frozenset({(PHASE, DATASET)})
_TOKEN = object()
MAIN_ROUTE = "main:68-76 > qa/mod:15-28 > Lab:374/Room:377 > qa/mod frame:243-250 > execute:135,196 > Lab.run"
PURGE = "Purge:695 > Mob clear:696, grid rebuild:697, wave=0:698 > clean:699 (panel:308 or smoke:45)"
CLEAR = "ClearFx:702 > clean:703 direct (panel:626; no authored smoke claim)"
TEST_ROUTE = "test-only authored current Lab; tests.rs:12 and :43,46 Purge/:181 ClearFx"
DEFINITION = "table.rs:145-151: clear delegates to truncate(0) of the initialized aligned row Vecs only"


def _h(b):
    return sha256(b).hexdigest()


def expected():
    return {s: PAIRS for s in TYPED}


@dataclass(frozen=True, slots=True)
class BoundClearFour(Mapping):
    issuer: object
    selected: tuple

    def __post_init__(self):
        require(self.issuer is _TOKEN and len(self.selected) == 4 and set(self.selected) == set(TYPED)
                and all(hasattr(s, "mode") for s in self.selected), "unverified QA Clear4 typed binding")

    def __iter__(self):
        return iter(self.selected)

    def __len__(self):
        return len(self.selected)

    def __getitem__(self, s):
        if s not in self.selected:
            raise KeyError(s)
        return PAIRS


def require_group(group, sites):
    require(type(group) is BoundClearFour and group.issuer is _TOKEN and dict(group) == expected() and
            all(sites.get(s) == BOTH for s in group), "QA Clear4 non-exact authenticated group")


def require_binding(site, pairs, labels):
    require(tuple(site) in TYPED and pairs == PAIRS and labels == BOTH,
            "QA Clear4 wrong terminal / owner / normal-test scope")


def sources(root=ROOT):
    root = root.resolve(strict=True)
    blobs = {}
    for n in PINS:
        p = root / n
        s = p.lstat()
        require(p.resolve(strict=True) == p and stat.S_ISREG(s.st_mode) and
                not getattr(s, "st_file_attributes", 0) & 0x400 and p.is_relative_to(root / "src"),
                "QA Clear4 source not plain or exact")
        blobs[n] = p.read_bytes()
    return blobs


def check_sources(blobs):
    require(set(blobs) == set(PINS) and all(_h(blobs[n]) == d for n, d in PINS.items()),
            "QA Clear4 source route/epoch/declaration pin")
    lines = {n: b.decode("utf-8").splitlines() for n, b in blobs.items()}
    for f, n, text in (
        ("src/main.rs", 68, 'feature = "qa-panel", feature = "iroh-net"'),
        ("src/main.rs", 76, "qa::start();"), (MOD, 15, 'q == "--qa"'), (MOD, 16, 's == "--smoke"'),
        (MOD, 21, "admission("), (MOD, 28, "assets/mob_packs.bin"), (MOD, 135, "fn execute("),
        (MOD, 196, "self.lab.run(act)"), (MOD, 243, "if blocked { None }"),
        (MOD, 250, "self.execute(op)"), (MOD, 374, "let mut lab = Lab::new();"),
        (MOD, 377, "let mut room = Room {"), (MOD, 389, "smoke::run(&mut room)"),
        (LAB, 160, "pub world: World,"), (LAB, 195, "world: World::seeded(42, false),"),
        (LAB, 463, "fn clean(&mut self)"), (LAB, 464, "let w = &mut self.world;"),
        (LAB, 695, "Purge =>"), (LAB, 696, "w.mobs.clear();"), (LAB, 697, "w.rebuild_spatial_grid();"),
        (LAB, 698, "self.wave = 0;"), (LAB, 699, "self.clean();"),
        (LAB, 702, "ClearFx =>"), (LAB, 703, "self.clean();"),
        (PANEL, 308, "Purge"), (PANEL, 626, "ClearFx"), (SMOKE, 45, "Purge"),
        (TESTS, 12, "l.run(op)"), (TESTS, 43, "Purge"), (TESTS, 46, "Purge"), (TESTS, 181, "ClearFx"),
        (TABLE, 145, "pub fn truncate"), (TABLE, 146, "self.$first.0.truncate(len);"),
        (TABLE, 147, "self.$copy.0.truncate(len);"), (TABLE, 148, "self.$borrow.0.truncate(len);"),
        (TABLE, 151, "pub fn clear(&mut self) { self.truncate(0); }"),
    ):
        require(text in lines[f][n-1], f"QA Clear4 exact source route/epoch {f}:{n}")
    require([n for n, s in enumerate(lines[LAB], 1) if "self.clean();" in s] == [699, 703],
            "QA Clear4 unexpected clean caller")
    for (_, f, _, n, c, _, _, field, _), (d, table, cols, digest, omit) in TYPED.items():
        line = lines[f][n-1]
        require(_h(line.encode()) == digest and line[c-3:] == f"w.{field}.clear();" and
                lines[WORLD][d-1].strip() == f"pub {field}: super::{field}::{table},",
                "QA Clear4 source/HIR receiver anchor")
        require(len(cols) in (14, 10, 8, 4) and "next_id" not in cols and len(set(cols)) == len(cols),
                "QA Clear4 unexpected packed columns or cursor")


def _rows(b, header):
    src = csv.reader(StringIO(b.decode("utf-8"), newline=""), delimiter="\t")
    require(next(src) == header, "QA Clear4 invalid report columns")
    out = tuple(tuple(r) for r in src)
    require(all(len(r) == len(header) for r in out), "QA Clear4 partial report row")
    return out


def _structural_rows(payload):
    require(_h(payload) == STRUCTURAL_PIN, "QA Clear4 current generated structural report pin")
    entries = _rows(payload, "target file line column body expanded mode table field call normal/test storage effect context links writer_anchors".split())
    subset = [r for r in entries if r[:2] == (APP, LAB) and r[4] == BODY and int(r[2]) in range(465,469)]
    wanted = {(APP, LAB, str(n), "9", BODY, "False", "receiver",
               f"::ecs::{f}::{t}", "", call, NORMAL+"/"+NORMAL, "storage."+t,
               "membership-api", "qa-lab", PHASE, "")
              for (_,_,_,n,_,_,_,f,call), (_,t,*_) in TYPED.items()}
    require(len(subset) == 4 and set(subset) == wanted,
            "QA Clear4 exact typed structural receiver/type/mask/no old writer")


def _owner(data, registry, phases):
    qa.check_owner(data, registry, phases)
    p = phases[PHASE]
    require(p["writes"].count(MASK) == p["resources"].count(DATASET) == 1 and
            p["source_epoch"] == EPOCH and p["cfg"] == "standalone qa-panel without Iroh; owner fixture/Rust graph separate from native authority mode",
            "QA Clear4 owner W mask/cfg/epoch")


def _profiles(units, tags):
    require(roster.profile_check(units, tags) == BOTH, "QA Clear4 profiles")
    apps = [u for u in units if u["key"]["target"] == APP]
    require(len(apps) == 128 and
            len({(u["profile"], u["key"]["test"]) for u in apps}) == 128 and
            len({u["key"]["triple"] for u in apps}) == 1 and
            all(type(u["key"]["test"]) is bool and u["key"]["triple"] in
                {"x86_64-pc-windows-msvc","x86_64-unknown-linux-gnu"} for u in apps),
            "QA Clear4 compiler APP universe")
    buckets = Counter((tags[u["profile"]] in roster.NORM, u["key"]["test"]) for u in apps)
    require(buckets == {(True,False):16, (True,True):16, (False,False):48, (False,True):48},
            "QA Clear4 32 exact QA/96 non-QA apps per target")


def _prior(previous, reports):
    require(set(reports) == set(PRIOR) and all(_h(reports[n]) == d for n,d in PRIOR.items()),
            "QA Clear4 prior QA report byte pin")
    require({name:len(previous.get(name,{})) for name in ("diagnostics", "qa_cardinality",
                "qa_structure_cardinality", "qa_boss_roster_cardinality")} ==
            {"diagnostics":86, "qa_cardinality":22, "qa_structure_cardinality":12, "qa_boss_roster_cardinality":4} and
            not any(set(TYPED)&set(group) for group in previous.values()), "QA Clear4 prior QA overlap or extent")
    header = "target file body line column expanded mode place callee normal_cfg queue status direction phase owner mask origin".split()
    entries = _rows(reports[qa.NAME], header)
    subset = [r for r in entries if r[:3] == (APP, LAB, BODY)]
    wanted = {tuple(map(str,s))+(NORMAL,"qa",st,"-","-","-","-","-") for s,st in
              (HOLD | {s:"review-borrow-mut" for s in TYPED}).items()}
    require(len(subset)==7 and set(subset)==wanted, "QA Clear4 exact four pending and three HOLD diagnostic keys")


def report():
    cols = ("target file body line column expanded mode place callee normal_cfg test_cfg "
            "structural_column structural_view direction phase owner mask epoch world_decl packed_columns "
            "method role exclusions main_route purge_route clearfx_route test_route line_sha256")
    rows = ["\t".join(cols.split())]
    for s, (d,t,columns,source_sha,omit) in sorted(TYPED.items()):
        rows.append("\t".join(map(str,(*s,NORMAL,NORMAL,9,f"storage.{t}","W",PHASE,DATASET,MASK,EPOCH,d,
            ",".join(columns),DEFINITION,"only current Lab fixture rows",omit+"; no reserve/allocator/capacity claim",
            MAIN_ROUTE,PURGE,CLEAR,TEST_ROUTE,source_sha))))
    return "\n".join(rows)+"\n"


def resolve(*,sites,pending,units,tags,phases,data,registry,linked,previous,blobs,reports,structural,approved):
    require(approved == report().encode(), "QA Clear4 reviewed report byte drift")
    check_sources(blobs)
    _owner(data,registry,phases)
    _profiles(units,tags)
    _structural_rows(structural)
    _prior(previous,reports)
    selected = tuple(sorted(s for s in sites if s[:3] == (APP,LAB,BODY)))
    require(len(selected) == 7 and set(selected) == set(TYPED)|set(HOLD),
            "QA Clear4 exact typed body/Site set")
    require(all(sites[s] == BOTH and not linked.get(s) and
                pending.get(s) == ("whole-borrow-mut" if s[7]=="*" else "borrow-mut") for s in selected),
            "QA Clear4 stale pending/upstream or wrong profile tag")
    admitted = BoundClearFour(_TOKEN,tuple(s for s in selected if s in TYPED))
    require_group(admitted,sites)
    return report(), admitted
