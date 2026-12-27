"""S01.3: compare typed table operations to both ownership registries."""
from collections import Counter, defaultdict
from hashlib import sha256
from typing import NamedTuple

from collect_world import SIM, relative, require


class Operation(NamedTuple):
    target: str
    file: str
    line: int
    column: int
    body: str
    expanded: bool
    mode: str
    table: str
    field: str
    call: str


def read_operations(out, units, tags):
    """One compiler output per unit; keep macro multiplicity in each profile."""
    operations = defaultdict(Counter)
    for u in units:
        key = u["key"]
        tag = tags[u["profile"]]
        if key["test"]:
            tag = tag.lower()
        files = set(u["files"])
        with (out / (u["ident"] + ".structural.tsv")).open(encoding="utf-8") as f:
            for line in f:
                path, n, c, body, macro, mode, table, field, call = line.rstrip("\n").split("\t")
                file = relative(path)
                require(file in files and macro in ("true", "false"), f"bad table span {file}:{n}")
                op = Operation(key["target"], file, int(n), int(c), body, macro == "true",
                               mode, table, field, call)
                operations[op][tag] += 1
    return operations


def profiles(counts):
    """Each code is a pair of bitsets (ordinary/test) with fixed multiplicity."""
    def bitmap(codes):
        return f"{sum(1 << int(k[1:]) for k in codes):016x}"

    parts = []
    for n in sorted(set(counts.values())):
        selected = [tag for tag, count in counts.items() if count == n]
        normal = bitmap(tag for tag in selected if tag.isupper())
        test = bitmap(tag for tag in selected if tag.islower())
        parts.append(f"{normal}/{test}" + (f"*{n}" if n > 1 else ""))
    return ";".join(parts)


WORLD = "src/ecs/world.rs"
GUEST = "src/network/client_projection.rs"
BOSSES = "src/ecs/bosses.rs"
MOBS = "src/ecs/mobs.rs"
COMBAT = "src/ecs/systems/combat.rs"
MOVE = "src/ecs/systems/movement.rs"
SKILLS = "src/ecs/systems/skills.rs"
COOP = "src/ecs/systems/coop.rs"
QA = "src/qa/lab.rs"
# table -> (defining module, World field, World declaration, constructor,
#           ClientProjection declaration, guest replace mask)
TABLES = {
    "BossTable":       ("bosses", "bosses", 424, 682, 23, "guest.boss.roster"),
    "DirectorTable":   ("directors", "directors", 451, 706, 24, "guest.director.table"),
    "MobTable":        ("mobs", "mobs", 441, 698, None, None),
    "VisibleMobs":     ("mobs", None, None, None, 25, "guest.mob.table"),
    "ProjectileTable": ("projectiles", "projectiles", 442, 699, 26, "guest.projectile.table"),
    "GemTable":        ("gems", "gems", 443, 700, 27, "guest.gem.table"),
    "StructureTable":  ("structures", "structures", 446, 703, 28, "guest.structure.table"),
    "AcidPoolTable":   ("acid_pools", "acid_pools", 447, 704, 29, "guest.acid_pool.table"),
    "BlackHoleTable":  ("black_holes", "black_holes", 448, 705, 30, "guest.black_hole.table"),
}
TYPES = {f"::ecs::{module}::{table}": table for table, (module, *_) in TABLES.items()}
TYPES["::ecs::mobs::SimulationColumns"] = "MobTable"
GUEST_PHASE = "P3.n2.table_replace"
GUEST_OWNER = "net.guest.projected_world"
INIT = ("P2.frame.open", "P2.frame.restart", "P2.ai.headless_init")
INIT_MASKS = {"BossTable": "authority.boss.roster", "DirectorTable": "authority.director.membership",
              "MobTable": "authority.mob.membership"}


# Approved Init5 structural slice. No alternate World or broad ownership grants.
# This is a source-pinned terminal contract, not a path search.
EMPTY_BODY = "ecs::world::World::with_rng"
EMPTY_PLAY = "src/play_scene.rs"
EMPTY_MAIN = "src/main.rs"
EMPTY_HEAD = "src/ai/simulation.rs"
EMPTY_TABLE = "src/ecs/table.rs"
EMPTY_NATIVE = "Anti_VS"
EMPTY_NORM = {f"N{i:02d}" for i in range(64)}
EMPTY_BOTH = EMPTY_NORM | {t.lower() for t in EMPTY_NORM}
EMPTY_TERMS = (
    (699, "projectiles", 442, "ProjectileTable", 26, "with_capacity", 1500, 14, "kernel.projectiles", "projectile.empty_init"),
    (700, "gems", 443, "GemTable", 19, "with_capacity", 3000, 4, "kernel.gems", "gem.empty_init"),
    (703, "structures", 446, "StructureTable", 25, "new", 0, 13, "kernel.structures", "structure.empty_init"),
    (704, "acid_pools", 447, "AcidPoolTable", 25, "new", 0, 8, "kernel.pools-and-holes", "acid_pool.empty_init"),
    (705, "black_holes", 448, "BlackHoleTable", 26, "new", 0, 10, "kernel.pools-and-holes", "black_hole.empty_init"),
)
EMPTY_ROUTES = {
    "P2.frame.open": (
        "match boundary",
        "PlayScene::new:30>new_world:40>World::interactive:639>World::seeded:643>with_rng:680",
        "ordinary APP non-QA; !guest; fresh authority before setup and first frame",
    ),
    "P2.frame.restart": (
        "replace old owner with new epoch",
        "PlayScene::restart:63>new_world:40>World::interactive:639>World::seeded:643>with_rng:680",
        "ordinary APP non-QA; Authority only; fresh RHS after begin_match and before replace/rejoin",
    ),
    "P2.ai.headless_init": (
        "new seeded World before first authoritative tick",
        "simulation:127>run_headless_simulation_inner:162>World::seeded:643>with_rng:680",
        "ordinary SIM; no-op setup entry 127; before setup/first tick; exclude sensor-ablation 139",
    ),
}
EMPTY_PINS = {'src/ai/simulation.rs': '6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4', 'src/content/structures.rs': '13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0', 'src/ecs/acid_pools.rs': '27ff1c029446f6e8a4ec573ec69a0bedd153a6399cafba181d57bde6121e47e7', 'src/ecs/black_holes.rs': 'bc39bc0b039af10f45e9ec61d7028b5510724e1e71e50cb667fe7f9c57d1f452', 'src/ecs/gems.rs': '2eb0660af48842502c41504df204da67ab6f2cdb2b12b8ff8c851f05a8fa8f2c', 'src/ecs/projectiles.rs': '2b0e59ad1947fa63a0e1b8efc5f67b609a863bc1496151e7131c68c77205f9c1', 'src/ecs/structures.rs': 'fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c', 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2', 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff', 'src/main.rs': '0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d', 'src/play_scene.rs': '003ace4a745bd386922e4980b17b09df4335a1165b3e01ad79ee73e429ade181', 'src/simulation_lib.rs': '309454f1ad1d8278bc86d76920c5cc090c8d72d373c5036188bb3ebae6055a7d'}

