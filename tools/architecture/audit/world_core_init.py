"""Exact typed fresh World clock, rule, stored-PCG and ledger initializers."""
from hashlib import sha256

from collect_world import SIM, require
import world_scope_init as ingress

NAME = "world-core-init.tsv"
WORLD, BODY, BOTH = ingress.WORLD, ingress.BODY, ingress.BOTH
OPEN, RESTART, HEADLESS = ingress.OPEN, ingress.RESTART, ingress.HEADLESS
ROUTES = ingress.ROUTES
CLOCK = "kernel.core.time-and-random"
IDENTITY = "kernel.world.identity-and-contributors"
TIME, RANDOM = "src/core/time.rs", "src/core/random.rs"
PINS = {
    TIME: "0a980ec843afb61eb3a9595e23238f876043166718e7ccff5de707b6baa1147d",
    RANDOM: "a8d4da9a5ab3e609a6df4594124df4d844316e699011b2d9a9c980f28d08518d",
}
TYPE = "anti_vs_sim::ecs::world::World"
TERMS = (
    (688, 425, "obelisk_contributors", "HashMap<usize,HashSet<u8>>", "HashMap::new()", IDENTITY,
     "id.obelisk_contributors", "fresh empty outer map; no key, contributor admission, nested set, deletion or clear"),
    (689, 426, "structure_contributors", "HashMap<usize,HashSet<u8>>", "HashMap::new()", IDENTITY,
     "id.structure_contributors", "fresh empty outer map; no key, structure attribution, deletion or clear"),
    (690, 427, "simulation_tick", "u32", "0", CLOCK,
     "clock.simulation_tick", "fresh tick index zero; no advance, fixed_dt or frame accumulator"),
    (691, 428, "game_time", "f32", "0.0", CLOCK,
     "clock.game_time", "fresh simulation seconds zero; no frame clock, ticks_to_seconds or final read"),
    (692, 429, "match_rules", "MatchRules", "MatchRules::default()", CLOCK,
     "rules.match_rules", "transient constructor default: cap 20400 ticks, decision every four; not later chosen rules or fixed_dt"),
    (693, 430, "simulation_rng", "Pcg32", "simulation_rng", CLOCK,
     "pcg.simulation_rng", "stores typed Pcg32 input; no creation, warm-up, draw, TLS or writeback here"),
    (701, 444, "used_gem_ids", "HashSet<usize>", "HashSet::new()", IDENTITY,
     "id.used_gem_ids", "fresh empty reservations; no reserve, claim, admission, live gem membership or clear"),
    (702, 445, "next_reward_gem_id", "usize", "usize::MAX", IDENTITY,
     "id.next_reward_gem_id", "initial fallback cursor maximum; no mint, decrement, reservation or insertion"),
    (708, 456, "next_entity_id", "usize", "1", IDENTITY,
     "id.next_entity_id", "initial entity cursor one; no alloc_id, mint, increment, reuse or published ID claim"),
    (709, 457, "total_damage_dealt_to_boss", "f32", "0.0", IDENTITY,
     "total.total_damage_dealt_to_boss", "fresh accumulator zero; no damage event, update, reset or final read"),
)
ANCHORS = {
    "clock": (CLOCK, 427, "u32.tick/f32.seconds"),
    "rules": (CLOCK, 429, "MatchRules/fixed_dt:f32"),
    "pcg": (CLOCK, 430, "simulation_rng:Pcg32"),
    "id": (IDENTITY, 456, "stable_entity_ID+contribution_and_reward_ledgers"),
    "total": (IDENTITY, 457, "total_damage_dealt_to_boss:f32"),
}
# These phases are already registered, but no initializer may turn a broad
# "now"/active/final-state mask into a permission or lend it to another path.
BROAD = {"clock@now", "rules@now", "pcg@entry_stored", "rng@active", "id@now", "total@now",
         "authority.clock", "authority.rules", "authority.pcg", "authority.rng", "authority.id"}


def mask(leaf):
    return leaf + "@fresh_world_rhs"


def expected():
    return {ingress.key(n, f): {(p, ds) for p in ROUTES} for n, _, f, _, _, ds, _, _ in TERMS}


def contract():
    return {"schema": "anti-vs-world-core-init/1", "source": WORLD, "body": BODY, "object_type": TYPE,
            "routes": {p: dict(epoch=e, route=r, guard=g) for p, (e, r, g) in ROUTES.items()},
            "terminals": {f"{n}:13": dict(field=f, decl=f"{WORLD}:{at}", physical_type=t, operation="init",
                                          direction="W", dataset=ds, mask=mask(leaf), rhs=rhs)
                          for n, at, f, t, rhs, ds, leaf, _ in TERMS}}


def require_binding(site, pairs, tags):
    require(expected().get(site) == pairs and tags == BOTH, f"core-init wrong typed terminal, phase or owner: {site}")


def sources(root):
    blobs = ingress.sources(root)
    for f in PINS:
        path = (root / f).resolve()
        require(path.is_relative_to(root / "src"), "core-init source escape")
        blobs[f] = path.read_bytes()
    return blobs


