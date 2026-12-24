"""Four explicit QA-owned BossTable length reads; not general shared borrow or call evidence."""
from collections import Counter
from collections.abc import Mapping
import csv
from dataclasses import dataclass
from hashlib import sha256
from io import StringIO

from collect_world import APP, ROOT, SIM, require
import world_diagnostics as qa
import world_qa_cardinality as mob
import world_qa_structure_cardinality as structure

NAME = "world-qa-boss-roster-cardinality.tsv"
KIND = "qa_boss_roster_cardinality"
PHASE, DATASET, MASK = "P6.Tool1.qa_owner", "qa.local.lab", "tool.qa_owned_world"
EPOCH = "owned Lab/Room has authored current scenario plus view feedback and operations"
NORMAL = "ff000000ff000000"
NORM = frozenset(f"N{i:02}" for i in (*range(24, 32), *range(56, 64)))
BOTH = NORM | frozenset(x.lower() for x in NORM)
LAB, MOD, DIRECTOR, PANEL, SMOKE, TESTS = ("src/qa/" + f + ".rs" for f in
                                          ("lab", "mod", "director", "panel", "smoke", "tests"))
MAIN, WORLD, BOSSES, TABLE = "src/main.rs", "src/ecs/world.rs", "src/ecs/bosses.rs", "src/ecs/table.rs"
CALLEE = "anti_vs_sim::ecs::world::BossRoster::len"
B = "qa::lab::Lab::"
FIELD = "BossTable.id:Column<PlayerId> slice length -> usize"
DEFINITION = "World.bosses:424 > BossRoster alias:344 > bosses.rs:7-10 > table.rs:109 > Column<T> Deref:6-13"
FRAME = "MAIN:68-76 > MOD:13-42 > fresh Lab:374; Room:377-378 > frame:400 or smoke:389"
RUN = FRAME + " > accepted Op frame:236,243-250 > execute:135,196 > Lab.run:558"
SQUAD = RUN + ":694 or QA Director route frame:351 > card:47 > squad:474"
TEST_ROOT = "QA test only: separate Lab + direct authored ops; no GUI or actual execution claimed"
SPEC = {
    (APP, LAB, B+"squad", 486, 71, False, "borrow", "bosses", CALLEE): (
        "&self.world via w:475", "pre-command paid squad cap",
        "after tier/unlock/funds :477,:481,:484; current roster count before hero checks :489 and command :500",
        SQUAD, TEST_ROOT + " tests:117-139; :119 funds refusal can skip this read",
        "e49d63c304022174d0231117ecc9b2b69bb6806aaadca7e7b4af015f0a342c9a"),
    (APP, LAB, B+"run", 707, 29, False, "borrow", "bosses", CALLEE): (
        "&mut self.world via w:561", "pre-add candidate label",
        "AddBoss :706; before separate max guard :708 and add_coop_boss :710; no ID allocation",
        RUN + " > AddBoss:706", TEST_ROOT + " tests:95,105-108 > act:10-12",
        "a235b913594eac30c5eba89afe9871775acd74ecaf800013fea151eefdacd193"),
    (APP, LAB, B+"run", 708, 26, False, "borrow", "bosses", CALLEE): (
        "&mut self.world via w:561", "pre-add roster limit",
        "AddBoss :706; same unchanged roster as :707, including cap refusal; before :710 on success",
        RUN + " > AddBoss:706", TEST_ROOT + " tests:95,105-108 > act:10-12",
        "fa350a3b9fbcd7af5ce25901667b23990378bee2ec4af4d9ece17b260f6c9cda"),
    (APP, LAB, B+"run", 716, 46, False, "borrow", "bosses", CALLEE): (
        "&mut self.world via w:561", "local target selector range",
        "Target :715; only bound for shift(&mut self.target,...); no row, field or roster write",
        RUN + " > Target:715", TEST_ROOT + " tests:95,110 > act:10-12",
        "130ad1568c6b9f24cc7ebee62b7042353be68e4c062063fba932b64341fd5efa"),
}
PINS = {
    LAB:"3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5",
    MOD:"c690a8f1b40ebe5569dfbfcc521b015f4927a5d085e7e1077f6c4a40c2a3fb70",
    DIRECTOR:"295e26ba13e812e382075cd48612f62cb7b9a451218d11f61762e202fea37dbe",
    PANEL:"02e342251954e299fe8dcc79d46a70ca73f6ae35c8e6f2ac87f57ae4b0f53107",
    SMOKE:"036725dd405521874e43ca931764c2cb7265db3bd345fda1508392be09b17eeb",
    TESTS:"59e1faee8daabcd88eca59f6aa136afdde614f3953592d09923ccabbdc0e173e",
    MAIN:"0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    BOSSES:"53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2",
    TABLE:"f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2",
    WORLD:"2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff",
}
PRIOR = {
    qa.NAME:"7a8f401e95eeafee8c2c33318f657f25ef68377c0ef651fde7c7b7f52518ccc1",
    mob.NAME:"2803afc5a983408a3ed4ddcf94eb402fb4ebb23a28a045566ff70e647c2cbfd7",
    structure.NAME:"38fb455891b4d8b8052bb5b78237fd3fa1eab232bfb08148cd7d4de235174adc",
}
PAIRS = frozenset({(PHASE, DATASET)})
_TOKEN = object()