def empty_init_contract():
    return {
        "schema": "anti-vs-world-empty-init/1", "source": WORLD, "body": EMPTY_BODY,
        "routes": {p: dict(epoch=e, route=r, guard=g) for p, (e, r, g) in EMPTY_ROUTES.items()},
        "terminals": {f"{n}:13": dict(field=f, table=tid, dataset=d, mask=m, constructor=c)
                      for n, f, _, tid, _, c, _, _, d, m in EMPTY_TERMS},
    }

def empty_init_site_key(n, field):
    return (SIM, WORLD, EMPTY_BODY, n, 13, False, "init", field, "")

def empty_init_expected():
    return {empty_init_site_key(n, f): tuple((p, m) for p in EMPTY_ROUTES)
            for n, f, _, _, _, _, _, _, _, m in EMPTY_TERMS}

def empty_init_ledger(site, pairs):
    """Only a complete exact local binding is exempt from the old broad writes check."""
    ref = empty_init_expected().get(site)
    return ref is not None and tuple(pairs) == ref

def empty_init_sources(root):
    out = {}
    for f in EMPTY_PINS:
        p = root / f
        require(p.resolve().is_relative_to((root / "src").resolve()), "empty-init source escape")
        out[f] = p.read_bytes()
    return out

def empty_init_source_check(blobs):
    require(set(blobs) == set(EMPTY_PINS) and all(sha256(b).hexdigest() == EMPTY_PINS[f] for f, b in blobs.items()),
            "empty-init source pins changed")
    src = {k: b.decode("utf8").splitlines() for k, b in blobs.items()}
    anchors = {
        WORLD: {639: "Self::seeded(seed, false)", 643: "Self::with_rng(Pcg32::new(seed), is_headless)", 680: "fn with_rng("},
        EMPTY_PLAY: {27:"if guest", 28:"return Self::Guest", 30:"Self::new_world(", 31:"Self::Authority(",
                     40:"World::interactive()", 45:"spawn_blood_altar_with_presentation(", 50:"spawn_corner_obelisks(",
                     61:"if let Self::Authority(", 62:"driver.begin_match();", 63:"(*world, *presentation) = Self::new_world(",
                     64:"driver.rejoin_commands()",65:"execute_command_with_presentation("},
        EMPTY_MAIN: {360:"PlayScene::new(net_driver.is_network_client()",533:"PlayScene::new(net_driver.is_network_client()",
                     1235:"Restart if !net_driver.is_network_client()",1236:"scene.restart(",
                     1279:"KeyCode::Space) && !net_driver.is_network_client()",1280:"scene.restart("},
        EMPTY_HEAD: {127:"|_| {}, on_frame)",130:"feature = \"sensor-ablation\"",162:"World::seeded(seed, true)",
                     195:"spawn_blood_altar(",196:"spawn_corner_obelisks(",197:"setup(&mut world);",199:"while !tick::match_finished"},
        EMPTY_TABLE: {89:"impl Default for $table",91:"Self::with_capacity(0)",96:"pub fn new() -> Self",
                      97:"Self::default()",100:"pub fn with_capacity(",102:"Column(Vec::with_capacity(capacity))",
                      103:"Column(Vec::with_capacity(capacity))",104:"Column(Vec::with_capacity(capacity))",
                      105:"$resource: $initial",109:"self.$first.len()",118:"pub fn reserve(",124:"pub fn push(",
                      128:"$prepare",131:".push(entity.$first)",151:"self.truncate(0)"},
        "src/ecs/acid_pools.rs": {18:"resource { next_id: usize = 1, }",19:"prepare |table, pool|",
                                 21:"pool.id = table.next_id",22:"table.next_id.checked_add(1)"},
        "src/content/structures.rs": {303:".push(",439:".push("},
    }
    require(all(needle in src[f][n-1] for f, pairs in anchors.items() for n, needle in pairs.items()),
            "empty-init guard/order/constructor drift")
    for n, f, decl, tid, _, method, cap, _, _, _ in EMPTY_TERMS:
        prefix = f"super::{f}::{tid}"
        require(src[WORLD][decl-1].strip() == f"pub {f}: {prefix}," and
                src[WORLD][n-1].strip() == f"{f}: {prefix}::{method}({cap or ''}),",
                "empty-init exact owned field or fresh constructor drift")
        require(any(f"{tid}, " in ln for ln in src["src/ecs/"+f+".rs"][:7]), "empty-init packed table declaration")
    return src

