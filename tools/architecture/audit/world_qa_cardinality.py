"""Exact QA-local MobTable cardinality reads, not a general borrow exception.

Run after world_diagnostics.summarize. Keep its original HIR inventory and 86
payload terminals intact. A method receiver has HIR mode 'borrow'; the only
derived semantics here are *reads of length* in the separate QA-owned World.
"""
from hashlib import sha256

from collect_world import APP, SIM, ROOT, require
import world_diagnostics as qa

NAME = "world-qa-cardinality.tsv"
PHASE, DATASET, MASK = "P6.Tool1.qa_owner", "qa.local.lab", "tool.qa_owned_world"
LAB, MOD, DIRECTOR, PANEL, SMOKE, HUD = (
    "src/qa/" + f + ".rs" for f in ("lab", "mod", "director", "panel", "smoke", "hud"))
MOBS, WORLD = "src/ecs/mobs.rs", "src/ecs/world.rs"
M = "anti_vs_sim::ecs::mobs::MobTable::"
W = "anti_vs_sim::ecs::world::World::"
B = "qa::lab::Lab::"
SPAWN, SQUAD, RUN = (B+f for f in ("spawn", "squad", "run"))
DRAW = "qa::panel::Tray::draw"
PLAN, PATH, SNAP = ("qa::smoke::"+f+"::{closure#0}" for f in ("run", "director_path", "snap"))
NORMAL = "ff000000ff000000"
HUD_SHA = "9a5ce310924dd09f4f1f7101ceaa9b9b2a6f1205e93f603bd1760724d4a70540"

# Before/after labels describe a conditional program point, never values
# observed in an actual run. No transfer of authorization to the intervening call.
SPEC = (
    (LAB, SPAWN, 381, 28, "len", "self.world", "spawn-limit", "before:389"),
    (LAB, SPAWN, 411, 24, "len", "self.world", "spawn-report", "success-after:389,407"),
    (LAB, SQUAD, 486, 15, "len", "w", "squad-limit", "before:500"),
    (LAB, SQUAD, 499, 24, "len", "w", "before-command", "passed-guards-before:500"),
    (LAB, SQUAD, 511, 28, "len", "self.world", "after-command-delta", "after:500-before:513"),
    (LAB, RUN, 784, 31, "len", "w", "status-loop-bound", "Status:782-before:785"),
    (PANEL, DRAW, 829, 19, "len", "w", "hud-player", "no-placement:816/player:822"),
    (PANEL, DRAW, 835, 19, "len", "w", "hud-director", "no-placement:816/nonplayer:831"),
    (SMOKE, PLAN, 125, 33, "len", "r.lab.world", "log", "Snap:118-after:119"),
    (SMOKE, PLAN, 131, 55, "len", "r.lab.world", "assert-horde", "Snap:horde:28"),
    (SMOKE, PLAN, 132, 57, "len", "r.lab.world", "assert-effects", "Snap:effects:33"),
    (SMOKE, PLAN, 191, 34, "is_empty", "r.lab.world", "assert-nonempty", "Squad(false):190"),
    (SMOKE, SNAP, 286, 21, "len", "r.lab.world", "log", "snap-after:267,275,279"),
    (SMOKE, PATH, 328, 33, "len", "r.lab.world", "before-click", "before:329"),
    (SMOKE, PATH, 332, 36, "len", "r.lab.world", "assert-unchanged", "after:329,330"),
    (SMOKE, PATH, 335, 36, "len", "r.lab.world", "assert-plus-eight", "after:334"),
    (SMOKE, PATH, 342, 36, "len", "r.lab.world", "assert-plus-eight", "after:339,341"),
    (SMOKE, PATH, 369, 32, "len", "r.lab.world", "assert-16", "director:369"),
    (SMOKE, PATH, 401, 28, "len", "r.lab.world", "assert-16", "director:401"),
    (SMOKE, PATH, 429, 21, "is_empty", "r.lab.world", "assert-empty", "after:426,427/LHS"),
    (SMOKE, PATH, 441, 28, "len", "r.lab.world", "assert-16", "after:432-440"),
    (SMOKE, PATH, 472, 32, "len", "r.lab.world", "assert-400", "keyboard:444"),
)
TERMINALS = {(APP, f, b, n, c, False, "borrow", "mobs", M+fn): (receiver, role, epoch)
             for f, b, n, c, fn, receiver, role, epoch in SPEC}