def h(b):
    return sha256(b).hexdigest()


def expected():
    return {s: PAIRS for s in SPEC}


@dataclass(frozen=True, slots=True)
class BoundRosterFour(Mapping):
    issuer: object
    selected: tuple

    def __post_init__(self):
        require(self.issuer is _TOKEN and set(self.selected) == set(SPEC) and len(self.selected) == 4
                and all(hasattr(s, "mode") for s in self.selected), "unverified QA Roster4 typed binding")

    def __iter__(self):
        return iter(self.selected)

    def __len__(self):
        return len(self.selected)

    def __getitem__(self, site):
        if site not in self.selected:
            raise KeyError(site)
        return PAIRS


def require_group(group, sites):
    require(type(group) is BoundRosterFour and group.issuer is _TOKEN and dict(group) == expected() and
            all(sites.get(s) == BOTH for s in group), "QA Roster4 non-exact authenticated group")


def require_binding(s, pairs, tags):
    require(tuple(s) in SPEC and pairs == PAIRS and tags == BOTH, "QA Roster4 wrong terminal / owner / QA normal-test")


def sources(root=ROOT):
    root = root.resolve(strict=True)
    result = {}
    for n in PINS:
        p = root / n
        require(p.resolve(strict=True) == p and p.is_file() and p.is_relative_to(root/"src"),
                "QA Roster4 source path drift")
        result[n] = p.read_bytes()
    return result