def verify_empty_init(sites, operations, tables, phases, owners, registry, rules, units, tags, blobs):
    require(rules.get("empty_init") == empty_init_contract(), "empty-init schema/field/caller/epoch drift")
    require(tuple(EMPTY_ROUTES) == INIT and not set(INIT) & set(rules["phase"]),
            "empty-init cannot use global phase masks")
    require(set(tags.values()) == EMPTY_NORM, "empty-init profile graph")
    empty_init_source_check(blobs)
    # Bind distinct APP/SIM lanes. APP tags may also compile in QA; they do not
    # authorize the ordinary frame route there, and :139 gets no headless grant.
    scope = {}
    for target in (SIM, EMPTY_NATIVE):
        use = [u for u in units if u["key"]["target"] == u["key"]["package"] == target
               and not u["key"]["test"] and (target == SIM or "qa-panel" not in u["key"]["features"])]
        scope[target] = {u["profile"]:u for u in use}
        require(len(use) == len(scope[target]) == (64 if target == SIM else 48), "empty-init caller cfg partition")
        must = tuple(EMPTY_PINS) if target == SIM else (EMPTY_PLAY, EMPTY_MAIN)
        if target == SIM:
            must = tuple(f for f in must if f not in (EMPTY_PLAY, EMPTY_MAIN))
        require(all(set(must) <= set(u["files"]) for u in use), "empty-init caller module closure")
        require(len({u["ident"] for u in use}) == (40 if target == SIM else 48), "empty-init unique typed unit scope")
    require(set(scope[EMPTY_NATIVE]) < set(scope[SIM]) and
            all(scope[EMPTY_NATIVE][k]["key"]["triple"] == scope[SIM][k]["key"]["triple"] for k in scope[EMPTY_NATIVE]),
            "empty-init APP to SIM scope mismatch")
    # These are typed World access contexts, not synthetic call Sites. Exact
    # ingress target and order are checked by full pinned source above.
    ctx = (
        (EMPTY_NATIVE,EMPTY_PLAY,"play_scene::PlayScene::new_world",40,25,False,"value","*",""),
        (EMPTY_NATIVE,EMPTY_PLAY,"play_scene::PlayScene::restart",63,15,False,"write","*",""),
        (EMPTY_NATIVE,EMPTY_PLAY,"play_scene::PlayScene::restart",63,77,False,"read","match_rules","play_scene::PlayScene::new_world"),
        (SIM,WORLD,"ecs::world::World::interactive",639,9,False,"value","*",""),
        (SIM,WORLD,"ecs::world::World::seeded",643,9,False,"value","*",""),
        (SIM,EMPTY_HEAD,"ai::simulation::run_headless_simulation_inner",162,21,False,"value","*",""),
    )
    require(all(sites.get(k) == EMPTY_BOTH for k in ctx), "empty-init typed caller/context drift")
    reverse = {q["dataset"]: q["systems"] for q in registry["dataset_system_join"]}
    central = {q["id"]: q for q in registry["systems"]}
    require(len(reverse) == len(registry["dataset_system_join"]) and len(central) == len(registry["systems"]),
            "empty-init duplicate registry owner/phase")
    links, witnesses = {}, {}
    for n, f, decl, tid, c, method, cap, width, ds, mask in EMPTY_TERMS:
        require(owners.get(f) == ds and
                (tables[tid]["id"],tables[tid]["owner_authority"],tables[tid]["current_family"],tables[tid]["physical_columns"]) ==
                ("storage."+tid, f"{WORLD}:{decl}", ds, width), "empty-init physical owner/table mismatch")
        path = f"::ecs::{f}::{tid}"
        raw = Operation(SIM,WORLD,n,13,EMPTY_BODY,False,"init",path,"",f)
        result = Operation(SIM,WORLD,n,c,EMPTY_BODY,False,"result",path,"",path.removeprefix("::")+"::"+method)
        site = unique((s for s in sites if s == empty_init_site_key(n, f)), "empty-init exact World Site")
        require(sites.get(site) == EMPTY_BOTH and
                all(set(operations.get(o, {})) == EMPTY_BOTH and set(operations[o].values()) == {1} for o in (raw,result)),
                "empty-init typed field/constructor/cfg mismatch")
        for ph, (epoch, _, _) in EMPTY_ROUTES.items():
            p = phases[ph]
            require(p == central[ph] and p["checkpoint"] == "P2" and p["source_epoch"] == epoch,
                    "empty-init phase epoch/caller registry drift")
            require(p["resources"].count(ds) == 1 and reverse.get(ds, []).count(ph) == 1 and ph not in rules["join"].get(ds, []),
                    "empty-init missing/duplicate reciprocal owner")
            require(mask not in p["writes"] and
                    (tid != "StructureTable" or p["writes"].count("authority.structure.spawn") == 1),
                    "empty-init local mask and late spawn must remain separate")
        pairs = empty_init_expected()[site]
        links[raw] = ("empty-init-mask", ",".join(f"{ph}={mask}" for ph, mask in pairs))
        witnesses[site] = pairs
    require(len(links) == len(witnesses) == 5, "empty-init exact five terminals")
    return links, witnesses