EXCLUDED = {(APP, LAB, b, n, c, False, "borrow", "mobs", M+"visible")
            for b, n, c in ((SQUAD, 491, 23), (RUN, 893, 24))}
# The World driver journals World uses, not a whole-program call graph.
# Root routes below are pinned source proofs; *only* the listed World
# coordinates and outer method are claimed as typed HIR, never the UI call graph.
FRAME = "mod:400|smoke:100,113,119,180,225,267>Room.frame:236"
ACTION = FRAME + ">mod:250,196>Lab.run"
SM = "mod:389>smoke.run:13"
DP = SM + ">director_path:21,294"
ROUTES = {
    SPAWN: ACTION + ":693|frame:351>director:351>run:693|frame:275>step:337-338>spawn:372",
    SQUAD: ACTION + ":694|frame:351,364>director:183,201,254,257>card:47>squad:474",
    RUN: ACTION + ":558>Status:782",
    DRAW: FRAME + ">mod:355,357>panel:154,157",
    PLAN: SM,
    PATH: DP,
    SNAP: DP + ">snap:353-358,420,500,502,505>smoke:266",
}
# Separate roots for the two previously unwitnessed bodies. Do not change
# qa.ROOTS: neither these nor any other roots grant any blanket payload access.
ROOTS = {RUN:"Lab.world:561", SQUAD:"Lab.world:475", DRAW:"Lab:157>Lab.world:165",
         PLAN:"Room:13>Room.lab.world", PATH:"Room:294>Room.lab.world"}
LOCAL = {SPAWN:"Lab.world:372", SNAP:"Room:266>Room.lab.world"}