def source_check(blobs):
    require(set(blobs) == set(PINS) and all(h(blobs[n]) == d for n,d in PINS.items()),
            "QA Roster4 source/owner/epoch pin drift")
    ls = {n:b.decode("utf-8").splitlines() for n,b in blobs.items()}
    for f,n,s in (
        (MAIN,68,'feature = "qa-panel", feature = "iroh-net"'),(MAIN,76,"qa::start();"),
        (MOD,15,'q == "--qa"'),(MOD,16,'s == "--smoke"'),(MOD,21,"admission("),
        (MOD,28,"assets/mob_packs.bin"),(MOD,42,"from_config(c, run(smoke))"),
        (MOD,196,"self.lab.run(act)"),(MOD,243,"if blocked { None }"),(MOD,250,"self.execute(op)"),
        (MOD,374,"let mut lab = Lab::new();"),(MOD,377,"let mut room = Room {"),
        (MOD,389,"smoke::run(&mut room).await;"),(MOD,400,"room.frame(pad, get_frame_time());"),
        (DIRECTOR,44,"tick::match_finished(&self.world)"),(DIRECTOR,47,"self.squad(tier, max)"),
        (DIRECTOR,183,"self.lab.card("),(DIRECTOR,201,"self.lab.card("),
        (DIRECTOR,254,"self.lab.card("),(DIRECTOR,257,"self.lab.card("),
        (PANEL,455,"Target"),(PANEL,456,"AddBoss"),(SMOKE,44,"Click(Squad(false))"),
        (TESTS,12,"l.run(op)"),(TESTS,95,"let mut l = Lab::new();"),(TESTS,106,"AddBoss"),
        (TESTS,108,"l.run(AddBoss).is_err()"),(TESTS,110,"Target"),
        (TESTS,117,"let mut l = Lab::new();"),(TESTS,119,"l.run(Squad(false)).is_err()"),
        (TESTS,139,"Squad(false)"),
        (LAB,130,"if cond { Ok(()) } else { Err(why) }"),
        (LAB,160,"pub world: World,"),(LAB,195,"world: World::seeded(42, false),"),
        (LAB,475,"let w = &self.world;"),(LAB,477,"(1..=18).contains(&tier)"),
        (LAB,481,"d.total_points_spent >= cfg.unlock_spent_threshold"),
        (LAB,484,"d.points >= cfg.cost"),(LAB,489,"if tier >= 17"),(LAB,500,"self.command(if all {"),
        (LAB,561,"let w = &mut self.world;"),(LAB,694,"Squad(all) => self.squad("),
        (LAB,706,"AddBoss => {"),(LAB,708,"w.bosses.len() < MAX_BOSSES"),
        (LAB,710,"w.add_coop_boss("),(LAB,715,"Target => {"),(LAB,716,"shift(&mut self.target, 1, w.bosses.len())"),
        (WORLD,344,"pub use super::bosses::BossTable as BossRoster;"),(WORLD,424,"pub bosses: BossRoster,"),
        (BOSSES,7,"packed_table!"),(BOSSES,8,"BossTable, BossPlayerState"),(BOSSES,10,"id: PlayerId,"),
        (TABLE,6,"pub struct Column<T>(pub(super) Vec<T>);"),(TABLE,9,"type Target = [T];"),
        (TABLE,12,"&self.0"),(TABLE,33,"pub $first: $crate::ecs::table::Column<$first_ty>,"),
        (TABLE,109,"pub fn len(&self) -> usize { self.$first.len() }"),
    ):
        require(s in ls[f][n-1], f"QA Roster4 source guard {f}:{n}")
    for k, values in SPEC.items():
        _,f,_,n,c,*_ = k
        line = ls[f][n-1]
        require(h(line.encode()) == values[-1] and line[c-1:].startswith("bosses.len()") and
                line[c-3:c-1] == "w.", f"QA Roster4 exact receiver/declaration :{n}:{c}")
    return ls


def report():
    cols = "target file body line column expanded mode place callee normal_cfg test_cfg direction phase owner mask field method_definition receiver role epoch normal_route test_route source_line_sha256"
    records = ["\t".join(cols.split())]
    for site, (receiver,role,epoch,nr,tr,sha) in sorted(SPEC.items()):
        records.append("\t".join(map(str,(*site,NORMAL,NORMAL,"R",PHASE,DATASET,MASK,FIELD,
                                          DEFINITION,receiver,role,epoch,nr,tr,sha))))
    return "\n".join(records)+"\n"


def key(r):
    return (r["target"],r["file"],r["body"],int(r["line"]),int(r["column"]),r["expanded"]=="True",
            r["mode"],r["place"],r["callee"])


def read_rows(b):
    return tuple(csv.DictReader(StringIO(b.decode("utf-8")), delimiter="\t"))


def prior_check(previous, reports):
    require(set(reports) == set(PRIOR) and all(h(reports[n]) == d for n,d in PRIOR.items()),
            "QA Roster4 previous exact report pin drift")
    open_rows = [r for r in read_rows(reports[qa.NAME]) if key(r) in SPEC]
    require(len(open_rows) == 4 and set(map(key,open_rows)) == set(SPEC) and
            all(tuple(r[n] for n in ("queue","status","normal_cfg","direction","phase","owner","mask")) ==
                ("qa","review-borrow",NORMAL,"-","-","-","-") for r in open_rows),
            "QA Roster4 old exact pending diagnostic disposition")
    for name, kind, size in ((mob.NAME,"qa_cardinality",22),(structure.NAME,"qa_structure_cardinality",12)):
        keys = {key(r) for r in read_rows(reports[name])}
        require(len(keys) == size and keys == set(previous.get(kind,{})) and not keys & set(SPEC),
                "QA Roster4 prior cardinality anti-join")
        require(all(previous[kind][s] == PAIRS for s in keys),"QA Roster4 prior cardinality owner")
    require(len(previous.get("diagnostics",{})) == 86 and
            not any(set(SPEC) & set(links) for links in previous.values()), "QA Roster4 duplicate prior evidence")