def catalog(data, phases, owners):
    tables = {r["storage_type"]: r for r in data["physical_storage"]}
    require(len(tables) == len(data["physical_storage"]) and tables.keys() == TABLES.keys(),
            "structural storage drift")
    columns = {}
    for table, (_, field, declaration, _, guest, replace) in TABLES.items():
        row = tables[table]
        names = [entry.split(":")[0] for entry in row["column_root_types"]]
        require(len(set(names)) == len(names) == row["physical_columns"], f"column roots: {table}")
        columns[table] = set(names)
        if field:
            require(row["owner_authority"] == f"{WORLD}:{declaration}" and
                    owners[field] == row["current_family"], f"World owner: {table}")
        else:
            require("owner_authority" not in row and row["current_family"] == GUEST_OWNER,
                    f"guest-only table: {table}")
        if guest:
            require(row["owner_guest"] == f"{GUEST}:{guest}", f"projection owner: {table}")
            role = "BossRoster" if table == "BossTable" else table
            p8 = phases["P8.N2.guest.columns." + role]
            require(GUEST_OWNER in p8["resources"] and
                    p8["writes"][0] == f"guest-only concrete typed SoA owner {role}" and
                    [w.partition(" <= ")[0] for w in p8["writes"][1:]] == names,
                    f"guest projection schema: {table}")
            if table == "VisibleMobs":
                # The existing check_types syn pass binds each projection RHS at 410..421
                # and the corresponding push_reserved arguments. Never grant authority
                # rights or treat stored structural receiver rows as resolved Into calls.
                visible = "id target_boss_id pos vel health status tier radius is_undead is_elite is_hero hero_enrage_timer".split()
                require(names == visible and p8["writes"][1:] == [
                    f"{f} <= accepted typed display projection (src/network/snapshot_projection.rs:{410+n})"
                    for n, f in enumerate(visible)], "VisibleMobs guest RHS registry locator")
            require(replace in phases[GUEST_PHASE]["writes"] and
                    GUEST_OWNER in phases[GUEST_PHASE]["resources"], f"replace owner: {table}")
        else:
            require("owner_guest" not in row, f"authority-only table: {table}")
    # The private mob columns and shared visible prefix are disjoint.
    require(columns["VisibleMobs"] < columns["MobTable"], "mob prefix drift")
    return tables, columns


# Each entry is a typed *site*, not an operation count at runtime. The
# second layer, where present, describes the encompassing ordinary phase.
# No phase is inferred from same-line candidates alone.
def authority_sites():
    director = (("P6.AI1.director_neural_apply", "world.mobs.spawn"),
                ("P6.AI1.director_fallback_apply", "world.mobs.spawn"))
    place = (("P7.command.place", "authority.structure.spawn"),)
    altar = (("P6.AI1.director_neural_apply", "world.structure.layout"),
             ("P6.AI1.director_fallback_apply", "world.structure.layout"))
    initial = (("P2.frame.open", "authority.structure.spawn"),
               ("P2.frame.restart", "authority.structure.spawn"),
               ("P2.ai.headless_init", "authority.structure.spawn"))
    gem = (("P7.combat.gem_xp", "authority.gem.membership"), ("P1.combat.xp", "g@after_combat"))
    join = (("P7.command.join", "authority.boss.roster"), ("P2.ai.headless_init", "authority.boss.roster"))
    hero = "P7.skills.hero_clone"
    personnel = "P7.skills.weapon_scratch"
    routes = {
        ("src/content/mobs.rs", 498): ("MobTable", "push", (
            ("P7.command.squads", "authority.mob.spawn"), ("P7.command.maxsquads", "authority.mob.spawn"),
            ("P1.dec.callback", "mi@now")) + director),
        ("src/content/mobs.rs", 526): ("MobTable", "push", (
            ("P7.skills.structure_spawn", "authority.mob.spawn"), ("P1.skills.structures", "mi@now"))),
        ("src/content/structures.rs", 303): ("StructureTable", "push", place + altar + initial),
        ("src/content/structures.rs", 394): ("StructureTable", "push", place),
        ("src/content/structures.rs", 439): ("StructureTable", "push", initial),
        (WORLD, 474): ("BossTable", "insert", join),
        (BOSSES, 101): ("BossTable", "push", join),
        (COMBAT, 1198): ("ProjectileTable", "retain_by", (
            ("P7.combat.expiry", "authority.proj.membership"), ("P1.combat.expire", "pr@after_combat"))),
        (COMBAT, 1214): ("MobTable", "remove_dead_with", (
            ("P7.combat.mob_death", "authority.mob.membership"), ("P1.combat.mob_deaths", "mi@after_combat"))),
        (COMBAT, 1314): ("ProjectileTable", "push", (
            ("P7.combat.mob_death", "authority.proj.spawn"), ("P1.combat.mob_deaths", "pr@after_combat"))),
        (COMBAT, 1337): ("StructureTable", "retain_live_or", (
            ("P7.combat.structure_death", "authority.structure.membership"),
            ("P1.combat.structure_deaths", "st@after_combat"))),
        (WORLD, 741): ("GemTable", "append", gem),
        (COMBAT, 1497): ("GemTable", "retain_by", gem),
        (COMBAT, 1533): ("GemTable", "clear", gem),
        (COMBAT, 1615): ("GemTable", "retain_by", gem),
        (MOVE, 405): ("AcidPoolTable", "retain_by", (
            ("P7.movement.arcs_acid", "authority.pool.live"), ("P1.move.pools", "pools@after_move"))),
        (SKILLS, 1645): ("ProjectileTable", "append", (
            (personnel, "authority.proj.spawn"), ("P1.skills.personal", "pr@now"))),
        (SKILLS, 1646): ("AcidPoolTable", "append", (
            (personnel, "authority.pool.spawn"), ("P1.skills.personal", "pools@now"))),
        (SKILLS, 1720): ("ProjectileTable", "push", (
            ("P7.skills.ranged", "authority.proj.spawn"), ("P1.skills.ranged", "pr@now"))),
        (SKILLS, 1984): ("BlackHoleTable", "retain_by", (
            ("P7.skills.holes", "authority.holes"), ("P1.skills.holes", "pools@now"))),
    }
    for line, table, op, mask, now in (
        (2223, "GemTable", "retain_by", "authority.gem.membership", "g"),
        (2243, "BlackHoleTable", "push", "authority.holes", "pools"),
        (2260, "ProjectileTable", "push", "authority.proj.spawn", "pr"),
        (2284, "MobTable", "push", "authority.mob.spawn", "mi"),
        (2321, "StructureTable", "push", "authority.structure.spawn", "st"),
    ):
        routes[SKILLS, line] = (table, op, ((hero, mask), ("P1.skills.heroes", now + "@now")))
    return routes