# Additional typed carriers, never terminals. In particular value/write at
# :247 do not turn this fixture read adapter into a write authorizer.
CARRIERS = {
    (LAB, B+"new", 195, 20, "value", ""),
    (LAB, B+"reset", 247, 9, "write", ""),
    (LAB, B+"reset", 247, 22, "value", ""),
    (LAB, B+"step", 333, 34, "borrow", "anti_vs_sim::ecs::systems::tick::match_finished"),
    (LAB, SPAWN, 389, 9, "borrow-mut", W+"run_authoritative"),
    (LAB, SPAWN, 407, 9, "borrow-mut", W+"rebuild_spatial_grid"),
    (LAB, B+"command", 415, 62, "borrow-mut", "anti_vs_sim::authority::execute_command_with_presentation"),
    (LAB, SQUAD, 475, 18, "borrow", ""),
    (LAB, SQUAD, 513, 9, "borrow-mut", W+"rebuild_spatial_grid"),
    (LAB, RUN, 561, 22, "borrow-mut", ""),
    (PANEL, DRAW, 165, 18, "borrow", ""),
}
# Supplement the full normalized SHA checks, keeping the relevant edges
# legible for review. ':' numbers are one-based *source* lines.
EDGES = {
    "src/main.rs": {5:"use anti_vs_sim::{ai, content, core, ecs, protocol};",
                    47:"use crate::ecs::world::World;", 68:'feature = "iroh-net"',
                    74:'#[cfg(feature = "qa-panel")]', 76:"qa::start();"},
    MOD: {15:'[q] if q == "--qa" => Some(false),', 16:'s == "--smoke" => Some(true),',
          21:"admission(", 28:"assets/mob_packs.bin", 32:"assets/mob_packs.bin", 42:"from_config(c, run(smoke))",
          117:"lab: Lab,", 196:"self.lab.run(act)", 250:"self.execute(op)", 257:"let lab = &mut self.lab;",
          275:"lab.step(", 351:"self.route_game(", 355:"self.tray.draw(", 357:"&self.lab,",
          364:"self.draw_modal(", 374:"let mut lab = Lab::new();", 377:"let mut room = Room {", 378:"lab,",
          389:"smoke::run(&mut room).await;", 390:"return;", 400:"room.frame(pad, get_frame_time());"},
    LAB: {160:"pub world: World,", 195:"world: World::seeded(42, false),", 227:"lab.reset(0);",
          247:"self.world = World::seeded(self.seed.into(), false);", 337:"self.wave != 0", 338:"self.spawn()",
          372:"fn spawn(&mut self)", 389:"self.world.run_authoritative(", 407:"self.world.rebuild_spatial_grid();",
          475:"let w = &self.world;", 500:"self.command(if all {", 513:"self.world.rebuild_spatial_grid()",
          561:"let w = &mut self.world;", 693:"Spawn => self.spawn(),", 694:"Squad(all) => self.squad(",
          782:"Status(s) => {", 785:"w.mobs.row_mut(i)", 491:"w.mobs.visible().any_live_hero()",
          893:"w.mobs.visible().any_live_hero()"},
    DIRECTOR: {47:"self.squad(tier, max)", 183:"self.lab.card(", 201:"self.lab.card(",
               254:"self.lab.card(", 257:"self.lab.card(", 351:"self.lab.run(Op::Spawn)"},
    PANEL: {157:"l: &Lab,", 165:"let w = &l.world;", 299:"Spawn)", 318:"Squad(false)",
            370:"Squad(false)", 614:"Status(0)", 816:"if let Some(t) = placing", 822:"else if l.player()", 831:"else {"},
    SMOKE: {13:"async fn run(r: &mut Room)", 21:"director_path(r, &out).await;", 28:'Snap("horde")',
            29:"Click(Spawn)", 32:"Click(Status(3))", 33:'Snap("effects")', 44:"Click(Squad(false))",
            119:"r.frame(pad,", 190:"if actual == Some(Squad(false))", 266:"async fn snap(r: &mut Room,",
            267:"r.frame(", 294:"async fn director_path(r: &mut Room,", 353:"snap(", 354:"r,", 358:".await;",
            420:"snap(r, out,", 500:"snap(r, out,", 502:"snap(r, out,", 505:"snap(r, out,"},
    WORLD: {2:"use super::mobs::{MobTable, VisibleMobs};", 423:"pub struct World {", 441:"pub mobs: MobTable,"},
    MOBS: {9:"macro_rules! columns", 13:"$($field: Vec<$component>,)+", 40:"columns! {", 41:"pub struct VisibleMobs {",
           42:"id: usize,", 91:"self.id.len()", 95:"self.id.is_empty()", 217:"pub struct MobTable {",
           218:"visible: VisibleMobs,", 299:"self.visible.len()", 303:"self.visible.is_empty()"},
}


def sources(root=ROOT):
    texts = qa.source_pins(root)
    hud = (root / HUD).resolve()
    require(hud.is_relative_to(root.resolve()) and hud.is_file(), "QA HUD path")
    raw = hud.read_bytes().replace(b"\r\n", b"\n")
    require(sha256(raw).hexdigest() == HUD_SHA, "QA HUD scope drift")
    texts[HUD] = raw.decode("utf8").splitlines()
    return texts


def source_edges(texts):
    for f, edges in EDGES.items():
        for line, needle in edges.items():
            require(needle in texts[f][line - 1], f"QA edge changed {f}:{line}")
    pins = dict(qa.PINS) | {HUD: HUD_SHA}
    for f, digest in pins.items():
        content = "\n".join(texts[f]).encode()
        require(digest in (sha256(content).hexdigest(), sha256(content+b"\n").hexdigest()),
                f"QA source drift {f}")
    require(set(ROUTES) == set(ROOTS) | set(LOCAL) and all(qa.ROOTS.get(k)==v for k,v in ROOTS.items()),
            "QA root proof drift")
    require(not set(LOCAL).intersection(qa.ROOTS), "revisit added QA roots")