def owner_check(data, registry, phases):
    qa.check_owner(data,registry,phases)
    p = phases[PHASE]
    direct = [r for r in registry["systems"] if r["id"] == PHASE]
    inverse = [r for r in registry["dataset_system_join"] if r["dataset"] == DATASET]
    dataset = [r for r in data["datasets"] if r["id"] == DATASET]
    require(direct == [p] and len(inverse) == len(dataset) == 1 and
            p["reads"].count(MASK) == p["resources"].count(DATASET) ==
              inverse[0]["systems"].count(PHASE) == 1 and
            p["source_epoch"] == EPOCH and p["cfg"].startswith("standalone qa-panel without Iroh;") and
            "separate World entirely from live runtime" in dataset[0]["owner_key_lifetime"]["lifetime_phase"],
            "QA Roster4 exact reciprocal QA owner/read mask/epoch")


def profile_check(units,tags):
    require(mob.lanes(units,tags) == BOTH,"QA Roster4 existing QA compiler lanes")
    apps = [u for u in units if u["key"]["target"] == APP and tags[u["profile"]] in NORM]
    sim = {(u["profile"], u["key"]["test"]):u for u in units if u["key"]["target"] == SIM}
    keys = {(u["profile"],u["key"]["test"]) for u in apps}
    want = {("release" if r else "dev",a,l,s) for r in (0,1) for a in (0,1) for l in (0,1) for s in (0,1)}
    want = {(f"{p}-qa-{a}{l}{s}", t) for p,a,l,s in want for t in (False,True)}
    require(len(apps) == len(keys) == 32 and keys == want,"QA Roster4 exact normal/test universe")
    buckets = Counter()
    for u in apps:
        k = u["key"]
        profile = u["profile"]
        release = profile.startswith("release-")
        observer = profile[-3] == "1"
        s = sim[profile,k["test"]]["key"]
        a, allocation, ablation = map(int,profile[-3:])
        common = (["allocation-profile"] if allocation else []) + (["sensor-ablation"] if ablation else [])
        af = sorted(["qa-panel", *common, *(["audit12"] if a else [])])
        sf = sorted([*common, *(["state-observer"] if a else [])])
        require(k["features"] == af and s["features"] == sf, "QA Roster4 exact feature flags")
        require(k["debug_assertions"] is (not release) and s["debug_assertions"] is (not release) and
                s["triple"] == k["triple"] and ("state-observer" in s["features"]) is observer and
                ("src/qa/tests.rs" in u["files"]) is k["test"],
                "QA Roster4 debug/test/observer separation")
        buckets[k["test"],k["debug_assertions"],observer] += 1
    require(len(buckets) == 8 and set(buckets.values()) == {4},"QA Roster4 8 independent QA cells")
    return BOTH


def resolve(*,sites,pending,units,tags,phases,data,registry,linked,previous,blobs,reports,approved):
    source_check(blobs)
    require(approved == report().encode(),"QA Roster4 reviewed report byte drift")
    owner_check(data,registry,phases)
    profile_check(units,tags)
    prior_check(previous,reports)
    selected = tuple(sorted(s for s in sites if s in SPEC))
    require(len(selected) == 4 and set(selected) == set(SPEC), "QA Roster4 missing exact Site set")
    require(all(pending.get(s) == "borrow" and not linked.get(s) and sites[s] == BOTH for s in selected),
            "QA Roster4 stale pending, upstream, or non-exact tag")
    obj = BoundRosterFour(_TOKEN,selected)
    require_group(obj,sites)
    return report(), obj