# The control flow above the site's own phase is checked at the typed
# World entry when the registry uses a broader P1 operation.
ENTRY = {
    "P1.skills.personal": (COOP, 331), "P1.skills.ranged": (COOP, 337),
    "P1.skills.holes": (COOP, 339), "P1.skills.heroes": (COOP, 340),
    "P1.combat.expire": (COMBAT, 431), "P1.combat.mob_deaths": (COMBAT, 433),
    "P1.combat.structure_deaths": (COMBAT, 434), "P1.combat.xp": (COMBAT, 437),
}


def normal(entries):
    return {op for op, tags in entries.items() if any(t.isupper() for t in tags)}


def unique(candidates, label):
    found = list(candidates)
    require(len(found) == 1, f"expected one {label}, got {len(found)}: {found[:3]}")
    return found[0]


def verified_routes(sites, operations, tables, phases, tags):
    """Resolve method bodies and concrete role, retaining actual and proxy anchors."""
    world = normal(sites)
    ordinary = normal(operations)
    links = {}
    anchors = {}
    witnesses = {}

    def at(file, line, table, call, mode="receiver"):
        return unique((op for op in ordinary if op.file == file and op.line == line and
                       not op.expanded and not op.field and op.mode == mode and
                       TYPES[op.table] == table and op.call.split("::")[-1] == call),
                      f"{table}.{call} {file}:{line}")

    def seen(op, role, reference=None):
        key = (TYPES[op.table], f"{op.file}:{reference or op.line}")
        if key[1] in tables[key[0]]["writer_anchors"]:
            require(key not in anchors, f"multiple structural effects at {key}")
            anchors[key] = (op, role)

    def access(file, line, place, mode="borrow-mut"):
        return unique((s for s in world if s.file == file and s.line == line and
                       s.place == place and s.mode == mode and not s.expanded),
                      f"{mode} {place} {file}:{line}")

    def typed_call(file, line, name):
        site = access(file, line, "*")
        require(site.call.removeprefix("anti_vs_sim::") == name, f"delegation changed {site}")
        return site

    def bind(op, scope, routes):
        require(op not in links, f"ambiguous table role {op}")
        links[op] = (scope, ",".join(routes))

    # Constructors establish storage even when it is empty. Only the three
    # explicitly masked initializations receive a membership mask.
    for table, (_, field, _, line, _, _) in TABLES.items():
        if field is None:
            continue
        op = at(WORLD, line, table, field, "init")
        w = access(WORLD, line, field, "init")
        require(op.target == w.target == SIM and op.body == w.body and op.column == w.column and
                set(operations[op]) == sites[w],
                f"initializer drift {table}")
        for phase in INIT:
            p = phases[phase]
            require("kernel.world.scope" in p["resources"], f"world context {phase}")
            if table in INIT_MASKS:
                require(INIT_MASKS[table] in p["writes"] and tables[table]["current_family"] in
                        p["resources"] and f"{WORLD}:{line}" in p["source_refs"], f"init {table}")
        if table in INIT_MASKS:
            witnesses[w] = tuple((phase, INIT_MASKS[table]) for phase in INIT)
        bind(op, "init-mask" if table in INIT_MASKS else "world-init-context", INIT)
        seen(op, "initialization")

    for (file, line), (table, member, pairs) in authority_sites().items():
        op = at(file, line, table, member)
        require({k for k in operations[op] if k.isupper()} == tags, f"conditional writer {op}")
        if (file, line) not in ((BOSSES, 101), (COMBAT, 1615)):
            field = TABLES[table][1]
            w = unique((s for s in world if s.file == file and s.line == line and s.body == op.body
                        and s.place.removeprefix("~") == field and s.call == op.call
                        and s.mode == "borrow-mut" and not s.expanded), f"World receiver {op}")
            # World HIR points at the field, structural HIR at the start
            # of the receiver. Aliases carry their own identical span.
            prefix = "" if w.place.startswith("~") else ("self." if file == WORLD else "world.")
            require(op.target == w.target == SIM and w.column == op.column + len(prefix),
                    f"different typed receiver spans {w} vs {op}")
            require(sites[w] == set(operations[op]), f"different receiver cfg {op}")
            witnesses[w] = pairs
        for phase, mask in pairs:
            p = phases[phase]
            module, loc = ENTRY.get(phase, (file, line))
            require(tables[table]["current_family"] in p["resources"] and mask in p["writes"] and
                    f"{module}:{loc}" in p["source_refs"], f"writer {op} -> {phase}/{mask}")
            if phase in ENTRY:
                entry = access(module, loc, "*").call
                if (file, line) in ((WORLD, 741), (COMBAT, 1615)):
                    # These helpers are linked to the XP entry below.
                    require(entry == "ecs::systems::combat::distribute_gem_xp_and_level_ups",
                            f"XP entry {entry}")
                else:
                    require(entry == op.body, f"writer delegated elsewhere {op}")
        bind(op, "authority", (p + "=" + m for p, m in pairs))
        seen(op, "authority-site")

    # A whole-World replacement and its two fresh table inserts are not
    # three writes to the existing table. Verify typed delegation; the
    # pinned syn check proves the Authority guard and the order vs commands.
    restart = phases["P2.frame.restart"]
    require(restart["cfg"] == "app, not qa-panel, Authority Local or ordinary Host" and
            restart["query"] == "only Authority variant; retain current rules by value" and
            restart["source_epoch"] == "replace old owner with new epoch" and
            restart["order"] == "begin -> replace -> ordered returned commands" and
            restart["apply"] == "new world before command drain", "restart Authority contract")
    scene, content = "src/play_scene.rs", "src/content/structures.rs"
    for path, lines in ((scene, (40, 45, 47, 50, 61, 63)), (content, (269, 303, 439))):
        require(all(f"{path}:{line}" in restart["source_refs"] for line in lines),
                f"missing restart route anchor: {path}")
    reset = access(scene, 63, "*", "write")
    retained = access(scene, 63, "match_rules", "read")
    fresh = access(scene, 40, "*", "value")
    altar = at(content, 303, "StructureTable", "push")
    corners = at(content, 439, "StructureTable", "push")
    relay = typed_call(content, 269, altar.body)
    first = typed_call(scene, 47, relay.body)
    second = typed_call(scene, 50, corners.body)
    require(reset.body == retained.body == "play_scene::PlayScene::restart" and
            retained.call == fresh.body == first.body == second.body == "play_scene::PlayScene::new_world" and
            relay.body == "content::structures::spawn_blood_altar_with_presentation" and
            altar.body == "content::structures::spawn_tier_altar_with_presentation" and
            corners.body == "content::structures::spawn_corner_obelisks", "restart structure delegation")
    for s, column in ((reset, 15), (retained, 77), (fresh, 25), (first, 18), (second, 36), (relay, 54)):
        require(s.target == ("Anti_VS" if s.file == scene else SIM) and s.column == column and
                {k for k in sites[s] if k.isupper()} == tags, f"restart receiver/cfg: {s}")

    # Direct World accesses stop at helper boundaries. Connect the actual
    # callee and body rather than treating &mut or an allocator as insertion.
    boss = at(WORLD, 474, "BossTable", "insert")
    require(boss.call == at(BOSSES, 101, "BossTable", "push").body, "Boss insert -> push")
    roster = at(BOSSES, 70, "BossTable", "collect", "result")
    require(roster.body == "ecs::bosses::BossTable::from_players", "Boss roster construction")
    bind(roster, "shared-constructor", INIT)
    seen(roster, "shared-constructor")

    xp = access(COMBAT, 437, "*").call
    append = at(WORLD, 741, "GemTable", "append")
    require(typed_call(COMBAT, 1482, append.body).body == xp, "gem append origin")
    merge = at(COMBAT, 1485, "GemTable", "merge_excess_gems", "argument")
    require(merge.call == access(COMBAT, 1485, "gems").call and merge.body == xp, "gem merge origin")
    compact = at(COMBAT, 1615, "GemTable", "retain_by")
    for line in (1626, 1628):
        delegate = at(COMBAT, line, "GemTable", "compress_gems_grid", "argument")
        require(delegate.body == merge.call and delegate.call == compact.body, f"gem merge {line}")
        bind(delegate, "delegation", ("P7.combat.gem_xp",))
    bind(merge, "delegation", ("P7.combat.gem_xp",))

    # Public API; the only ordinary direct World caller here is the QA lab,
    # not P7.combat.gem_xp. Do not silently expand the authority registry.
    single = at(WORLD, 728, "GemTable", "push")
    require(access(WORLD, 728, "gems").call == single.call and
            {(s.file, s.line) for s in world if s.call.removeprefix("anti_vs_sim::") == single.body}
            == {(QA, 808)}, "review insert_dropped_gem callers")
    require("tool.qa_owned_world" in phases["P6.Tool1.qa_owner"]["writes"], "QA fixture scope")
    bind(single, "public-api-with-qa-caller", ("P6.Tool1.qa_owner",))

    for file, line, field, table, end in (
        (MOVE, 371, "acid_pools", "AcidPoolTable", 405),
        (COMBAT, 1191, "projectiles", "ProjectileTable", 1198),
    ):
        start = access(file, line, field)
        stop = access(file, end, "~" + field)
        require(start.body == stop.body and stop.call == at(file, end, table, "retain_by").call,
                f"retain alias {field}")
        anchors[table, f"{file}:{line}"] = (at(file, end, table, "retain_by"), "borrow-only")
    retire = at(MOBS, 380, "MobTable", "retain_slots")
    require(at(COMBAT, 1214, "MobTable", "remove_dead_with").call == retire.body, "mob death helper")
    anchors["MobTable", f"{MOBS}:379"] = (retire, "method-declaration")

    # Same physical type, different storage. Only these typed guest transfers
    # are accepted. P8 verifies column names; P3 owns replacement operations.
    def guest_at(line, col, table, method, mode, body):
        # Compilation in QA/test is not admission of a guest frame. Bind the concrete
        # APP owner, full callee/type, column and multiplicity before routing this leaf.
        op = at(GUEST, line, table, method, mode)
        ty = f"::ecs::{TABLES[table][0]}::{table}"
        call = "anti_vs_sim" + ty + "::" + method if mode == "receiver" else method
        require(op == Operation(EMPTY_NATIVE, GUEST, line, col, body, False, mode, ty, "", call)
                and set(operations[op]) == EMPTY_BOTH and set(operations[op].values()) == {1},
                f"guest typed target/body/column/cfg drift: {table} {line}:{col}")
        return op

    default = "<network::client_projection::ClientProjection as std::default::Default>::default"
    accept = "network::client_projection::ClientProjection::accept_at"
    for line, table in enumerate(("BossTable", "DirectorTable", "VisibleMobs", "ProjectileTable",
                                  "GemTable", "StructureTable", "AcidPoolTable", "BlackHoleTable"), 53):
        init = guest_at(line, 13, table, TABLES[table][1] or "mobs", "init", default)
        require(GUEST_OWNER in phases["P2.frame.open"]["resources"], "guest opening context")
        bind(init, "guest-init-context", ("P2.frame.open",))
    for table, start, end, method in (
        ("BossTable", 246, 246, ""), ("DirectorTable", 251, 253, "push"),
        ("VisibleMobs", 255, 258, "push"), ("ProjectileTable", 260, 262, "extend"),
        ("GemTable", 263, 265, "extend"), ("StructureTable", 266, 268, "extend"),
        ("AcidPoolTable", 269, 271, "extend"), ("BlackHoleTable", 272, 274, "extend"),
    ):
        require(f"{GUEST}:{start}" in phases[GUEST_PHASE]["source_refs"], f"guest entry {table}")
        # Five extend calls split the receiver and the registered method
        # token across adjacent lines. The HIR coordinate is the receiver.
        line = end - 1 if method == "extend" else end
        finish = guest_at(line, 13 if method == "push" else 9, table, method,
                          "receiver" if method else "assign", accept)
        routes = [GUEST_PHASE + "=" + TABLES[table][5]]
        if method:
            clear = guest_at(start, 9, table, "clear", "receiver", accept)
            require(clear.body == finish.body and operations[clear] == operations[finish],
                    f"guest clear/fill {table}")
            bind(clear, "guest-clear", routes)
            seen(clear, "guest-clear")
        bind(finish, "guest-replace", routes)
        seen(finish, "guest-replace", end)
    # The two remaining VisibleMobs references label the sample pass, not
    # row-count changes. Only :324 is a typed view; :327 is the source-only write anchor.
    view = guest_at(324, 39, "VisibleMobs", "positions_mut", "receiver",
                    "network::client_projection::ClientProjection::sample")
    sample = "P3.n2.sample_pos"
    require("guest.mob.pos" in phases[sample]["writes"] and
            GUEST_OWNER in phases[sample]["resources"], "guest sample contract")
    bind(view, "payload-view", (sample,))
    for line, role in ((324, "payload-view"), (327, "sample-context")):
        ref = f"{GUEST}:{line}"
        require(ref in phases[sample]["source_refs"], f"guest context {ref}")
        anchors["VisibleMobs", ref] = (view, role)

    expected = Counter((table, ref) for table, row in tables.items() for ref in row["writer_anchors"])
    require(expected == Counter(anchors.keys()), f"physical writer anchors {expected - Counter(anchors.keys())}")
    return links, anchors, witnesses