def lanes(units, tags):
    _, ordinary = qa.compiler_lanes(units, tags)
    expected = {f"N{i:02}" for i in (*range(24,32), *range(56,64))}
    require(ordinary == expected, "QA cfg lanes drift")
    seen = set()
    for u in units:
        k = u["key"]
        target = k["target"]
        if target not in (APP, SIM):
            continue
        label = tags[u["profile"]]
        scope = label in ordinary
        token = label.lower() if k["test"] else label
        require((target, token) not in seen and k["package"] == target, "QA duplicate profile")
        seen.add((target, token))
        members = set(u["files"])
        if target == APP:
            qa_files = {LAB, MOD, DIRECTOR, SMOKE, PANEL, HUD} if scope else set()
            if scope and k["test"]:
                qa_files.add("src/qa/tests.rs")
            require(k["kind"] == "bin" and "src/main.rs" in members and
                    {x for x in members if x.startswith("src/qa/")} == qa_files and
                    ("qa-panel" in k["features"]) == scope and
                    not (scope and {"iroh-net","default"}.intersection(k["features"])),
                    "QA APP ingress drift")
        elif scope:
            require(k["kind"] == "lib" and {MOBS,WORLD} <= members, "QA SIM definitions missing")
    require(len(seen)==256, "QA profile coverage")
    return ordinary | {tag.lower() for tag in ordinary}


def require_binding(site, pairs):
    require(tuple(site) in TERMINALS and pairs == {(PHASE, DATASET)}, f"unapproved QA count binding {site}")


def resolve(*, sites, pending, units, tags, phases, data, registry, fixtures, texts):
    """Return reviewed TSV and per-site phase/dataset pairs, without mutating any input."""
    qa.check_owner(data, registry, phases)
    require((qa.PHASE, qa.DATASET, qa.MASK) == (PHASE, DATASET, MASK)
            and phases[PHASE]["reads"].count(MASK)==1, "QA cardinality read mask")
    source_edges(texts)
    allowed = lanes(units, tags)
    require(len(fixtures)==86 and all(s.mode in qa.KINDS and v=={(PHASE,DATASET)}
            for s,v in fixtures.items()), "QA86 owner overlap or scope drift")
    for f, b, n, col, mode, call in CARRIERS:
        key = (APP,f,b,n,col,False,mode,"*",call)
        require(sites.get(key)==allowed, f"QA typed root/epoch changed {key}")
    found = {tuple(s):s for s in sites if s.file.startswith("src/qa/") and s.call in
             {M+"len", M+"is_empty", M+"visible"} and any(t.isupper() for t in sites[s])}
    require(set(found) == set(TERMINALS) | EXCLUDED and len(TERMINALS)==22, "QA exact HIR coverage")
    for key in found:
        require(sites[key]==allowed and pending.get(key)=="borrow" and key not in fixtures,
                f"QA count cfg/overlap drift {key}")
    bindings = {}
    lines = ["\t".join(("target file body line column expanded mode place callee normal_cfg test_cfg "
             "direction phase owner mask field method_definition role epoch owner_root route").split())]
    for key, (prefix, role, epoch) in sorted(TERMINALS.items()):
        s = found[key]
        fn = s.call.rsplit("::",1)[-1]
        line = texts[s.file][s.line-1]
        start = s.column - 1 - len(prefix) - 1
        require(start>=0 and line[start:].startswith(prefix+".mobs."+fn+"()")
                and (line[:start].endswith((" ", "(", "!")) or
                     (s.body==RUN and s.line==784 and line[:start].strip()=="for i in 0..")),
                f"QA wrong receiver {s}")
        where = "298-300>90-92" if fn=="len" else "302-304>94-96"
        origin = (ROOTS | LOCAL)[s.body]
        if s.body==SQUAD and prefix=="self.world":
            origin = "Lab.world:511"
        fields = (*s,NORMAL,NORMAL,"R",PHASE,DATASET,MASK,"visible.id.length",where,
                  role,epoch,origin,ROUTES[s.body])
        lines.append("\t".join(map(str,fields)))
        bindings[s] = {(PHASE, DATASET)}
        require_binding(s, bindings[s])
    return "\n".join(lines)+"\n", bindings