def source_check(blobs):
    require(set(blobs) == (ingress.PINS.keys() | PINS.keys()) and
            all(sha256(blobs[p]).hexdigest() == d for p, d in PINS.items()), "core-init source pin drift")
    src = ingress.source_check({p: blobs[p] for p in ingress.PINS})
    src.update({p: blobs[p].decode("utf8").splitlines() for p in PINS})
    facts = {
        WORLD: {3: "std::collections::{HashMap, HashSet", 643: "Self::with_rng(Pcg32::new(seed), is_headless)",
                648: "with_game_rng(self.simulation_rng", 649: "self.simulation_rng = updated",
                748: "&mut self.used_gem_ids", 749: "issued.reserve(drops.len())", 763: "issued.insert(id)",
                768: "self.next_reward_gem_id -= 1", 778: "self.next_entity_id += 1"},
        ingress.PLAY: {43: "world.match_rules = rules;"},
        ingress.HEAD: {163: "world.match_rules = rules;"},
        TIME: {3: "GAME_DURATION_SECS: f32 = 1020.0", 4: "SIM_TICKS_PER_SECOND: u32 = 20",
               8: "GAME_DURATION_SECS as u32 * SIM_TICKS_PER_SECOND", 24: "DEFAULT: Self = Self(4)",
               48: "cap_ticks: u32", 49: "boss_decision: BossDecisionInterval", 52: "impl Default for MatchRules",
               55: "cap_ticks: DEFAULT_CAP_TICKS", 56: "boss_decision: BossDecisionInterval::DEFAULT"},
        RANDOM: {12: "pub struct Pcg32", 13: "state: u64", 14: "inc: u64", 22: "pub const fn new(seed: u64)",
                 28: "rng.state = rng.state.wrapping_mul", 33: "pub fn next_u32("},
    }
    require(all(s in src[f][n - 1] for f, anchors in facts.items() for n, s in anchors.items()),
            "core-init exact initializer vs runtime boundary drift")
    for n, at, f, t, rhs, *_ in TERMS:
        declaration = src[WORLD][at - 1].split("//", 1)[0].strip().removeprefix("pub ").replace(", ", ",")
        expression = f"{f}: {rhs}," if f != rhs else f + ","
        require(declaration == f"{f}: {t}," and src[WORLD][n - 1] == " " * 12 + expression,
                "core-init exact source declaration/RHS drift " + f)
    return src


def registry_check(phases, resources, owners, data, registry, rules, fields):
    require(rules.get("world_core_init") == contract(), "core-init exact schema/phase/mask/field/RHS drift")
    require(not set(ROUTES).intersection(rules["phase"]) and "fresh_world_rhs" not in registry["editions"],
            "core-init cannot use generic phase rules or epoch")
    one = ingress.one
    for alias, (ds, loc, ty) in ANCHORS.items():
        a = one(registry["authority_resources"], "id", alias)
        require(resources.get(alias) == a and
                (a["owner"], a["dataset"], a["source"], a["line"], a["type"]) == ("World", ds, WORLD, loc, ty),
                "core-init coarse field owner drift " + alias)
    rng = one(registry["authority_resources"], "id", "rng")
    require(rng == resources.get("rng") and rng["owner"] == "World.gameplay_TLS",
            "core-init stored PCG cannot be active TLS")
    t = one(data["datasets"], "id", CLOCK)
    q = one(data["datasets"], "id", IDENTITY)
    require("World PCG/clock match scope" in t["owner_key_lifetime"] and "World match" in q["owner_key_lifetime"] and
            "HashMap<usize,HashSet<u8>>" in q["rust_container_and_physical_layout"],
            "core-init physical World lifetime/storage drift")
    local_masks = {mask(leaf) for _, _, _, _, _, _, leaf, _ in TERMS}
    require(all(not local_masks.intersection(n[k]) for n in registry["systems"] for k in ("reads", "writes")),
            "core-init local masks must not become global")
    for p, (epoch, _, _) in ROUTES.items():
        n = one(registry["systems"], "id", p)
        path, refs = ingress.PHASE_REFS[p]
        require(n == phases.get(p) and n["checkpoint"] == "P2" and n["source_epoch"] == epoch and
                all(n["source_refs"].count(f"{path}:{x}") == 1 for x in refs), "core-init registered phase/caller/epoch drift")
        require(not BROAD.intersection(n["reads"] + n["writes"]), "core-init broad/global permission forbidden")
        for ds in (CLOCK, IDENTITY):
            join = one(registry["dataset_system_join"], "dataset", ds)
            require(n["resources"].count(ds) == join["systems"].count(p) == 1 and p not in rules["join"].get(ds, ()),
                    "core-init missing/duplicate reciprocal owner " + p + ":" + ds)
    for _, at, f, t, _, ds, leaf, _ in TERMS:
        require(owners.get(f) == ds and fields.get(f) == [t, at] and f not in rules["columns"] and
                leaf not in resources, "core-init exact typed leaf owner drift " + f)


def report(src):
    header = "target file body line column expanded mode place call phase dataset mask field rhs source_epoch route guard effect source_sha256 decl_sha256"
    rows = [header.replace(" ", "\t")]
    for n, at, f, t, rhs, ds, leaf, meaning in TERMS:
        hashes = tuple(sha256(src[WORLD][i - 1].encode()).hexdigest() for i in (n, at))
        for p, route in ROUTES.items():
            rows.append("\t".join(map(str, (*ingress.key(n, f), p, ds, mask(leaf), f"World.{f}:{t}",
                                           rhs, *route, meaning, *hashes))))
    return "\n".join(rows) + "\n"


def resolve(*, sites, pending, units, tags, blobs, phases, resources, owners, data, registry, rules,
            linked, used, fields):
    src = source_check(blobs)
    registry_check(phases, resources, owners, data, registry, rules, fields)
    ingress.scope_check(sites, units, tags)
    ingress.raw_body(sites)
    approved = expected()
    witnesses = {s: approved[s] for s in sites if s in approved}
    require(witnesses == approved, "core-init missing exact typed initializer")
    for site, pairs in witnesses.items():
        require_binding(site, pairs, sites[site])
        require(pending.get(site) == "init" and site not in used and not linked.get(site),
                "core-init stale/overlapping or not pending initializer")
    return report(src), witnesses