def types_for_columns(columns):
    direct = {path: columns[table] for path, table in TYPES.items() if table != "MobTable"}
    # MobTable itself has no Vec; VisibleMobs is reused, not a second
    # physical push. Count the shared 12 only once in the implementation.
    direct["::ecs::mobs::SimulationColumns"] = columns["MobTable"] - columns["VisibleMobs"]
    return direct


def column_writers(operations, columns, tags):
    actual = defaultdict(Counter)
    physical = types_for_columns(columns)
    for op in normal(operations):
        if not op.field:
            continue
        action = op.call.split("::")[-1]
        if op.mode == "receiver" and action in ("push", "truncate", "swap"):
            require(op.field in physical.get(op.table, ()), f"unknown physical column {op}")
            owner = op.table.removeprefix("::")
            if owner.startswith("ecs::mobs::"):
                if action == "push":
                    body = "ecs::mobs::VisibleMobs::push_reserved" if owner.endswith("VisibleMobs") else (
                        "ecs::mobs::MobTable::push")
                else:
                    body = f"{owner}::{action}_columns"
            else:
                body = owner + "::" + ("retain_slots" if action == "swap" else action)
            callee = ("core::slice::<impl [T]>::swap" if action == "swap" else
                      "std::vec::Vec::<T, A>::" + action)
            require(op.body == body and op.call == callee, f"physical writer drift {op}")
            require({k for k in operations[op] if k.isupper()} == tags and
                    set(operations[op].values()) == {1}, f"conditional or repeated implementation {op}")
            actual[op.table, action][op.field] += 1
    expected = {(path, action): Counter(fields) for path, fields in physical.items()
                for action in ("push", "truncate", "swap")}
    require(actual == expected, f"structural column coverage drift: "
            f"{[k for k in set(expected) | set(actual) if expected.get(k) != actual.get(k)]}")
    for line, owner, method in (
        (108, "VisibleMobs::push", "push_reserved"),
        (321, "MobTable::push", "push_reserved"),
        (361, "MobTable::truncate", "truncate_columns"),
        (367, "MobTable::swap", "swap_columns"),
    ):
        unique((op for op in normal(operations) if op.file == MOBS and op.line == line and
                op.mode == "receiver" and op.body == "ecs::mobs::" + owner and
                op.call == "ecs::mobs::VisibleMobs::" + method), f"shared mob columns {line}")
    return sum(map(len, physical.values()))


MEMBERSHIP = frozenset("""
    push push_reserved insert extend append clear retain retain_by retain_mut retain_slots
    remove_dead_with retain_live_or truncate truncate_columns swap swap_columns
""".split())
CAPACITY = {"reserve", "reserve_columns"}
VIEWS = frozenset("""
    row_mut iter_mut positions_mut last_mut first_mut get_mut tiers_mut others_mut damage_mut
    attack_columns health_geometry for_each_motion
""".split())


def kind(op):
    method = op.call.split("::")[-1]
    if op.mode == "result":
        return "constructor-or-move"
    if op.mode in ("init", "literal"):
        return "initialization"
    if op.mode == "assign" and op.table == "::ecs::acid_pools::AcidPoolTable" and op.field == "next_id":
        return "identity-control"
    if op.mode == "receiver" and op.field and method == "fill":
        return "payload-fill"
    if op.mode == "assign":
        return "column-replacement" if op.field else "replacement"
    if op.mode in ("argument", "expose"):
        return "delegate-or-view"
    if op.mode == "receiver" and method in MEMBERSHIP:
        return "column-operation" if op.field else "membership-api"
    if op.mode == "receiver" and method in CAPACITY:
        return "capacity"
    if op.mode == "receiver" and method in VIEWS:
        return "payload-view"
    raise ValueError(f"review new table candidate {op}")


def context(op, effect, counts, links):
    if not any(k.isupper() for k in counts):
        return "test-only", ""
    if op in links:
        return links[op]
    if op.file == "src/render/art_review.rs":
        return "art-fixture", "P2.tools.art_and_qa"
    if op.file == QA:
        return "qa-lab", "P6.Tool1.qa_owner"
    if op.file.startswith("src/bench/") or op.file == "src/bench.rs":
        return "benchmark-fixture", "P2.tools.profiles"
    if op.file == "src/ai/sensor_audit.rs":
        return "sensor-fixture", "P6.Tool1.sensor_corpus"
    if op.file == "src/ecs/observer/effect_probe.rs":
        return "diagnostic-fixture", "kernel.diagnostic.sidecar"
    if op.file == MOBS or op.file == "src/ecs/" + TABLES[TYPES[op.table]][0] + ".rs":
        return "table-implementation", ""
    if effect in ("membership-api", "column-operation", "replacement", "column-replacement"):
        raise ValueError(f"unrouted table operation {op}")
    if op.file == GUEST:
        return "guest-context", GUEST_OWNER
    return "other-context", ""


def summarize(sites, operations, owners, data, phases, tags, *, registry, rules, units, unit_tags, blobs):
    tables, columns = catalog(data, phases, owners)
    require(all(op.table in TYPES for op in operations), "review new typed ECS storage")
    physical = column_writers(operations, columns, tags)
    links, anchors, witnesses = verified_routes(sites, operations, tables, phases, tags)
    init_contexts, init_witnesses = verify_empty_init(sites, operations, tables, phases, owners, registry, rules,
                                                     units, unit_tags, blobs)
    require(all(links.get(o) == ("world-init-context", ",".join(INIT)) for o in init_contexts) and
            not (set(witnesses) & set(init_witnesses)), "empty-init shadowed or duplicate prior structural credit")
    links.update(init_contexts)
    witnesses.update(init_witnesses)
    # Replacing a whole World is not a row insert. Track it separately so
    # the structural scan never reports eight fictitious table operations.
    resets = {(s.file, s.line, s.body) for s in normal(sites)
              if s.mode in ("write", "rmw") and s.place == "*"}
    require(resets == {("src/play_scene.rs", 63, "play_scene::PlayScene::restart"),
                       (QA, 247, "qa::lab::Lab::reset")} and
            "src/play_scene.rs:63" in phases["P2.frame.restart"]["source_refs"] and
            "tool.qa_owned_world" in phases["P6.Tool1.qa_owner"]["writes"],
            "review whole World replacement")
    roles, effects = Counter(), Counter()
    refs = defaultdict(list)
    for (_, ref), (op, role) in sorted(anchors.items()):
        refs[op].append(ref + "=" + role)
    lines = ["\t".join((*Operation._fields, "normal/test", "storage", "effect", "context",
                        "links", "writer_anchors"))]
    for op, counts in sorted(operations.items()):
        effect = kind(op)
        role, registered = context(op, effect, counts, links)
        if registered and op not in links and registered.startswith("P"):
            require(registered in phases, f"missing phase context {registered}")
        roles[role] += 1
        effects[effect] += 1
        storage = tables[TYPES[op.table]]["id"]
        lines.append("\t".join((*map(str, op), profiles(counts), storage, effect, role, registered,
                                ",".join(refs[op]))))
    return "\n".join(lines) + "\n", dict(
        candidates=len(operations), normal=len(normal(operations)), storage=len(tables),
        implementation_columns=physical, world_resets=len(resets), roles=roles, effects=effects,
        registered_anchors=Counter(role for _, role in anchors.values()), confirmed_contexts=len(links),
        world_sites=len(witnesses), phase_links=sum(map(len, witnesses.values())),
    ), witnesses


def verify_structural(sites, phases, owners, data, out, units, tags, *, registry, rules):
    from collect_world import ROOT

    operations = read_operations(out, units, tags)
    report, summary, witnesses = summarize(sites, operations, owners, data, phases, set(tags.values()),
                                           registry=registry, rules=rules, units=units, unit_tags=tags,
                                           blobs=empty_init_sources(ROOT))
    name = "world-structural.tsv"
    approved, dest = ROOT / "docs/architecture" / name, out / name
    expected = approved.read_text(encoding="utf-8")
    require(not dest.is_symlink() and (not dest.exists() or not dest.samefile(approved)),
            "approved structural report cannot be an output")
    dest.write_text(report, encoding="utf-8", newline="\n")
    require(expected == report, f"typed structural drift; review {out / name}")
    return summary, witnesses
